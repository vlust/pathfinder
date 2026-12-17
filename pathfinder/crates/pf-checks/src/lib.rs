//! The checks that need nothing but the design: whether stated subjects are
//! one node, whether they are kept apart, and whether a length or two-core
//! DC voltage drop is within a limit; and, in [`mating`] and [`fit`], whether mated housings
//! are a pair as products and whether each port takes the conductor in it.
//!
//! A sheet states a requirement with `require(check, at = [...], ...)` and
//! the kernel stores it unread. This crate is one engine that reads some of
//! them. It also checks, unasked, that every net inside an assembly is
//! built ([`open`]), that supply inputs are connected ([`supplies`]),
//! and that the design is earthed as its sheets say
//! ([`earthing`]). It is optional: without it every requirement is reported as not
//! verified, and a design builds all the same.

use std::collections::{BTreeMap, BTreeSet, HashMap};

mod earthing;
mod mating;
pub use earthing::earthing;
pub use mating::{fit, mating, pinout};

use pf_aspects::{aspect, AspectError, Finding, Outcome, Requirement, Requirements};
use pf_ir::{Design, Index, Node};
use serde_json::Value;

/// The requirements this crate verifies, wherever they are stated. A build
/// asks for them, so nothing is reported twice.
pub const IMPLEMENTED: [&str; 4] = ["connected", "isolated", "max-length", "voltage-drop"];

/// Check the actual input pins, before following any internal bridges.
/// A plug on a downstream outlet can reach the same node while the inlet
/// is empty. A connection here says nothing about the source's capacity.
pub fn supplies(design: &Design) -> Vec<Finding> {
    let index = design.index();
    let mut inputs: BTreeMap<(&str, &str), Vec<&pf_ir::Port>> = BTreeMap::new();
    for port in &design.ports {
        let Some(ty) = index
            .instance(&port.instance)
            .and_then(|i| i.ty.as_ref())
            .and_then(|name| design.types.get(name))
        else {
            continue;
        };
        if let Some(input) = ty["ports"][&port.name]["supply"].as_str() {
            inputs
                .entry((&port.instance, input))
                .or_default()
                .push(port);
        }
    }
    if inputs.is_empty() {
        return vec![];
    }
    // Two pins on the same part do not constitute an external connection.
    let mut owners: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for port in &design.ports {
        owners.entry(&port.net).or_default().insert(&port.instance);
    }
    inputs
        .into_iter()
        .map(|((part, input), pins)| {
            let missing: Vec<_> = pins
                .iter()
                .filter(|p| owners[p.net.as_str()].len() == 1)
                .collect();
            let (outcome, subjects, message) = if missing.is_empty() {
                (
                    Outcome::Pass,
                    pins.iter().map(|p| p.id.clone()).collect(),
                    format!("{part} supply input {input} has external connections on all pins"),
                )
            } else {
                let names = missing
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                (
                    Outcome::Fail,
                    missing.iter().map(|p| p.id.clone()).collect(),
                    format!("{part} supply input {input} has unconnected pins: {names}"),
                )
            };
            Finding::new(
                &index,
                "supply-input",
                format!("{part}:{input}"),
                outcome,
                subjects,
                message,
            )
        })
        .collect()
}

fn millimetres(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    (value.get("unit")?.as_str()? == "mm").then(|| value.get("value")?.as_f64())?
}

fn mm(value: f64) -> String {
    format!("{} mm", (value * 10.0).round() / 10.0)
}

/// Whether the subjects are one node, or all different ones. A subject is a
/// port or a net; an instance has no single node to ask about.
fn joined(
    check: &str,
    requirement: &Requirement,
    node_of: &HashMap<&str, &str>,
) -> (Outcome, String) {
    let nodes: Option<Vec<&str>> = (requirement.at.iter())
        .map(|subject| node_of.get(subject.as_str()).copied())
        .collect();
    let Some(nodes) = nodes else {
        return (
            Outcome::Insufficient,
            format!("{check} is about ports or nets, not whole instances"),
        );
    };
    let joined = nodes.iter().all(|node| *node == nodes[0]);
    let apart = (nodes.iter().enumerate()).all(|(i, node)| !nodes[..i].contains(node));
    match (check, joined, apart) {
        ("connected", true, _) => (Outcome::Pass, "all subjects are connected".into()),
        ("connected", false, _) => (Outcome::Fail, "the subjects are not all connected".into()),
        (_, _, true) => (Outcome::Pass, "no two subjects are connected".into()),
        _ => (Outcome::Fail, "at least two subjects are connected".into()),
    }
}

