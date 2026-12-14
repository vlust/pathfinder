//! A cabinet in 3D, starting from one part on what carries it: its maker's
//! model placed in the part's frame, as its `solid` states, on a rail at
//! its line or on a plate, as its `mount` states.
//!
//! The part's frame is the scene's: seen from the front, x runs right along
//! the part's width, y up along its height and z out of the wall, from the
//! plane it is mounted at. A cabinet's scene ([`cabinet`]) places the same
//! frame on its plate and on each face of its enclosure, and a rack's
//! on each of its plates.

use std::collections::{BTreeMap, BTreeSet};

use pf_aspects::{aspect, Mount, Solid};
use pf_ir::Design;
use pf_ir::Instance;
use pf_scene::transform::{self, Matrix};
use pf_scene::{Builder, Item, ItemKind, Region, Scene, Triangles};
use serde::Serialize;
use serde_json::Value;

use crate::faces::{EnclosureUse, RAIL_DEPTH};
use crate::Arrangement;

const EPSILON: f64 = 1e-6;

fn millimetres(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    (value.get("unit")?.as_str()? == "mm").then(|| value.get("value")?.as_f64())?
}

/// A dimension a part record states, in mm.
fn dimension(part: &Value, name: &str) -> Option<f64> {
    let value = part.get(name)?;
    (value.get("unit")?.as_str()? == "mm")
        .then(|| value.get("value")?.as_f64())?
        .filter(|v| v.is_finite() && *v > 0.0)
}

fn add(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}

/// An instance's part record, as a value.
fn part_of(instance: &Instance) -> Option<Value> {
    let part = aspect::<pf_aspects::Part>(instance, "part")
        .ok()
        .flatten()?;
    Some(Value::Object(part.0.into_iter().collect()))
}

/// Where a plate is in space, a rack's or a cabinet's: the point of its top
/// left corner as it is seen, the directions its x and y run in, and the
/// one its parts stand out towards, the side it is seen from.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(rename = "PlateFrame")]
pub struct Frame {
    pub origin: [f64; 3],
    pub right: [f64; 3],
    pub down: [f64; 3],
    pub out: [f64; 3],
}

impl Frame {
    /// Where a point on the plate is in space.
    pub fn point(&self, at: [f64; 2]) -> [f64; 3] {
        add(add(self.origin, self.right, at[0]), self.down, at[1])
    }
}

/// A part fitted to a component, as its host places it: what it is to its
/// host, its part, and its placing in the host's frame, its origin and the
/// host's directions that are its right, its up and its out.
pub struct FittedPart<'a> {
    pub role: &'a str,
    pub part: &'a Value,
    pub origin: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub out: [f64; 3],
}

/// The parts fitted to `instance` that state where they are placed.
pub fn fitted_parts(instance: &Instance) -> Vec<FittedPart<'_>> {
    let Some(Value::Array(fitted)) = instance.aspects.get("pf.parts") else {
        return vec![];
    };
    fn read(one: &Value) -> Option<FittedPart<'_>> {
        let place = one.get("place")?;
        let triple = |key: &str, read: &dyn Fn(&Value) -> Option<f64>| -> Option<[f64; 3]> {
            let items = place.get(key)?.as_array()?;
            let v: Vec<f64> = items.iter().filter_map(read).collect();
            (v.len() == 3).then(|| [v[0], v[1], v[2]])
        };
        let length = |v: &Value| millimetres(Some(v)).or_else(|| v.as_f64());
        let (right, up) = (
            triple("right", &Value::as_f64)?,
            triple("up", &Value::as_f64)?,
        );
        Some(FittedPart {
            role: one.get("role").and_then(Value::as_str).unwrap_or("part"),
            part: one.get("part")?,
            origin: triple("offset", &length)?,
            right,
            up,
            out: [
                right[1] * up[2] - right[2] * up[1],
                right[2] * up[0] - right[0] * up[2],
                right[0] * up[1] - right[1] * up[0],
            ],
        })
    }
    fitted.iter().filter_map(read).collect()
}

/// How far a rail or a plate runs past the part on each side, so it reads
/// as what the part is on rather than as part of it.
const BEYOND: f64 = 15.0;

/// A plate's thickness, behind the wall face a part is mounted on.
const PLATE: f64 = 2.0;

