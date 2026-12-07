//! A board in 3D, made from its layout alone ([`scene`]).
//!
//! In the scene's frame (see [`pf_scene`]): the laminate from z = 0 down to
//! the board's thickness, its outline extruded with every hole in it cut
//! through, plated or not; the front copper above it by the stackup's
//! copper thickness, and the back copper as far below it. The body takes the
//! colour the stackup gives the front mask, green when it gives none.
//!
//! Copper is drawn per layer and per node: each (layer, node) is one item,
//! its tracks, vias' rings, zone fills, pads and what a footprint draws in
//! copper together, so following a node lights all its copper on a side.
//! Pads are a mesh of their own in that item, in the colour of their finish.
//! Copper on no node (a net the sheet does not know) is one item per layer
//! with no node. Copper and silkscreen are faces at their height, looking
//! away from the board, not solids ([`Triangles::sheet`]): a viewer draws
//! them over the body they lie on.
//!
//! Only the outer copper is drawn. An inner layer cannot be seen through
//! an opaque laminate, and its fills are most of a board's triangles; a via
//! shows where a node goes down. Silkscreen is drawn as marking from its
//! lines, arcs, circles and polygons; its text is not, since that needs
//! KiCad's stroke font.
//!
//! Each footprint's model is tessellated once per distinct embedded file and
//! placed as KiCad places it: the footprint's position and rotation, turned
//! over about x when it is on the back, the model's offset, its rotation
//! about z, y and x by the negated angles, and its scale, sitting on the
//! outer copper. A model the board does not embed, or that will not
//! tessellate, gets no solid, and the scene's notes say so.
//!
//! A footprint read on its own is seen the same way, on no board ([`part`]).
use std::collections::{BTreeMap, BTreeSet};

use pf_scene::{transform, Builder, Item, ItemKind, Region, Scene, Triangles};

use crate::geometry::{self, Point};
use crate::layout::{BoardLayout, PadKind, Shape, Side};

const COPPER: [f32; 4] = [0.72, 0.45, 0.20, 1.0];
const FINISH: [f32; 4] = [0.85, 0.70, 0.36, 1.0];
const SILK: [f32; 4] = [0.95, 0.95, 0.93, 1.0];
const LAMINATE: [f32; 4] = [0.08, 0.32, 0.16, 1.0];

/// How far silkscreen stands off the copper, in mm.
const INK: f64 = 0.015;

/// A colour as KiCad's stackup names it.
fn colour(name: &str) -> Option<[f32; 4]> {
    if let Some(hex) = name.strip_prefix('#') {
        let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        let [r, g, b] = [byte(0)?, byte(2)?, byte(4)?].map(|v| f32::from(v) / 255.0);
        return Some([r, g, b, 1.0]);
    }
    Some(match name.to_lowercase().as_str() {
        "green" => [0.08, 0.32, 0.16, 1.0],
        "red" => [0.55, 0.08, 0.08, 1.0],
        "blue" => [0.06, 0.18, 0.50, 1.0],
        "purple" => [0.30, 0.12, 0.45, 1.0],
        "black" | "matte black" => [0.06, 0.06, 0.06, 1.0],
        "white" => [0.92, 0.92, 0.90, 1.0],
        "yellow" => [0.80, 0.70, 0.10, 1.0],
        _ => return None,
    })
}

/// The point in the scene's frame: KiCad's y negated.
fn flip(p: Point) -> [f64; 2] {
    [p[0], -p[1]]
}

fn flipped(ring: &[Point]) -> Vec<[f64; 2]> {
    ring.iter().map(|p| flip(*p)).collect()
}

fn region(outer: &[Point], holes: &[Vec<Point>]) -> Region {
    Region {
        outer: flipped(outer),
        holes: holes.iter().map(|h| flipped(h)).collect(),
    }
}

/// A hole as a ring in board coordinates: a circle or a slot.
fn hole(at: Point, size: [f64; 2], rotation: f64, slot: bool) -> Vec<Point> {
    if !slot || (size[0] - size[1]).abs() < 1e-9 {
        return geometry::circle_points(at, size[0].min(size[1]) / 2.0);
    }
    let r = size[0].min(size[1]) / 2.0;
    let half = (size[0].max(size[1]) / 2.0 - r).max(0.0);
    let along = if size[0] >= size[1] {
        [half, 0.0]
    } else {
        [0.0, half]
    };
    let d = geometry::rotate(along, rotation);
    geometry::capsule(
        [at[0] - d[0], at[1] - d[1]],
        [at[0] + d[0], at[1] + d[1]],
        r,
    )
}

/// The scene of a board, from its layout and the models it embeds.
pub fn scene(layout: &BoardLayout) -> Scene {
    build(layout, true)
}

/// The scene of one footprint read on its own ([`crate::layout::footprint`]):
/// its copper and its models, on no board.
pub fn part(layout: &BoardLayout) -> Scene {
    build(layout, false)
}