/// Whether every subject's length is within `limit`. The length is the
/// subject's own attribute, an instance's or a conductor's, whoever
/// supplied it.
fn max_length(index: &Index<'_>, requirement: &Requirement) -> (Outcome, String) {
    let Some(limit) = millimetres(requirement.params.get("limit")) else {
        return (
            Outcome::Insufficient,
            "max-length needs limit = mm(...)".into(),
        );
    };
    let mut over = vec![];
    for path in &requirement.at {
        let attributes = match index.instance(path) {
            Some(instance) => Some(&instance.attributes),
            None => (index.design().connections.iter())
                .find(|c| c.id == *path)
                .map(|c| &c.attributes),
        };
        let length = attributes.and_then(|a| millimetres(a.get("length")));
        match length {
            None => {
                return (
                    Outcome::Insufficient,
                    format!("{path} states no length in mm"),
                )
            }
            Some(length) if length > limit => over.push(format!("{path} is {}", mm(length))),
            Some(_) => {}
        }
    }
    if over.is_empty() {
        (
            Outcome::Pass,
            format!("every subject is at most {}", mm(limit)),
        )
    } else {
        (
            Outcome::Fail,
            format!("over {}: {}", mm(limit), over.join(", ")),
        )
    }
}

/// Steady DC, a dedicated pair of equal conductors. The resistance is
/// per core per km at the design temperature. Gauge alone cannot give it.
/// The limit applies only to this cable, excluding upstream and contact drop.
fn voltage_drop(index: &Index<'_>, requirement: &Requirement) -> (Outcome, String) {
    let [path] = requirement.at.as_slice() else {
        return (
            Outcome::Insufficient,
            "voltage-drop needs one two-core DC cable".into(),
        );
    };
    let cores: Vec<_> = index
        .design()
        .connections
        .iter()
        .filter(|c| c.cable.as_ref() == Some(path) && c.by == "conductor")
        .collect();
    if cores.len() != 2
        || cores[0].net == cores[1].net
        || cores
            .iter()
            .any(|c| matches!(c.a, pf_ir::End::Free) || matches!(c.b, pf_ir::End::Free))
    {
        return (
            Outcome::Insufficient,
            format!("{path} needs a connected DC supply and return pair"),
        );
    }
    let quantity = |key: &str, base: &str, milli: &str| {
        let q = requirement.params.get(key)?;
        let value = q.get("value")?.as_f64()?;
        match q.get("unit")?.as_str()? {
            unit if unit == base => Some(value),
            unit if unit == milli => Some(value / 1000.0),
            _ => None,
        }
    };
    let length = index
        .instance(path)
        .and_then(|i| millimetres(i.attributes.get("length")))
        .filter(|x| *x > 0.0);
    let volts = quantity("voltage", "V", "mV").filter(|x| *x > 0.0);
    let amps = quantity("current", "A", "mA").filter(|x| *x > 0.0);
    let resistance = quantity("resistance_per_km", "Ω", "mΩ").filter(|x| *x > 0.0);
    let limit = requirement
        .params
        .get("max_percent")
        .and_then(Value::as_f64)
        .filter(|x| (0.0..=100.0).contains(x));
    let (Some(mm), Some(v), Some(i), Some(r), Some(max)) = (length, volts, amps, resistance, limit)
    else {
        let missing: Vec<_> = [
            (length, "length in mm"),
            (volts, "voltage in V"),
            (amps, "current in A"),
            (resistance, "resistance_per_km in ohms per core"),
            (limit, "max_percent"),
        ]
        .into_iter()
        .filter_map(|(value, name)| value.is_none().then_some(name))
        .collect();
        return (
            Outcome::Insufficient,
            format!("{path} voltage-drop needs {}", missing.join(", ")),
        );
    };
    let drop = 2.0 * mm / 1_000_000.0 * r * i;
    let percent = 100.0 * drop / v;
    let outcome = if percent <= max + 1e-10 {
        Outcome::Pass
    } else {
        Outcome::Fail
    };
    (outcome, format!("{path} DC pair drops {drop:.4} V ({percent:.3}% of {v} V, limit {max}%) at {i} A, {mm} mm each way, {r} Ω/km per core"))
}

