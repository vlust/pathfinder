//! The enclosure and its faces, as a sheet describes them.
//!
//! A sheet states `Enclosure(part, door = Face(Row(...)), bottom = ...)`:
//! which parts are on which face, row by row from the top and left to
//! right as seen from outside, never where. This derives the millimetres:
//! each face's size from the enclosure part's width, height and depth, each
//! row's parts from the left margin with the policy's gap between them, each
//! row below the one before, as tall as its tallest part. A `Gap` stated in
//! a row or between rows is the space there in place of the policy's. A
//! row or a face the parts do not fit, and two parts on a face that
//! overlap, are a finding; the parts are still placed, so the drawing shows
//! by how much.
//!
//! A part's outline on a face is its part's `front` where it states one, a
//! connector housing's flange or, a length alone, the diameter of a round
//! front such as a push button's ring; else its `width` and `height`.
//!
//! A door handle that turns a switch on the plate, `Through(switch,
//! handle)`, is placed from the switch: where the shaft its part's
//! `Shaft(...)` says it puts out meets the door, closed. The shaft is the
//! shortest of the handle's `shafts` that the handle's overlap allows for
//! the distance from the switch's front to the door's outside: the
//! enclosure's `installation_depth`, from the plate to the door's inside,
//! and its `door_thickness`. Where the plate can be set at a depth, an
//! installation depth from one length to another, the shaft is the
//! shortest that serves some setting, and the finding says which settings.
//! The rows flow round such a handle: a part that would stand where it
//! is goes on past it, the policy's gap clear of it. A handle a row places is held against the
//! shafts of the cabinet's switches instead (`door-handle`). What a door
//! part states it reaches behind the door, `behind`, is held against what
//! stands on the plate beneath it (`door-clearance`).
//!
//! A wire from the plate to a part on a face covers the distance along the
//! enclosure's three axes: the plate is the back of the enclosure, the door
//! its front, `depth` apart.
use std::collections::BTreeMap;

use pf_aspects::{aspect, Outcome, Part, Requirement, Requirements};
use pf_ir::{Design, Index, Instance};
use serde::Serialize;
use serde_json::Value;

use crate::{footprint, overlap, Arrangement, Rect};

/// The requirement an `Enclosure` is stated as.
pub const ENCLOSURE: &str = "enclosure";

/// The check that a door handle stands in front of its switch's shaft, on
/// a shaft its door's distance allows.
pub const HANDLE: &str = "door-handle";

/// The check that a gland clamps the cable the sheet says passes it, and
/// that no cable passes two.
pub const GLAND: &str = "gland";

/// The check that what reaches behind the closed door clears what stands
/// on the plate beneath it.
pub const CLEARANCE: &str = "door-clearance";

/// The faces in the order a reader goes round an enclosure.
pub const FACES: [&str; 6] = ["door", "back", "left", "right", "top", "bottom"];

/// How far a handle may stand from its switch's shaft and still be in
/// front of it, in mm: a shaft is straight.
const ALIGNED: f64 = 0.5;

/// How far a part on a rail stands out from the plate where its rail's
/// part states no depth: a TS 35 × 7.5 rail's.
pub const RAIL_DEPTH: f64 = 7.5;

/// One part on a face: its centre in mm from the face's top left corner,
/// seen from outside, and its outline there.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct OnFace {
    /// The instance's path, or for mounting hardware its face and place.
    pub id: String,
    /// The part, for mounting hardware that is no instance: a gland, a
    /// door handle.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub part: Option<Value>,
    pub at: [f64; 2],
    pub width: f64,
    pub height: f64,
    /// Its outline is not stated, and is drawn at a nominal size.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<_>")]
    pub nominal: bool,
    /// Its front is round, `width` across.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<_>")]
    pub round: bool,
    /// For a door handle placed through its switch, the switch it turns.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub turns: Option<String>,
    /// For a gland, the cable the sheet says passes it, by its path.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cable: Option<String>,
}

/// One face: its size and what is on it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct FaceUse {
    /// Width and height seen from outside, in mm.
    pub size: [f64; 2],
    pub items: Vec<OnFace>,
}

/// The shaft from a switch on the plate to the handle on the door that
/// turns it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct ShaftUse {
    /// The switch, by its path, and the handle, by its id on the door.
    pub switch: String,
    pub handle: String,
    /// Where it comes out of the switch, in mm from the plate's top left
    /// corner, and how far out of the plate.
    pub at: [f64; 2],
    pub out: f64,
    /// The shaft, as stated or chosen: a library's part, and its length.
    /// None where no length the handle takes serves the door's distance.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub part: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub length: Option<f64>,
    /// From the switch's front to the door's outside, in mm: the least the
    /// shaft serves, where the plate can be set at a depth.
    pub distance: f64,
}

/// The enclosure an assembly is built in, and its faces.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct EnclosureUse {
    pub part: Value,
    /// The component the enclosure is, where the schematic makes it one:
    /// it is on the bill as that component, not again as mounted.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub instance: Option<String>,
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    pub faces: BTreeMap<String, FaceUse>,
    /// The shafts from switches on the plate to handles on the door.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub shafts: Vec<ShaftUse>,
}

impl EnclosureUse {
    /// Where a point of a face is in the enclosure, in mm: x across from
    /// the left, y down from the top, z out from the plate towards the
    /// door.
    pub fn point(&self, face: &str, at: [f64; 2]) -> [f64; 3] {
        let (w, h, d) = (self.width, self.height, self.depth);
        let [u, v] = at;
        match face {
            "door" => [u, v, d],
            "back" => [w - u, v, 0.0],
            "left" => [0.0, v, u],
            "right" => [w, v, d - u],
            "top" => [u, 0.0, v],
            _ => [u, h, d - v],
        }
    }

