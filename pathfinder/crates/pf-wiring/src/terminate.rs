//! The terminate pass: every statement a sheet makes about how ends are
//! finished, recorded on the ends it finishes, and how every end nobody
//! terminated is finished by the component it lands on.
//!
//! What goes on an end is the business of the port it lands on, and the
//! pass reads nothing else: the port's landing, and the conductor's
//! stranding and size. A port whose landing states a contact puts that
//! contact on every end, billed with the connector. A port whose landing
//! states forms puts on the first form that takes the conductor, with the
//! first of its termination types that fits its size; the order is the
//! library's. A port with a landing and no form leaves the end to the sheet.
//! No assembly says how an end is finished. A termination someone stated is
//! never replaced; one the pass made is marked derived and made again on
//! every build.
use std::collections::{BTreeMap, BTreeSet};

use pf_aspects::{
    forget, landings, record, resolve, terminations, Conductor, Finding, Landing, Outcome, Size,
    Termination,
};
use pf_ir::{Design, Port};
use serde_json::Value;

use crate::{policies, Lock, WiringError};

/// Stranding as the conductor states it, `solid`, `stranded` or `fine`, and
/// as a landing's forms name it: a form for one takes that one only, since a
/// datasheet gives each its own sizes and its own ferrules.
fn stranding(conductor: &Conductor) -> Option<&str> {
    conductor
        .attributes
        .get("stranding")
        .and_then(Value::as_str)
}

/// A form in words, as a finding names it: `ferrule, fine, 0.25–2.5 mm2`.
fn described(form: &pf_aspects::Form) -> String {
    let mut words = vec![form.termination.clone()];
    if let Some(n) = form.conductors.filter(|n| *n > 1) {
        words[0] = format!("{n} ends in one {}", form.termination);
    }
    words.extend(form.stranding.clone());
    words.extend(form.gauge.iter().map(ToString::to_string));
    words.join(", ")
}

/// What a group of ends gets here: the first form of the port that takes
/// them, by stranding, size and number of ends, with the first of its
/// termination types that fits their size, and its parts; or why none does.
fn choose(landing: &Landing, group: &[&Conductor]) -> Result<(String, Vec<Value>), String> {
    // A conductor's stranding matters to a form that names one; a ring lug
    // takes whatever its size fits.
    let strands: Vec<Option<&str>> = group.iter().map(|c| stranding(c)).collect();
    let gauge = group[0]
        .attributes
        .get("gauge")
        .cloned()
        .unwrap_or(Value::Null);
    let size: Option<pf_aspects::Quantity> = serde_json::from_value(gauge).ok();
    // A group's ends are of one stranding when they all state the same.
    let strand = strands[0].filter(|s| strands.iter().all(|t| *t == Some(s)));
    let taking: Vec<&pf_aspects::Form> = (landing.forms.iter())
        .filter(|f| f.takes(group.len(), strand, size.as_ref()))
        .collect();
    for form in &taking {
        if let Some(offer) = form.offer(size.as_ref()) {
            return Ok((form.termination.clone(), offer.parts.clone()));
        }
    }
    let size = size.map_or("no stated size".into(), |q| Size::Size(q).to_string());
    let what = match strands[0] {
        Some(strand) => format!(
            "{} {strand} end{} of {size}",
            group.len(),
            if group.len() == 1 { "" } else { "s" }
        ),
        None => format!(
            "{} end{} of {size} whose stranding is not stated",
            group.len(),
            if group.len() == 1 { "" } else { "s" }
        ),
    };
    if taking.is_empty() {
        let forms: Vec<String> = landing.forms.iter().map(described).collect();
        return Err(format!(
            "the port takes {}, and none of it is for {what}",
            forms.join("; ")
        ));
    }
    let mut words: Vec<&str> = taking.iter().map(|f| f.termination.as_str()).collect();
    words.dedup();
    // The sizes its termination types are for, beside the conductor's.
    let mut sizes: Vec<String> = (taking.iter())
        .flat_map(|f| {
            f.terminations
                .iter()
                .flat_map(|o| o.gauge.iter().map(ToString::to_string))
        })
        .collect();
    sizes.dedup();
    Err(match &words[..] {
        [one] => format!(
            "the port takes {what} in a {one}, and names no {one} for {size}: its {one}s are for {}",
            sizes.join(", ")
        ),
        several => format!(
            "the port takes {what} in a {}, and names none for {size}: they are for {}",
            several.join(" or "),
            sizes.join(", ")
        ),
    })
}

