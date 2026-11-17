//! The terminate pass: every statement a sheet makes about how ends are
//! finished, recorded on the ends it finishes, and how every end nobody
//! terminated is finished, chosen where it lands and recorded on it.
//!
//! The decision needs four things only the joint sees: what the port
//! takes (its landing table), what each conductor is (its stranding and
//! size), what parts there are (the policy's catalogue), and what the
//! project prefers (the policy's `ends`). A wire type and a terminal type
//! could not make it alone. A termination someone stated is never replaced;
//! one the pass made is marked derived and made again on every build.
use std::collections::{BTreeMap, BTreeSet};

use pf_aspects::{
    forget, landings, record, resolve, terminations, Conductor, Finding, Landing, Outcome, Size,
    Termination,
};
use pf_ir::{Design, Port};
use serde_json::Value;

use crate::{policies, Lock, Policy, WiringError};

/// Stranding as a landing's forms name it: a stranded conductor is finished
/// as a fine-stranded one is.
fn stranding(conductor: &Conductor) -> Option<&str> {
    match conductor
        .attributes
        .get("stranding")
        .and_then(Value::as_str)?
    {
        "stranded" => Some("fine"),
        other => Some(other),
    }
}

/// The form a group of ends takes here, and its part, or why there is none.
fn choose(
    landing: &Landing,
    group: &[&Conductor],
    policy: &Policy,
) -> Result<(String, Option<Value>), String> {
    let strands: Vec<&str> = group.iter().filter_map(|c| stranding(c)).collect();
    if strands.len() != group.len() {
        return Err(format!(
            "the {} states no stranding",
            pf_aspects::words(pf_aspects::Domain::Electrical.as_str()).built()
        ));
    }
    let solid = strands.iter().all(|s| *s == "solid");
    let gauge = group[0]
        .attributes
        .get("gauge")
        .cloned()
        .unwrap_or(Value::Null);
    let size: Option<pf_aspects::Quantity> = serde_json::from_value(gauge.clone()).ok();
    let takes = |form: &pf_aspects::Form| {
        let count = form.conductors.unwrap_or(1) as usize;
        count == group.len()
            && (form.stranding.as_deref()).is_none_or(|s| strands.iter().all(|t| *t == s))
            && (form.gauge.is_empty()
                || size
                    .as_ref()
                    .is_some_and(|q| form.gauge.iter().any(|g| g.accepts(q))))
    };
    let mut forms: Vec<&pf_aspects::Form> = landing.forms.iter().filter(|f| takes(f)).collect();
    if forms.is_empty() {
        return Err(format!(
            "the port states no way to land {} {} end{}",
            group.len(),
            strands[0],
            if group.len() == 1 { "" } else { "s" }
        ));
    }
    // The project's preference among what the port allows.
    let bare_first = match policy.ends.as_str() {
        "ferrule" => false,
        "bare-if-allowed" => true,
        _ => solid,
    };
    forms.sort_by_key(|f| (f.termination == "bare") != bare_first);
    let mut missing = vec![];
    for form in forms {
        if form.termination == "bare" {
            return Ok(("bare".into(), None));
        }
        let part = (policy.catalogue.iter()).find(|entry| {
            entry.form == form.termination && entry.gauge.as_ref().is_none_or(|g| *g == gauge)
        });
        match part {
            Some(entry) => return Ok((form.termination.clone(), Some(entry.part.clone()))),
            None => missing.push(form.termination.clone()),
        }
    }
    Err(format!(
        "the catalogue has no {} for {}",
        missing.join(" or "),
        size.map_or("this size".into(), |q| Size::Size(q).to_string())
    ))
}

/// Terminate every landing nobody terminated, in assemblies whose policy has
/// a catalogue, and report every end on a port with a landing table, or
/// in an assembly with a policy, that is still not finished.
pub fn terminate(
    design: &mut Design,
    conductors: &[Conductor],
) -> Result<Vec<Finding>, WiringError> {
    terminate_locked(design, conductors, &BTreeMap::new())
}

