//! A harness's layout as its sheet states it: flat sections between named
//! points.
//!
//! Geometry is diagram space. The topology allocates space to branches,
//! while the section lengths alone determine material requirements. A
//! .formboard.json beside a sheet with sections can pin individual points.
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
        let mut order: Vec<(String, String)> = vec![];
        for (n, section) in sections.iter().enumerate() {
            let id = section
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("S{}", n + 1));
            if id.trim().is_empty() || id.contains(['+', '#']) || segments.contains_key(&id) {
                return Err(FormboardError(format!(
                    "invalid or duplicate section name {id:?} in {path}"
                )));
            }
            let allowance = section
                .get("allowance")
                .map(|v| {
                    millimetres(Some(v)).filter(|n| *n >= 0.0).ok_or_else(|| {
                        FormboardError(format!("section {id} needs a non-negative allowance in mm"))
                    })
                })
                .transpose()?;
            let mut carries = vec![];
            if let Some(values) = section.get("carries") {
                for value in values.as_array().ok_or_else(|| {
                    FormboardError(format!(
                        "section {id} carries a list of cables or conductors"
                    ))
                })? {
                    let target = value.as_str().ok_or_else(|| {
                        FormboardError(format!("invalid carrier in section {id}"))
                    })?;
                    let carrier = design.connections.iter().any(|c| {
                        c.cable.as_deref() == Some(target)
                            || (c.id == target && c.by == "conductor" && c.cable.is_none())
                    });
                    let Some(local) = target.strip_prefix(&format!("{path}/")).filter(|_| carrier)
                    else {
                        return Err(FormboardError(format!(
                            "section {id} cannot carry {target}, expected a cable or loose conductor in {path}"
                        )));
                    };
                    carries.push(local.to_owned());
                }
            }
            let length = millimetres(section.get("length"))
                .filter(|n| *n > 0.0)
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
            order.push((ends[0].clone(), ends[1].clone()));
            segments.insert(
                id,
                Segment {
                    from: ends[0].clone(),
                    to: ends[1].clone(),
                    length: Some(length),
                    label: section
                        .get("label")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    allowance,
                    carries,
                },
            );
        }
        let at = arrange(&order);
        for (id, node) in nodes.iter_mut() {
            node.at = at[id];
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
                assembly: pinned.and_then(|board| board.assembly.clone()).or(name),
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

/// Give each branch a column per leaf, including all its descendants.
/// Only the spanning tree controls placement. Extra edges remain available
/// to the router, and a disconnected tree gets its own strip of paper.
fn arrange(order: &[(String, String)]) -> BTreeMap<String, [f64; 2]> {
    const PITCH: f64 = 152.0;
    const ROW: f64 = 158.0;
    let mut links = BTreeMap::<&str, Vec<&str>>::new();
    for (a, b) in order {
        links.entry(a).or_default().push(b);
        links.entry(b).or_default().push(a);
    }
    let mut at = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut baseline = 0.0;
    for (start, _) in order {
        let start = start.as_str();
        if !seen.insert(start) {
            continue;
        }
        // Breadth first, keeping the sheet's order to break ties. Never
        // recurse on the input graph: even a closed loop must terminate.
        let mut tree = vec![start];
        let mut children = BTreeMap::new();
        let mut i = 0;
        while i < tree.len() {
            let node = tree[i];
            let next: Vec<_> = links[node]
                .iter()
                .copied()
                .filter(|n| seen.insert(*n))
                .collect();
            tree.extend(&next);
            children.insert(node, next);
            i += 1;
        }
        let mut width = BTreeMap::new();
        let mut depth = BTreeMap::new();
        for &node in tree.iter().rev() {
            let below = &children[node];
            width.insert(node, below.iter().map(|n| width[n]).sum::<usize>().max(1));
            depth.insert(
                node,
                1 + below.iter().map(|n| depth[n]).max().unwrap_or(0usize),
            );
        }

        // Continue through the biggest subtree. Balance the remaining
        // subtrees across the trunk, keeping each one wholly on its side.
        let mut trunk = Some(start);
        let mut x = 0.0;
        let mut previous = 0.0;
        let mut preferred = 0;
        let mut rows = [0; 2];
        let mut positions = vec![];
        while let Some(node) = trunk {
            let mut next = children.remove(node).unwrap();
            next.sort_by_key(|n| std::cmp::Reverse((width[n], depth[n])));
            trunk = next.first().copied();
            let mut sides = [vec![], vec![]];
            let mut used = [0; 2];
            for &child in next.iter().skip(1) {
                let side = if used[0] == used[1] {
                    preferred
                } else {
                    usize::from(used[1] < used[0])
                };
                used[side] += width[child];
                rows[side] = rows[side].max(depth[child]);
                sides[side].push(child);
            }
            if next.len() > 1 {
                preferred = 1 - preferred;
            }
            let half = (*used.iter().max().unwrap() as f64 * PITCH / 2.0).max(120.0);
            if node != start {
                x += previous + half;
            }
            previous = half;
            positions.push((node, [x, 0.0]));
            for (side, branches) in sides.into_iter().enumerate() {
                let dy = if side == 0 { ROW } else { -ROW };
                let mut stack = vec![(branches, x - used[side] as f64 * PITCH / 2.0, dy)];
                while let Some((group, mut left, y)) = stack.pop() {
                    for child in group {
                        let space = width[child] as f64 * PITCH;
                        positions.push((child, [left + space / 2.0, y]));
                        stack.push((children.remove(child).unwrap(), left, y + dy));
                        left += space;
                    }
                }
            }
        }
        if !at.is_empty() {
            baseline += (rows[1] + 2) as f64 * ROW;
        }
        for (node, [x, y]) in positions {
            at.insert(node.to_owned(), [x, baseline + y]);
        }
        baseline += rows[0] as f64 * ROW;
    }
    at
}

pub const SOLVED: &str = "Derived by pf-harness from the sections the sheet states";

#[cfg(test)]
mod tests {
    use super::arrange;

    fn section(a: &str, b: &str) -> (String, String) {
        (a.into(), b.into())
    }

    #[test]
    fn neighbouring_fans_have_disjoint_columns_and_use_both_sides() {
        let mut order = vec![
            section("P1", "B1"),
            section("B1", "B2"),
            section("B2", "B3"),
        ];
        for k in 0..6 {
            order.push(section("B2", &format!("L{k}")));
            order.push(section("B3", &format!("M{k}")));
        }
        let at = arrange(&order);
        assert_eq!(at["B2"][1], at["B3"][1]);
        for group in ["L", "M"] {
            let points: Vec<_> = (0..6).map(|k| at[&format!("{group}{k}")]).collect();
            assert!(points.iter().any(|p| p[1] < 0.0));
            assert!(points.iter().any(|p| p[1] > 0.0));
            for (i, p) in points.iter().enumerate() {
                assert!(!points[..i].contains(p));
            }
        }
        assert!((0..6).all(|k| (0..6).all(|j| at[&format!("L{k}")][0] < at[&format!("M{j}")][0])));
    }

    #[test]
    fn loops_and_disconnected_sections_keep_every_point() {
        let order = [
            section("A", "B"),
            section("B", "C"),
            section("C", "A"),
            section("D", "E"),
        ];
        let at = arrange(&order);
        assert_eq!(at.len(), 5);
        assert!(at["D"][1] > at["C"][1]);
        assert_eq!(at, arrange(&order));
    }
}