    /// Where an instance on a face is, in the enclosure.
    pub fn place(&self, path: &str) -> Option<[f64; 3]> {
        self.faces.iter().find_map(|(face, used)| {
            (used.items.iter())
                .find(|item| item.id == path)
                .map(|item| self.point(face, item.at))
        })
    }
}

/// A finding the faces give, for the caller to make against the design.
pub struct Said {
    pub check: &'static str,
    pub id: String,
    pub outcome: Outcome,
    pub subjects: Vec<String>,
    pub message: String,
}

/// The faces placed: the enclosure, what does not fit in words, and what
/// the door's handles and clearance give.
pub struct Faces {
    pub used: EnclosureUse,
    pub problems: Vec<String>,
    pub said: Vec<Said>,
}

fn mm(value: f64) -> String {
    format!("{} mm", (value * 10.0).round() / 10.0)
}

fn millimetres(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    (value.get("unit")?.as_str()? == "mm").then(|| value.get("value")?.as_f64())?
}

/// A part's outline on a face: its `front`, else its width and height.
fn outline(part: &Value) -> Option<(f64, f64)> {
    if let Some([w, h]) = part.get("front").and_then(Value::as_array).map(|v| &v[..]) {
        return Some((millimetres(Some(w))?, millimetres(Some(h))?));
    }
    if let Some(d) = millimetres(part.get("front")) {
        return Some((d, d));
    }
    Some((
        millimetres(part.get("width"))?,
        millimetres(part.get("height"))?,
    ))
}

/// What a part record's `shaft = Shaft(...)` states.
struct Shaft {
    at: Vec<f64>,
    axis: [f64; 3],
    size: Option<f64>,
    least: Option<f64>,
    most: Option<f64>,
}

fn shaft_of(part: &Value) -> Option<Shaft> {
    let shaft = part.get("shaft")?;
    if shaft.get("pf").and_then(Value::as_str) != Some("shaft") {
        return None;
    }
    let at: Option<Vec<f64>> = (shaft.get("at")?.as_array()?.iter())
        .map(|c| millimetres(Some(c)))
        .collect();
    let axis: Vec<f64> = (shaft.get("axis")?.as_array()?.iter())
        .filter_map(Value::as_f64)
        .collect();
    let overlap = shaft.get("overlap");
    Some(Shaft {
        at: at?,
        axis: <[f64; 3]>::try_from(axis).ok()?,
        size: millimetres(shaft.get("size")),
        least: millimetres(overlap.and_then(|o| o.get("least"))),
        most: millimetres(overlap.and_then(|o| o.get("most"))),
    })
}

/// What a part is called in a message: its designation, else its number.
fn called(part: &Value) -> String {
    ["designation", "mpn", "kind"]
        .iter()
        .find_map(|key| part.get(*key).and_then(Value::as_str))
        .unwrap_or("a part")
        .to_owned()
}

/// The part record of an instance, as a value.
fn part_of(instance: &Instance) -> Option<Value> {
    aspect::<Part>(instance, "part")
        .ok()
        .flatten()
        .map(|p| Value::Object(p.0.into_iter().collect()))
}

/// The enclosure an assembly's own sheet states.
pub fn stated(instance: &Instance) -> Option<Requirement> {
    let stated = aspect::<Requirements>(instance, "requirements")
        .ok()
        .flatten()?;
    stated.0.into_iter().find(|r| r.check == ENCLOSURE)
}

/// The enclosure's part: the part of the component a sheet gives, or the
/// library's part it names.
pub fn part(design: &Design, requirement: &Requirement) -> Option<Value> {
    match requirement.params.get("instance").and_then(Value::as_str) {
        Some(instance) => Some(Value::Object(
            aspect::<Part>(design.index().instance(instance)?, "part")
                .ok()
                .flatten()?
                .0
                .into_iter()
                .collect(),
        )),
        None => requirement.params.get("part").cloned(),
    }
}

/// How a part with no stated outline is drawn, in mm.
const NOMINAL: f64 = 20.0;

/// From the plate to the door's inside, in mm, the least and the most
/// where the plate can be set at a depth; the door's thickness; and how
/// that was read, in words.
fn door_distance(part: &Value, depth: f64) -> ([f64; 2], f64, String) {
    let stated = part.get("installation_depth");
    let inside = match stated.and_then(Value::as_array).map(Vec::as_slice) {
        Some([least, most]) => millimetres(Some(least))
            .zip(millimetres(Some(most)))
            .map(|(a, b)| [a.min(b), a.max(b)]),
        _ => millimetres(stated).map(|i| [i, i]),
    };
    let door = millimetres(part.get("door_thickness"));
    let to_inside = inside.unwrap_or([depth, depth]);
    let said_inside = |i: [f64; 2]| {
        if i[1] > i[0] + 1e-6 {
            format!("{} to {}, as its plate is set,", mm(i[0]), mm(i[1]))
        } else {
            mm(i[0])
        }
    };
    let said = match (inside, door) {
        (Some(i), Some(t)) => format!(
            "the enclosure's installation depth {} and its door {}",
            said_inside(i),
            mm(t)
        ),
        (Some(i), None) => format!(
            "the enclosure's installation depth {}; it states no door thickness, so none is counted",
            said_inside(i)
        ),
        (None, Some(t)) => format!(
            "the enclosure's depth {}, as it states no installation depth, and its door {}",
            mm(depth),
            mm(t)
        ),
        (None, None) => format!(
            "the enclosure's depth {}, as it states no installation depth nor door thickness",
            mm(depth)
        ),
    };
    (to_inside, door.unwrap_or(0.0), said)
}

