//! The terminate pass: how every conductor end nobody terminated is finished,
//! chosen where it lands (design 14).
//!
//! The decision needs four things only the joint sees: what the contact
//! takes (its landing table), what each conductor is (its stranding and
//! size), what parts there are (the policy's catalogue), and what the
//! project prefers (the policy's `ends`). A wire type and a terminal type
//! could not make it alone. A termination someone stated is never replaced;
//! one the pass made is marked derived and made again on every build.
use std::collections::{BTreeMap, BTreeSet};

use pf_assemblies::{landings, terminations, Conductor, Finding, Landing, Outcome, Size};
use pf_ir::{Design, Port};
use serde_json::{json, Value};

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
        return Err("the conductor states no stranding".into());
    }
    let solid = strands.iter().all(|s| *s == "solid");
    let gauge = group[0]
        .attributes
        .get("gauge")
        .cloned()
        .unwrap_or(Value::Null);
    let size: Option<pf_assemblies::Quantity> = serde_json::from_value(gauge.clone()).ok();
    let takes = |form: &pf_assemblies::Form| {
        let count = form.conductors.unwrap_or(1) as usize;
        count == group.len()
            && (form.stranding.as_deref()).is_none_or(|s| strands.iter().all(|t| *t == s))
            && (form.gauge.is_empty()
                || size
                    .as_ref()
                    .is_some_and(|q| form.gauge.iter().any(|g| g.accepts(q))))
    };
    let mut forms: Vec<&pf_assemblies::Form> = landing.forms.iter().filter(|f| takes(f)).collect();
    if forms.is_empty() {
        return Err(format!(
            "the contact states no way to land {} {} end{}",
            group.len(),
            strands[0],
            if group.len() == 1 { "" } else { "s" }
        ));
    }
    // The project's preference among what the contact allows.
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
/// a catalogue, and report every end on a contact with a landing table, or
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
    let (stated, _) = terminations(design, conductors)?;
    let mut covered: BTreeSet<String> = stated.iter().flat_map(|t| t.ends.clone()).collect();
    let by_end: BTreeMap<String, &Conductor> = (conductors.iter())
        .flat_map(|c| [&c.a, &c.b].map(|end| (format!("{}:{}", c.instance, end.name), c)))
        .collect();
    let net_of: BTreeMap<String, String> = (design.ports.iter())
        .map(|p| (p.id.clone(), p.net.clone()))
        .collect();
    let mut on_net: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for end in by_end.keys() {
        if let Some(net) = net_of.get(end) {
            on_net.entry(net).or_default().push(end);
        }
    }
    let owners: BTreeMap<String, String> = (design.nets.iter())
        .map(|n| (n.id.clone(), n.owner.clone()))
        .collect();
    let owner = |net: &str| owners.get(net).cloned();
    let index = design.index();
    let landing_of = |port: &Port| -> Option<&Landing> {
        let ty = index.instance(&port.instance)?.ty.as_deref()?;
        tables.get(ty)?.get(&port.name)
    };
    let mut made: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut why: BTreeMap<String, String> = BTreeMap::new();
    let mut drift: Vec<(String, String)> = vec![];
    // Locked terminations first: kept as input where their ends still meet
    // at their contact, and held to what the rule would choose there now.
    for (module, (file, lock)) in locks {
        let absolute = |p: &str| format!("{module}/{p}");
        for locked in &lock.terminations {
            let at = absolute(&locked.at);
            let ends: Vec<String> = locked.ends.iter().map(|e| absolute(e)).collect();
            let port = design.ports.iter().find(|p| p.id == at);
            let here = |e: &String| by_end.contains_key(e) && net_of.get(e) == port.map(|p| &p.net);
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
                let wires: Vec<&Conductor> = ends.iter().map(|e| by_end[e]).collect();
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
            made.entry(module.clone()).or_default().push(json!({
                "form": locked.form, "at": at, "ends": ends, "parts": locked.parts, "origin": "input"}));
        }
    }
    for port in &design.ports {
        let Some(landing) = landing_of(port) else {
            continue;
        };
        let here: Vec<&str> = (on_net.get(port.net.as_str()).into_iter().flatten())
            .filter(|e| !covered.contains(**e))
            .copied()
            .collect();
        if here.is_empty() {
            continue;
        }
        let Some(module) = owner(&port.net) else {
            continue;
        };
        let Some(policy) = policies.get(&module).filter(|p| !p.catalogue.is_empty()) else {
            continue;
        };
        // One end per separate conductor the contact takes; more than that
        // share a part, when a form says they may.
        let groups: Vec<Vec<&str>> = if here.len() <= landing.conductors as usize {
            here.iter().map(|e| vec![*e]).collect()
        } else {
            vec![here.clone()]
        };
        for group in groups {
            let wires: Vec<&Conductor> = group.iter().map(|e| by_end[*e]).collect();
            match choose(landing, &wires, policy) {
                Ok((form, part)) => {
                    let mut entry =
                        json!({"form": form, "at": port.id, "ends": group, "origin": "derived"});
                    if let Some(part) = part {
                        entry["parts"] = json!([part]);
                    }
                    made.entry(module.clone()).or_default().push(entry);
                }
                Err(reason) => {
                    for end in group {
                        why.insert(end.to_owned(), reason.clone());
                    }
                }
            }
        }
    }
    drop(index);
    for (module, entries) in made {
        let instance = design
            .instances
            .iter_mut()
            .find(|i| i.path == module)
            .unwrap();
        let list = instance
            .aspects
            .entry("terminations".to_owned())
            .or_insert_with(|| json!([]));
        if let Value::Array(items) = list {
            items.extend(entries);
        }
    }

    // What is still not finished, and what is finished in a form its contact
    // does not take.
    let (all, _) = terminations(design, conductors)?;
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
    for (end, conductor) in &by_end {
        if finished.contains(end) {
            continue;
        }
        let Some(net) = net_of.get(end) else { continue };
        let landed = (design.ports.iter()).find(|p| p.net == *net && landing_of(p).is_some());
        let governed = owner(net).is_some_and(|m| policies.contains_key(&m));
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
        let _ = conductor;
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