/// A TS 35 × 7.5 rail's cross-section (EN 60715), across the rail and out
/// of the wall, its centre line at 0 and its front face at 0: brims 35 mm
/// across and 1 mm thick in front, a channel 27 mm across reaching 7.5 mm
/// back to the plate, its walls 1 mm thick.
const TS35: [[f64; 2]; 12] = [
    [-17.5, 0.0],
    [-12.5, 0.0],
    [-12.5, -6.5],
    [12.5, -6.5],
    [12.5, 0.0],
    [17.5, 0.0],
    [17.5, -1.0],
    [13.5, -1.0],
    [13.5, -7.5],
    [-13.5, -7.5],
    [-13.5, -1.0],
    [-17.5, -1.0],
];

pub const METAL: [f32; 4] = [0.74, 0.76, 0.79, 1.0];
const PLATE_COLOUR: [f32; 4] = [0.58, 0.6, 0.63, 1.0];

/// What carries a part `size` wide and tall, in the part's frame: a rail
/// running across it at its line, or a plate behind it. None for a part
/// that states no mount.
pub fn carrier(mount: Option<Mount>, size: [f64; 2]) -> Option<(Triangles, Matrix)> {
    let [width, height] = size;
    match mount? {
        Mount::Rail { line } => {
            let mut rail = Triangles::new(METAL);
            let profile = Region {
                outer: TS35.to_vec(),
                holes: vec![],
            };
            rail.extrude(&profile, -BEYOND, width + BEYOND);
            // The profile is drawn across the rail (its x) and out of the
            // wall (its y), and runs along its z: turned so it runs along
            // the part's width, at its line.
            let mut turned = transform::IDENTITY;
            turned[..12].copy_from_slice(&[
                0.0, 1.0, 0.0, 0.0, //
                0.0, 0.0, 1.0, 0.0, //
                1.0, 0.0, 0.0, 0.0,
            ]);
            turned[13] = line;
            Some((rail, turned))
        }
        Mount::Wall => {
            let mut plate = Triangles::new(PLATE_COLOUR);
            let (low, high) = ([-BEYOND, -BEYOND], [width + BEYOND, height + BEYOND]);
            let outline = Region {
                outer: vec![low, [high[0], low[1]], high, [low[0], high[1]]],
                holes: vec![],
            };
            plate.extrude(&outline, -PLATE, 0.0);
            Some((plate, transform::IDENTITY))
        }
    }
}

/// The scene of one part, named `name`, on its carrier: the model
/// placed by `solid`, and what `mount` puts it on. A part's `size`, width
/// and height in mm, is what its part states; where it states none, the
/// placed model's.
pub fn part(
    name: &str,
    model: pf_scene::Model,
    solid: &Solid,
    mount: Option<Mount>,
    size: [Option<f64>; 2],
) -> Scene {
    let placing = solid.placing();
    let mut scene = Builder::new(name);
    let meshes: Vec<usize> = model.meshes.iter().filter_map(|m| scene.mesh(m)).collect();
    // The placed model's box, for a part that states no size.
    let mut extent = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for mesh in &model.meshes {
        let Some([low, high]) = mesh.bounds() else {
            continue;
        };
        for corner in 0..8 {
            let pick = |axis: usize| {
                if corner >> axis & 1 == 0 {
                    low[axis]
                } else {
                    high[axis]
                }
            };
            let p = transform::apply(&placing, [pick(0), pick(1), pick(2)]);
            extent = [
                extent[0].min(p[0]),
                extent[1].min(p[1]),
                extent[2].max(p[0]),
                extent[3].max(p[1]),
            ];
        }
    }
    let size = [
        size[0].unwrap_or(extent[2].max(0.0)),
        size[1].unwrap_or(extent[3].max(0.0)),
    ];
    if let Some((triangles, placed)) = carrier(mount, size) {
        if let Some(mesh) = scene.mesh(&triangles) {
            let mut item = Item::new(ItemKind::Body, vec![mesh]);
            item.transform = placed;
            scene.item(item);
        }
    }
    let mut part = Item::new(ItemKind::Part, meshes);
    part.transform = placing;
    scene.item(part);
    if mount.is_none() {
        scene.note(format!(
            "{name} states no mount, so it stands alone in its own frame"
        ));
    }
    for problem in model.problems {
        scene.note(problem);
    }
    scene.finish()
}

pub const SHEET: [f32; 4] = PLATE_COLOUR;
const DUCT_GREY: [f32; 4] = [0.84, 0.85, 0.85, 1.0];
const PART: [f32; 4] = [0.3, 0.42, 0.58, 1.0];

