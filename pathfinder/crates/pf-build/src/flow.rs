//! Placement hints: a file beside a sheet that states the flow of that
//! sheet's Schematic, `<sheet>.flow.json`. The drawing is derived; the file
//! only says what someone wants on purpose, as a layout file does for a
//! cabinet.
//!
//! The format, and nothing else:
//!
//! ```json
//! {
//!   "fluidic": {
//!     "direction": "right",
//!     "chains": [["GN2-SUPPLY", "HV-001", "PR-100"]],
//!     "rows": [["PT-101", "TT-101"]],
//!     "columns": [["FV-201", "ZS-201"]]
//!   }
//! }
//! ```
//!
//! - Hints are per domain, because each domain's Schematic is arranged on
//!   its own. A domain the file does not name is arranged with no hints.
//! - `direction` is the way the drawing flows: `right`, `left`, `down` or
//!   `up`. It is `right` where none is stated.
//! - A chain lists parts of the sheet in order: each stands before the next
//!   in the direction of flow.
//! - A row, and a column, is a group of parts that stand in one row, or in
//!   one column. Along the flow a group stands in the order it is written;
//!   across the flow its parts share one rank.
//!
//! A hint names a part by the name its sheet gave it. It is about order and
//! direction, never about coordinates. A name that is not on the sheet stops
//! the build with the file, the line and the name. A hint the arranger
//! cannot keep is a finding, `flow-hint`, that says which one: a part with no
//! port in the hint's domain, which that domain's sheet does not draw; a
//! part in two groups across the flow; chains whose orders contradict.
use std::collections::{BTreeMap, BTreeSet};

use pf_aspects::{Domain, Finding, Outcome};
use pf_ir::{within, Design, Instance};
use serde::{Deserialize, Serialize};

/// What a hint file is called, after the stem of its sheet.
pub const FILE_SUFFIX: &str = ".flow.json";

/// The check a hint the arranger cannot keep is reported under.
pub const CHECK: &str = "flow-hint";

/// The hints of one sheet, by domain.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(transparent)]
pub struct Flow(pub BTreeMap<String, Hints>);

/// The way a drawing flows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Right,
    Left,
    Down,
    Up,
}

/// The hints for one domain's Schematic of a sheet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Hints {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub direction: Option<Direction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chains: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<Vec<String>>,
}

impl Hints {
    fn horizontal(&self) -> bool {
        matches!(
            self.direction,
            None | Some(Direction::Right | Direction::Left)
        )
    }

    /// The groups that run along the flow, in order, and those across it.
    fn along_and_across(&self) -> (Vec<&Vec<String>>, Vec<&Vec<String>>) {
        let (along, across) = if self.horizontal() {
            (&self.rows, &self.columns)
        } else {
            (&self.columns, &self.rows)
        };
        (
            self.chains.iter().chain(along).collect(),
            across.iter().collect(),
        )
    }

    fn names(&self) -> impl Iterator<Item = &String> {
        (self.chains.iter().chain(&self.rows).chain(&self.columns)).flatten()
    }
}

/// The line of `text` a name is first written on, from 1.
fn line_of(text: &str, name: &str) -> usize {
    let quoted = format!("\"{name}\"");
    text.find(&quoted)
        .map_or(1, |at| text[..at].matches('\n').count() + 1)
}

/// Read a hint file for the sheet `sheet`, whose parts are `children`: the
/// names the module's sheet gave its children. A malformed file, a domain
/// with no name, or a name not on the sheet is an error that says the line.
pub fn read(
    file: &str,
    text: &str,
    sheet: &str,
    children: &BTreeSet<&str>,
) -> Result<Flow, String> {
    let flow: Flow = serde_json::from_str(text).map_err(|e| format!("{file}:{}: {e}", e.line()))?;
    for (domain, hints) in &flow.0 {
        Domain::try_from(domain.as_str())
            .map_err(|e| format!("{file}:{}: {}", line_of(text, domain), e.message))?;
        for name in hints.names() {
            if !children.contains(name.as_str()) {
                return Err(format!(
                    "{file}:{}: {name} is not on {sheet}; a hint names a part of the sheet beside it",
                    line_of(text, name)
                ));
            }
        }
    }
    Ok(flow)
}