/// How far out of the plate the face a placed part is mounted at is: a
/// rail's depth for a part on one, else the plate itself.
fn base(plate: &Arrangement, path: &str) -> f64 {
    let Some(placed) = plate.placed.get(path) else {
        return 0.0;
    };
    match &placed.rail {
        Some(rail) => (plate.rails.get(rail))
            .and_then(|r| r.part.as_ref())
            .and_then(|p| millimetres(p.get("depth")))
            .unwrap_or(RAIL_DEPTH),
        None => 0.0,
    }
}

/// Where a switch on the plate puts its shaft out: on the plate, in mm from
/// its top left corner, and how far out of it; with the size it takes. Or
/// why that is not known, in words.
struct Exit {
    plate: [f64; 2],
    out: f64,
    size: Option<f64>,
}

fn exit(index: &Index, plate: &Arrangement, path: &str) -> Result<Exit, String> {
    let name = local(path);
    let Some(placed) = plate.placed.get(path).filter(|p| p.on.is_empty()) else {
        return Err(format!("{name} is not placed on the plate"));
    };
    let Some(part) = index.instance(path).and_then(part_of) else {
        return Err(format!("{name} states no part"));
    };
    let Some(shaft) = shaft_of(&part) else {
        return Err(format!(
            "{name}'s part, {}, states no shaft = Shaft(...): where its shaft comes out is not known",
            called(&part)
        ));
    };
    let [x, y, z] = shaft.at[..] else {
        return Err(format!(
            "{name}'s shaft is where it comes out on its front, three lengths: across, up and out"
        ));
    };
    if (shaft.axis[2] - 1.0).abs() > 1e-6 {
        return Err(format!(
            "{name}'s shaft comes out along {:?} of its frame, not out of its front towards the door",
            shaft.axis
        ));
    }
    if placed
        .rotation
        .is_some_and(|r| r.rem_euclid(360.0).abs() > 1e-6)
    {
        return Err(format!(
            "{name} stands turned on the plate, and a shaft is taken out of a part standing upright"
        ));
    }
    let (Some(w), Some(h)) = (placed.width, placed.height) else {
        return Err(format!("{name} states no width and height"));
    };
    Ok(Exit {
        plate: [placed.at[0] - w / 2.0 + x, placed.at[1] + h / 2.0 - y],
        out: base(plate, path) + z,
        size: shaft.size,
    })
}

fn local(path: &str) -> String {
    path.rsplit_once('/').map_or(path, |(_, n)| n).to_owned()
}

/// The shafts a handle takes, each a part with its length, shortest first.
fn shafts(handle: &Value) -> Vec<(f64, Value)> {
    let mut sold: Vec<(f64, Value)> = (handle.get("shafts").and_then(Value::as_array))
        .into_iter()
        .flatten()
        .filter_map(|p| Some((millimetres(p.get("length"))?, p.clone())))
        .collect();
    sold.sort_by(|a, b| a.0.total_cmp(&b.0));
    sold
}

