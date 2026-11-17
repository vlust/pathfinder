//! Terminations: how conductor ends are finished. A termination sits on an
//! end of a connection.
//!
//! A ferrule is crimped onto a conductor's end, but it is chosen by the
//! clamp it goes into. So a sheet states terminations where it sees the ends
//! and the port, in the module that sees them: `land` and `terminate` put a
//! statement in the module's `terminations` aspect. A build resolves each
//! statement to the ends it finishes and records it on each of them, in the
//! connection's own `terminations` aspect, by end; a wiring policy records
//! what it chooses there too. It is not connectivity, so a termination adds
//! no instance, port or net. A plug in an empty cavity finishes no end, and
//! stays a statement at its port.
//!
//! A statement names its ends three ways, all resolved here once the design
//! exists: `ends`, the ends themselves, `<connection id>#a`; `to`, the point
//! at each conductor's other end, for a conductor a policy derived and so has
//! no name in the sheet; `on`, every end of a conductor on these nets that
//! the stating module hands on beyond its own parts, a flying lead or an end
//! landing inside a child module. With none of them and an `at`, it covers
//! every end landing there.
use std::collections::BTreeMap;

use pf_ir::{within, Design};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{aspect, AspectError, Assembly, Conductor, End, Finding, Outcome};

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
    /// The port the parts go into, when the termination is made where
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

/// What sits on one end: how it is finished, by whom, and which other ends
/// share the parts, for a form that takes several.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnEnd {
    pub form: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Value>,
    /// The port the parts go into, when the termination is made where the
    /// end lands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// authored, derived, or input.
    pub origin: String,
    /// The module whose statement or policy it is.
    pub module: String,
    /// The other ends in the same parts, a twin ferrule's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<String>,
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
    /// assembly of its ends' conductors, or the port's for no ends.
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

/// Every conductor end of the design by its key, `<connection id>#a`.
pub(crate) fn conductor_ends(conductors: &[Conductor]) -> BTreeMap<String, (&Conductor, &End)> {
    let mut out = BTreeMap::new();
    for conductor in conductors {
        for end in conductor.ends() {
            out.insert(end.key(&conductor.id), (conductor, end));
        }
    }
    out
}

/// Whether `end` reaches past the parts of the module that states its
/// conductor: a flying lead, or an end landing inside a child module. What
/// `on` selects: the ends a module hands on beyond itself.
fn reaches_beyond(design: &Design, conductor: &Conductor, end: &End) -> bool {
    match &end.at {
        pf_ir::End::Io(_) => true,
        pf_ir::End::Port(pin) => {
            let instance = pin.rsplit_once(':').map_or(pin.as_str(), |(i, _)| i);
            design
                .instance(instance)
                .and_then(|i| i.parent.as_deref())
                .is_some_and(|parent| parent != conductor.owner)
        }
        pf_ir::End::Free => false,
    }
}

/// Whether an end is on `net`: the conductor builds it, or the end leaves
/// its module at an io field that names it. A conductor between two io
/// fields builds a net of its own, and each end is still on the net it
/// leaves to.
fn on_net(design: &Design, conductor: &Conductor, end: &End, net: &str) -> bool {
    conductor.a.net == net
        || match &end.at {
            pf_ir::End::Io(field) => (design.instance(&conductor.owner))
                .is_some_and(|owner| owner.io.get(field).is_some_and(|id| id == net)),
            _ => false,
        }
}

