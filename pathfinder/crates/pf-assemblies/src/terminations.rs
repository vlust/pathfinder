//! Terminations: how conductor ends are finished, recorded at the joint.
//!
//! A ferrule is crimped onto a wire, but it is chosen by the clamp it goes
//! into, and two ends can share one. So a termination is neither the wire's
//! nor the terminal's: it is a set of parts applied to a set of conductor
//! ends, optionally at a contact, stated in a module that sees all of those
//! ends (design 14). It is not connectivity: a twin ferrule and double
//! clamping are the same netlist, so a termination is an aspect entry and
//! never an instance.
//!
//! An entry names its ends three ways, all resolved here once the design
//! exists: `ends`, the ports themselves; `to`, the point at each conductor's
//! other end, for a wire a policy derived and so has no name in the sheet;
//! `on`, every conductor end on these nets inside the stating module. With
//! none of them and an `at`, it covers every end landing there.
use std::collections::BTreeMap;

use pf_ir::{within, Design};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{aspect, AspectError, Assembly, Conductor, Finding, Outcome};

/// Forms that put one conductor end into one part: a selector naming several
/// ends makes one termination per end.
const SINGLE: [&str; 4] = ["bare", "ferrule", "crimp", "lug"];

/// One termination as stated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stated {
    /// How the ends are finished: bare, ferrule, twin-ferrule, crimp, lug,
    /// plug. A landing table's forms use the same words.
    pub form: String,
    /// The contact the parts go into, when the termination is made where
    /// it lands; none for an end finished before it is landed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ends: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub to: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<String>,
    /// The parts, each a small part record (`kind`, and what a buyer needs).
    /// A part used twice is listed twice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Value>,
    /// authored, derived, or input. Aspects carry no provenance of their own,
    /// so the entry does (T7).
    #[serde(default = "authored")]
    pub origin: String,
}

fn authored() -> String {
    "authored".into()
}

/// The `terminations` aspect: a module's list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Terminations(pub Vec<Stated>);

impl TryFrom<&Value> for Terminations {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        Vec::<Stated>::deserialize(value)
            .map(Self)
            .map_err(|e| AspectError::new("terminations", e.to_string()))
    }
}

/// A termination with its ends resolved and its assembly found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Termination {
    /// The module that stated it.
    pub module: String,
    pub form: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    pub ends: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Value>,
    pub origin: String,
    /// Who builds it, and whose bill its parts are on: the lowest common
    /// assembly of its ends' conductors, or the contact's for no ends.
    pub assembly: String,
}

/// The nearest assembly at or above `path`, or the root.
pub fn assembly_of(design: &Design, path: &str) -> String {
    let index = design.index();
    let mut at = Some(path);
    while let Some(here) = at {
        if let Some(instance) = index.instance(here) {
            if aspect::<Assembly>(instance, "assembly")
                .ok()
                .flatten()
                .is_some()
            {
                return here.to_owned();
            }
            at = instance.parent.as_deref();
        } else {
            at = here.rsplit_once('/').map(|(parent, _)| parent);
        }
    }
    design.root.clone()
}

/// The longest path both `a` and `b` lie within.
fn common(a: &str, b: &str) -> String {
    let mut out = vec![];
    for (x, y) in a.split('/').zip(b.split('/')) {
        if x != y {
            break;
        }
        out.push(x);
    }
    out.join("/")
}

/// Every conductor end port of the design: the conductor, and its pin.
fn conductor_ends(conductors: &[Conductor]) -> BTreeMap<String, &Conductor> {
    let mut out = BTreeMap::new();
    for conductor in conductors {
        for end in [&conductor.a, &conductor.b] {
            out.insert(format!("{}:{}", conductor.instance, end.name), conductor);
        }
    }
    out
}