/// Place an assembly's enclosure faces, with what does not fit, said in
/// words. `margin` and `gap` are the layout policy's; `plate` is the
/// assembly's plate, laid out, where a handle's switch is.
pub fn enclosure(
    design: &Design,
    path: &str,
    margin: f64,
    gap: f64,
    plate: &Arrangement,
) -> Option<Faces> {
    let index = design.index();
    let requirement = stated(index.instance(path)?)?;
    let part = part(design, &requirement)?;
    let (width, height, depth) = (
        millimetres(part.get("width"))?,
        millimetres(part.get("height"))?,
        millimetres(part.get("depth"))?,
    );
    let name = |p: &str| local(p);
    let mut problems = vec![];
    let mut said = vec![];
    let mut faces = BTreeMap::new();
    let mut shafts_used = vec![];
    let empty = serde_json::Map::new();
    let described = (requirement.params.get("faces").and_then(Value::as_object)).unwrap_or(&empty);
    // Where the plate is in the enclosure: centred in its back.
    let [pw, ph] = (plate.panel.as_ref())
        .map(|p| [p.width, p.height])
        .unwrap_or([width, height]);
    let offset = [(width - pw) / 2.0, (height - ph) / 2.0];
    let (inside, door_thickness, distance_said) = door_distance(&part, depth);
    let outside = [inside[0] + door_thickness, inside[1] + door_thickness];
    // The settings of the plate every chosen shaft serves, from the plate
    // to the door's inside.
    let mut setting = inside;
    for face in FACES {
        let Some(entries) = described.get(face).and_then(Value::as_array) else {
            continue;
        };
        let size = match face {
            "door" | "back" => [width, height],
            "left" | "right" => [depth, height],
            _ => [width, depth],
        };
        let mut items = vec![];
        let mut handles: Vec<OnFace> = vec![];
        // A handle through its switch: where the switch's shaft meets the
        // door, closed. It stands there first, and the rows flow round it.
        for through in entries.iter().filter_map(|e| e.get("through")) {
            let Some(switch) = through.get("switch").and_then(Value::as_str) else {
                continue;
            };
            let Some(handle) = through.get("handle") else {
                continue;
            };
            let id = format!("{path}#handle:{}", name(switch));
            let mut say = |outcome, message: String| {
                said.push(Said {
                    check: HANDLE,
                    id: id.clone(),
                    outcome,
                    subjects: vec![switch.to_owned()],
                    message,
                })
            };
            let exit = match exit(&index, plate, switch) {
                Ok(exit) => exit,
                Err(why) => {
                    say(
                        Outcome::Insufficient,
                        format!(
                            "the handle {} through {}: {why}, so where it stands on the door is not derived",
                            called(handle),
                            name(switch)
                        ),
                    );
                    continue;
                }
            };
            let Some(grip) = shaft_of(handle).filter(|s| s.at.len() == 2) else {
                say(
                    Outcome::Insufficient,
                    format!(
                        "the handle {} states no shaft = Shaft(at = (across, up)) on its front, so where it stands is not derived",
                        called(handle)
                    ),
                );
                continue;
            };
            let (w, h) = outline(handle).unwrap_or((NOMINAL, NOMINAL));
            let door = [offset[0] + exit.plate[0], offset[1] + exit.plate[1]];
            let centre = [
                door[0] - grip.at[0] + w / 2.0,
                door[1] + grip.at[1] - h / 2.0,
            ];
            handles.push(OnFace {
                id: id.clone(),
                part: Some(handle.clone()),
                at: centre,
                width: w,
                height: h,
                nominal: outline(handle).is_none(),
                round: false,
                turns: Some(switch.to_owned()),
                cable: None,
            });
            let distance = [outside[0] - exit.out, outside[1] - exit.out];
            let stated = through.get("shaft").cloned();
            let (outcome, message, chosen, serves) = shaft_length(
                &name(switch),
                handle,
                &grip,
                exit.size,
                stated,
                distance,
                &distance_said,
            );
            say(
                outcome,
                format!(
                    "the handle {} stands on the door at {}, {} from its top left corner, in front of {}'s shaft; {message}",
                    called(handle),
                    mm(door[0]),
                    mm(door[1]),
                    name(switch)
                ),
            );
            shafts_used.push(ShaftUse {
                switch: switch.to_owned(),
                handle: id.clone(),
                at: exit.plate,
                out: exit.out,
                length: chosen.as_ref().and_then(|p| millimetres(p.get("length"))),
                part: chosen,
                distance: serves.map_or(distance[0], |d| d[0]),
            });
            if let Some(d) = serves {
                let back = exit.out - door_thickness;
                setting = [setting[0].max(d[0] + back), setting[1].min(d[1] + back)];
            }
        }
        let mut y = margin;
        // A stated gap stands in place of the policy's, between rows as
        // between two parts of a row.
        let mut stated_gap: Option<f64> = None;
        let mut started = false;
        // What adds up down the face: each row's height, and the gaps.
        let mut down = vec![format!("{} margin", mm(margin))];
        let mut rows = 0;
        for entry in entries {
            if let Some(g) = millimetres(entry.get("gap")) {
                stated_gap = Some(stated_gap.unwrap_or(0.0) + g);
                down.push(format!("Gap {}", mm(g)));
                continue;
            }
            let Some(row) = entry.get("row").and_then(Value::as_array) else {
                continue;
            };
            rows += 1;
            let r = rows;
            if started {
                let g = stated_gap.unwrap_or(gap);
                if stated_gap.is_none() {
                    down.push(mm(gap));
                }
                y += g;
            } else {
                y += stated_gap.unwrap_or(0.0);
            }
            stated_gap = None;
            started = true;
            let mut x = margin;
            let mut tallest: f64 = 0.0;
            let mut placed: Vec<OnFace> = vec![];
            let mut along = vec![format!("{} margin", mm(margin))];
            let mut space: Option<f64> = None;
            // What the row holds, each part with its outline, so that the
            // row is as tall as its tallest part before any is placed.
            let mut n = 0;
            type Held = (String, Option<Value>, f64, f64, bool, bool, Option<String>);
            let mut held: Vec<Result<Held, f64>> = vec![];
            for item in row {
                if let Some(g) = item.get("gap").and_then(|g| millimetres(Some(g))) {
                    held.push(Err(g));
                    continue;
                }
                n += 1;
                let cable = item.get("cable").and_then(Value::as_str).map(str::to_owned);
                let (id, gland, part) = match item {
                    Value::String(at) => {
                        let instance = index.instance(at);
                        let part = instance.and_then(part_of);
                        // A part fitted to it with an outline on a face, a
                        // connector's housing, is what the face holds.
                        let fitted = (instance.and_then(|i| i.aspects.get("pf.parts")))
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(|f| f.get("part"))
                            .find(|p| p.get("front").is_some() && outline(p).is_some())
                            .cloned();
                        let shown = fitted.or(part);
                        (at.clone(), None, shown)
                    }
                    other => {
                        let part = other.get("part").cloned().unwrap_or(Value::Null);
                        (format!("{face}:{r}.{n}"), Some(part.clone()), Some(part))
                    }
                };
                let round = part
                    .as_ref()
                    .is_some_and(|p| millimetres(p.get("front")).is_some());
                let outline = part.as_ref().and_then(outline);
                let nominal = outline.is_none();
                let (w, h) = outline.unwrap_or((NOMINAL, NOMINAL));
                held.push(Ok((id, gland, w, h, nominal, round, cable)));
                tallest = tallest.max(h);
            }
            let mut n = 0;
            for entry in held {
                let (id, gland, w, h, nominal, round, cable) = match entry {
                    Err(g) => {
                        space = Some(space.unwrap_or(0.0) + g);
                        along.push(format!("Gap {}", mm(g)));
                        continue;
                    }
                    Ok(part) => part,
                };
                n += 1;
                match (n > 1, space) {
                    (_, Some(g)) => x += g,
                    (true, None) => {
                        x += gap;
                        along.push(mm(gap));
                    }
                    (false, None) => {}
                }
                space = None;
                // A handle where the part would stand: the part goes on past
                // it, the policy's gap clear of it, as from a part beside it.
                let (top, bottom) = (y + (tallest - h) / 2.0, y + (tallest + h) / 2.0);
                while let Some(handle) = handles.iter().find(|handle| {
                    let [left, above, right, below] =
                        footprint(handle.at, handle.width, handle.height, None);
                    above - gap < bottom - 1e-6
                        && below + gap > top + 1e-6
                        && left - gap < x + w - 1e-6
                        && right + gap > x + 1e-6
                }) {
                    let right = footprint(handle.at, handle.width, handle.height, None)[2];
                    along.push(format!(
                        "{} round the handle {}",
                        mm(right + gap - x),
                        called(handle.part.as_ref().unwrap_or(&Value::Null))
                    ));
                    x = right + gap;
                }
                along.push(format!("{} {}", name(&id), mm(w)));
                placed.push(OnFace {
                    id,
                    part: gland,
                    at: [x + w / 2.0, 0.0],
                    width: w,
                    height: h,
                    nominal,
                    round,
                    turns: None,
                    cable,
                });
                x += w;
            }
            x += space.unwrap_or(0.0);
            for item in &mut placed {
                item.at[1] = y + tallest / 2.0;
            }
            along.push(format!("{} margin", mm(margin)));
            if x + margin > size[0] + 1e-6 {
                problems.push(format!(
                    "row {r} of the {face} takes {} with its margins, and the {face} is {} wide: {} too much; \
                     it holds {}: move a part to another row of the Face, or an enclosure with a wider {face}",
                    mm(x + margin),
                    mm(size[0]),
                    mm(x + margin - size[0]),
                    along.join(", ")
                ));
            }
            let tallest_part = (placed.iter())
                .max_by(|a, b| a.height.total_cmp(&b.height))
                .map(|p| name(&p.id))
                .unwrap_or_default();
            down.push(format!(
                "row {r} {} ({tallest_part} the tallest)",
                mm(tallest)
            ));
            items.extend(placed);
            y += tallest;
        }
        let used = y + stated_gap.unwrap_or(0.0) + margin;
        down.push(format!("{} margin", mm(margin)));
        if started && used > size[1] + 1e-6 {
            problems.push(format!(
                "the {face}'s rows take {} with its margins, and it is {} tall: {} too much; from the top, {}: \
                 move a part into a row with room, take out a Gap, or an enclosure with a taller {face}",
                mm(used),
                mm(size[1]),
                mm(used - size[1]),
                down.join(", ")
            ));
        }
        items.extend(handles);
        // A gland the sheet says a cable passes clamps it, or not.
        for item in items.iter().filter(|i| i.cable.is_some()) {
            let cable = item.cable.as_deref().unwrap_or_default();
            let gland = item.part.as_ref().unwrap_or(&Value::Null);
            let range = (gland.get("cable").and_then(Value::as_array))
                .filter(|r| r.len() == 2)
                .and_then(|r| Some([millimetres(r.first())?, millimetres(r.get(1))?]));
            let across = (index.instance(cable).and_then(part_of))
                .and_then(|p| millimetres(p.get("diameter")));
            let (outcome, message) = match (across, range) {
                (_, None) => (
                    Outcome::Insufficient,
                    format!(
                        "{} on the {face} states no cable = (least, most) it clamps, so whether it takes {} is not known",
                        called(gland),
                        name(cable)
                    ),
                ),
                (None, Some(_)) => (
                    Outcome::Insufficient,
                    format!(
                        "{} states no diameter, so whether {} on the {face} clamps it is not known",
                        name(cable),
                        called(gland)
                    ),
                ),
                (Some(d), Some([least, most])) => {
                    let said = format!(
                        "{} is {} across, and {} on the {face} clamps {} to {}",
                        name(cable),
                        mm(d),
                        called(gland),
                        mm(least),
                        mm(most)
                    );
                    if d + 1e-6 < least {
                        (Outcome::Fail, format!("{said}: {} too thin", mm(least - d)))
                    } else if d > most + 1e-6 {
                        (Outcome::Fail, format!("{said}: {} too thick", mm(d - most)))
                    } else {
                        (Outcome::Pass, said)
                    }
                }
            };
            said.push(Said {
                check: GLAND,
                id: format!("{path}#gland:{}", item.id),
                outcome,
                subjects: vec![cable.to_owned()],
                message,
            });
        }
        // What overlaps on the face, and what stands off it.
        for (i, a) in items.iter().enumerate() {
            let rect = |o: &OnFace| footprint(o.at, o.width, o.height, None);
            let ra = rect(a);
            let off =
                ra[0] < -1e-6 || ra[1] < -1e-6 || ra[2] > size[0] + 1e-6 || ra[3] > size[1] + 1e-6;
            if off && a.turns.is_some() {
                problems.push(format!(
                        "{}, through {}, stands off the {face}: from {}, {} to {}, {} on a {face} {} by {}",
                        called(a.part.as_ref().unwrap_or(&Value::Null)),
                        name(a.turns.as_deref().unwrap_or_default()),
                        mm(ra[0]),
                        mm(ra[1]),
                        mm(ra[2]),
                        mm(ra[3]),
                        mm(size[0]),
                        mm(size[1])
                    ));
            }
            for b in &items[i + 1..] {
                let rb = rect(b);
                if overlap(&ra, &rb) && (a.turns.is_some() || b.turns.is_some()) {
                    let what = |o: &OnFace| match &o.turns {
                        Some(switch) => format!(
                            "the handle {} through {}",
                            called(o.part.as_ref().unwrap_or(&Value::Null)),
                            name(switch)
                        ),
                        None => name(&o.id),
                    };
                    problems.push(format!(
                        "on the {face}, {} overlaps {} by {} across and {} down: move the row it is in with a Gap",
                        what(a),
                        what(b),
                        mm(ra[2].min(rb[2]) - ra[0].max(rb[0])),
                        mm(ra[3].min(rb[3]) - ra[1].max(rb[1]))
                    ));
                }
            }
        }
        // A handle a row places is held against the switches' shafts.
        if face == "door" {
            let switches: Vec<(&str, Exit)> = (plate.placed.keys())
                .filter_map(|p| Some((p.as_str(), exit(&index, plate, p).ok()?)))
                .collect();
            for item in items.iter().filter(|i| i.turns.is_none()) {
                let Some(handle) = &item.part else {
                    continue;
                };
                let Some(grip) = shaft_of(handle).filter(|s| s.at.len() == 2) else {
                    continue;
                };
                let id = format!("{path}#handle:{}", item.id);
                let left_bottom = [
                    item.at[0] - item.width / 2.0,
                    item.at[1] + item.height / 2.0,
                ];
                let point = [left_bottom[0] + grip.at[0], left_bottom[1] - grip.at[1]];
                let nearest = (switches.iter())
                    .map(|(p, e)| {
                        let at = [offset[0] + e.plate[0], offset[1] + e.plate[1]];
                        (p, e, at, (at[0] - point[0]).hypot(at[1] - point[1]))
                    })
                    .min_by(|a, b| a.3.total_cmp(&b.3));
                let (outcome, subjects, message) = match nearest {
                    None => (
                        Outcome::Insufficient,
                        vec![path.to_owned()],
                        format!(
                            "the handle {} on the door turns no switch whose part states its shaft: \
                             place it Through(switch, handle)",
                            called(handle)
                        ),
                    ),
                    Some((switch, _, at, off)) if off > ALIGNED => (
                        Outcome::Fail,
                        vec![switch.to_string()],
                        format!(
                            "the handle {} on the door has its shaft at {}, {}, and {}'s shaft meets the door at {}, {}: \
                             {} {} and {} {}; place it Through({}, handle), which stands it there",
                            called(handle),
                            mm(point[0]),
                            mm(point[1]),
                            name(switch),
                            mm(at[0]),
                            mm(at[1]),
                            mm((point[0] - at[0]).abs()),
                            if point[0] > at[0] { "right" } else { "left" },
                            mm((point[1] - at[1]).abs()),
                            if point[1] > at[1] { "below" } else { "above" },
                            name(switch).to_lowercase()
                        ),
                    ),
                    Some((switch, e, _, _)) => {
                        // The shaft fitted to the switch, where its sheet
                        // states one.
                        let fitted = (index.instance(switch))
                            .and_then(|i| i.aspects.get("pf.parts"))
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(|f| f.get("part"))
                            .find(|p| p.get("kind").and_then(Value::as_str) == Some("handle-shaft"))
                            .cloned();
                        let distance = [outside[0] - e.out, outside[1] - e.out];
                        let (outcome, message, _, _) = match fitted {
                            Some(shaft) => shaft_length(
                                &name(switch),
                                handle,
                                &grip,
                                e.size,
                                Some(shaft),
                                distance,
                                &distance_said,
                            ),
                            None => (
                                Outcome::Insufficient,
                                format!(
                                    "{} states no shaft fitted to it, so its length is not held against the door's distance; \
                                     Through({}, handle) chooses one",
                                    name(switch),
                                    name(switch).to_lowercase()
                                ),
                                None,
                                None,
                            ),
                        };
                        (
                            outcome,
                            vec![switch.to_string()],
                            format!(
                                "the handle {} stands on the door in front of {}'s shaft; {message}",
                                called(handle),
                                name(switch)
                            ),
                        )
                    }
                };
                said.push(Said {
                    check: HANDLE,
                    id,
                    outcome,
                    subjects,
                    message,
                });
            }
            said.push(clearance(
                &index,
                path,
                plate,
                &items,
                offset,
                setting[0].min(setting[1]),
                &distance_said,
            ));
        }
        faces.insert(face.to_owned(), FaceUse { size, items });
    }
    // A cable passes one gland.
    let mut passes: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (face, used) in &faces {
        for item in &used.items {
            if let Some(cable) = &item.cable {
                let gland = called(item.part.as_ref().unwrap_or(&Value::Null));
                passes
                    .entry(cable)
                    .or_default()
                    .push(format!("{gland} on the {face}"));
            }
        }
    }
    for (cable, glands) in passes.into_iter().filter(|(_, g)| g.len() > 1) {
        said.push(Said {
            check: GLAND,
            id: format!("{path}#gland:{}", name(cable)),
            outcome: Outcome::Fail,
            subjects: vec![cable.to_owned()],
            message: format!(
                "{} is said to pass {} glands, {}: a cable passes one",
                name(cable),
                glands.len(),
                glands.join(" and ")
            ),
        });
    }
    Some(Faces {
        used: EnclosureUse {
            part,
            instance: (requirement.params.get("instance").and_then(Value::as_str))
                .map(str::to_owned),
            width,
            height,
            depth,
            faces,
            shafts: shafts_used,
        },
        problems,
        said,
    })
}

