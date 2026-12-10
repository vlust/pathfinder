//! Whether mated housings are a pair as products, and whether each wire is
//! one the port it lands on takes. The first reads the `mating` aspect,
//! the second each type's landing table; the pairs and the conductors are
//! derived elsewhere and passed in.

use std::collections::{BTreeMap, BTreeSet};

use pf_aspects::{
    aspect, landings, AspectError, Conductor, Face, Finding, Insulation, Landing, Mate, Mating,
    Outcome, Quantity, Size,
};
use pf_ir::{Design, InstanceKind};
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
/// which cavity meets which. Equal port counts prove nothing.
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
        // Why these two are a pair at all: a net on the faces of two
        // connectors is how a sheet says they plug together, and two
        // sockets that share a net behind a box are read that way too.
        let leaf = |path: &str| path.rsplit_once('/').map_or(path, |(_, n)| n).to_owned();
        let nets: Vec<String> = (mate.nets.iter())
            .map(|net| {
                (design.nets.iter())
                    .find(|n| n.id == *net)
                    .map_or(leaf(net), |n| n.name.clone())
            })
            .collect();
        let and = |names: &[String]| match names {
            [one] => one.clone(),
            [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
            [] => String::new(),
        };
        let pair: Vec<String> = mate.connectors.iter().map(|c| leaf(c)).collect();
        let why = format!(
            "{} are taken to mate with each other, as their faces share {}: a net on the faces of two \
             connectors is how a sheet says they plug together. If they do not, put each face on a \
             net of its own, the one it shares with what plugs into it, and join the two behind it, \
             on their back ports or through a part",
            and(&pair),
            match &nets[..] {
                [a, b, c, ..] if nets.len() > 3 =>
                    format!("{a}, {b}, {c} and {} more", nets.len() - 3),
                _ => and(&nets),
            },
        );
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
                "no mating interface is stated for {}, so whether these housings mate is unknown; {why}",
                unstated.join(" and ")),
            ));
            continue;
        }
        let [(a_path, Some(a)), (b_path, Some(b))] = sides[..] else {
            continue;
        };
        let (a_id, b_id) = (a.id().unwrap(), b.id().unwrap());
        let mut problems = vec![];
        // What two configured faces must share, said one by one, so the
        // finding names which failed: the arrangement, opposite contacts,
        // the keying.
        let mut said = false;
        if let (Some(x), Some(y)) = (&a.arrangement, &b.arrangement) {
            if x != y {
                problems.push(format!(
                    "the arrangements differ: {a_path} is {x} and {b_path} is {y}"
                ));
                said = true;
            }
        }
        if let (Some(x), Some(y)) = (a.gender, b.gender) {
            if x == y {
                let contacts = if x == pf_aspects::Gender::Male {
                    "pin"
                } else {
                    "socket"
                };
                problems.push(format!(
                    "the contacts are not opposite: {a_path} and {b_path} both have {contacts} contacts"
                ));
                said = true;
            }
        }
        if a.key != b.key && (a.key.is_some() || b.key.is_some()) {
            let key = |k: &Option<String>| k.clone().unwrap_or_else(|| "none".into());
            problems.push(format!(
                "the keying differs: {a_path} is keyed {} and {b_path} {}",
                key(&a.key),
                key(&b.key)
            ));
            said = true;
        }
        for (from, from_id, to_id) in [(a, &a_id, &b_id), (b, &b_id, &a_id)] {
            if !said && !from.mates_with.contains(to_id) {
                problems.push(format!(
                    "{from_id} does not state that it mates with {to_id}"
                ));
            }
        }
        // A cavity pair whose two ports carry two nets crosses them.
        let net_of = |port: &str| {
            (design.ports.iter())
                .find(|p| p.id == port)
                .map(|p| p.net.as_str())
        };
        let carried = |net: &str| design.ports.iter().filter(|p| p.net == net).count() > 1;
        for [x, y] in &mate.pairs {
            if let (Some(nx), Some(ny)) = (net_of(x), net_of(y)) {
                if nx != ny && carried(nx) && carried(ny) {
                    problems.push(format!(
                        "{x} meets {y}, and they are on two nets, {nx} and {ny}"
                    ));
                }
            }
        }
        // Correspondence is the whole point of the record: without it, two
        // compatible housings still say nothing about which port meets which.
        // A cavity that carries a net must meet one; one that carries none
        // may meet nothing, as the positions a 5-pin socket has beyond a
        // 3-pin plug's.
        let net_of = |port: &str| {
            (design.ports.iter())
                .find(|p| p.id == port)
                .map(|p| p.net.as_str())
        };
        let carried = |net: &str| design.ports.iter().filter(|p| p.net == net).count() > 1;
        let carries = |path: &str, face: &Face, cavity: &str| {
            (face.cavities.iter().position(|c| c == cavity))
                .and_then(|n| face.ports.get(n))
                .and_then(|pin| net_of(&format!("{path}:{pin}")))
                .is_some_and(carried)
        };
        for (own, own_face, other, other_face) in [(a, a_path, b, b_path), (b, b_path, a, a_path)] {
            let missing: Vec<&str> = (own.cavities.iter())
                .filter(|cavity| !own.correspondence.contains_key(*cavity))
                .filter(|cavity| carries(own_face, own, cavity))
                .map(String::as_str)
                .collect();
            if !missing.is_empty() {
                problems.push(format!(
                    "{own_face} states no opposite cavity for {}",
                    missing.join(", ")
                ));
            }
            for (cavity, opposite) in &own.correspondence {
                if !other.cavities.contains(opposite) && !carries(own_face, own, cavity) {
                    continue;
                }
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
            (Outcome::Fail, format!("{}; {why}", problems.join("; ")))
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

/// The ports of `path` a cavity's crimp contact joins its face port to: where the
/// wire in that cavity lands.
fn behind<'d>(design: &'d Design, path: &str, face: &Face, nth: usize) -> Vec<&'d str> {
    let port = format!("{path}:{}", face.ports[nth]);
    // What is behind a cavity is where a conductor enters, never another
    // mating face: a box's sockets share a supply inside, and a cordset's
    // two ends are each a face.
    let faces = (design.instances.iter())
        .find(|i| i.path == path)
        .and_then(|i| aspect::<Mating>(i, "mating").ok().flatten())
        .map(|m| m.faces)
        .unwrap_or_default();
    let on_face: BTreeSet<String> = (faces.iter().flat_map(|f| f.ports.iter()))
        .chain(face.ports.iter())
        .map(|pin| format!("{path}:{pin}"))
        .collect();
    let mut pins = vec![];
    for own in design
        .nets
        .iter()
        .filter(|n| n.owner == path && n.ports.contains(&port))
    {
        for back in own.ports.iter().filter(|p| !on_face.contains(*p)) {
            pins.extend(
                back.strip_prefix(path)
                    .and_then(|rest| rest.strip_prefix(':')),
            );
        }
    }
    pins
}

