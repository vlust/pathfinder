//! Which component circuit each device channel reaches, and which part's
//! power reaches which, derived from the design and never declared.
//!
//! A channel reaches a circuit when both speak one interface and, field by
//! field, their pins are on one electrical node: `out` with `out`, `ret`
//! with `ret`. A channel that gives fewer fields matches on the ones it
//! has. The same answer holds whether or not the electrical domain is
//! simulated, and on the real hardware: it is the wiring.
//!
//! A channel also reads a circuit of another interface where one is a
//! subset of the other's wiring ([`READS`]): a 4–20 mA input channel
//! (`Loop420`, `p` its supply point and `n` its input) reads a three-wire
//! sensor (`Sensor420`) whose `signal` is on the input and whose `supply`
//! is on the channel's supply point. The sensor's `zero` is no field of the
//! channel and the trace does not ask where it lands: the electrical model
//! does, and a 0 V landed elsewhere carries no current at `Ideal`.
//!
//! Power is traced part to part ([`power`]): a `Feed` circuit (a drive's
//! motor terminals) reaches the `Fed` circuit (a motor's winding) whose
//! phases are on its phases' nodes. All three arriving feed it; a phase
//! that does not, or two that land on one, leave it unfed; phases that
//! arrive swapped feed it turning the other way.

use std::collections::BTreeMap;

use pf_ir::{Design, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::binding::{ChannelKind, Device};
use crate::Error;

/// A circuit parameter of a component's type, as `Pins(...)` declares it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TypeCircuit {
    pub interface: String,
    pub fields: BTreeMap<String, String>,
}

/// The circuit parameters of a type, from the design's types table.
pub fn type_circuits(design: &Design, ty: &str) -> BTreeMap<String, TypeCircuit> {
    design
        .types
        .get(ty)
        .and_then(|t| t.get("circuits"))
        .and_then(|c| serde_json::from_value(c.clone()).ok())
        .unwrap_or_default()
}

/// A channel interface, a circuit interface it reads, and the circuit's
/// field each channel field is on.
pub type Reads = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// Which channel interface reads which circuit interface besides its own,
/// and the circuit's field each channel field is on.
pub const READS: &[Reads] = &[("Loop420", "Sensor420", &[("p", "supply"), ("n", "signal")])];

/// The circuit field a channel's `field` must be on, where a channel of
/// `channel` reads a circuit of `circuit`.
fn read_field<'a>(channel: &str, circuit: &str, field: &'a str) -> Option<&'a str> {
    if channel == circuit {
        return Some(field);
    }
    READS
        .iter()
        .find(|(c, k, _)| *c == channel && *k == circuit)
        .and_then(|(_, _, map)| map.iter().find(|(f, _)| *f == field))
        .map(|(_, k)| *k)
}

/// A component's circuit: its path, the circuit parameter, its interface,
/// and the node of each field.
type Placed = (String, String, String, BTreeMap<String, Option<usize>>);

/// One channel and what it reaches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Link {
    /// The device's instance path.
    pub device: String,
    pub channel: String,
    pub kind: ChannelKind,
    pub interface: String,
    /// The channel's port ids, by field.
    pub ports: BTreeMap<String, String>,
    /// The component whose circuit it reaches, and the circuit parameter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub circuit: Option<String>,
    /// Every circuit that matched, where more than one did: a channel with
    /// too few fields to tell them apart.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ambiguous: Vec<String>,
}

/// Every channel of every device, in order of device path and channel name,
/// with the circuit it reaches.
pub fn links(
    design: &Design,
    nodes: &[Node],
    devices: &BTreeMap<String, Device>,
) -> Result<Vec<Link>, Error> {
    let node_of: BTreeMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.domain == "electrical")
        .flat_map(|(i, n)| n.ports.iter().map(move |p| (p.as_str(), i)))
        .collect();
    let exists: BTreeMap<&str, &pf_ir::Port> =
        design.ports.iter().map(|p| (p.id.as_str(), p)).collect();
    // Every component circuit, as (component, parameter, interface, field to node).
    let mut circuits: Vec<Placed> = vec![];
    let mut instances: Vec<_> = design.instances.iter().collect();
    instances.sort_by(|a, b| a.path.cmp(&b.path));
    for instance in &instances {
        let Some(ty) = &instance.ty else { continue };
        for (parameter, circuit) in type_circuits(design, ty) {
            let fields: BTreeMap<String, Option<usize>> = circuit
                .fields
                .iter()
                .map(|(field, marking)| {
                    let id = format!("{}:{marking}", instance.path);
                    (field.clone(), node_of.get(id.as_str()).copied())
                })
                .collect();
            circuits.push((instance.path.clone(), parameter, circuit.interface, fields));
        }
    }
    let mut links = vec![];
    for (path, device) in devices {
        let ty = design
            .instance(path)
            .and_then(|i| i.ty.clone())
            .unwrap_or_default();
        for (name, channel) in &device.channels {
            let kind = ChannelKind::of(&channel.interface).ok_or_else(|| {
                Error::Binding(format!(
                    "{path} ({ty}): channel {name} speaks {}, which pf-sim does not read; it reads DigitalOut24V, DigitalIn24V, Loop420, Rtd2Wire and AnalogOut10V",
                    channel.interface
                ))
            })?;
            let mut ports = BTreeMap::new();
            let mut on = BTreeMap::new();
            for (field, marking) in &channel.fields {
                let id = format!("{path}:{marking}");
                match exists.get(id.as_str()) {
                    Some(port) if port.domain == "electrical" => {}
                    _ => {
                        return Err(Error::Binding(format!(
                            "{path} ({ty}): channel {name} puts {field} on {marking}, which is not one of its pins"
                        )))
                    }
                }
                on.insert(field.clone(), node_of.get(id.as_str()).copied());
                ports.insert(field.clone(), id);
            }
            let matched: Vec<&Placed> = circuits
                .iter()
                .filter(|(component, _, interface, fields)| {
                    component != path
                        && on.iter().all(|(field, node)| {
                            read_field(&channel.interface, interface, field).is_some_and(|f| {
                                node.is_some() && fields.get(f).copied().flatten() == *node
                            })
                        })
                })
                .collect();
            let (component, circuit, ambiguous) = match matched.as_slice() {
                [] => (None, None, vec![]),
                [(component, parameter, _, _)] => {
                    (Some(component.clone()), Some(parameter.clone()), vec![])
                }
                many => (
                    None,
                    None,
                    many.iter().map(|(c, p, _, _)| format!("{c}.{p}")).collect(),
                ),
            };
            links.push(Link {
                device: path.clone(),
                channel: name.clone(),
                kind,
                interface: channel.interface.clone(),
                ports,
                component,
                circuit,
                ambiguous,
            });
        }
    }
    Ok(links)
}

