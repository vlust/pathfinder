//! A harness's layout as its sheet states it: flat sections between named
//! points.
//!
//! A sheet states `Breakout("B1")` values and `Section(a, b, mm(...))`
//! lines, each section between two of its points: a connector, a splice, a
//! cable's side, a lead's free end or a breakout. This builds the formboard from them: a node
//! per point, a segment per section with its length, and where each node
//! is drawn, derived. The tree is drawn from the first section's start: a
//! node's first branch carries on the way it came, the others leave it at
//! right angles, alternating sides, and every run is drawn as long as it
//! is. A file beside the sheet only pins a node someone moved on the board;
//! it states no section and no length, and a harness builds without it.
use std::collections::{BTreeMap, BTreeSet};

use pf_ir::{Design, Instance};
use serde_json::Value;

use crate::{Formboard, FormboardError, Node, Segment};

/// The aspect the sheet's sections are stated under.
pub const SECTIONS: &str = "pf.sections";

/// The board a sheet's sections make, and the cover each section has.
#[derive(Debug, Clone, PartialEq)]
pub struct Derived {
    pub board: Formboard,
    pub covers: BTreeMap<String, Value>,
}

/// The sections a harness's own sheet states.
pub fn stated(instance: &Instance) -> Option<&Vec<Value>> {
    instance.aspects.get(SECTIONS)?.as_array()
}

fn millimetres(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    (value.get("unit")?.as_str()? == "mm").then(|| value.get("value")?.as_f64())?
}

/// A point of a section, as a node id and the instance it places.
fn point(harness: &str, end: &Value) -> Result<(String, Option<String>), FormboardError> {
    if let Some(name) = end.get("breakout").and_then(Value::as_str) {
        return Ok((name.to_owned(), None));
    }
    let Some(text) = end.as_str() else {
        return Err(FormboardError(
            "a section ends at a part, a cable's side or a breakout".into(),
        ));
    };
    let (path, side) = match text.split_once('#') {
        Some((path, side)) => (path, Some(side)),
        None => (text, None),
    };
    let Some(local) = path.strip_prefix(&format!("{harness}/")) else {
        return Err(FormboardError(format!(
            "a section of {harness} ends at {path}, which is not in it"
        )));
    };
    // A lead's free end is named by its designator, as the board shows it.
    let id = match side {
        Some(side) => format!("{local}.{side}"),
        None => local
            .strip_prefix("connection:")
            .unwrap_or(local)
            .to_owned(),
    };
    Ok((id, Some(local.to_owned())))
}

/// The board a harness's sheet states, with the nodes the file beside it
/// pins where it pins them.
pub fn solve(
    design: &Design,
    path: &str,
    pinned: Option<&Formboard>,
) -> Option<Result<Derived, FormboardError>> {
    let index = design.index();
    let sections = stated(index.instance(path)?)?;
    Some((|| {
        if let Some(file) = pinned {
            if !file.segments.is_empty() {
                return Err(FormboardError(
                    "the sheet states its sections, so the formboard file beside it only pins nodes; it states no segment".into(),
                ));
            }
        }
        let mut nodes: BTreeMap<String, Node> = BTreeMap::new();
        let mut segments = BTreeMap::new();
        let mut covers = BTreeMap::new();
        let mut order: Vec<(String, String, f64)> = vec![];
        for (n, section) in sections.iter().enumerate() {
            let id = format!("S{}", n + 1);
            let length = millimetres(section.get("length"))
                .ok_or_else(|| FormboardError(format!("section {id} states no length")))?;
            let mut ends = vec![];
            for key in ["a", "b"] {
                let (node, instance) = point(path, section.get(key).unwrap_or(&Value::Null))?;
                let entry = nodes.entry(node.clone()).or_insert_with(|| Node {
                    instance: instance.clone(),
                    at: [0.0, 0.0],
                    label: instance.is_none().then(|| node.clone()),
                });
                if entry.instance != instance {
                    return Err(FormboardError(format!("{node} names two different points")));
                }
                ends.push(node);
            }
            if ends[0] == ends[1] {
                return Err(FormboardError(format!(
                    "section {id} starts and ends at {}",
                    ends[0]
                )));
            }
            if let Some(cover) = section.get("cover") {
                covers.insert(id.clone(), cover.clone());
            }
            order.push((ends[0].clone(), ends[1].clone(), length));
            segments.insert(
                id,
                Segment {
                    from: ends[0].clone(),
                    to: ends[1].clone(),
                    length: Some(length),
                    label: None,
                    carries: vec![],
                },
            );
        }
        // Where each node is drawn: the tree from the first section's start,
        // each run as long as it is.
        let mut at: BTreeMap<String, [f64; 2]> = BTreeMap::new();
        let mut seen = BTreeSet::new();
        if let Some((root, _, _)) = order.first() {
            at.insert(root.clone(), [0.0, 0.0]);
            seen.insert(root.clone());
            let mut stack = vec![(root.clone(), 0.0f64)];
            while let Some((node, heading)) = stack.pop() {
                let here = at[&node];
                let branches: Vec<(String, f64)> = (order.iter())
                    .filter_map(|(a, b, length)| {
                        if *a == node {
                            Some((b.clone(), *length))
                        } else if *b == node {
                            Some((a.clone(), *length))
                        } else {
                            None
                        }
                    })
                    .filter(|(other, _)| !seen.contains(other))
                    .collect();
                // Straight on, then at right angles, alternating sides,
                // then at the diagonals.
                const TURNS: [f64; 7] = [0.0, 90.0, -90.0, 45.0, -45.0, 135.0, -135.0];
                for (k, (other, length)) in branches.into_iter().enumerate() {
                    let angle = heading + TURNS[k % TURNS.len()].to_radians();
                    let position = [
                        here[0] + length * angle.cos(),
                        here[1] + length * angle.sin(),
                    ];
                    seen.insert(other.clone());
                    at.insert(other.clone(), position);
                    stack.push((other, angle));
                }
            }
        }
        // A part no section reaches is drawn below the board, and the
        // sections that do not join the rest, where they start.
        for (id, node) in nodes.iter_mut() {
            node.at = at.get(id).copied().unwrap_or([0.0, 0.0]);
            let rounded = |v: f64| (v * 10.0).round() / 10.0;
            node.at = [rounded(node.at[0]), rounded(node.at[1])];
            if let Some(pin) = pinned.and_then(|file| file.nodes.get(id)) {
                node.at = pin.at;
            }
        }
        if let Some(file) = pinned {
            if let Some(id) = file.nodes.keys().find(|id| !nodes.contains_key(*id)) {
                return Err(FormboardError(format!(
                    "the formboard file pins {id}, which no section of the sheet reaches"
                )));
            }
        }
        let name = (index.instance(path))
            .and_then(|i| i.aspects.get("assembly"))
            .and_then(|a| a.get("name"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        Ok(Derived {
            board: Formboard {
                assembly: name,
                units: "mm".into(),
                nodes,
                segments,
                source: Some(SOLVED.into()),
                doc: None,
            },
            covers,
        })
    })())
}

/// The name the board records as its source when its sheet's sections made it.
pub const SOLVED: &str = "Derived by pf-harness from the sections the sheet states";