/// Whether each conductor fits the port its end lands on: one its landing
/// takes, and no more of them than it takes. Read from the ends of the
/// connections. A terminal block's clamping point and the crimp contact
/// behind a connector cavity are judged the same way: a conductor size range
/// or list, and an insulation diameter range, because a conductor can
/// satisfy one and not the other. A cavity whose crimp contact has no
/// landing stated is reported as such.
pub fn fit(design: &Design, conductors: &[Conductor]) -> Result<Vec<Finding>, AspectError> {
    let index = design.index();
    let tables = landings(design)?;
    let faces = stated(design)?;
    // The conductor ends landing on each port, read from the ends
    // themselves: a port end lands on its port, a flying lead on the ports
    // where its net is reached.
    let mut ends: BTreeMap<&str, Vec<&Conductor>> = BTreeMap::new();
    for conductor in conductors.iter().filter(|c| c.by == "conductor") {
        for end in conductor.ends() {
            for pin in &end.lands {
                let here = ends.entry(pin.as_str()).or_default();
                if !here.iter().any(|c| c.id == conductor.id) {
                    here.push(conductor);
                }
            }
        }
    }
    let mut findings = vec![];
    for instance in design
        .instances
        .iter()
        .filter(|i| i.kind == InstanceKind::Component)
    {
        let path = instance.path.as_str();
        let empty = BTreeMap::new();
        let table = (instance.ty.as_deref())
            .and_then(|ty| tables.get(ty))
            .unwrap_or(&empty);
        let mating = faces.get(path);
        if table.is_empty() && mating.is_none() {
            continue;
        }
        // Cavities first, in the housing's order, then any other landing.
        let mut order: Vec<(String, String, Option<&str>)> = vec![];
        let mut named = BTreeSet::new();
        for face in mating.map(|m| m.faces.as_slice()).unwrap_or_default() {
            for (nth, cavity) in face.cavities.iter().enumerate() {
                let backs = behind(design, path, face, nth);
                // A cavity whose landing states nothing, no contact and no
                // size, has no contact anybody specified.
                let landed = (backs.iter())
                    .find(|pin| {
                        table.get(**pin).is_some_and(|l| {
                            l.contact.is_some() || !l.forms.is_empty() || !l.gauge.is_empty()
                        })
                    })
                    .copied();
                if backs.is_empty() && landed.is_none() {
                    continue;
                }
                named.extend(backs.iter().map(|pin| pin.to_string()));
                order.push((cavity.clone(), format!("cavity {cavity}"), landed));
            }
        }
        for pin in table.keys().filter(|pin| !named.contains(*pin)) {
            let said = words_at(&index, &format!("{path}:{pin}"));
            order.push((
                pin.clone(),
                format!("{} {pin}", said.port),
                Some(pin.as_str()),
            ));
        }
        for (id, label, pin) in order {
            let id = format!("{path}:{id}");
            let Some(pin) = pin else {
                let at = vec![path.to_owned()];
                let cavity = label.trim_start_matches("cavity ");
                findings.push(Finding::new(
                    &index,
                    "fit",
                    &id,
                    Outcome::Insufficient,
                    at,
                    format!("no contact is stated for cavity {cavity}"),
                ));
                continue;
            };
            let landing = &table[pin];
            let port = format!("{path}:{pin}");
            let said = words_at(&index, &port);
            let built = said.built();
            let mut at = vec![path.to_owned(), port.clone()];
            let landed = ends.get(port.as_str()).cloned().unwrap_or_default();
            let capacity = landing.capacity();
            let (outcome, message) = match &landed[..] {
                [] => (
                    Outcome::NotApplicable,
                    format!("no {built} reaches {label}"),
                ),
                several if several.len() > capacity as usize => {
                    at.extend(several.iter().map(|c| c.id.clone()));
                    (
                        Outcome::Fail,
                        format!(
                            "{} {built}s land on {label}, which takes {capacity}",
                            several.len()
                        ),
                    )
                }
                several => {
                    at.extend(several.iter().map(|c| c.id.clone()));
                    let verdicts: Vec<_> = several
                        .iter()
                        .map(|wire| judge(&label, &said, landing, wire))
                        .collect();
                    let worst = [Outcome::Fail, Outcome::Insufficient]
                        .into_iter()
                        .find(|o| verdicts.iter().any(|(v, _)| v == o))
                        .unwrap_or(Outcome::Pass);
                    let said: Vec<String> = (verdicts.into_iter())
                        .filter(|(v, _)| *v == worst)
                        .map(|(_, message)| message)
                        .collect();
                    (worst, said.join("; "))
                }
            };
            findings.push(Finding::new(&index, "fit", &id, outcome, at, message));
        }
    }
    Ok(findings)
}

