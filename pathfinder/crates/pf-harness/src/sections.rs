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
        // each run as long as it is, laid out as a harness drawing is.
        let at = arrange(&order);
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

/// Where each node of a tree of sections is drawn, from the first
/// section's start, each section as long as it is: as a harness drawing
/// lays a bundle out. The branch that carries the most goes straight on as
/// the trunk; the others leave it to one side, fanned about the right
/// angle, and the next node that branches off the trunk puts its branches
/// on the other side, so neighbouring breakouts do not fan into each other.
/// A single branch goes straight on. Only the directions are
/// drawn: the drawing lays each section out at its own drawn length.
fn arrange(order: &[(String, String, f64)]) -> BTreeMap<String, [f64; 2]> {
    let mut at: BTreeMap<String, [f64; 2]> = BTreeMap::new();
    let Some((root, _, _)) = order.first() else {
        return at;
    };
    let next = |node: &str, seen: &BTreeSet<String>| -> Vec<(String, f64)> {
        (order.iter())
            .filter_map(|(a, b, length)| {
                if a == node {
                    Some((b.clone(), *length))
                } else if b == node {
                    Some((a.clone(), *length))
                } else {
                    None
                }
            })
            .filter(|(other, _)| !seen.contains(other))
            .collect()
    };
    // How many ends hang below a node, coming from `from`.
    fn ends(order: &[(String, String, f64)], node: &str, from: &str) -> usize {
        let below: Vec<&str> = (order.iter())
            .filter_map(|(a, b, _)| {
                if a == node && b != from {
                    Some(b.as_str())
                } else if b == node && a != from {
                    Some(a.as_str())
                } else {
                    None
                }
            })
            .collect();
        if below.is_empty() {
            1
        } else {
            below.iter().map(|one| ends(order, one, node)).sum()
        }
    }
    let mut seen = BTreeSet::from([root.clone()]);
    at.insert(root.clone(), [0.0, 0.0]);
    let mut side = 1.0f64;
    let mut stack = vec![(root.clone(), 0.0f64)];
    while let Some((node, heading)) = stack.pop() {
        let here = at[&node];
        let branches = next(&node, &seen);
        let weights: Vec<usize> = (branches.iter())
            .map(|(other, _)| ends(order, other, &node))
            .collect();
        // The trunk: the branch with the most ends below it, if it divides.
        let trunk = (0..branches.len())
            .filter(|&k| weights[k] > 1)
            .max_by_key(|&k| (weights[k], std::cmp::Reverse(k)));
        let others = branches.len() - usize::from(trunk.is_some());
        let mut turns = vec![0.0; branches.len()];
        let mut n = 0;
        for (k, turn) in turns.iter_mut().enumerate() {
            if Some(k) == trunk {
                continue;
            }
            // One branch alone goes straight on; the rest leave to one
            // side, fanned about the right angle.
            let fanned = trunk.is_some() || others > 1;
            *turn = if !fanned {
                0.0
            } else {
                let step = if others > 1 {
                    (120.0 / (others - 1) as f64).min(45.0)
                } else {
                    0.0
                };
                side * (90.0 + ((others - 1) as f64 / 2.0 - n as f64) * step)
            };
            n += 1;
        }
        if others > 0 && (trunk.is_some() || others > 1) {
            side = -side;
        }
        for ((other, length), turn) in branches.into_iter().zip(turns) {
            let angle = heading + turn.to_radians();
            at.insert(
                other.clone(),
                [
                    here[0] + length * angle.cos(),
                    here[1] + length * angle.sin(),
                ],
            );
            seen.insert(other.clone());
            stack.push((other, angle));
        }
    }
    at
}

/// The name the board records as its source when its sheet's sections made it.
pub const SOLVED: &str = "Derived by pf-harness from the sections the sheet states";

#[cfg(test)]
mod tests {
    use super::arrange;

    fn section(a: &str, b: &str, length: f64) -> (String, String, f64) {
        (a.into(), b.into(), length)
    }

    #[test]
    fn the_trunk_goes_straight_on_and_each_breakout_fans_to_the_other_side() {
        let mut order = vec![
            section("P1", "B1", 100.0),
            section("P2", "B1", 100.0),
            section("B1", "B2", 800.0),
            section("B2", "B3", 300.0),
        ];
        for k in 0..6 {
            order.push(section("B2", &format!("L{k}"), 250.0));
            order.push(section("B3", &format!("M{k}"), 250.0));
        }
        let at = arrange(&order);
        let round = |p: [f64; 2]| [p[0].round(), p[1].round()];
        // P1, B1, B2 and B3 on one straight line.
        assert_eq!(round(at["B1"]), [100.0, 0.0]);
        assert_eq!(round(at["B2"]), [900.0, 0.0]);
        assert_eq!(round(at["B3"]), [1200.0, 0.0]);
        // P2 off B1 to one side, B2's leads to the other, B3's to the first.
        let sign = |p: [f64; 2]| p[1].signum();
        assert!(at["P2"][1].abs() > 99.0);
        assert!((0..6).all(|k| sign(at[&format!("L{k}")]) == -sign(at["P2"])));
        assert!((0..6).all(|k| sign(at[&format!("M{k}")]) == sign(at["P2"])));
    }
}