/// Whether a shaft serves the distance from a switch's front to the door's
/// outside, `distance`, for the handle that couples it: the one stated, or
/// the shortest of the handle's `shafts` that is long enough by the
/// handle's least overlap and not too long by its most. Where the plate
/// can be set at a depth, `distance` is the least and the most, and a
/// shaft serves when it serves some setting between. The outcome, what it
/// found in words, the shaft, and the distances it serves.
fn shaft_length(
    switch: &str,
    handle: &Value,
    grip: &Shaft,
    size: Option<f64>,
    stated: Option<Value>,
    distance: [f64; 2],
    distance_said: &str,
) -> (Outcome, String, Option<Value>, Option<[f64; 2]>) {
    let set = distance[1] > distance[0] + 1e-6;
    let door = if set {
        format!(
            "the door's outside is {} to {} from {switch}'s front: {distance_said}",
            mm(distance[0]),
            mm(distance[1])
        )
    } else {
        format!(
            "the door's outside is {} from {switch}'s front: {distance_said}",
            mm(distance[0])
        )
    };
    // The distances a shaft this long serves.
    let serves = |length: f64| {
        let least = grip
            .most
            .map_or(distance[0], |m| distance[0].max(length - m));
        let most = grip
            .least
            .map_or(distance[1], |l| distance[1].min(length - l));
        (least <= most + 1e-6).then_some([least, most])
    };
    let setting = |length: f64| match serves(length) {
        Some([a, b]) if set => format!(
            "; the plate is set so the door's outside is {} to {} from it",
            mm(a),
            mm(b)
        ),
        _ => String::new(),
    };
    // Sizes that do not fit each other.
    let sized = |part: Option<&Value>| -> Option<String> {
        let shaft = part.and_then(|p| millimetres(p.get("size")));
        let named = [
            ("its switch", size),
            ("the handle", grip.size),
            ("the shaft", shaft),
        ];
        let stated: Vec<(&str, f64)> = named
            .iter()
            .filter_map(|(who, s)| Some((*who, (*s)?)))
            .collect();
        let differ = stated.windows(2).any(|w| (w[0].1 - w[1].1).abs() > 1e-6);
        differ.then(|| {
            stated
                .iter()
                .map(|(who, s)| format!("{who} takes {}", mm(*s)))
                .collect::<Vec<_>>()
                .join(", ")
        })
    };
    let range = match (grip.least, grip.most) {
        (Some(l), Some(m)) => format!("{} to {}", mm(distance[0] + l), mm(distance[1] + m)),
        (Some(l), None) => format!("at least {}", mm(distance[0] + l)),
        (None, Some(m)) => format!("at most {}", mm(distance[1] + m)),
        (None, None) => String::new(),
    };
    if grip.least.is_none() && grip.most.is_none() {
        return (
            Outcome::Insufficient,
            format!(
                "{door}, and the handle states no overlap, how much of a shaft it and its switch take up, so no length is chosen or checked"
            ),
            stated,
            None,
        );
    }
    let fits = |length: f64| serves(length).is_some();
    let unstated_end = match (grip.least, grip.most) {
        (Some(_), None) => Some("how much more the handle takes, its most overlap,"),
        (None, Some(_)) => Some("how much less the handle takes, its least overlap,"),
        _ => None,
    };
    let finish = |part: Value,
                  length: f64,
                  how: &str|
     -> (Outcome, String, Option<Value>, Option<[f64; 2]>) {
        if let Some(sizes) = sized(Some(&part)) {
            return (
                Outcome::Fail,
                format!(
                    "{door}; {how} {}, {} long, and the sizes differ: {sizes}",
                    called(&part),
                    mm(length)
                ),
                Some(part),
                None,
            );
        }
        if !fits(length) {
            return (
                Outcome::Fail,
                format!(
                    "{door}, so its shaft is {range} long, and {how} {}, {} long",
                    called(&part),
                    mm(length)
                ),
                Some(part),
                None,
            );
        }
        match unstated_end {
            Some(which) => (
                Outcome::Insufficient,
                format!(
                    "{door}, so its shaft is {range} long: {how} {}, {} long{}; {which} is not stated, so whether it is too long is not checked",
                    called(&part),
                    mm(length),
                    setting(length)
                ),
                Some(part),
                serves(length),
            ),
            None => (
                Outcome::Pass,
                format!(
                    "{door}, so its shaft is {range} long: {how} {}, {} long{}",
                    called(&part),
                    mm(length),
                    setting(length)
                ),
                Some(part),
                serves(length),
            ),
        }
    };
    if let Some(part) = stated {
        let Some(length) = millimetres(part.get("length")) else {
            return (
                Outcome::Insufficient,
                format!("{door}, and the shaft {} states no length", called(&part)),
                Some(part),
                None,
            );
        };
        return finish(part, length, "it is");
    }
    let sold = shafts(handle);
    if sold.is_empty() {
        return (
            Outcome::Insufficient,
            format!(
                "{door}, so its shaft is {range} long, and the handle lists no shafts it takes; state one, Through(..., shaft = ...)"
            ),
            None,
            None,
        );
    }
    match sold.iter().find(|(length, _)| fits(*length)) {
        Some((length, part)) => finish(part.clone(), *length, "it takes"),
        None => {
            let listed: Vec<String> = sold.iter().map(|(l, _)| mm(*l)).collect();
            (
                Outcome::Fail,
                format!(
                    "{door}, so its shaft is {range} long, and the handle takes shafts of {}: none of them",
                    listed.join(", ")
                ),
                None,
                None,
            )
        }
    }
}