/// [`terminate`], held to the locks of the modules that have one: a locked
/// termination is kept as input and checked against what the rule would now
/// choose, never chosen again.
pub fn terminate_locked(
    design: &mut Design,
    conductors: &[Conductor],
    locks: &BTreeMap<String, (String, Lock)>,
) -> Result<Vec<Finding>, WiringError> {
    let policies = policies(design)?;
    let tables: BTreeMap<String, BTreeMap<String, Landing>> = (landings(design)?.into_iter())
        .map(|(ty, table)| (ty.to_owned(), table))
        .collect();
    // What sits on the ends is made again from the statements and the
    // policy on every build: what the sheet states first, as it stands.
    forget(design);
    let (stated, _) = resolve(design, conductors)?;
    record(design, &stated);
    let mut covered: BTreeSet<String> = stated.iter().flat_map(|t| t.ends.clone()).collect();
    let by_end: BTreeMap<String, (&Conductor, &pf_aspects::End)> = (conductors.iter())
        .flat_map(|c| c.ends().map(|end| (end.key(&c.id), (c, end))))
        .collect();
    // The ends landing on each port.
    let mut landing_here: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (key, (_, end)) in &by_end {
        for pin in &end.lands {
            landing_here.entry(pin).or_default().push(key);
        }
    }
    let lands_at = |end: &str, at: &str| {
        by_end
            .get(end)
            .is_some_and(|(_, e)| e.lands.iter().any(|p| p == at))
    };
    let index = design.index();
    let landing_of = |port: &Port| -> Option<&Landing> {
        let ty = index.instance(&port.instance)?.ty.as_deref()?;
        tables.get(ty)?.get(&port.name)
    };
    let mut made: Vec<Termination> = vec![];
    let mut why: BTreeMap<String, String> = BTreeMap::new();
    let mut drift: Vec<(String, String)> = vec![];
    // Locked terminations first: kept as input where their ends still meet
    // at their port, and held to what the rule would choose there now.
    for (module, (file, lock)) in locks {
        let absolute = |p: &str| format!("{module}/{p}");
        for locked in &lock.terminations {
            let at = absolute(&locked.at);
            let ends: Vec<String> = locked.ends.iter().map(|e| absolute(e)).collect();
            let port = design.ports.iter().find(|p| p.id == at);
            let here = |e: &String| lands_at(e, &at);
            let (Some(port), true) = (port, ends.iter().all(here)) else {
                drift.push((
                    module.clone(),
                    format!(
                        "{file} has a {} at {} for ends that no longer land there",
                        locked.form, locked.at
                    ),
                ));
                continue;
            };
            if ends.iter().any(|e| covered.contains(e)) {
                continue;
            }
            if let (Some(landing), Some(policy)) = (landing_of(port), policies.get(module)) {
                let wires: Vec<&Conductor> = ends.iter().map(|e| by_end[e].0).collect();
                if let Ok((form, part)) = choose(landing, &wires, policy) {
                    if form != locked.form || part.as_ref() != locked.parts.first() {
                        drift.push((
                            module.clone(),
                            format!(
                                "{} is locked as a {}; the rule now chooses a {form}{}",
                                locked.at,
                                locked.form,
                                part.and_then(|p| p.get("spec").cloned()).map_or(
                                    String::new(),
                                    |s| format!(" ({})", s.as_str().unwrap_or_default())
                                )
                            ),
                        ));
                    }
                }
            }
            covered.extend(ends.iter().cloned());
            made.push(Termination {
                module: module.clone(),
                form: locked.form.clone(),
                at: Some(at),
                ends,
                parts: locked.parts.clone(),
                origin: "input".into(),
                assembly: String::new(),
            });
        }
    }
    for port in &design.ports {
        let Some(landing) = landing_of(port) else {
            continue;
        };
        let here: Vec<&str> = (landing_here.get(port.id.as_str()).into_iter().flatten())
            .filter(|e| !covered.contains(**e))
            .copied()
            .collect();
        if here.is_empty() {
            continue;
        }
        // Made by whoever builds the conductors: the module that states them.
        let module = by_end[here[0]].0.owner.clone();
        let Some(policy) = policies.get(&module).filter(|p| !p.catalogue.is_empty()) else {
            continue;
        };
        // One end per separate conductor the port takes; more than that
        // share a part, when a form says they may.
        let groups: Vec<Vec<&str>> = if here.len() <= landing.conductors as usize {
            here.iter().map(|e| vec![*e]).collect()
        } else {
            vec![here.clone()]
        };
        for group in groups {
            let wires: Vec<&Conductor> = group.iter().map(|e| by_end[*e].0).collect();
            match choose(landing, &wires, policy) {
                Ok((form, part)) => made.push(Termination {
                    module: module.clone(),
                    form,
                    at: Some(port.id.clone()),
                    ends: group.iter().map(|e| (*e).to_owned()).collect(),
                    parts: part.into_iter().collect(),
                    origin: "derived".into(),
                    assembly: String::new(),
                }),
                Err(reason) => {
                    for end in group {
                        why.insert(end.to_owned(), reason.clone());
                    }
                }
            }
        }
    }
    drop(index);
    record(design, &made);

    // What is still not finished, and what is finished in a form its port
    // does not take.
    let all = terminations(design, conductors)?;
    let finished: BTreeSet<&String> = all.iter().flat_map(|t| t.ends.iter()).collect();
    let index = design.index();
    let landing_of = |port: &Port| -> Option<&Landing> {
        let ty = index.instance(&port.instance)?.ty.as_deref()?;
        tables.get(ty)?.get(&port.name)
    };
    let mut findings: Vec<Finding> = (drift.into_iter().enumerate())
        .map(|(n, (module, message))| {
            Finding::new(
                &index,
                "wiring-lock",
                format_args!("{module}#t{n}"),
                Outcome::Fail,
                vec![module.clone()],
                message,
            )
        })
        .collect();
    for (end, (conductor, at)) in &by_end {
        if finished.contains(end) {
            continue;
        }
        let landed = (at.lands.iter())
            .filter_map(|pin| design.ports.iter().find(|p| p.id == *pin))
            .find(|p| landing_of(p).is_some());
        let governed = policies.contains_key(&conductor.owner);
        let message = match (landed, why.get(end)) {
            (Some(at), Some(reason)) => {
                format!("{end} lands on {} and is not finished: {reason}", at.id)
            }
            (Some(at), None) => format!(
                "{end} lands on {} and nothing says how it is finished",
                at.id
            ),
            (None, _) if governed => {
                format!("{end} is wired by policy and nothing says how it is finished")
            }
            (None, _) => continue,
        };
        findings.push(Finding::new(
            &index,
            "termination",
            end,
            Outcome::Insufficient,
            vec![end.clone()],
            message,
        ));
    }
    for termination in &all {
        let Some(at) = &termination.at else { continue };
        let Some(port) = design.ports.iter().find(|p| p.id == *at) else {
            continue;
        };
        let Some(landing) = landing_of(port).filter(|l| !l.forms.is_empty()) else {
            continue;
        };
        let count = termination.ends.len().max(1);
        let allowed = landing.forms.iter().any(|f| {
            f.termination == termination.form && (f.conductors.unwrap_or(1) as usize) >= count
        }) || termination.form == "plug";
        if !allowed {
            findings.push(Finding::new(
                &index,
                "termination",
                format_args!("{at}#{}", termination.form),
                Outcome::Fail,
                termination
                    .ends
                    .iter()
                    .cloned()
                    .chain([at.clone()])
                    .collect(),
                format!(
                    "{at} takes no {} of {count} end{}",
                    termination.form,
                    if count == 1 { "" } else { "s" }
                ),
            ));
        }
    }
    Ok(findings)
}