/// The colour a part is moulded in, from its part record's `colour`.
pub fn tint(part: Option<&Value>) -> [f32; 4] {
    match part.and_then(|p| p.get("colour")).and_then(Value::as_str) {
        Some("gray" | "grey" | "light gray") => [0.66, 0.68, 0.7, 1.0],
        Some("blue") => [0.2, 0.4, 0.75, 1.0],
        Some("green-yellow") => [0.55, 0.72, 0.2, 1.0],
        Some("black") => [0.16, 0.16, 0.17, 1.0],
        Some("red") => [0.75, 0.2, 0.2, 1.0],
        Some("green") => [0.2, 0.6, 0.3, 1.0],
        Some("orange") => [0.9, 0.48, 0.13, 1.0],
        Some("yellow") => [0.9, 0.78, 0.2, 1.0],
        Some("white") => [0.9, 0.9, 0.88, 1.0],
        _ => PART,
    }
}

/// The colour a model that states none is drawn in: its part's, where the
/// part states one. A model that states its own keeps them.
fn paint(model: &pf_scene::Model, part: Option<&Value>) -> Option<[f32; 4]> {
    let stated = part.and_then(|p| p.get("colour")).is_some();
    (!model.coloured && stated).then(|| tint(part))
}

/// How deep a part with no stated depth is drawn, and how wide and tall
/// one with no stated size, in mm.
pub const NOMINAL: f64 = 20.0;

/// Boxes for a scene, one mesh for each size and colour, and each part
/// type's model, stored once.
pub struct Boxes {
    builder: pf_scene::Builder,
    meshes: BTreeMap<String, usize>,
    models: BTreeMap<String, Vec<usize>>,
}

/// Where a model stands: its part's frame in the rack, the instance it is
/// or is fitted to, and the role it is fitted in.
struct Placed<'a> {
    frame: &'a PartFrame,
    instance: Option<&'a str>,
    fitted: Option<&'a str>,
    /// Where it stands in its instance's own frame: the identity for the
    /// instance's own model, its fitting for a part fitted to it.
    host: pf_scene::transform::Matrix,
}

/// A part's own frame in the rack or the cabinet: where its origin is, and the rack
/// directions of its right, its up and its out of the wall.
pub struct PartFrame {
    pub origin: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub out: [f64; 3],
}

impl Boxes {
    pub fn new(assembly: &str) -> Self {
        Boxes {
            builder: Builder::new(assembly),
            meshes: BTreeMap::new(),
            models: BTreeMap::new(),
        }
    }

    /// The part at `path` as its maker's model, placed by its solid in its
    /// own frame and by `frame` in the rack. False where its type has no
    /// solid or no model was read for it.
    pub fn solid(
        &mut self,
        design: &Design,
        models: &BTreeMap<String, pf_scene::Model>,
        path: &str,
        frame: &PartFrame,
        unread: &mut BTreeSet<String>,
    ) -> bool {
        let index = design.index();
        let Some(instance) = index.instance(path) else {
            return false;
        };
        let Ok(Some(solid)) = aspect::<pf_aspects::Solid>(instance, "solid") else {
            return false;
        };
        let Some(model) = models.get(&solid.key()) else {
            unread.insert(path.to_owned());
            return false;
        };
        let part = part_of(instance);
        let placing = solid.placing();
        let at = Placed {
            frame,
            instance: Some(path),
            fitted: None,
            host: pf_scene::transform::IDENTITY,
        };
        self.model(&solid.key(), model, part.as_ref(), &placing, at);
        true
    }

    /// Mounting hardware whose part states a solid, as its model: cut or
    /// stretched to `length` along its x where it is bought by length, a
    /// rail or a duct. False where its part states no solid or no model
    /// was read for it; `name` is what the scene's note calls it.
    pub fn hardware(
        &mut self,
        models: &BTreeMap<String, pf_scene::Model>,
        part: Option<&Value>,
        length: Option<f64>,
        frame: &PartFrame,
        name: &str,
        unread: &mut BTreeSet<String>,
    ) -> bool {
        let Some(solid) =
            (part.and_then(|p| p.get("solid"))).and_then(|s| pf_aspects::Solid::try_from(s).ok())
        else {
            return false;
        };
        let Some(model) = models.get(&solid.key()) else {
            unread.insert(name.to_owned());
            return false;
        };
        match length {
            // Cut once for each length, in its part's frame.
            Some(length) => {
                let key = format!("{} cut {length:.1}", solid.key());
                let cut = (!self.models.contains_key(&key))
                    .then(|| pf_scene::along(model, &solid.placing(), length));
                let model = cut.as_ref().unwrap_or(model);
                let at = Placed {
                    frame,
                    instance: None,
                    fitted: None,
                    host: pf_scene::transform::IDENTITY,
                };
                self.model(&key, model, part, &pf_scene::transform::IDENTITY, at);
            }
            None => {
                let at = Placed {
                    frame,
                    instance: None,
                    fitted: None,
                    host: pf_scene::transform::IDENTITY,
                };
                self.model(&solid.key(), model, part, &solid.placing(), at)
            }
        }
        true
    }

