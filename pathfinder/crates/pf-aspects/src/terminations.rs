//! Terminations: how conductor ends are finished. A termination sits on an
//! end of a connection.
//!
//! A ferrule is crimped onto a conductor's end, but it is chosen by the
//! clamp it goes into. So a sheet says it where the end is passed into the
//! port: the evaluator records it on that end, in the connection's own
//! `terminations` aspect, by end, as authored; a wiring policy records what
//! it chooses there too, as derived. It is not connectivity, so a
//! termination adds no instance, port or net.
//!
//! In a cabinet the conductors are derived, so a sheet that wants a port's
//! ends finished one way applies the termination to the net it passes into
//! that port: a statement in the module's `terminations` aspect, at the port,
//! that every conductor end the policy derives there ends so. A build
//! resolves each statement to those ends and records it on them.
use std::collections::{BTreeMap, BTreeSet};

use pf_ir::Design;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{aspect, AspectError, Assembly, Conductor, End, Finding, Outcome};

/// One termination a sheet states on a net it passes into a port: what
/// every conductor end derived to that port ends in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "StatedTermination")]
#[serde(deny_unknown_fields)]
pub struct Stated {
    /// How the ends are finished: bare, ferrule, twin-ferrule, crimp, lug.
    /// A landing table's forms use the same words.
    pub form: String,
    /// The port the parts go into.
    pub at: String,
    /// How many ends one of it takes, when not one: two for a twin ferrule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub conductors: Option<usize>,
    /// The parts, each a small part record (`kind`, and what a buyer needs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Value>,
    /// authored, derived, or input. Aspects carry no provenance of their own,
    /// so the entry does (T7).
    #[serde(default = "authored")]
    // An aspect is read as it was written, and it may leave this out.
    #[ts(optional, as = "Option<_>")]
    pub origin: String,
}

fn authored() -> String {
    "authored".into()
}

/// The `terminations` aspect: a module's list.
#[derive(Debug, Clone, Default, PartialEq, ts_rs::TS)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct OnEnd {
    pub form: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Value>,
    /// The port the parts go into, when the end was passed into a port.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub at: Option<String>,
    /// authored, derived, or input.
    pub origin: String,
    /// The module whose sheet or policy it is.
    pub module: String,
    /// The other ends in the same parts, a twin ferrule's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<String>,
    /// Brought by the component at `at`: a connector's own contact, billed
    /// with the connector rather than with the conductor.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub brought: bool,
}

/// A termination with its ends resolved and its assembly found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Termination {
    /// The module that stated it.
    pub module: String,
    pub form: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub at: Option<String>,
    pub ends: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Value>,
    pub origin: String,
    /// Who builds it, and whose bill its parts are on: the lowest common
    /// assembly of its ends' conductors, or the component's for a contact
    /// it brings.
    pub assembly: String,
    /// Brought by the component at `at`, a connector's own contact.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub brought: bool,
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
/// Who puts a termination on: the one owner of all its ends; ends of
/// several meet only at the port, so the instance that holds the port, and
/// so its assembly: a harness lead and a cabinet wire in one twin ferrule
/// are the cabinet's. Without a port, the owners' common module.
fn builder<'a>(owners: impl Iterator<Item = &'a str>, at: Option<&str>, fallback: &str) -> String {
    let owners: Vec<&str> = owners.collect::<BTreeSet<_>>().into_iter().collect();
    match (&owners[..], at) {
        ([], _) => fallback.to_owned(),
        ([one], _) => (*one).to_owned(),
        (_, Some(at)) => at
            .split_once(':')
            .map_or(at, |(instance, _)| instance)
            .to_owned(),
        (several, None) => (several.iter())
            .map(|o| (*o).to_owned())
            .reduce(|acc, owner| common(&acc, &owner))
            .unwrap_or_else(|| fallback.to_owned()),
    }
}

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

/// The ends a sheet finished where it passed them, by key: authored, and
/// not recorded from a statement on a net, which a build records again.
fn authored_ends(design: &Design) -> std::collections::BTreeSet<String> {
    let stated = |module: &str, at: Option<&str>, form: &str| {
        (design.instance(module))
            .and_then(|m| aspect::<Terminations>(m, "terminations").ok().flatten())
            .is_some_and(|t| {
                t.0.iter()
                    .any(|s| Some(s.at.as_str()) == at && s.form == form)
            })
    };
    let mut out = std::collections::BTreeSet::new();
    for connection in &design.connections {
        let Some(Value::Object(by_end)) = connection.aspects.get("terminations") else {
            continue;
        };
        for (end, on) in by_end {
            let text = |key: &str| on.get(key).and_then(Value::as_str);
            if text("origin") == Some("authored")
                && !stated(
                    text("module").unwrap_or_default(),
                    text("at"),
                    text("form").unwrap_or_default(),
                )
            {
                out.insert(format!("{}#{end}", connection.id));
            }
        }
    }
    out
}

