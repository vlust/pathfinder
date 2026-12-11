//! Whether a design is earthed as its sheets say, unasked:
//!
//! - `bond`: each `Bond` is made through a part that opens between the two
//!   nets, so an insulation test can lift it, and a circuit is bonded to
//!   earth at one point (a PELV circuit; an earthed secondary).
//! - `rail`: a rail that a part's foot joins to a net states that net as its
//!   potential, every foot on a rail at a potential is on that net, and a
//!   rail at a potential has a foot on it that bonds it.
//! - `exposed`: every exposed conductive part's earth point, a pin whose
//!   type says what it `earths`, reaches protective earth: a node of class
//!   `pe`. One finding per assembly lists every one that does not.
use std::collections::{BTreeMap, HashMap};

use pf_aspects::{classes, feet, feet_on, Finding, Outcome, PROTECTIVE_EARTH};
use pf_ir::{Design, Index, InstanceKind, Node};
use serde_json::Value;

/// Names in a sentence: `X1`, `X1 and X2`, `X1, X2 and X3`.
fn and(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, n)| n)
}

/// What a node is called in a finding: the name of the net on it a sheet
/// most likely named, one a module owns with a class, else with the most
/// ports.
fn node_name(design: &Design, index: &Index<'_>, node: &Node) -> String {
    let parts =
        |owner: &str| index.instance(owner).map(|i| i.kind) == Some(InstanceKind::Component);
    (node.nets.iter())
        .filter_map(|id| design.nets.iter().find(|n| n.id == *id))
        .filter(|net| !parts(&net.owner))
        .max_by_key(|net| {
            let ports = design.ports.iter().filter(|p| p.net == net.id).count();
            (
                net.class.is_some(),
                ports,
                std::cmp::Reverse(net.name.clone()),
            )
        })
        .map_or_else(|| node.id.clone(), |net| net.name.clone())
}

/// The nearest assembly an instance is in, or the root.
fn assembly<'i>(index: &'i Index<'_>, path: &'i str) -> &'i str {
    let mut at = index.instance(path).and_then(|i| i.parent.as_deref());
    let mut last = path;
    while let Some(here) = at {
        if index
            .instance(here)
            .is_some_and(|i| i.aspects.contains_key("assembly"))
        {
            return here;
        }
        last = here;
        at = index.instance(here).and_then(|i| i.parent.as_deref());
    }
    last
}

/// What an assembly is called: the name its kind call gives it, else the
/// last part of its path.
fn assembly_name<'i>(index: &'i Index<'_>, path: &'i str) -> &'i str {
    (index.instance(path))
        .and_then(|i| i.aspects.get("assembly")?.get("name")?.as_str())
        .unwrap_or_else(|| name(path))
}

/// Every earthing finding of a design, from its nodes.
pub fn earthing(design: &Design, nodes: &[Node]) -> Result<Vec<Finding>, pf_aspects::AspectError> {
    let index = design.index();
    let node_of: HashMap<&str, &Node> = (nodes.iter())
        .flat_map(|node| {
            (node.nets.iter().chain(node.ports.iter())).map(move |id| (id.as_str(), node))
        })
        .collect();
    let (carried, _) = classes(design, nodes);
    let mut findings = bonds(design, &index, &node_of)?;
    findings.extend(rails(design, &index, &node_of));
    findings.extend(exposed(design, &index, &node_of, &carried));
    Ok(findings)
}