    /// The parts fitted to the part at `path` that state a model, each
    /// where its placing puts it in the part's frame, and the part's frame
    /// where `frame` puts it in the rack. One whose model was not read is
    /// said, by its host and its role.
    pub fn fitted(
        &mut self,
        design: &Design,
        models: &BTreeMap<String, pf_scene::Model>,
        path: &str,
        frame: &PartFrame,
        unread: &mut BTreeSet<String>,
    ) {
        let index = design.index();
        let Some(instance) = index.instance(path) else {
            return;
        };
        for fitted in fitted_parts(instance) {
            let Some(solid) =
                (fitted.part.get("solid")).and_then(|s| pf_aspects::Solid::try_from(s).ok())
            else {
                continue;
            };
            let Some(model) = models.get(&solid.key()) else {
                unread.insert(format!("{path}'s {}", fitted.role));
                continue;
            };
            // A direction of the host's frame, in the rack.
            let host = |d: [f64; 3]| {
                add(
                    add(frame.right.map(|v| v * d[0]), frame.up, d[1]),
                    frame.out,
                    d[2],
                )
            };
            let placed = PartFrame {
                origin: add(frame.origin, host(fitted.origin), 1.0),
                right: host(fitted.right),
                up: host(fitted.up),
                out: host(fitted.out),
            };
            let (o, r, u, f) = (fitted.origin, fitted.right, fitted.up, fitted.out);
            let at = Placed {
                frame: &placed,
                instance: Some(path),
                fitted: Some(fitted.role),
                host: [
                    r[0], r[1], r[2], 0.0, //
                    u[0], u[1], u[2], 0.0, //
                    f[0], f[1], f[2], 0.0, //
                    o[0], o[1], o[2], 1.0,
                ],
            };
            self.model(&solid.key(), model, Some(fitted.part), &solid.placing(), at);
        }
    }

    /// A model stored once by `key` and the colour it is painted in, placed
    /// by `placing` in its part's frame and by `at` in the rack. `part` is
    /// the record it is the model of, whose colour paints a model that
    /// states none.
    fn model(
        &mut self,
        key: &str,
        model: &pf_scene::Model,
        part: Option<&Value>,
        placing: &pf_scene::transform::Matrix,
        at: Placed,
    ) {
        use pf_scene::{transform, Item, ItemKind};
        let Placed {
            frame,
            instance,
            fitted,
            host,
        } = at;
        let paint = paint(model, part);
        let key = match paint {
            Some(colour) => format!("{key} in {colour:?}"),
            None => key.to_owned(),
        };
        let meshes = self
            .models
            .entry(key)
            .or_insert_with(|| {
                (model.meshes.iter())
                    .filter_map(|m| match paint {
                        Some(color) => self
                            .builder
                            .mesh(&pf_scene::Triangles { color, ..m.clone() }),
                        None => self.builder.mesh(m),
                    })
                    .collect()
            })
            .clone();
        // The rack's y is the scene's z: each column of the part's frame
        // in the rack, its rows swapped.
        let scene = |p: [f64; 3]| [p[0], p[2], p[1]];
        let [r, u, o, at] = [frame.right, frame.up, frame.out, frame.origin].map(scene);
        let placed = [
            r[0], r[1], r[2], 0.0, //
            u[0], u[1], u[2], 0.0, //
            o[0], o[1], o[2], 0.0, //
            at[0], at[1], at[2], 1.0,
        ];
        let kind = if instance.is_some() {
            ItemKind::Part
        } else {
            ItemKind::Body
        };
        let mut item = Item::new(kind, meshes);
        item.transform = transform::multiply(&placed, placing);
        // Alone, the part stands as it does in the rack, unturned: its up
        // is the scene's, and a fitted part sits where it is fitted.
        const STANDING: transform::Matrix = [
            1.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ];
        let own = transform::multiply(&transform::multiply(&STANDING, &host), placing);
        item.own = Some(own);
        item.instance = instance.map(str::to_owned);
        item.fitted = fitted.map(str::to_owned);
        self.builder.item(item);
    }

