//! Whether mated housings are a pair as products, and whether the wire in
//! each contact is one that contact accepts. Both read the `mating` aspect;
//! the pairs and the conductors are derived elsewhere and passed in.

use std::collections::{BTreeMap, BTreeSet};

use pf_assemblies::{
    aspect, AspectError, Conductor, ContactSpec, Face, Finding, Mate, Mating, Outcome, Quantity,
};
use pf_ir::{Design, Index, InstanceKind};
use serde_json::Value;

fn quantity(value: Option<&Value>) -> Option<Quantity> {
    serde_json::from_value(value?.clone()).ok()
}

/// The face of `path` whose ports are exactly `ports`.
fn face<'a>(faces: &'a BTreeMap<&str, Mating>, path: &str, ports: &[String]) -> Option<&'a Face> {
    let pins: BTreeSet<&str> = ports
        .iter()
        .filter_map(|p| p.rsplit_once(':').map(|(_, pin)| pin))
        .collect();
    faces.get(path)?.faces.iter().find(|face| {
        face.ports
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            == pins
    })
}

fn stated(design: &Design) -> Result<BTreeMap<&str, Mating>, AspectError> {
    let mut faces = BTreeMap::new();
    for instance in &design.instances {
        if let Some(mating) = aspect::<Mating>(instance, "mating")? {
            faces.insert(instance.path.as_str(), mating);
        }
    }
    Ok(faces)
}

/// Two mated housings have to be stated compatible, and have to agree about
/// which cavity meets which. Equal contact counts prove nothing.
pub fn mating(design: &Design, mates: &[Mate]) -> Result<Vec<Finding>, AspectError> {
    let index = design.index();
    let faces = stated(design)?;
    let mut findings = vec![];
    for mate in mates {
        let sides: Vec<(&str, Option<&Face>)> = (mate.connectors.iter().zip(&mate.faces))
            .map(|(path, ports)| {
                (
                    path.as_str(),
                    face(&faces, path, ports).filter(|f| f.id().is_some()),
                )
            })
            .collect();
        let at: Vec<String> = mate.connectors.clone();
        let id = mate.id.strip_prefix("mate:").unwrap_or(&mate.id);
        let unstated: Vec<&str> = (sides.iter())
            .filter(|(_, f)| f.is_none())
            .map(|(path, _)| *path)
            .collect();
        if !unstated.is_empty() {
            findings.push(Finding::new(
                &index,
                "mating-interface",
                id,
                Outcome::Insufficient,
                at,
                format!(
                "no mating interface is stated for {}, so whether these housings mate is unknown",
                unstated.join(" and ")),
            ));
            continue;
        }
        let [(a_path, Some(a)), (b_path, Some(b))] = sides[..] else {
            continue;
        };
        let (a_id, b_id) = (a.id().unwrap(), b.id().unwrap());
        let mut problems = vec![];
        for (from, from_id, to_id) in [(a, &a_id, &b_id), (b, &b_id, &a_id)] {
            if !from.mates_with.contains(to_id) {
                problems.push(format!(
                    "{from_id} does not state that it mates with {to_id}"
                ));
            }
        }
        // Correspondence is the whole point of the record: without it, two
        // compatible housings still say nothing about which pin meets which.
        for (own, own_face, other, other_face) in [(a, a_path, b, b_path), (b, b_path, a, a_path)] {
            let missing: Vec<&str> = (own.cavities.iter())
                .filter(|cavity| !own.correspondence.contains_key(*cavity))
                .map(String::as_str)
                .collect();
            if !missing.is_empty() {
                problems.push(format!(
                    "{own_face} states no opposite cavity for {}",
                    missing.join(", ")
                ));
            }
            for (cavity, opposite) in &own.correspondence {
                if !other.cavities.contains(opposite) {
                    problems.push(format!(
                        "{own_face} cavity {cavity} names cavity {opposite}, which {other_face} does not have"));
                } else if other.correspondence.get(opposite) != Some(cavity) {
                    problems.push(format!(
                        "{own_face} pairs {cavity} with {opposite}, but {other_face} does not pair {opposite} back"));
                }
            }
        }
        let (outcome, message) = if problems.is_empty() {
            (
                Outcome::Pass,
                format!(
                    "{a_id} and {b_id} are stated to mate, with all {} cavities paired both ways",
                    a.cavities.len()
                ),
            )
        } else {
            (Outcome::Fail, problems.join("; "))
        };
        findings.push(Finding::new(
            &index,
            "mating-interface",
            id,
            outcome,
            at,
            message,
        ));
    }
    Ok(findings)
}

/// The conductors crimped into each cavity of a component: those with an
/// end on a net the cavity's contact joins its face port to. That is the
/// contact's own net, so which wire is in which cavity is never stated.
fn crimped<'c>(
    index: &Index<'_>,
    path: &str,
    face: &Face,
    cavity: usize,
    ends: &BTreeMap<&str, Vec<&'c Conductor>>,
) -> Vec<&'c Conductor> {
    let design = index.design();
    let port = format!("{path}:{}", face.ports[cavity]);
    let on_face: BTreeSet<String> = face
        .ports
        .iter()
        .map(|pin| format!("{path}:{pin}"))
        .collect();
    let mut found: Vec<&Conductor> = vec![];
    for own in design
        .nets
        .iter()
        .filter(|n| n.owner == path && n.ports.contains(&port))
    {
        for back in own.ports.iter().filter(|p| !on_face.contains(*p)) {
            let Some(net) = design
                .ports
                .iter()
                .find(|p| p.id == *back)
                .map(|p| p.net.as_str())
            else {
                continue;
            };
            for conductor in ends.get(net).into_iter().flatten() {
                if !found.iter().any(|c| c.instance == conductor.instance) {
                    found.push(conductor);
                }
            }
        }
    }
    found
}