fn build(layout: &BoardLayout, board: bool) -> Scene {
    let mut scene = Builder::new(&layout.assembly);
    let thickness = layout.thickness;
    let copper_of = |name: &str| {
        (layout.stackup.iter())
            .find(|s| s.name == name)
            .and_then(|s| s.thickness)
            .unwrap_or(0.035)
    };
    let (front, back) = (copper_of("F.Cu"), copper_of("B.Cu"));
    let (front_name, back_name) = ("F.Cu", layout.copper.last().map_or("B.Cu", String::as_str));
    // Where each outer layer's copper faces, and whether that is up.
    let face = |layer: &str| -> Option<(f64, bool)> {
        if layer == front_name {
            Some((front, true))
        } else if layer == back_name && layout.copper.len() > 1 {
            Some((-thickness - back, false))
        } else {
            None
        }
    };

    // The body, with every hole through it.
    let mut drills: Vec<Vec<Point>> = vec![];
    for pad in layout.footprints.iter().flat_map(|f| &f.pads) {
        if let Some(drill) = &pad.drill {
            drills.push(hole(
                drill.at,
                drill.size,
                pad.rotation,
                drill.shape == "slot",
            ));
        }
    }
    for via in &layout.vias {
        drills.push(geometry::circle_points(via.at, via.drill / 2.0));
    }
    let rings: Vec<Vec<Point>> = layout.outline.iter().map(|c| c.points.clone()).collect();
    if rings.is_empty() && board {
        scene.note(format!(
            "{} has no closed outline, so its body is not drawn",
            layout.assembly
        ));
    } else {
        let colour = (layout.stackup.iter())
            .find(|s| s.name == "F.Mask")
            .and_then(|s| s.color.as_deref())
            .and_then(colour)
            .unwrap_or(LAMINATE);
        let mut body = Triangles::new(colour);
        for mut part in pf_scene::regions(&rings) {
            for drill in &drills {
                if geometry::inside(drill[0], &part.outer)
                    && !part.holes.iter().any(|h| geometry::inside(drill[0], h))
                {
                    part.holes.push(drill.clone());
                }
            }
            body.extrude(&region(&part.outer, &part.holes), -thickness, 0.0);
        }
        if let Some(mesh) = scene.mesh(&body) {
            scene.item(Item::new(ItemKind::Body, vec![mesh]));
        }
    }

    // Copper, by layer and node.
    let node_of_net: BTreeMap<&str, &str> = (layout.nets.iter())
        .filter_map(|n| Some((n.name.as_str(), n.node.as_deref()?)))
        .collect();
    let net_node = |net: &Option<String>| net.as_deref().and_then(|n| node_of_net.get(n).copied());
    type Group = (Triangles, Triangles);
    let mut groups: BTreeMap<(String, Option<String>), Group> = BTreeMap::new();
    let mut add = |layer: &str, node: Option<&str>, pad: bool, regions: Vec<Region>| {
        let Some((z, up)) = face(layer) else {
            return;
        };
        let group = groups
            .entry((layer.to_owned(), node.map(str::to_owned)))
            .or_insert_with(|| (Triangles::new(COPPER), Triangles::new(FINISH)));
        let target = if pad { &mut group.1 } else { &mut group.0 };
        for region in &regions {
            target.sheet(region, z, up);
        }
    };
    for track in &layout.tracks {
        let line = match &track.shape {
            Shape::Arc {
                start, mid, end, ..
            } => geometry::arc_points(*start, *mid, *end),
            Shape::Line { start, end } => vec![*start, *end],
            _ => continue,
        };
        let regions = geometry::stroke(&line, track.width)
            .into_iter()
            .map(|r| region(&r.outer, &[]))
            .collect();
        add(&track.layer, net_node(&track.net), false, regions);
    }
    for via in &layout.vias {
        let ring = geometry::circle_points(via.at, via.diameter / 2.0);
        let drill = geometry::circle_points(via.at, via.drill / 2.0);
        for layer in [front_name, back_name] {
            let spans = |end: usize| via.layers[end] == layer;
            let reaches = spans(0) || spans(1) || via.kind == "through";
            if reaches {
                add(
                    layer,
                    net_node(&via.net),
                    false,
                    vec![region(&ring, std::slice::from_ref(&drill))],
                );
            }
        }
    }
    for zone in layout.zones.iter().filter(|z| !z.keepout) {
        for fill in &zone.fills {
            add(
                &fill.layer,
                net_node(&zone.net),
                false,
                vec![region(&fill.points, &[])],
            );
        }
    }
    for pad in layout.footprints.iter().flat_map(|f| &f.pads) {
        if pad.kind == PadKind::NpThruHole {
            continue;
        }
        let node = pad.node.as_deref().or_else(|| net_node(&pad.net));
        let drill = pad
            .drill
            .as_ref()
            .map(|d| hole(d.at, d.size, pad.rotation, d.shape == "slot"));
        let rings = geometry::pad_rings(pad);
        let regions: Vec<Region> = (rings.iter().enumerate())
            .map(|(i, ring)| {
                let holes: Vec<Vec<Point>> = drill.iter().filter(|_| i == 0).cloned().collect();
                region(ring, &holes)
            })
            .collect();
        for layer in &pad.layers {
            add(layer, node, true, regions.clone());
        }
    }
    // What a footprint draws in copper, a net tie's bridge, is on the node
    // of its pads when they are on one.
    for footprint in &layout.footprints {
        let nodes: BTreeSet<&str> = (footprint.pads.iter())
            .filter_map(|p| p.node.as_deref())
            .collect();
        let node = (nodes.len() == 1).then(|| *nodes.first().unwrap());
        for graphic in &footprint.graphics {
            let regions = geometry::regions(&graphic.drawn)
                .iter()
                .map(|r| region(&r.outer, &r.holes))
                .collect();
            add(&graphic.layer, node, false, regions);
        }
    }
    for graphic in &layout.graphics {
        let regions = geometry::regions(&graphic.drawn)
            .iter()
            .map(|r| region(&r.outer, &r.holes))
            .collect();
        add(&graphic.layer, None, false, regions);
    }
    for ((layer, node), (copper, finish)) in groups {
        let meshes: Vec<usize> = [&copper, &finish]
            .into_iter()
            .filter_map(|t| scene.mesh(t))
            .collect();
        if meshes.is_empty() {
            continue;
        }
        let mut item = Item::new(ItemKind::Copper, meshes);
        item.node = node;
        item.layer = Some(layer);
        scene.item(item);
    }

    // Silkscreen, a side at a time.
    for (layer, z, up) in [
        ("F.SilkS", front + INK, true),
        ("B.SilkS", -thickness - back - INK, false),
    ] {
        let mut ink = Triangles::new(SILK);
        let drawn = (layout.graphics.iter())
            .chain(layout.footprints.iter().flat_map(|f| &f.graphics))
            .filter(|g| g.layer == layer);
        for graphic in drawn {
            for part in geometry::regions(&graphic.drawn) {
                ink.sheet(&region(&part.outer, &part.holes), z, up);
            }
        }
        if let Some(mesh) = scene.mesh(&ink) {
            let mut item = Item::new(ItemKind::Marking, vec![mesh]);
            item.layer = Some(layer.to_owned());
            scene.item(item);
        }
    }

    // Parts, from the models the board embeds.
    let mut made: BTreeMap<&str, Option<Vec<usize>>> = BTreeMap::new();
    for footprint in &layout.footprints {
        let who = match &footprint.instance {
            Some(path) => format!("{} ({path})", footprint.reference),
            None if board => footprint.reference.clone(),
            None => footprint.library.clone(),
        };
        let shown: Vec<_> = footprint.models.iter().filter(|m| !m.hidden).collect();
        if shown.is_empty() {
            scene.note(format!("{who} has no 3D model, so it has no solid"));
            continue;
        }
        for model in shown {
            let Some(name) = model
                .embedded
                .as_deref()
                .filter(|n| layout.models.contains_key(*n))
            else {
                scene.note(format!(
                    "{who}'s model {} is not embedded in the board, so it has no solid",
                    model.file
                ));
                continue;
            };
            let meshes = made.entry(name).or_insert_with(|| {
                match pf_scene::tessellate(&layout.models[name]) {
                    Ok(tessellated) => {
                        for problem in &tessellated.problems {
                            scene.note(format!("model {name}: {problem}"));
                        }
                        Some(
                            tessellated
                                .meshes
                                .iter()
                                .filter_map(|m| scene.mesh(m))
                                .collect(),
                        )
                    }
                    Err(error) => {
                        scene.note(format!("model {name} has no solid: {error}"));
                        None
                    }
                }
            });
            let Some(meshes) = meshes.clone() else {
                continue;
            };
            let [x, y] = flip(footprint.at);
            // The model on its footprint, which is how the part alone is
            // seen; then the footprint on the board, on its copper.
            let own = transform::chain(&[
                transform::scale(model.scale),
                transform::rotation(0, -model.rotate[0]),
                transform::rotation(1, -model.rotate[1]),
                transform::rotation(2, -model.rotate[2]),
                transform::translation(model.offset),
            ]);
            let placing = match footprint.side {
                Side::Front => vec![
                    transform::translation([0.0, 0.0, front]),
                    transform::rotation(2, footprint.rotation),
                    transform::translation([x, y, 0.0]),
                ],
                Side::Back => vec![
                    transform::translation([0.0, 0.0, back]),
                    transform::rotation(0, 180.0),
                    transform::rotation(2, footprint.rotation),
                    transform::translation([x, y, -thickness]),
                ],
            };
            let mut item = Item::new(ItemKind::Part, meshes);
            item.transform = transform::chain(&[&[own][..], &placing].concat());
            item.own = Some(own);
            item.instance = footprint.instance.clone();
            item.layer = Some(
                if footprint.side == Side::Front {
                    "F.Cu"
                } else {
                    "B.Cu"
                }
                .into(),
            );
            scene.item(item);
        }
    }
    scene.finish()
}