    /// A box between two rack points, as the scene's frame has it: x
    /// across, y back, z up.
    pub fn put(
        &mut self,
        a: [f64; 3],
        b: [f64; 3],
        colour: [f32; 4],
        kind: pf_scene::ItemKind,
        instance: Option<&str>,
    ) {
        use pf_scene::{transform, Item, Region, Triangles};
        let scene = |p: [f64; 3]| [p[0], p[2], p[1]];
        let (a, b) = (scene(a), scene(b));
        let low = [0, 1, 2].map(|k| a[k].min(b[k]));
        let size = [0, 1, 2].map(|k| (a[k] - b[k]).abs().max(0.5));
        let key = format!("{:.2} {:.2} {:.2} {colour:?}", size[0], size[1], size[2]);
        let mesh = match self.meshes.get(&key) {
            Some(mesh) => *mesh,
            None => {
                let mut triangles = Triangles::new(colour);
                let [w, d, h] = size;
                let outline = Region {
                    outer: vec![[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]],
                    holes: vec![],
                };
                triangles.extrude(&outline, 0.0, h);
                let Some(mesh) = self.builder.mesh(&triangles) else {
                    return;
                };
                self.meshes.insert(key, mesh);
                mesh
            }
        };
        let mut item = Item::new(kind, vec![mesh]);
        item.transform = transform::translation(low);
        item.instance = instance.map(str::to_owned);
        self.builder.item(item);
    }

    /// A plate placed by `frame`, and what stands out from it towards the
    /// side it is seen from: a rail its profile's depth, a part on a rail
    /// from the rail's face, a duct from the plate. Each part's box is the
    /// instance it is; one whose type states a solid is its model.
    pub fn plate(
        &mut self,
        design: &Design,
        models: &BTreeMap<String, pf_scene::Model>,
        frame: &Frame,
        arranged: &Arrangement,
        unread: &mut BTreeSet<String>,
        shallow: &mut BTreeSet<String>,
    ) {
        use pf_scene::ItemKind;
        let index = design.index();
        let at = |p: [f64; 2], out: f64| add(frame.point(p), frame.out, out);
        if let Some(panel) = &arranged.panel {
            self.put(
                at([0.0, 0.0], -2.0),
                at([panel.width, panel.height], 0.0),
                SHEET,
                ItemKind::Body,
                None,
            );
        }
        let up = frame.down.map(|v| -v);
        for (id, rail) in &arranged.rails {
            let half = rail.profile / 2.0;
            let part_frame = PartFrame {
                origin: at([rail.at[0], rail.at[1] + half], 0.0),
                right: frame.right,
                up,
                out: frame.out,
            };
            let name = format!("rail {id}");
            if self.hardware(
                models,
                rail.part.as_ref(),
                Some(rail.length),
                &part_frame,
                &name,
                unread,
            ) {
                continue;
            }
            self.put(
                at([rail.at[0], rail.at[1] - half], 0.0),
                at([rail.at[0] + rail.length, rail.at[1] + half], RAIL_DEPTH),
                METAL,
                ItemKind::Body,
                None,
            );
        }
        for (id, duct) in &arranged.ducts {
            let half = duct.width / 2.0;
            // A duct runs right along its x; one that runs down the plate
            // is turned a quarter, its x up the plate.
            let across = (duct.from[1] - duct.to[1]).abs() < EPSILON;
            let part_frame = if across {
                PartFrame {
                    origin: at([duct.from[0].min(duct.to[0]), duct.from[1] + half], 0.0),
                    right: frame.right,
                    up,
                    out: frame.out,
                }
            } else {
                PartFrame {
                    origin: at([duct.from[0] + half, duct.from[1].max(duct.to[1])], 0.0),
                    right: up,
                    up: frame.right.map(|v| -v),
                    out: frame.out,
                }
            };
            let name = format!("duct {id}");
            if self.hardware(
                models,
                duct.part.as_ref(),
                Some(duct.length),
                &part_frame,
                &name,
                unread,
            ) {
                continue;
            }
            let d = (duct.part.as_ref())
                .and_then(|p| dimension(p, "depth"))
                .unwrap_or(40.0);
            let (low, high) = if (duct.from[1] - duct.to[1]).abs() < EPSILON {
                (
                    [duct.from[0].min(duct.to[0]), duct.from[1] - half],
                    [duct.from[0].max(duct.to[0]), duct.from[1] + half],
                )
            } else {
                (
                    [duct.from[0] - half, duct.from[1].min(duct.to[1])],
                    [duct.from[0] + half, duct.from[1].max(duct.to[1])],
                )
            };
            self.put(at(low, 0.0), at(high, d), DUCT_GREY, ItemKind::Body, None);
        }
        for item in &arranged.items {
            let (w, h) = (
                item.width.unwrap_or(NOMINAL),
                item.height.unwrap_or(NOMINAL),
            );
            let d = dimension(&item.part, "depth").unwrap_or(NOMINAL);
            let part_frame = PartFrame {
                origin: at([item.at[0] - w / 2.0, item.at[1] + h / 2.0], RAIL_DEPTH),
                right: frame.right,
                up,
                out: frame.out,
            };
            if self.hardware(
                models,
                Some(&item.part),
                None,
                &part_frame,
                &item.id,
                unread,
            ) {
                continue;
            }
            self.put(
                at([item.at[0] - w / 2.0, item.at[1] - h / 2.0], RAIL_DEPTH),
                at([item.at[0] + w / 2.0, item.at[1] + h / 2.0], RAIL_DEPTH + d),
                tint(Some(&item.part)),
                ItemKind::Body,
                None,
            );
        }
        for (path, placed) in &arranged.placed {
            if !placed.on.is_empty() && placed.stand_off.is_none() {
                continue;
            }
            let (w, h) = (
                placed.width.unwrap_or(NOMINAL),
                placed.height.unwrap_or(NOMINAL),
            );
            let base = if placed.rail.is_some() {
                RAIL_DEPTH
            } else {
                0.0
            } + placed.stand_off.unwrap_or_default();
            let frame = PartFrame {
                origin: at([placed.at[0] - w / 2.0, placed.at[1] + h / 2.0], base),
                right: frame.right,
                up: frame.down.map(|v| -v),
                out: frame.out,
            };
            self.fitted(design, models, path, &frame, unread);
            if placed.width.is_some()
                && placed.height.is_some()
                && self.solid(design, models, path, &frame, unread)
            {
                continue;
            }
            let part = index.instance(path).and_then(part_of);
            let d = (part.as_ref())
                .and_then(|p| dimension(p, "depth"))
                .unwrap_or_else(|| {
                    shallow.insert(path.clone());
                    NOMINAL
                });
            self.put(
                at([placed.at[0] - w / 2.0, placed.at[1] - h / 2.0], base),
                at([placed.at[0] + w / 2.0, placed.at[1] + h / 2.0], base + d),
                tint(part.as_ref()),
                ItemKind::Part,
                Some(path),
            );
        }
    }