/// The domains an instance has a port in, or an io net of.
fn domains(design: &Design, instance: &Instance) -> BTreeSet<String> {
    let mut found: BTreeSet<String> = (design.ports.iter())
        .filter(|p| within(&p.instance, &instance.path))
        .map(|p| p.domain.clone())
        .collect();
    let nets: BTreeSet<&str> = instance.io.values().map(String::as_str).collect();
    found.extend(
        (design.nets.iter())
            .filter(|n| nets.contains(n.id.as_str()))
            .map(|n| n.domain.clone()),
    );
    found
}

/// What the arranger cannot keep of the hints each sheet's file states, for
/// every module drawn from that sheet.
pub fn findings(design: &Design, flows: &BTreeMap<String, Flow>) -> Vec<Finding> {
    let index = design.index();
    let mut found = vec![];
    for module in (design.instances.iter()).filter(|i| i.kind == pf_ir::InstanceKind::Module) {
        let Some(flow) = module.ty.as_ref().and_then(|ty| flows.get(ty)) else {
            continue;
        };
        let file = format!(
            "{}{FILE_SUFFIX}",
            module
                .ty
                .as_deref()
                .unwrap_or_default()
                .trim_end_matches(".star")
        );
        let child = |name: &str| {
            (design.instances.iter())
                .find(|i| i.parent.as_deref() == Some(module.path.as_str()) && i.name() == name)
        };
        for (domain, hints) in &flow.0 {
            let mut say = |what: String, subjects: Vec<String>, n: usize| {
                found.push(Finding::new(
                    &index,
                    CHECK,
                    format_args!("{}#{domain}.{n}", module.path),
                    Outcome::Insufficient,
                    subjects,
                    format!("{file}: {what}"),
                ));
            };
            let mut n = 0;
            let mut seen = BTreeSet::new();
            for name in hints.names() {
                let Some(part) = child(name) else { continue };
                if seen.insert(name) && !domains(design, part).contains(domain) {
                    n += 1;
                    say(
                        format!("{name} has no {domain} port, so the {domain} Schematic does not draw it and cannot place it"),
                        vec![part.path.clone()],
                        n,
                    );
                }
            }
            let (along, across) = hints.along_and_across();
            let mut grouped: BTreeMap<&str, usize> = BTreeMap::new();
            for group in &across {
                for name in group.iter() {
                    *grouped.entry(name).or_default() += 1;
                }
            }
            for (name, count) in grouped.into_iter().filter(|(_, c)| *c > 1) {
                n += 1;
                say(
                    format!("{name} is in {count} groups across the flow, and it can stand in one"),
                    child(name)
                        .map(|c| vec![c.path.clone()])
                        .unwrap_or_default(),
                    n,
                );
            }
            // Orders that contradict: a part that has to stand before itself.
            let mut after: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
            for chain in &along {
                for pair in chain.windows(2) {
                    after.entry(&pair[0]).or_default().insert(&pair[1]);
                }
            }
            for start in after.keys().copied().collect::<Vec<_>>() {
                let mut stack: Vec<&str> = after[start].iter().copied().collect();
                let mut visited = BTreeSet::new();
                let mut cycle = false;
                while let Some(at) = stack.pop() {
                    if at == start {
                        cycle = true;
                        break;
                    }
                    if visited.insert(at) {
                        stack.extend(after.get(at).into_iter().flatten().copied());
                    }
                }
                if cycle {
                    n += 1;
                    say(
                        format!("the chains put {start} both before and after itself, so their orders contradict"),
                        child(start).map(|c| vec![c.path.clone()]).unwrap_or_default(),
                        n,
                    );
                }
            }
        }
    }
    found
}