/// Verify every stated requirement this engine implements, against the
/// design and the nodes derived from it. One finding per requirement, under
/// the id an unverified one would have had.
pub fn requirements(design: &Design, nodes: &[Node]) -> Result<Vec<Finding>, AspectError> {
    let index = design.index();
    let mut node_of: HashMap<&str, &str> = HashMap::new();
    for node in nodes {
        for id in node.ports.iter().chain(&node.nets) {
            node_of.insert(id, &node.id);
        }
    }
    let mut findings = vec![];
    for instance in &design.instances {
        let stated = aspect::<Requirements>(instance, "requirements")?.unwrap_or_default();
        for (nth, requirement) in stated.0.iter().enumerate() {
            let (outcome, message) = match requirement.check.as_str() {
                check @ ("connected" | "isolated") => joined(check, requirement, &node_of),
                "max-length" => max_length(&index, requirement),
                "voltage-drop" => voltage_drop(&index, requirement),
                _ => continue,
            };
            findings.push(Finding::new(
                &index,
                &requirement.check,
                format_args!("{}#{nth}", instance.path),
                outcome,
                requirement.at.clone(),
                message,
            ));
        }
    }
    Ok(findings)
}

/// The chosen check: one finding for each placed generic, a component
/// whose part stands in the tree of types and names no part number. It
/// builds, and its sheet line takes a library's part under its type in its
/// place; until then the part is not chosen, which is said, not failed.
/// A part delivered with another, such as a connector's fitted leads, is
/// chosen with that part.
pub fn chosen(design: &Design) -> Result<Vec<Finding>, AspectError> {
    let index = design.index();
    let mut findings = vec![];
    for instance in &design.instances {
        let Some(part) = aspect::<pf_aspects::Part>(instance, "part")? else {
            continue;
        };
        if part.chosen() || !part.0.contains_key("kinds") {
            continue;
        }
        let ty = instance.ty.as_deref().unwrap_or("its type");
        let kind = part.kind().unwrap_or("part");
        let article = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
            "an"
        } else {
            "a"
        };
        findings.push(Finding::new(
            &index,
            "chosen",
            &instance.path,
            Outcome::Insufficient,
            vec![instance.path.clone()],
            format!(
                "{} is {article} {kind}, its part not chosen: put a library's part under {ty} in its place",
                instance.path,
            ),
        ));
    }
    Ok(findings)
}

/// The assembly kinds whose nets are built from stored connections: a
/// system is the whole, and a board's copper is its layout tool's.
const BUILT_IN: [pf_aspects::AssemblyKind; 4] = [
    pf_aspects::AssemblyKind::Cabinet,
    pf_aspects::AssemblyKind::Rack,
    pf_aspects::AssemblyKind::Harness,
    pf_aspects::AssemblyKind::Skid,
];