/// Each bond opens, and each circuit is bonded once.
fn bonds(
    design: &Design,
    index: &Index<'_>,
    node_of: &HashMap<&str, &Node>,
) -> Result<Vec<Finding>, pf_aspects::AspectError> {
    let stated = pf_aspects::bonds(design)?;
    let mut findings = vec![];
    // The bonds of each circuit's node, to say where one is bonded twice.
    let mut at: BTreeMap<&str, (&Node, Vec<&pf_aspects::StatedBond>)> = BTreeMap::new();
    for one in &stated {
        let bond = &one.bond;
        let (Some(circuit), Some(earth)) = (
            node_of.get(bond.circuit.as_str()),
            node_of.get(bond.earth.as_str()),
        ) else {
            continue;
        };
        at.entry(circuit.id.as_str())
            .or_insert((circuit, vec![]))
            .1
            .push(one);
        let (circuit_name, earth_name) = (
            node_name(design, index, circuit),
            node_name(design, index, earth),
        );
        let via = name(&bond.via);
        let subjects = vec![bond.via.clone(), bond.circuit.clone(), bond.earth.clone()];
        let id = format!("{}#{}", one.module, one.nth);
        let opens = (index.instance(&bond.via))
            .and_then(|i| design.types.get(i.ty.as_deref()?))
            .and_then(|record| record.get("opens")?.as_array().cloned())
            .unwrap_or_default();
        let on = |marking: &Value, node: &Node| {
            marking
                .as_str()
                .is_some_and(|m| node.ports.contains(&format!("{}:{m}", bond.via)))
        };
        let opening = opens
            .iter()
            .any(|pair| match pair.as_array().map(Vec::as_slice) {
                Some([a, b]) => {
                    (on(a, circuit) && on(b, earth)) || (on(a, earth) && on(b, circuit))
                }
                _ => false,
            });
        let (outcome, message) = if circuit.id == earth.id {
            (
                Outcome::Fail,
                format!(
                    "{circuit_name} and {earth_name} are one node, so the bond at {via} cannot be \
                     lifted: something joins them for good, and a bond is made only through a part \
                     that opens between them"
                ),
            )
        } else if !opening {
            (
                Outcome::Fail,
                format!(
                    "{circuit_name} is bonded to {earth_name} at {via}, which does not open between \
                     them: a bond is made through a part an insulation test can open, a disconnect \
                     terminal block"
                ),
            )
        } else {
            (
                Outcome::Pass,
                format!(
                    "{circuit_name} is bonded to {earth_name} at {via}, which opens between them for \
                     an insulation test"
                ),
            )
        };
        findings.push(Finding::new(index, "bond", id, outcome, subjects, message));
    }
    for (node, (circuit, list)) in at {
        if list.len() < 2 {
            continue;
        }
        let places: Vec<String> = list.iter().map(|b| name(&b.bond.via).to_owned()).collect();
        let mut subjects: Vec<String> = list.iter().map(|b| b.bond.via.clone()).collect();
        subjects.push(list[0].bond.circuit.clone());
        findings.push(Finding::new(
            index,
            "bond",
            format_args!("{node}#once"),
            Outcome::Fail,
            subjects,
            format!(
                "{} is bonded to earth at {}: a circuit is bonded at one point, so that no current \
                 flows in the protective conductor between two",
                node_name(design, index, circuit),
                and(&places)
            ),
        ));
    }
    Ok(findings)
}

/// Each rail's potential against the feet on it.
fn rails(design: &Design, index: &Index<'_>, node_of: &HashMap<&str, &Node>) -> Vec<Finding> {
    let feet = feet(design);
    let mut findings = vec![];
    for rail in pf_aspects::rails(design) {
        let on = feet_on(&feet, &rail);
        let rail_name = rail.named();
        let id = format!("{}#rail{}", rail.module, rail.nth);
        // What each foot's own part joins it to: its node, where that node
        // holds more than the foot itself.
        let joined: Vec<(&str, &Node)> = (on.iter())
            .filter_map(|(part, foot)| {
                let node = node_of.get(foot.as_str())?;
                (node.ports.len() > 1).then_some((*part, *node))
            })
            .collect();
        match rail.potential.as_deref() {
            None => {
                if joined.is_empty() {
                    continue;
                }
                let mut by_node: BTreeMap<String, Vec<String>> = BTreeMap::new();
                for (part, node) in &joined {
                    by_node
                        .entry(node_name(design, index, node))
                        .or_default()
                        .push(name(part).to_owned());
                }
                let said: Vec<String> = (by_node.iter())
                    .map(|(net, parts)| {
                        format!(
                            "{} {} it to {net}",
                            and(parts),
                            if parts.len() == 1 { "joins" } else { "join" }
                        )
                    })
                    .collect();
                let net = by_node.keys().next().cloned().unwrap_or_default();
                findings.push(Finding::new(
                    index,
                    "rail",
                    id,
                    Outcome::Fail,
                    joined.iter().map(|(p, _)| (*p).to_owned()).collect(),
                    format!(
                        "{rail_name} states no potential, and the feet of the parts on it join it: {}. \
                         State the net it is at, `Rail(..., potential = pe)`, where `pe` is the net {net}",
                        said.join("; "),
                    ),
                ));
            }
            Some(potential) => {
                let Some(at) = node_of.get(potential) else {
                    continue;
                };
                let at_name = node_name(design, index, at);
                let elsewhere: Vec<String> = (on.iter())
                    .filter(|(_, foot)| node_of.get(foot.as_str()).is_some_and(|n| n.id != at.id))
                    .filter(|(_, foot)| {
                        node_of
                            .get(foot.as_str())
                            .is_some_and(|n| n.ports.len() > 1)
                    })
                    .map(|(part, foot)| {
                        format!(
                            "{} is on {}",
                            name(part),
                            node_name(design, index, node_of[foot.as_str()])
                        )
                    })
                    .collect();
                let bonding: Vec<String> = (joined.iter())
                    .filter(|(_, node)| node.id == at.id)
                    .map(|(part, _)| name(part).to_owned())
                    .collect();
                let mut subjects: Vec<String> = on.iter().map(|(p, _)| (*p).to_owned()).collect();
                subjects.push(potential.to_owned());
                let (outcome, message) = if !elsewhere.is_empty() {
                    (
                        Outcome::Fail,
                        format!(
                            "{rail_name} is at {at_name}, and the feet on it join it to another net: {}. \
                             Move the part to a rail at its own net, or put it on {at_name}",
                            elsewhere.join("; ")
                        ),
                    )
                } else if bonding.is_empty() {
                    (
                        Outcome::Fail,
                        format!(
                            "{rail_name} is at {at_name}, and nothing on it bonds it: stand a part with \
                             a foot on it, a PE block on {at_name}, which a conductor reaches"
                        ),
                    )
                } else {
                    (
                        Outcome::Pass,
                        match &bonding[..] {
                            [one] => format!("{rail_name} is at {at_name}: {one}'s foot joins it"),
                            _ => format!(
                                "{rail_name} is at {at_name}: the feet of {} join it",
                                and(&bonding)
                            ),
                        },
                    )
                };
                findings.push(Finding::new(index, "rail", id, outcome, subjects, message));
            }
        }
    }
    findings
}