/// Resolve every stated termination, check what can be checked without a
/// landing table, and attribute each to the assembly that builds it.
pub fn terminations(
    design: &Design,
    conductors: &[Conductor],
) -> Result<(Vec<Termination>, Vec<Finding>), AspectError> {
    let index = design.index();
    let net_of: BTreeMap<&str, &str> = (design.ports.iter())
        .map(|p| (p.id.as_str(), p.net.as_str()))
        .collect();
    let ends = conductor_ends(conductors);
    // The conductor ends on each net, and each end's other end.
    let mut on_net: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut other: BTreeMap<&str, String> = BTreeMap::new();
    for (end, conductor) in &ends {
        if let Some(net) = net_of.get(end.as_str()) {
            on_net.entry(net).or_default().push(end);
        }
        let (a, b) = (
            format!("{}:{}", conductor.instance, conductor.a.name),
            format!("{}:{}", conductor.instance, conductor.b.name),
        );
        other.insert(end, if *end == a { b } else { a });
    }
    let mut out = vec![];
    let mut findings = vec![];
    let mut refuse = |module: &str, n: usize, message: String| {
        findings.push(Finding::new(
            &index,
            "termination",
            format_args!("{module}#{n}"),
            Outcome::Fail,
            vec![module.to_owned()],
            message,
        ));
    };
    for module in &design.instances {
        let Some(stated) = aspect::<Terminations>(module, "terminations")? else {
            continue;
        };
        for (n, entry) in stated.0.iter().enumerate() {
            let mut found: Vec<String> = vec![];
            for end in &entry.ends {
                if ends.contains_key(end) {
                    found.push(end.clone());
                } else {
                    refuse(&module.path, n, format!("{end} is not a conductor end"));
                }
            }
            let at_net = entry.at.as_deref().and_then(|at| net_of.get(at)).copied();
            for point in &entry.to {
                let Some(net) = net_of.get(point.as_str()) else {
                    refuse(&module.path, n, format!("{point} is not a port"));
                    continue;
                };
                // The conductor whose other end is on that point, and whose
                // near end is where this termination is made.
                let near: Vec<&String> = (on_net.get(net).into_iter().flatten())
                    .map(|far| &other[far])
                    .filter(|near| at_net.is_none_or(|at| net_of.get(near.as_str()) == Some(&at)))
                    .collect();
                match near[..] {
                    [one] => found.push(one.clone()),
                    [] => refuse(
                        &module.path,
                        n,
                        format!("no conductor runs from {point} to here"),
                    ),
                    _ => refuse(
                        &module.path,
                        n,
                        format!(
                            "{} conductors run from {point} to here; name the ends instead",
                            near.len()
                        ),
                    ),
                }
            }
            for net in &entry.on {
                for end in on_net.get(net.as_str()).into_iter().flatten() {
                    if within(ends[*end].instance.as_str(), &module.path) {
                        found.push((*end).to_owned());
                    }
                }
            }
            if entry.ends.is_empty() && entry.to.is_empty() && entry.on.is_empty() {
                if let Some(net) = at_net {
                    found.extend(
                        on_net
                            .get(net)
                            .into_iter()
                            .flatten()
                            .map(|e| (*e).to_owned()),
                    );
                }
            }
            found.sort();
            found.dedup();
            // A termination is stated where all its ends can be seen.
            if let Some(end) = found
                .iter()
                .find(|e| !within(&ends[e.as_str()].instance, &module.path))
            {
                refuse(
                    &module.path,
                    n,
                    format!("{end} is not inside {}, which states it", module.path),
                );
                continue;
            }
            let groups: Vec<Vec<String>> = if SINGLE.contains(&entry.form.as_str()) {
                found.into_iter().map(|e| vec![e]).collect()
            } else {
                vec![found]
            };
            for ends_here in groups {
                let assembly = match ends_here.split_first() {
                    Some((first, rest)) => {
                        let path = rest.iter().fold(ends[first].instance.clone(), |acc, e| {
                            common(&acc, &ends[e.as_str()].instance)
                        });
                        assembly_of(design, &path)
                    }
                    None => entry.at.as_deref().map_or_else(
                        || assembly_of(design, &module.path),
                        |at| assembly_of(design, at.rsplit_once(':').map_or(at, |(i, _)| i)),
                    ),
                };
                out.push(Termination {
                    module: module.path.clone(),
                    form: entry.form.clone(),
                    at: entry.at.clone(),
                    ends: ends_here,
                    parts: entry.parts.clone(),
                    origin: entry.origin.clone(),
                    assembly,
                });
            }
        }
    }
    // One end, one termination.
    let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
    for termination in &out {
        for end in &termination.ends {
            if let Some(first) = seen.insert(end, &termination.module) {
                findings.push(Finding::new(
                    &index,
                    "termination",
                    format_args!("{end}"),
                    Outcome::Fail,
                    vec![end.clone()],
                    format!(
                        "{end} is finished twice, by {first} and by {}; an end is in one termination",
                        termination.module
                    ),
                ));
            }
        }
    }
    Ok((out, findings))
}