/// With the door closed, what each part on the door reaches behind it
/// against what stands on the plate beneath it: one finding for the door.
#[allow(clippy::too_many_arguments)]
fn clearance(
    index: &Index,
    path: &str,
    plate: &Arrangement,
    items: &[OnFace],
    offset: [f64; 2],
    inside: f64,
    distance_said: &str,
) -> Said {
    // What stands on the plate: its outline there, how far out of the
    // plate it reaches where that is stated, and what it is called.
    let mut beneath: Vec<(Rect, Option<f64>, String, String)> = vec![];
    for (at, placed) in plate.placed.iter().filter(|(_, p)| p.on.is_empty()) {
        let (Some(w), Some(h)) = (placed.width, placed.height) else {
            continue;
        };
        let depth = (index.instance(at).and_then(part_of))
            .and_then(|p| millimetres(p.get("depth")))
            .map(|d| base(plate, at) + d);
        beneath.push((
            footprint(placed.at, w, h, placed.rotation),
            depth,
            local(at),
            at.clone(),
        ));
    }
    for (id, duct) in &plate.ducts {
        let half = duct.width / 2.0;
        let rect = [
            duct.from[0].min(duct.to[0])
                - if duct.from[0] == duct.to[0] {
                    half
                } else {
                    0.0
                },
            duct.from[1].min(duct.to[1])
                - if duct.from[1] == duct.to[1] {
                    half
                } else {
                    0.0
                },
            duct.from[0].max(duct.to[0])
                + if duct.from[0] == duct.to[0] {
                    half
                } else {
                    0.0
                },
            duct.from[1].max(duct.to[1])
                + if duct.from[1] == duct.to[1] {
                    half
                } else {
                    0.0
                },
        ];
        let depth = duct.part.as_ref().and_then(|p| millimetres(p.get("depth")));
        beneath.push((rect, depth, format!("duct {id}"), String::new()));
    }
    let mut collide = vec![];
    let mut unstated = vec![];
    let mut unknown = vec![];
    let mut least: Option<(f64, String, String)> = None;
    let mut subjects = vec![];
    for item in items {
        let part = match &item.part {
            Some(part) => Some(part.clone()),
            None => index.instance(&item.id).and_then(part_of),
        };
        let what = match &item.turns {
            Some(switch) => format!(
                "the handle {} through {}",
                called(item.part.as_ref().unwrap_or(&Value::Null)),
                local(switch)
            ),
            None if item.part.is_some() => called(item.part.as_ref().unwrap()),
            None => local(&item.id),
        };
        let Some(behind) = part.as_ref().and_then(|p| millimetres(p.get("behind"))) else {
            unstated.push(what);
            continue;
        };
        if item.part.is_none() {
            subjects.push(item.id.clone());
        }
        let on_plate = [
            item.at[0] - item.width / 2.0 - offset[0],
            item.at[1] - item.height / 2.0 - offset[1],
            item.at[0] + item.width / 2.0 - offset[0],
            item.at[1] + item.height / 2.0 - offset[1],
        ];
        let reaches = inside - behind;
        for (rect, depth, called_as, at) in &beneath {
            if item.turns.as_deref() == Some(at.as_str()) || !overlap(&on_plate, rect) {
                continue;
            }
            match depth {
                None => unknown.push(format!("{called_as}, beneath {what}")),
                Some(d) if *d > reaches + 1e-6 => {
                    collide.push(format!(
                        "{what} reaches {} behind the door, to {} from the plate, and {called_as} beneath it stands {} out of the plate: {} into it",
                        mm(behind),
                        mm(reaches),
                        mm(*d),
                        mm(d - reaches)
                    ));
                    if !at.is_empty() {
                        subjects.push(at.clone());
                    }
                }
                Some(d) => {
                    let clear = reaches - d;
                    if least.as_ref().is_none_or(|(c, _, _)| clear < *c) {
                        least = Some((clear, what.clone(), called_as.clone()));
                    }
                }
            }
        }
    }
    let door = format!(
        "the door's inside is {} from the plate{}: {distance_said}",
        mm(inside),
        if distance_said.contains("as its plate is set") {
            ", the plate set as near the door as it may be"
        } else {
            ""
        }
    );
    let (outcome, message) = if !collide.is_empty() {
        (
            Outcome::Fail,
            format!("with the door closed, {}; {door}", collide.join("; ")),
        )
    } else if !unstated.is_empty() || !unknown.is_empty() {
        let mut gaps = vec![];
        if !unstated.is_empty() {
            gaps.push(format!(
                "{} on the door state{} no depth behind it, `behind`",
                unstated.join(", "),
                if unstated.len() == 1 { "s" } else { "" }
            ));
        }
        if !unknown.is_empty() {
            gaps.push(format!("{} state no depth", unknown.join(", ")));
        }
        (
            Outcome::Insufficient,
            format!(
                "with the door closed, nothing that states its depth collides, and {}, so whether it clears is not checked; {door}",
                gaps.join("; ")
            ),
        )
    } else {
        let closest = match least {
            Some((clear, what, other)) => {
                format!(", {what} the closest, {} clear of {other}", mm(clear))
            }
            None => ", with nothing on the plate beneath them".to_owned(),
        };
        (
            Outcome::Pass,
            format!("with the door closed, every part on it clears the plate{closest}; {door}"),
        )
    };
    subjects.sort();
    subjects.dedup();
    if subjects.is_empty() {
        subjects.push(path.to_owned());
    }
    Said {
        check: CLEARANCE,
        id: format!("{path}#door-clearance"),
        outcome,
        subjects,
        message,
    }
}