/// The open check: a net inside an assembly is built when its connections,
/// together with ports that touch without a conductor, join all its ports;
/// one that is not is a finding on the net, naming the parts not joined.
/// Each assembly builds the part of a net inside it: the ports whose
/// nearest assembly is a cabinet, a harness or a skid have to be joined
/// among themselves there, through the ports of any such assembly inside,
/// a harness in a cabinet, which pass the net on and are not named. What
/// lies outside every one is not checked, since nothing says it is built
/// there. A conductor's end a sheet passed
/// nowhere is free, and a finding names it, insufficient, unless the sheet
/// marked it `NotConnected(end)`: a screen cut back on purpose.
pub fn open(
    design: &Design,
    conductors: &[pf_aspects::Conductor],
) -> Result<Vec<Finding>, AspectError> {
    let index = design.index();
    let groups = pf_aspects::groups(design)?;
    let group_of: HashMap<&str, usize> = (groups.iter().enumerate())
        .flat_map(|(i, g)| g.ports.iter().map(move |p| (p.as_str(), i)))
        .collect();
    // The assemblies that build a part's nets, nearest first: its own, and
    // every one around it, up to the first that does not build its nets. A
    // strip is built in its cabinet, and its ports are the cabinet's to
    // join: the cabinet wires to it, and it to itself, on one panel.
    let builds = |part: &str| -> Vec<String> {
        let mut found = vec![];
        let mut at = index.instance(part).and_then(|i| i.parent.clone());
        while let Some(path) = at {
            let Some(instance) = index.instance(&path) else {
                break;
            };
            if let Some(assembly) = pf_aspects::aspect::<pf_aspects::Assembly>(instance, "assembly")
                .ok()
                .flatten()
                .filter(|found| found.kind != pf_aspects::AssemblyKind::Strip)
            {
                if !BUILT_IN.contains(&assembly.kind) {
                    break;
                }
                found.push(path.clone());
            }
            at = instance.parent.clone();
        }
        found
    };
    // A port is its nearest assembly's to join. An assembly inside another,
    // a harness in a cabinet, is a part of the outer one's net too: what
    // joins its ports joins the outer one's through it, so its ports are
    // passed through there, and never named.
    let mut on: BTreeMap<(&str, String), Vec<&str>> = BTreeMap::new();
    let mut through: BTreeMap<(&str, String), Vec<&str>> = BTreeMap::new();
    for port in &design.ports {
        let mut assemblies = builds(&port.instance).into_iter();
        if let Some(assembly) = assemblies.next() {
            on.entry((port.net.as_str(), assembly))
                .or_default()
                .push(port.id.as_str());
        }
        for outer in assemblies {
            through
                .entry((port.net.as_str(), outer))
                .or_default()
                .push(port.id.as_str());
        }
    }
    // Two single pins in different locations would each pass the
    // local check. Check the entire crossing too, using the same actual
    // landings, mates and internal joins. Never supply the missing wire.
    let crossings: BTreeSet<_> = design
        .instances
        .iter()
        .filter(|i| i.aspects.contains_key("pf.location"))
        .flat_map(|i| i.io.values())
        .collect();
    for net in design.nets.iter().filter(|n| crossings.contains(&n.id)) {
        let key = (net.id.as_str(), net.owner.clone());
        through.remove(&key);
        on.insert(
            key,
            design
                .ports
                .iter()
                .filter(|p| p.net == net.id)
                .map(|p| p.id.as_str())
                .collect(),
        );
    }
    // Every pair of ports a connection joins: its two port ends, or a
    // flying lead's port and where it lands.
    let lands: HashMap<&str, [&Vec<String>; 2]> = (conductors.iter())
        .map(|c| (c.id.as_str(), [&c.a.lands, &c.b.lands]))
        .collect();
    let mut joins: BTreeMap<&str, Vec<(String, String)>> = BTreeMap::new();
    for connection in &design.connections {
        let ends: Vec<String> = match lands.get(connection.id.as_str()) {
            Some([a, b]) => a.iter().chain(b.iter()).cloned().collect(),
            None => (connection.ends().iter())
                .filter_map(|end| end.port().map(str::to_owned))
                .collect(),
        };
        for pair in ends.windows(2) {
            (joins.entry(connection.net.as_str()).or_default())
                .push((pair[0].clone(), pair[1].clone()));
        }
    }
    let names: HashMap<&str, &str> = (design.nets.iter())
        .map(|n| (n.id.as_str(), n.name.as_str()))
        .collect();
    let part = |port: &str| port.rsplit_once(':').map_or(port, |(i, _)| i).to_owned();
    let nets_of: HashMap<&str, &str> = (design.ports.iter())
        .map(|p| (p.id.as_str(), p.net.as_str()))
        .collect();
    let mut unmounted: HashMap<&str, Option<String>> = HashMap::new();
    let mut findings = vec![];
    for ((net, assembly), own) in &on {
        if own.len() < 2 {
            continue;
        }
        let passed = through.get(&(*net, assembly.clone())).into_iter().flatten();
        let ports: Vec<&str> = own.iter().copied().chain(passed.copied()).collect();
        // Union the ports: through a part or by mounting, and through the
        // connections that build this net.
        let at: HashMap<&str, usize> = ports.iter().enumerate().map(|(i, p)| (*p, i)).collect();
        let mut sets: Vec<usize> = (0..ports.len()).collect();
        fn find(sets: &mut [usize], i: usize) -> usize {
            if sets[i] != i {
                sets[i] = find(sets, sets[i]);
            }
            sets[i]
        }
        let join = |sets: &mut Vec<usize>, a: usize, b: usize| {
            let (a, b) = (find(sets, a), find(sets, b));
            sets[a.max(b)] = a.min(b);
        };
        for (i, port) in ports.iter().enumerate() {
            for (j, other) in ports.iter().enumerate().skip(i + 1) {
                if group_of.get(port) == group_of.get(other) {
                    join(&mut sets, i, j);
                }
            }
        }
        for (a, b) in joins.get(net).into_iter().flatten() {
            if let (Some(&a), Some(&b)) = (at.get(a.as_str()), at.get(b.as_str())) {
                join(&mut sets, a, b);
            }
        }
        // A piece a connection takes out of the assembly, a harness's open
        // lead landed on a terminal outside it, is built where it lands:
        // the assembly around both sees the whole net and says whether it
        // is joined there.
        let inside = |port: &str| {
            port.strip_prefix(assembly.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
        };
        let mut leaves = vec![false; ports.len()];
        for (a, b) in joins.get(net).into_iter().flatten() {
            for (here, there) in [(a, b), (b, a)] {
                if let Some(&i) = at.get(here.as_str()) {
                    if inside(here) && !inside(there) && !at.contains_key(there.as_str()) {
                        leaves[i] = true;
                    }
                }
            }
        }
        let gone: BTreeSet<usize> = (0..ports.len())
            .filter(|&i| leaves[i])
            .map(|i| find(&mut sets, i))
            .collect();
        // A part by its path in the assembly; by its port where the part
        // is in more than one piece, two pins of one card.
        let in_assembly = |id: &str| {
            (id.strip_prefix(assembly.as_str()))
                .and_then(|rest| rest.strip_prefix('/'))
                .unwrap_or(id)
                .to_owned()
        };
        let mut roots: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        for (i, port) in own.iter().enumerate() {
            let root = find(&mut sets, i);
            if !gone.contains(&root) {
                roots.entry(part(port)).or_default().insert(root);
            }
        }
        let mut apart: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for (i, port) in own.iter().enumerate() {
            let root = find(&mut sets, i);
            if gone.contains(&root) {
                continue;
            }
            let name = match roots[&part(port)].len() {
                1 => in_assembly(&part(port)),
                _ => in_assembly(port),
            };
            let here = apart.entry(root).or_default();
            if !here.contains(&name) {
                here.push(name);
            }
        }
        if apart.len() < 2 {
            continue;
        }
        let pieces: Vec<String> = (apart.into_values())
            .map(|names| match &names[..] {
                [one] => one.clone(),
                several => format!("({})", several.join(", ")),
            })
            .collect();
        let pieces = match &pieces[..] {
            [rest @ .., last] => vec![format!("{} and {last}", rest.join(", "))],
            [] => vec![],
        };
        let within = assembly
            .rsplit_once('/')
            .map_or(assembly.as_str(), |(_, n)| n);
        // Where mounting would join the net but for a port on it, say so:
        // the parts it names are apart because of that one port. Mounting
        // that joins them through another net, the rail their feet are on,
        // is said with that net's name.
        let mut cause = String::new();
        let mut reached: Vec<&str> = vec![*net];
        for port in own {
            for other in &groups[group_of[port]].ports {
                let Some(on) = nets_of.get(other.as_str()) else {
                    continue;
                };
                if !reached.contains(on) {
                    reached.push(on);
                }
            }
        }
        for through in reached {
            let known = unmounted.contains_key(through);
            if !known {
                unmounted.insert(through, pf_aspects::unmounted(design, through)?);
            }
            if let Some(why) = &unmounted[through] {
                cause = if through == *net {
                    format!("; {why}")
                } else {
                    let name = names.get(through).copied().unwrap_or(through);
                    format!("; {name} would join them by mounting, but {why}")
                };
                break;
            }
        }
        findings.push(Finding::new(
            &index,
            "open",
            format_args!("{net}@{assembly}"),
            Outcome::Fail,
            vec![(*net).to_owned()],
            format!(
                "{} is not built in {within}: {} are not joined{cause}",
                names.get(net).copied().unwrap_or(net),
                pieces.join(" and ")
            ),
        ));
    }
    // A conductor's end the sheet passed nowhere and did not mark
    // NotConnected(): it may be meant, a screen cut back, so it is not known
    // to be wrong, and it is not known to be meant either. One that leaves
    // the assembly, a field cable's far end it exposes, is the outside's.
    for connection in &design.connections {
        let meant = |side: &str| {
            [pf_aspects::NOT_CONNECTED, pf_aspects::LEAVES]
                .iter()
                .any(|aspect| {
                    (connection.aspects.get(*aspect))
                        .and_then(|o| o.as_array())
                        .is_some_and(|o| o.iter().any(|e| e.as_str() == Some(side)))
                })
        };
        for (end, side) in [(&connection.a, "a"), (&connection.b, "b")] {
            if *end != pf_ir::End::Free || meant(side) {
                continue;
            }
            let shown = (connection.designator.as_deref())
                .or_else(|| {
                    connection
                        .id
                        .rsplit_once("connection:")
                        .map(|(_, name)| name)
                })
                .unwrap_or(&connection.id);
            // A cable's core is named on the sheet by its side and its
            // number, `w1.b5`; a conductor of its own by its name, whose
            // next free end NotConnected takes.
            let statement = match (connection.cable.is_some())
                .then(|| connection.id.rsplit_once('.'))
                .flatten()
            {
                Some((_, core)) => format!("NotConnected(w.{side}{core}), w being the cable"),
                None => "NotConnected(w), w being the conductor".to_owned(),
            };
            findings.push(Finding::new(
                &index,
                "open",
                format_args!("{}#{side}", connection.id),
                Outcome::Insufficient,
                vec![connection.id.clone()],
                format!(
                    "{shown}, end {side}, is free: the sheet passes it nowhere; land it on a port, or say \
                     it is free on purpose in the layout sheet, {statement}"
                ),
            ));
        }
    }
    Ok(findings)
}
