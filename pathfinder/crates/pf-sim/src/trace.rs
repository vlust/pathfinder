//! Which component circuit each device channel reaches, derived from the
//! design and never declared.
//!
//! A channel reaches a circuit when both speak one interface and, field by
//! field, their pins are on one electrical node: `out` with `out`, `ret`
//! with `ret`. A channel that gives fewer fields matches on the ones it
//! has. The same answer holds whether or not the electrical domain is
//! simulated, and on the real hardware: it is the wiring.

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
                    "{path} ({ty}): channel {name} speaks {}, which pf-sim does not read; it reads DigitalOut24V, DigitalIn24V, Loop420 and Rtd2Wire",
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
                        && *interface == channel.interface
                        && on.iter().all(|(field, node)| {
                            node.is_some() && fields.get(field).copied().flatten() == *node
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