    /// The scene, with a note naming what states a solid this build did
    /// not read and what states no depth, each by its path below
    /// `assembly`.
    pub fn finish(
        mut self,
        assembly: &str,
        unread: &BTreeSet<String>,
        shallow: &BTreeSet<String>,
    ) -> Scene {
        let local = |p: &String| {
            p.strip_prefix(&format!("{assembly}/"))
                .unwrap_or(p)
                .to_owned()
        };
        let said = |names: &[String], one: &str, many: &str| {
            if names.len() == 1 {
                one.to_owned()
            } else {
                many.to_owned()
            }
        };
        if !unread.is_empty() {
            let names: Vec<String> = unread.iter().map(local).collect();
            self.builder.note(format!(
                "{} state{} a solid this build did not read, and {} drawn as {}",
                names.join(", "),
                said(&names, "s", ""),
                said(&names, "is", "are"),
                said(&names, "a box", "boxes"),
            ));
        }
        if !shallow.is_empty() {
            let names: Vec<String> = shallow.iter().map(local).collect();
            self.builder.note(format!(
                "{} state{} no depth, and {} drawn {NOMINAL} mm deep",
                names.join(", "),
                said(&names, "s", ""),
                said(&names, "is", "are"),
            ));
        }
        self.builder.finish()
    }
}

/// An enclosure's walls, outside the size it states, in mm.
const WALL: f64 = 1.5;