/// Finish every end nobody terminated by the landing of the port it lands
/// on, and report every end on a port with a landing, or in an assembly
/// with a wiring policy, that is still not finished.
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
    // What the sheets finished, as the conductor's end or at a port alone:
    // never chosen again.
    let mut covered: BTreeSet<String> = (terminations(design, conductors)?.into_iter())
        .flat_map(|t| t.ends)
        .collect();
    // A cord's ends are its plugs, made on it when it is bought: nothing
    // here finishes them.
    let by_end: BTreeMap<String, (&Conductor, &pf_aspects::End)> = (conductors.iter())
        .filter(|c| c.by != pf_aspects::CORD)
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
            if let Some(landing) = landing_of(port).filter(|l| l.contact.is_none()) {
                let wires: Vec<&Conductor> = ends.iter().map(|e| by_end[e].0).collect();
                if let Ok((form, parts)) = choose(landing, &wires) {
                    if form != locked.form || parts != locked.parts {
                        drift.push((
                            module.clone(),
                            format!(
                                "{} is locked as a {}; the rule now chooses a {form}{}",
                                locked.at,
                                locked.form,
                                (parts.first())
                                    .and_then(|p| p.get("mpn").or_else(|| p.get("spec")).cloned())
                                    .map_or(String::new(), |s| format!(
                                        " ({})",
                                        s.as_str().unwrap_or_default()
                                    ))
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
                brought: false,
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
        // A connector's own contact goes on every end that lands in its
        // cavity, and is on the connector's bill.
        if let Some(contact) = &landing.contact {
            for end in here {
                made.push(Termination {
                    module: by_end[end].0.owner.clone(),
                    form: contact.termination.clone(),
                    at: Some(port.id.clone()),
                    ends: vec![end.to_owned()],
                    parts: contact.parts.clone(),
                    origin: "derived".into(),
                    assembly: String::new(),
                    brought: true,
                });
            }
            continue;
        }
        // A landing with no form leaves the end to the sheet: nothing here
        // knows how it ends.
        if landing.forms.is_empty() {
            continue;
        }
        // Made by whoever builds the conductors: the module that states them.
        let module = by_end[here[0]].0.owner.clone();
        // One end per separate conductor the port takes; more than that
        // share a part, when a form says they may.
        let groups: Vec<Vec<&str>> = if here.len() <= landing.conductors as usize {
            here.iter().map(|e| vec![*e]).collect()
        } else {
            vec![here.clone()]
        };
        for group in groups {
            let wires: Vec<&Conductor> = group.iter().map(|e| by_end[*e].0).collect();
            match choose(landing, &wires) {
                Ok((form, parts)) => made.push(Termination {
                    module: module.clone(),
                    form,
                    at: Some(port.id.clone()),
                    ends: group.iter().map(|e| (*e).to_owned()).collect(),
                    parts,
                    origin: "derived".into(),
                    assembly: String::new(),
                    brought: false,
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
        // An end that lands on nothing is not this sheet's to finish: a
        // lead the assembly exposes is finished where the sheet above lands
        // it, one left free on purpose, NotConnected(...), by nobody, and
        // one free by mistake is said free by the `open` check, once.
        if at.lands.is_empty() {
            continue;
        }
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
    // A net that a conductor must build, since two parts on it each take
    // one, and on which no conductor lands: nothing builds it. Such nets
    // come together, a whole sheet before its layout sheet is written, so
    // they are said once for the module that owns them, with what is
    // missing to build them; the finding's subjects are every port that
    // waits. In a cabinet the wiring policy has derived its conductors by
    // now. Where one does land, the net is built there, and which other
    // port a bridge or a part's own metal reaches is not in the design, so
    // nothing more is said.
    let built: BTreeSet<&str> = (design.ports.iter())
        .filter(|p| landing_here.contains_key(p.id.as_str()))
        .map(|p| p.net.as_str())
        .collect();
    let takes: Vec<&Port> = (design.ports.iter())
        .filter(|p| landing_of(p).is_some() && !built.contains(p.net.as_str()))
        .collect();
    // Ports the design already joins without a conductor, such as the
    // feet of PE blocks on a rail at a stated potential, are one group: a
    // net whose waiting ports are all in one group is built.
    let group_of: BTreeMap<String, String> = (pf_aspects::groups(design)?.into_iter())
        .flat_map(|g| g.ports.into_iter().map(move |p| (p, g.id.clone())))
        .collect();
    let joined =
        |a: &Port, b: &Port| (group_of.get(&a.id)).is_some_and(|g| group_of.get(&b.id) == Some(g));
    let mut unbuilt: BTreeMap<&str, BTreeMap<&str, Vec<&Port>>> = BTreeMap::new();
    for port in &takes {
        let elsewhere = (takes.iter())
            .any(|p| p.net == port.net && p.instance != port.instance && !joined(p, port));
        let Some(net) = design.nets.iter().find(|n| n.id == port.net) else {
            continue;
        };
        if elsewhere {
            (unbuilt.entry(net.owner.as_str()).or_default())
                .entry(net.name.as_str())
                .or_default()
                .push(port);
        }
    }
    let words = pf_aspects::words(pf_aspects::Domain::Electrical.as_str());
    let built = words.built();
    let leaf = |path: &str| path.rsplit_once('/').map_or(path, |(_, n)| n).to_owned();
    for (owner, nets) in &unbuilt {
        let name = leaf(owner);
        // The assembly the module is built in: itself or the nearest
        // module around it that states one.
        let mut at = Some(*owner);
        let mut assembly = None;
        while let Some(here) = at {
            let kind = (index.instance(here))
                .and_then(|i| i.aspects.get("assembly"))
                .and_then(|a| a.get("kind"))
                .and_then(Value::as_str);
            if let Some(kind) = kind {
                assembly = Some((here, kind));
                break;
            }
            at = index.instance(here).and_then(|i| i.parent.as_deref());
        }
        // A module with no layout sheet of its own, outside any assembly
        // but a system: the sheet it lacks is what builds them.
        let sheet = index.instance(owner).and_then(|i| i.ty.as_deref());
        let without = sheet
            .filter(|sheet| sheet.ends_with(".star"))
            .filter(|sheet| (design.types.get(*sheet)).is_none_or(|t| t.get("layout").is_none()))
            .filter(|_| assembly.is_none_or(|(path, kind)| kind == "system" && path != *owner));
        let missing = match assembly {
            _ if policies.contains_key(*owner) => {
                format!("the wiring policy derives no {built} there")
            }
            _ if without.is_some() => {
                let sheet = without.unwrap_or_default();
                let file = sheet.rsplit_once('/').map_or(sheet, |(_, f)| f);
                let stem = file.strip_suffix(".star").unwrap_or(file);
                format!(
                    "{name} has no layout sheet: {stem}.layout.star beside {file} states the {built}s that \
                     build them, the Panel that places its parts and the kind call, Cabinet(...), whose \
                     wiring policy derives the rest"
                )
            }
            None => format!(
                "{name} is in no assembly: a layout sheet beside its sheet states the {built}s \
                 that build them, or makes it one, Cabinet(...), whose wiring policy derives them"
            ),
            Some((path, "system")) => format!(
                "{}'s layout sheet states no cable or {built} that lands on them",
                leaf(path)
            ),
            Some((path, _)) => format!(
                "{}'s layout sheet states no {built} on them, and has no wiring policy to derive one",
                leaf(path)
            ),
        };
        let ports: Vec<String> = nets.values().flatten().map(|p| p.id.clone()).collect();
        let names: Vec<&str> = nets.keys().copied().collect();
        let which = match &names[..] {
            [one] => format!("net {one}"),
            several if several.len() <= 4 => {
                let (last, rest) = several.split_last().expect("several nets");
                format!("nets {} and {last}", rest.join(", "))
            }
            several => format!(
                "{} nets, {} and {} more,",
                several.len(),
                several[..3].join(", "),
                several.len() - 3
            ),
        };
        findings.push(Finding::new(
            &index,
            "termination",
            format_args!("{owner}#unbuilt"),
            Outcome::Insufficient,
            ports.clone(),
            format!(
                "nothing builds {which} of {name}: {} ports take a {built} there, and none lands; {missing}",
                ports.len(),
            ),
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
                    "{at} takes no {} of {count} end{}: it takes {}{}",
                    termination.form,
                    if count == 1 { "" } else { "s" },
                    (landing.forms.iter())
                        .map(described)
                        .collect::<Vec<_>>()
                        .join("; or "),
                    if count > 1 {
                        format!(
                            ". {count} conductors there need {count} points: a block with more clamps \
                             on its net, or one joined to it by a jumper"
                        )
                    } else {
                        String::new()
                    }
                ),
            ));
        }
    }
    Ok(findings)
}