/// What the domain of a port calls its things.
fn words_at(index: &pf_ir::Index<'_>, port: &str) -> pf_aspects::Words {
    let found = index.design().ports.iter().find(|p| p.id == port);
    pf_aspects::words(found.map_or("", |p| p.domain.as_str()))
}

fn judge(
    label: &str,
    said: &pf_aspects::Words,
    landing: &Landing,
    wire: &Conductor,
) -> (Outcome, String) {
    let (port, built) = (said.port.as_str(), said.built());
    let gauge = quantity(wire.attributes.get("gauge"));
    let insulation = quantity(wire.attributes.get("insulation"));
    let mut unknown = vec![];
    let mut refused = vec![];
    let mut equivalent = false;
    match (&gauge, landing.gauge.as_slice()) {
        (_, []) => unknown.push(format!("the {port} states no accepted {built} sizes")),
        (None, _) => unknown.push(format!("the {built} states no size")),
        (Some(size), accepted) => {
            if accepted.iter().any(|a| a.accepts(size)) {
                // Accepted as stated, in the unit the manufacturer used.
            } else if accepted.iter().any(|a| a.accepts_equivalent(size)) {
                // Accepted by the standard AWG–mm2 equivalence, which the
                // pass says.
                equivalent = true;
            } else if accepted.iter().all(|a| a.unit() != size.unit)
                && pf_aspects::equivalent_area(size).is_none()
            {
                unknown.push(format!(
                    "the {built} is {} {} and the {port} is specified in {}",
                    size.value,
                    size.unit,
                    accepted[0].unit()
                ));
            } else {
                let listed: Vec<String> = accepted.iter().map(Size::to_string).collect();
                let mut listed = listed.join(", ");
                // A size in the other unit says what it is taken as.
                if accepted.iter().all(|a| a.unit() != size.unit) {
                    if let Some(area) =
                        pf_aspects::equivalent_area(size).filter(|_| size.unit == "AWG")
                    {
                        listed += &format!(
                            "; {} AWG is taken as {} mm2 by the AWG–mm2 equivalence of IEC 60947-1",
                            size.value,
                            (area * 1000.0).round() / 1000.0
                        );
                    }
                }
                refused.push(if accepted.iter().all(|a| matches!(a, Size::Size(_))) {
                    format!(
                        "{} {} is not among the accepted sizes ({listed})",
                        size.value, size.unit
                    )
                } else {
                    format!(
                        "{} {} is outside the accepted sizes ({listed})",
                        size.value, size.unit
                    )
                });
            }
        }
    }
    match (&insulation, &landing.insulation) {
        (_, None) => unknown.push(format!("the {port} states no insulation diameter range")),
        (_, Some(Insulation::Unlimited(_))) => {}
        (None, Some(_)) => unknown.push(format!("the {built} states no insulation diameter")),
        (Some(actual), Some(Insulation::Range([low, high]))) => {
            if actual.unit != low.unit || actual.unit != high.unit {
                unknown.push(format!(
                    "insulation is given in {} and the {port}'s range in {}",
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
        return (Outcome::Fail, format!("{label}: {}", refused.join("; ")));
    }
    if !unknown.is_empty() {
        return (
            Outcome::Insufficient,
            format!("{label}: {}", unknown.join("; ")),
        );
    }
    let by = if equivalent {
        ", its size by the AWG–mm2 equivalence of IEC 60947-1"
    } else {
        ""
    };
    (Outcome::Pass, format!(
        "{label}: the terminated {built} is within the {port}'s accepted size and insulation diameter{by}"))
}

/// Every cavity of a connector's face is stated: connected, its back on a
/// net with another port or a conductor landed on it, or spare, passed
/// `NotConnected()`. A cavity the sheet does neither is a finding, so a
/// pinout is never complete by omission.
pub fn pinout(design: &Design, conductors: &[Conductor]) -> Result<Vec<Finding>, AspectError> {
    let index = design.index();
    let faces = stated(design)?;
    let landed: BTreeSet<&str> = (conductors.iter())
        .flat_map(|c| {
            c.ends()
                .into_iter()
                .flat_map(|end| end.lands.iter().map(String::as_str))
        })
        .collect();
    let mut on_net: BTreeMap<&str, usize> = BTreeMap::new();
    for port in &design.ports {
        *on_net.entry(port.net.as_str()).or_default() += 1;
    }
    let net_of: BTreeMap<&str, &str> = (design.ports.iter())
        .map(|p| (p.id.as_str(), p.net.as_str()))
        .collect();
    let mut findings = vec![];
    for (path, mating) in &faces {
        let instance = index.instance(path);
        let spare: BTreeSet<String> = (instance.and_then(|i| i.aspects.get("pf.not_connected")))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|port| format!("{path}:{port}"))
            .collect();
        for face in &mating.faces {
            for (nth, cavity) in face.cavities.iter().enumerate() {
                let backs: Vec<String> = behind(design, path, face, nth)
                    .into_iter()
                    .map(|pin| format!("{path}:{pin}"))
                    .collect();
                if backs.is_empty() {
                    continue;
                }
                // A net passed into the face reaches it through the mate.
                let face_port = format!("{path}:{}", face.ports[nth]);
                let stated = std::iter::once(&face_port).chain(backs.iter()).any(|port| {
                    spare.contains(port)
                        || landed.contains(port.as_str())
                        || net_of.get(port.as_str()).is_some_and(|net| on_net[net] > 1)
                });
                if stated {
                    continue;
                }
                let name = path.rsplit_once('/').map_or(*path, |(_, n)| n);
                findings.push(Finding::new(
                    &index,
                    "pinout",
                    format_args!("{path}:{cavity}"),
                    Outcome::Fail,
                    vec![(*path).to_owned()],
                    format!(
                        "cavity {cavity} of {name} is neither connected nor spare: pass it a net, or NotConnected()"
                    ),
                ));
            }
        }
    }
    Ok(findings)
}