/// Resolve every stated termination to the ends it finishes, check what can
/// be checked without a landing table, and attribute each to the assembly
/// that builds it.
pub fn resolve(
    design: &Design,
    conductors: &[Conductor],
) -> Result<(Vec<Termination>, Vec<Finding>), AspectError> {
    let index = design.index();
    let ends = conductor_ends(conductors);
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
    let lands_at = |end: &End, at: &str| end.lands.iter().any(|p| p == at);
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
                    refuse(
                        &module.path,
                        n,
                        format!("{end} is not an end of a connection"),
                    );
                }
            }
            for point in &entry.to {
                // The conductor whose other end lands on that point, and
                // whose near end is where this termination is made.
                let near: Vec<String> = (ends.iter())
                    .filter(|(_, (c, end))| {
                        let other = if end.name == "a" { &c.b } else { &c.a };
                        lands_at(other, point)
                            && entry.at.as_deref().is_none_or(|at| lands_at(end, at))
                    })
                    .map(|(key, _)| key.clone())
                    .collect();
                match &near[..] {
                    [one] => found.push(one.clone()),
                    [] => refuse(
                        &module.path,
                        n,
                        format!("no connection runs from {point} to here"),
                    ),
                    _ => refuse(
                        &module.path,
                        n,
                        format!(
                            "{} connections run from {point} to here; name the ends instead",
                            near.len()
                        ),
                    ),
                }
            }
            for net in &entry.on {
                for (key, (conductor, end)) in &ends {
                    if on_net(design, conductor, end, net)
                        && within(&conductor.owner, &module.path)
                        && reaches_beyond(design, conductor, end)
                    {
                        found.push(key.clone());
                    }
                }
            }
            if entry.ends.is_empty() && entry.to.is_empty() && entry.on.is_empty() {
                if let Some(at) = entry.at.as_deref() {
                    found.extend(
                        (ends.iter())
                            .filter(|(_, (_, end))| lands_at(end, at))
                            .map(|(key, _)| key.clone()),
                    );
                }
            }
            found.sort();
            found.dedup();
            // A termination is stated where all its ends can be seen.
            if let Some(end) = found
                .iter()
                .find(|e| !within(&ends[e.as_str()].0.owner, &module.path))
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
                        let path = rest.iter().fold(ends[first].0.owner.clone(), |acc, e| {
                            common(&acc, &ends[e.as_str()].0.owner)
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

/// Record each termination on the ends it finishes, replacing what was
/// there.
pub fn record(design: &mut Design, terminations: &[Termination]) {
    for termination in terminations {
        for end in &termination.ends {
            let Some((connection, name)) = end.rsplit_once('#') else {
                continue;
            };
            let Some(found) = design.connections.iter_mut().find(|c| c.id == connection) else {
                continue;
            };
            let on = OnEnd {
                form: termination.form.clone(),
                parts: termination.parts.clone(),
                at: termination.at.clone(),
                origin: termination.origin.clone(),
                module: termination.module.clone(),
                with: (termination.ends.iter())
                    .filter(|e| *e != end)
                    .cloned()
                    .collect(),
            };
            let slot = found
                .aspects
                .entry("terminations".to_owned())
                .or_insert_with(|| Value::Object(Default::default()));
            if let Value::Object(map) = slot {
                map.insert(name.to_owned(), serde_json::to_value(on).expect("JSON"));
            }
        }
    }
}

/// Forget every termination recorded on an end: a build records them again
/// from the statements and the policy.
pub fn forget(design: &mut Design) {
    for connection in &mut design.connections {
        connection.aspects.remove("terminations");
    }
}

/// Every termination of the design: what sits on each end, one entry for a
/// part several ends share, and each plug a sheet put in an empty cavity,
/// each with the assembly that builds it.
pub fn terminations(
    design: &Design,
    conductors: &[Conductor],
) -> Result<Vec<Termination>, AspectError> {
    let ends = conductor_ends(conductors);
    let mut seen = std::collections::BTreeSet::new();
    let mut out = vec![];
    for connection in &design.connections {
        let Some(value) = connection.aspects.get("terminations") else {
            continue;
        };
        let by_end: BTreeMap<String, OnEnd> = serde_json::from_value(value.clone())
            .map_err(|e| AspectError::new("terminations", e.to_string()).on(&connection.id))?;
        for (name, on) in by_end {
            let mut keys: Vec<String> = on.with.clone();
            keys.push(format!("{}#{name}", connection.id));
            keys.sort();
            if !seen.insert((
                on.module.clone(),
                on.form.clone(),
                on.at.clone(),
                keys.clone(),
            )) {
                continue;
            }
            let path = (keys.iter())
                .filter_map(|k| ends.get(k.as_str()).map(|(c, _)| c.owner.clone()))
                .reduce(|acc, owner| common(&acc, &owner))
                .unwrap_or_else(|| connection.owner.clone());
            out.push(Termination {
                module: on.module,
                form: on.form,
                at: on.at,
                ends: keys,
                parts: on.parts,
                origin: on.origin,
                assembly: assembly_of(design, &path),
            });
        }
    }
    // A plug in an empty cavity: stated at a port, on no end.
    let (stated, _) = resolve(design, conductors)?;
    out.extend(stated.into_iter().filter(|t| t.ends.is_empty()));
    Ok(out)
}