/// A cabinet in space: its mounting plate with its rails, ducts and parts
/// standing out from it, as a rack's plates stand ([`Boxes::plate`]), and
/// round it the enclosure its sheet states, with what is on each face. A
/// part whose type states a solid is its maker's model, from `models`; any
/// other part is a box at the size it states, and one that states no depth
/// is drawn [`NOMINAL`] deep, which the scene says.
///
/// The enclosure is drawn from the size its part states, as its inside,
/// with its walls round it: the plate is its back, centred in it, and its
/// door is drawn open, turned a quarter about its left edge as seen from the
/// front, so what is inside is seen and what is on the door stands out to
/// the left. A scene draws no glass, and a closed door would hide the plate.
/// What is on a face stands out from it, placed by its solid in its own
/// frame: its origin the bottom left corner of its outline as seen from
/// outside, on the face's outside, its z out of the enclosure; a part that
/// states how far it reaches `behind` the face is drawn that far in. A
/// handle's shaft is drawn from its switch's shaft exit along its axis, its
/// length as chosen, towards where the closed door's handle would take it.
///
/// The scene's frame is `pf-scene`'s, z up: x across from the enclosure's
/// left as seen from the front, y back from its door, z up from its bottom.
/// With no enclosure, the plate's front is at y = 0.
pub fn cabinet(
    design: &Design,
    arranged: &Arrangement,
    models: &BTreeMap<String, pf_scene::Model>,
) -> Scene {
    let index = design.index();
    let mut boxes = Boxes::new(&arranged.assembly);
    let (mut unread, mut shallow) = (BTreeSet::new(), BTreeSet::new());
    let plate = arranged.panel.as_ref().map(|p| [p.width, p.height]);
    let enclosure = arranged.enclosure.as_ref();
    // The plate's top left corner: centred in the enclosure's back, in
    // front of it by its own thickness.
    let origin = match (enclosure, plate) {
        (Some(e), Some([pw, ph])) => [
            (e.width - pw) / 2.0,
            e.height - (e.height - ph) / 2.0,
            e.depth - PLATE,
        ],
        (Some(e), None) => [0.0, e.height, e.depth - PLATE],
        (None, Some([_, ph])) => [0.0, ph, 0.0],
        (None, None) => [0.0, 0.0, 0.0],
    };
    let frame = Frame {
        origin,
        right: [1.0, 0.0, 0.0],
        down: [0.0, -1.0, 0.0],
        out: [0.0, 0.0, -1.0],
    };
    boxes.plate(design, models, &frame, arranged, &mut unread, &mut shallow);
    if let Some(enclosure) = enclosure {
        walls(&mut boxes, enclosure);
        for (face, used) in &enclosure.faces {
            for item in &used.items {
                let at = |u: f64, v: f64| on_face(enclosure, face, [u, v]);
                let corner = at(
                    item.at[0] - item.width / 2.0,
                    item.at[1] + item.height / 2.0,
                );
                let right = sub(at(1.0, 0.0), at(0.0, 0.0));
                let up = sub(at(0.0, 0.0), at(0.0, 1.0));
                let out = cross(right, up).map(|v| -v);
                let part_frame = PartFrame {
                    origin: add(corner.0, out, WALL),
                    right: right.0,
                    up: up.0,
                    out,
                };
                let instance = item
                    .part
                    .is_none()
                    .then(|| index.instance(&item.id))
                    .flatten();
                let part = match (&item.part, instance) {
                    (Some(part), _) => Some(part.clone()),
                    (None, Some(instance)) => part_of(instance),
                    (None, None) => None,
                };
                let drawn = match instance {
                    Some(_) => {
                        boxes.fitted(design, models, &item.id, &part_frame, &mut unread);
                        boxes.solid(design, models, &item.id, &part_frame, &mut unread)
                    }
                    None => boxes.hardware(
                        models,
                        part.as_ref(),
                        None,
                        &part_frame,
                        &item.id,
                        &mut unread,
                    ),
                };
                if drawn {
                    continue;
                }
                let d = (part.as_ref())
                    .and_then(|p| dimension(p, "depth"))
                    .unwrap_or_else(|| {
                        if instance.is_some() {
                            shallow.insert(item.id.clone());
                        }
                        NOMINAL
                    });
                // What it states it reaches behind the face is inside.
                let behind = (part.as_ref())
                    .and_then(|p| dimension(p, "behind"))
                    .unwrap_or(0.0)
                    .min(d);
                let near = add(part_frame.origin, out, -behind);
                let far = add(
                    add(add(near, right.0, item.width), up.0, item.height),
                    out,
                    d,
                );
                boxes.put(
                    near,
                    far,
                    tint(part.as_ref()),
                    if instance.is_some() {
                        ItemKind::Part
                    } else {
                        ItemKind::Body
                    },
                    instance.map(|_| item.id.as_str()),
                );
            }
        }
    }
    // Each shaft from its switch's front towards the door, as its model
    // along its x from its switch's end, or a bar its size across.
    for shaft in enclosure.map(|e| &e.shafts[..]).unwrap_or_default() {
        let Some(length) = shaft.length else {
            continue;
        };
        let start = add(frame.point(shaft.at), frame.out, shaft.out);
        let up = frame.down.map(|v| -v);
        let part_frame = PartFrame {
            origin: start,
            right: frame.out,
            up,
            out: cross(Point(frame.out), Point(up)),
        };
        let name = format!("shaft of {}", shaft.switch);
        if boxes.hardware(
            models,
            shaft.part.as_ref(),
            None,
            &part_frame,
            &name,
            &mut unread,
        ) {
            continue;
        }
        let half = (shaft.part.as_ref())
            .and_then(|p| dimension(p, "size"))
            .unwrap_or(6.0)
            / 2.0;
        let corner = |k: f64| add(add(start, frame.right, k * half), up, k * half);
        boxes.put(
            corner(-1.0),
            add(corner(1.0), frame.out, length),
            METAL,
            ItemKind::Body,
            None,
        );
    }
    boxes.finish(&arranged.assembly, &unread, &shallow)
}