/// The signal name of a component: its `tag` attribute, else its name.
pub fn tag(instance: &pf_ir::Instance) -> String {
    instance
        .attributes
        .get("tag")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| instance.name().to_owned())
}

/// One power circuit fed, or not, by another part's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Power {
    /// The part fed, and its `Fed` circuit.
    pub component: String,
    pub circuit: String,
    /// The part whose `Feed` reaches it, and that circuit, where one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed: Option<String>,
    /// Each of the fed circuit's phases to the feeding circuit's phase it
    /// is on, or none where none arrives.
    pub phases: BTreeMap<String, Option<String>>,
    /// Whether it is fed: every phase arrives, each on a phase of its own.
    pub fed: bool,
    /// Whether the phases arrive in the opposite order, so it turns the
    /// other way.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reversed: bool,
}

/// Every `Fed` circuit of `models` and the `Feed` that reaches it, along
/// the design's electrical nodes. A fed circuit's phases are matched to the
/// feed that reaches the most of them; the first such feed by path wins a
/// tie.
pub fn power(
    design: &Design,
    nodes: &[Node],
    models: &BTreeMap<String, crate::binding::Model>,
) -> Vec<Power> {
    use crate::binding::Circuit;
    let node_of: BTreeMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.domain == "electrical")
        .flat_map(|(i, n)| n.ports.iter().map(move |p| (p.as_str(), i)))
        .collect();
    // (component, circuit parameter, field to node), each kind.
    let mut feeds = vec![];
    let mut fed = vec![];
    for (path, model) in models {
        let Some(ty) = design.instance(path).and_then(|i| i.ty.clone()) else {
            continue;
        };
        let circuits = type_circuits(design, &ty);
        for (parameter, circuit) in &model.circuits {
            let list = match circuit {
                Circuit::Feed { .. } => &mut feeds,
                Circuit::Fed { .. } => &mut fed,
                _ => continue,
            };
            let Some(declared) = circuits.get(parameter) else {
                continue;
            };
            let fields: BTreeMap<String, Option<usize>> = declared
                .fields
                .iter()
                .map(|(field, marking)| {
                    let id = format!("{path}:{marking}");
                    (field.clone(), node_of.get(id.as_str()).copied())
                })
                .collect();
            list.push((path.clone(), parameter.clone(), fields));
        }
    }
    let mut out = vec![];
    for (component, circuit, phases) in &fed {
        let reach = |feed: &BTreeMap<String, Option<usize>>| -> BTreeMap<String, Option<String>> {
            phases
                .iter()
                .map(|(phase, node)| {
                    let on = node.and_then(|node| {
                        feed.iter()
                            .find(|(_, n)| **n == Some(node))
                            .map(|(f, _)| f.clone())
                    });
                    (phase.clone(), on)
                })
                .collect()
        };
        let best = feeds
            .iter()
            .filter(|(path, _, _)| path != component)
            .map(|(path, parameter, fields)| (path, parameter, reach(fields)))
            .max_by_key(|(path, _, r)| {
                (
                    r.values().filter(|v| v.is_some()).count(),
                    std::cmp::Reverse((*path).clone()),
                )
            })
            .filter(|(_, _, r)| r.values().any(Option::is_some));
        let (from, feed, phases) = match best {
            Some((path, parameter, r)) => (Some(path.clone()), Some(parameter.clone()), r),
            None => (
                None,
                None,
                phases.keys().map(|p| (p.clone(), None)).collect(),
            ),
        };
        let arrived: Vec<&String> = phases.values().flatten().collect();
        let distinct: std::collections::BTreeSet<&String> = arrived.iter().copied().collect();
        let all = arrived.len() == phases.len() && distinct.len() == arrived.len();
        // An odd permutation of the phases reverses the field.
        let order: Vec<&str> = phases.values().flatten().map(String::as_str).collect();
        let names: Vec<&str> = phases.keys().map(String::as_str).collect();
        let mut inversions = 0;
        for i in 0..order.len() {
            for j in i + 1..order.len() {
                let (a, b) = (
                    names.iter().position(|n| *n == order[i]),
                    names.iter().position(|n| *n == order[j]),
                );
                if a > b {
                    inversions += 1;
                }
            }
        }
        out.push(Power {
            component: component.clone(),
            circuit: circuit.clone(),
            from,
            feed,
            phases,
            fed: all,
            reversed: all && inversions % 2 == 1,
        });
    }
    out
}
