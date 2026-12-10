//! The enclosure and its faces, as a sheet describes them.
//!
//! A sheet states `Enclosure(part, door = Face(Row(...)), bottom = ...)`:
//! which parts are on which face, row by row from the top and left to
//! right as seen from outside, never where. This derives the millimetres:
//! each face's size from the enclosure part's width, height and depth, each
//! row's parts from the left margin with the policy's gap between them, each
//! row below the one before, as tall as its tallest part. A row or a face
//! the parts do not fit is a finding, and its parts are still placed, so
//! the drawing shows by how much.
//!
//! A part's outline on a face is its part's `front` where it states one, a
//! connector housing's flange or, a length alone, the diameter of a round
//! front such as a push button's ring; else its `width` and `height`.
//!
//! A wire from the plate to a part on a face covers the distance along the
//! enclosure's three axes: the plate is the back of the enclosure, the door
//! its front, `depth` apart.
use std::collections::BTreeMap;

use pf_aspects::{aspect, Part, Requirement, Requirements};
use pf_ir::{Design, Instance};
use serde::Serialize;
use serde_json::Value;

/// The requirement an `Enclosure` is stated as.
pub const ENCLOSURE: &str = "enclosure";

/// The faces in the order a reader goes round an enclosure.
pub const FACES: [&str; 6] = ["door", "back", "left", "right", "top", "bottom"];

/// One part on a face: its centre in mm from the face's top left corner,
/// seen from outside, and its outline there.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct OnFace {
    /// The instance's path, or for mounting hardware its face and place.
    pub id: String,
    /// The part, for mounting hardware that is no instance: a gland.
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
}

/// One face: its size and what is on it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct FaceUse {
    /// Width and height seen from outside, in mm.
    pub size: [f64; 2],
    pub items: Vec<OnFace>,
}

/// The enclosure an assembly is built in, and its faces.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct EnclosureUse {
    pub part: Value,
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    pub faces: BTreeMap<String, FaceUse>,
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

/// Place an assembly's enclosure faces, with what does not fit, said in
/// words. `margin` and `gap` are the layout policy's.
pub fn enclosure(
    design: &Design,
    path: &str,
    margin: f64,
    gap: f64,
) -> Option<(EnclosureUse, Vec<String>)> {
    let index = design.index();
    let requirement = stated(index.instance(path)?)?;
    let part = part(design, &requirement)?;
    let (width, height, depth) = (
        millimetres(part.get("width"))?,
        millimetres(part.get("height"))?,
        millimetres(part.get("depth"))?,
    );
    let name = |p: &str| p.rsplit_once('/').map_or(p, |(_, n)| n).to_owned();
    let mut problems = vec![];
    let mut faces = BTreeMap::new();
    let empty = serde_json::Map::new();
    let described = (requirement.params.get("faces").and_then(Value::as_object)).unwrap_or(&empty);
    for face in FACES {
        let Some(rows) = described.get(face).and_then(Value::as_array) else {
            continue;
        };
        let size = match face {
            "door" | "back" => [width, height],
            "left" | "right" => [depth, height],
            _ => [width, depth],
        };
        let mut items = vec![];
        let mut y = margin;
        // What adds up down the face: each row's height, and the gaps.
        let mut down = vec![format!("{} margin", mm(margin))];
        for (r, entry) in rows.iter().enumerate() {
            if let Some(g) = millimetres(entry.get("gap")) {
                y += g;
                down.push(format!("Gap {}", mm(g)));
                continue;
            }
            let row = entry
                .get("row")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut x = margin;
            let mut tallest: f64 = 0.0;
            let mut placed = vec![];
            let mut along = vec![format!("{} margin", mm(margin))];
            for (n, item) in row.iter().enumerate() {
                let (id, gland, part) = match item {
                    Value::String(at) => {
                        let instance = index.instance(at);
                        let part = instance
                            .and_then(|i| aspect::<Part>(i, "part").ok().flatten())
                            .map(|p| Value::Object(p.0.into_iter().collect()));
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
                        (
                            format!("{face}:{}.{}", r + 1, n + 1),
                            Some(part.clone()),
                            Some(part),
                        )
                    }
                };
                let round = part
                    .as_ref()
                    .is_some_and(|p| millimetres(p.get("front")).is_some());
                let outline = part.as_ref().and_then(outline);
                let nominal = outline.is_none();
                let (w, h) = outline.unwrap_or((NOMINAL, NOMINAL));
                if n > 0 {
                    x += gap;
                    along.push(mm(gap));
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
                });
                x += w;
                tallest = tallest.max(h);
            }
            for item in &mut placed {
                item.at[1] = y + tallest / 2.0;
            }
            along.push(format!("{} margin", mm(margin)));
            if x + margin > size[0] + 1e-6 {
                problems.push(format!(
                    "row {} of the {face} takes {} with its margins, and the {face} is {} wide: {} too much; \
                     it holds {}: move a part to another row of the Face, or an enclosure with a wider {face}",
                    r + 1,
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
                "row {} {} ({tallest_part} the tallest)",
                r + 1,
                mm(tallest)
            ));
            down.push(mm(gap));
            items.extend(placed);
            y += tallest + gap;
        }
        let used = y - gap + margin;
        // The space after the last row is the margin.
        if let Some(last) = down.iter().rposition(|d| d.starts_with("row ")) {
            down.remove(last + 1);
        }
        down.push(format!("{} margin", mm(margin)));
        if used > size[1] + 1e-6 {
            problems.push(format!(
                "the {face}'s rows take {} with its margins, and it is {} tall: {} too much; from the top, {}: \
                 move a part into a row with room, take out a Gap, or an enclosure with a taller {face}",
                mm(used),
                mm(size[1]),
                mm(used - size[1]),
                down.join(", ")
            ));
        }
        faces.insert(face.to_owned(), FaceUse { size, items });
    }
    Some((
        EnclosureUse {
            part,
            width,
            height,
            depth,
            faces,
        },
        problems,
    ))
}