/// Resolve every termination a sheet stated on a net it passed into a port
/// to the ends that land there, and attribute each to the assembly that
/// builds it. An end the sheet finished where it passed it is not covered
/// again. A form that takes several ends needs exactly that many, or the
/// count is a finding.
pub fn resolve(
    design: &Design,
    conductors: &[Conductor],
) -> Result<(Vec<Termination>, Vec<Finding>), AspectError> {
    let index = design.index();
    let ends = conductor_ends(conductors);
    let finished = authored_ends(design);
    let mut out = vec![];
    let mut findings = vec![];
    for module in &design.instances {
        let Some(stated) = aspect::<Terminations>(module, "terminations")? else {
            continue;
        };
        for entry in &stated.0 {
            let here: Vec<String> = (ends.iter())
                .filter(|(key, (_, end))| {
                    end.lands.contains(&entry.at) && !finished.contains(key.as_str())
                })
                .map(|(key, _)| key.clone())
                .collect();
            // Every end that lands on the port is covered, a lead from
            // outside the module too: the port is the module's, so what
            // arrives at it is in its hand.
            let takes = entry.conductors.unwrap_or(1);
            let groups: Vec<Vec<String>> = if takes == 1 {
                here.into_iter().map(|e| vec![e]).collect()
            } else if here.len() == takes {
                vec![here]
            } else {
                findings.push(Finding::new(
                    &index,
                    "termination",
                    format_args!("{}#{}", entry.at, entry.form),
                    Outcome::Fail,
                    vec![entry.at.clone()],
                    format!(
                        "{} is to take one {} of {takes} ends, and {} arrive{}",
                        entry.at,
                        entry.form,
                        if here.is_empty() {
                            "none".into()
                        } else {
                            here.len().to_string()
                        },
                        if here.len() == 1 { "s" } else { "" }
                    ),
                ));
                continue;
            };
            for ends_here in groups {
                let path = builder(
                    ends_here.iter().map(|e| ends[e.as_str()].0.owner.as_str()),
                    Some(&entry.at),
                    &module.path,
                );
                out.push(Termination {
                    module: module.path.clone(),
                    form: entry.form.clone(),
                    at: Some(entry.at.clone()),
                    ends: ends_here,
                    parts: entry.parts.clone(),
                    origin: entry.origin.clone(),
                    assembly: assembly_of(design, &path),
                    brought: false,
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
                brought: termination.brought,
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

/// Forget every termination recorded on an end that a sheet did not state
/// where it passed the end: a build records them again from the statements
/// on nets and the policy.
pub fn forget(design: &mut Design) {
    for connection in &mut design.connections {
        let empty = match connection.aspects.get_mut("terminations") {
            Some(Value::Object(by_end)) => {
                by_end.retain(|_, on| on.get("origin").and_then(Value::as_str) == Some("authored"));
                by_end.is_empty()
            }
            Some(_) => true,
            None => false,
        };
        if empty {
            connection.aspects.remove("terminations");
        }
    }
}

/// Every termination of the design: what sits on each end, one entry for a
/// part several ends share, each with the assembly that builds it.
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
            // A contact the component brings is on the bill of the assembly
            // the component is in; anything else, of the one that builds the
            // conductors.
            let component = (on.at.as_deref())
                .filter(|_| on.brought)
                .and_then(|at| design.ports.iter().find(|p| p.id == at))
                .map(|p| p.instance.clone());
            let path = component.unwrap_or_else(|| {
                builder(
                    (keys.iter())
                        .filter_map(|k| ends.get(k.as_str()).map(|(c, _)| c.owner.as_str())),
                    on.at.as_deref(),
                    &connection.owner,
                )
            });
            out.push(Termination {
                module: on.module,
                form: on.form,
                at: on.at,
                ends: keys,
                parts: on.parts,
                origin: on.origin,
                assembly: assembly_of(design, &path),
                brought: on.brought,
            });
        }
    }
    Ok(out)
}