/// A point or a direction in the cabinet's frame, x across, y up, z back
/// from the door; for the door's, as the door stands open.
#[derive(Clone, Copy)]
struct Point([f64; 3]);

fn sub(a: Point, b: Point) -> Point {
    Point([a.0[0] - b.0[0], a.0[1] - b.0[1], a.0[2] - b.0[2]])
}

fn cross(a: Point, b: Point) -> [f64; 3] {
    let (a, b) = (a.0, b.0);
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Where a point of a face is in the cabinet's frame: the enclosure's own
/// (y down from the top, z out towards the door) turned up and back, and
/// the door's turned open a quarter about its left edge.
fn on_face(enclosure: &EnclosureUse, face: &str, at: [f64; 2]) -> Point {
    let [x, y, z] = enclosure.point(face, at);
    let p = [x, enclosure.height - y, enclosure.depth - z];
    Point(if face == "door" { open(p) } else { p })
}

/// A point of the closed door, the door turned open a quarter about its
/// left edge, the line x = 0 and y = 0 of the cabinet's frame: its right
/// runs towards the viewer, and its outside faces left.
fn open(p: [f64; 3]) -> [f64; 3] {
    [p[2], p[1], -p[0]]
}

/// The enclosure's walls round its inside, and its door open.
fn walls(boxes: &mut Boxes, enclosure: &EnclosureUse) {
    let (w, h, d) = (enclosure.width, enclosure.height, enclosure.depth);
    let wall = |boxes: &mut Boxes, a: [f64; 3], b: [f64; 3]| {
        boxes.put(a, b, SHEET, ItemKind::Body, None);
    };
    wall(boxes, [0.0, 0.0, d], [w, h, d + WALL]);
    wall(boxes, [-WALL, 0.0, 0.0], [0.0, h, d + WALL]);
    wall(boxes, [w, 0.0, 0.0], [w + WALL, h, d + WALL]);
    wall(boxes, [-WALL, -WALL, 0.0], [w + WALL, 0.0, d + WALL]);
    wall(boxes, [-WALL, h, 0.0], [w + WALL, h + WALL, d + WALL]);
    wall(boxes, open([0.0, 0.0, -WALL]), open([w, h, 0.0]));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(carrier: (Triangles, Matrix)) -> [[f64; 3]; 2] {
        let (triangles, m) = carrier;
        let [low, high] = triangles.bounds().unwrap();
        let (a, b) = (transform::apply(&m, low), transform::apply(&m, high));
        [
            [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])],
            [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])],
        ]
    }

    #[test]
    fn a_rail_runs_across_the_part_at_its_line_behind_its_mounting_plane() {
        let rail = carrier(Some(Mount::Rail { line: 36.2 }), [12.0, 100.0]).unwrap();
        let [low, high] = placed(rail);
        let close = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
        assert!(close(low, [-15.0, 36.2 - 17.5, -7.5]), "{low:?}");
        assert!(close(high, [27.0, 36.2 + 17.5, 0.0]), "{high:?}");
    }

    #[test]
    fn a_plate_is_behind_a_part_on_a_wall() {
        let plate = carrier(Some(Mount::Wall), [40.0, 60.0]).unwrap();
        let [low, high] = placed(plate);
        assert_eq!(low, [-15.0, -15.0, -2.0]);
        assert_eq!(high, [55.0, 75.0, 0.0]);
    }

    #[test]
    fn a_part_with_no_mount_has_no_carrier() {
        assert!(carrier(None, [1.0, 1.0]).is_none());
    }
}