/// Every exposed conductive part reaches protective earth.
fn exposed(
    design: &Design,
    index: &Index<'_>,
    node_of: &HashMap<&str, &Node>,
    carried: &BTreeMap<String, String>,
) -> Vec<Finding> {
    let points = pf_aspects::earth_points(design);
    let earthed = |port: &str| {
        node_of
            .get(port)
            .and_then(|node| carried.get(&node.id))
            .is_some_and(|class| class == PROTECTIVE_EARTH)
    };
    let any_earth = carried.values().any(|c| c == PROTECTIVE_EARTH);
    let mut by_assembly: BTreeMap<&str, Vec<&(String, String)>> = BTreeMap::new();
    for point in &points {
        let part = point.0.split_once(':').map_or(point.0.as_str(), |(p, _)| p);
        by_assembly
            .entry(assembly(index, part))
            .or_default()
            .push(point);
    }
    let said = |(port, earths): &(String, String)| {
        let (part, marking) = port.split_once(':').unwrap_or((port, ""));
        format!("{}'s {earths} ({marking})", name(part))
    };
    let mut findings = vec![];
    for (at, list) in by_assembly {
        let open: Vec<&&(String, String)> = list.iter().filter(|(p, _)| !earthed(p)).collect();
        let subjects: Vec<String> = list.iter().map(|(p, _)| p.clone()).collect();
        let (outcome, message) = if open.is_empty() {
            let all: Vec<String> = list.iter().map(|p| said(p)).collect();
            (
                Outcome::Pass,
                format!(
                    "every exposed conductive part of {} reaches protective earth: {}",
                    assembly_name(index, at),
                    and(&all)
                ),
            )
        } else {
            let missing: Vec<String> = open.iter().map(|p| said(p)).collect();
            let why = if any_earth {
                "put each earth point on the PE net, and its conductor, an earth strap or a wire, \
                 is built as the net is"
                    .to_owned()
            } else {
                format!(
                    "no net of this design is protective earth: PE's net type carries the class \
                     {PROTECTIVE_EARTH}, `Pe = net(Net, netclass = \"{PROTECTIVE_EARTH}\")`"
                )
            };
            (
                Outcome::Fail,
                format!(
                    "{} of {} {} not reach protective earth: {why}",
                    and(&missing),
                    assembly_name(index, at),
                    if missing.len() == 1 { "does" } else { "do" }
                ),
            )
        };
        findings.push(Finding::new(
            index, "exposed", at, outcome, subjects, message,
        ));
    }
    findings
}