/// The wire crimped into a contact has to be a wire that contact accepts.
/// Gauge alone does not settle it: a contact states a conductor size range
/// and an insulation diameter range, and a wire can satisfy one and not the
/// other.
pub fn contacts(design: &Design, conductors: &[Conductor]) -> Result<Vec<Finding>, AspectError> {
    let index = design.index();
    // Outermost conductors only: the wire inside a wire with ferrules is
    // read through the one around it.
    let mut ends: BTreeMap<&str, Vec<&Conductor>> = BTreeMap::new();
    for conductor in conductors.iter().filter(|c| c.inside.is_none()) {
        for end in [&conductor.a, &conductor.b] {
            ends.entry(end.net.as_str()).or_default().push(conductor);
        }
    }
    let mut findings = vec![];
    for (path, mating) in stated(design)? {
        if !index.is(path, InstanceKind::Component) {
            continue;
        }
        for face in &mating.faces {
            for (nth, cavity) in face.cavities.iter().enumerate() {
                let id = format!("{path}:{cavity}");
                let mut at = vec![path.to_owned(), format!("{path}:{}", face.ports[nth])];
                let Some(contact) = face.contacts.get(cavity) else {
                    findings.push(Finding::new(
                        &index,
                        "contact-wire",
                        &id,
                        Outcome::Insufficient,
                        at,
                        format!("no contact is stated for cavity {cavity}"),
                    ));
                    continue;
                };
                let (outcome, message) = match crimped(&index, path, face, nth, &ends)[..] {
                    [] => (
                        Outcome::NotApplicable,
                        format!("no conductor reaches cavity {cavity}"),
                    ),
                    [one] => {
                        at.push(one.instance.clone());
                        judge(cavity, contact, one)
                    }
                    ref several => (
                        Outcome::Insufficient,
                        format!(
                            "{} conductors are terminated in cavity {cavity}; a contact takes one",
                            several.len()
                        ),
                    ),
                };
                findings.push(Finding::new(
                    &index,
                    "contact-wire",
                    &id,
                    outcome,
                    at,
                    message,
                ));
            }
        }
    }
    Ok(findings)
}

fn judge(cavity: &str, contact: &ContactSpec, wire: &Conductor) -> (Outcome, String) {
    let gauge = quantity(wire.attributes.get("gauge"));
    let insulation = quantity(wire.attributes.get("insulation"));
    let mut unknown = vec![];
    let mut refused = vec![];
    match (&gauge, contact.accepts.as_slice()) {
        (_, []) => unknown.push("the contact states no accepted conductor sizes".to_owned()),
        (None, _) => unknown.push("the conductor states no size".to_owned()),
        (Some(size), accepted) => {
            if accepted
                .iter()
                .any(|a| a.unit == size.unit && a.value == size.value)
            {
                // Accepted verbatim, in the unit the manufacturer used.
            } else if accepted.iter().all(|a| a.unit != size.unit) {
                // Equal areas in two unit systems are not evidence that a
                // commercial size is approved; say so rather than convert.
                unknown.push(format!(
                    "the conductor is {} {} and the contact is specified in {}",
                    size.value, size.unit, accepted[0].unit
                ));
            } else {
                let listed: Vec<String> = accepted
                    .iter()
                    .map(|a| format!("{} {}", a.value, a.unit))
                    .collect();
                refused.push(format!(
                    "{} {} is not among the accepted sizes ({})",
                    size.value,
                    size.unit,
                    listed.join(", ")
                ));
            }
        }
    }
    match (&insulation, &contact.insulation) {
        (_, None) => unknown.push("the contact states no insulation diameter range".to_owned()),
        (None, Some(_)) => unknown.push("the conductor states no insulation diameter".to_owned()),
        (Some(actual), Some([low, high])) => {
            if actual.unit != low.unit || actual.unit != high.unit {
                unknown.push(format!(
                    "insulation is given in {} and the contact's range in {}",
                    actual.unit, low.unit
                ));
            } else if actual.value < low.value || actual.value > high.value {
                refused.push(format!(
                    "{} {} insulation is outside the accepted {}–{} {}",
                    actual.value, actual.unit, low.value, high.value, low.unit
                ));
            }
        }
    }
    if !refused.is_empty() {
        return (
            Outcome::Fail,
            format!("cavity {cavity}: {}", refused.join("; ")),
        );
    }
    if !unknown.is_empty() {
        return (
            Outcome::Insufficient,
            format!("cavity {cavity}: {}", unknown.join("; ")),
        );
    }
    (Outcome::Pass, format!(
        "cavity {cavity}: the terminated conductor is within the contact's accepted size and insulation diameter"))
}
