//! The `conductor` aspect: an instance that carries one circuit between two
//! named, distinct ends, and the one derivation every tool that asks "what is
//! a wire here" reads.
//!
//! To the kernel a wire and a two-point terminal are the same: two ports and
//! a net of their own. That a wire's ends are in two places is a statement,
//! and this is where it is stated and held to. A cable is not a conductor;
//! it is a module of them.
use std::collections::HashMap;

use pf_ir::{Attributes, Design, Instance, InstanceKind, Net, Port};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{aspect, parse, AspectError};

/// The aspect as stored: the names of the two pins a component's circuit
/// runs between.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConductorEnds {
    pub a: String,
    pub b: String,
}

impl TryFrom<&Value> for ConductorEnds {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        parse("conductor", value)
    }
}

/// One end of a conductor: the net it sits on, and what else is there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct End {
    /// The pin the conductor calls this end.
    pub name: String,
    pub net: String,
    /// Every port on that net that is not part of the conductor itself.
    /// One is a point-to-point landing; none is an open end; several is a
    /// junction someone has to decide how to wire.
    pub lands: Vec<String>,
}

/// A conductor of a design, with both ends resolved.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Conductor {
    pub instance: String,
    pub a: End,
    pub b: End,
    /// The instance's attributes.
    pub attributes: Attributes,
}

fn refuse(instance: &Instance, message: impl std::fmt::Display) -> AspectError {
    AspectError::new("conductor", message).on(&instance.path)
}

/// The design's records by the instance or net they belong to, built once.
struct Tables<'a> {
    ports_of: HashMap<&'a str, Vec<&'a Port>>,
    on_net: HashMap<&'a str, Vec<&'a Port>>,
    nets_of: HashMap<&'a str, Vec<&'a Net>>,
}

impl<'a> Tables<'a> {
    fn new(design: &'a Design) -> Self {
        let mut tables = Tables {
            ports_of: HashMap::new(),
            on_net: HashMap::new(),
            nets_of: HashMap::new(),
        };
        for port in &design.ports {
            tables
                .ports_of
                .entry(&port.instance)
                .or_default()
                .push(port);
            tables.on_net.entry(&port.net).or_default().push(port);
        }
        for net in &design.nets {
            tables.nets_of.entry(&net.owner).or_default().push(net);
        }
        tables
    }

    fn end(&self, name: &str, net: &str, conductor: &str) -> End {
        End {
            name: name.to_owned(),
            net: net.to_owned(),
            lands: self
                .on_net
                .get(net)
                .into_iter()
                .flatten()
                .filter(|port| !pf_ir::within(&port.instance, conductor))
                .map(|port| port.id.clone())
                .collect(),
        }
    }

    /// A component's two ends: its only two pins, joined by a net of its own.
    fn component(
        &self,
        instance: &Instance,
        ends: &ConductorEnds,
    ) -> Result<(End, End), AspectError> {
        let ports = self.ports_of.get(instance.path.as_str());
        let ports = ports.map_or(&[][..], Vec::as_slice);
        let pin = |end: &str, name: &str| {
            ports.iter().find(|port| port.name == name).ok_or_else(|| {
                refuse(
                    instance,
                    format!("end {end} names pin {name:?}, which the component does not have"),
                )
            })
        };
        if ends.a == ends.b {
            return Err(refuse(
                instance,
                format!("both ends are pin {:?}; a conductor has two", ends.a),
            ));
        }
        let (a, b) = (pin("a", &ends.a)?, pin("b", &ends.b)?);
        if ports.len() != 2 {
            return Err(refuse(
                instance,
                format!(
                    "a conductor has two ends, and this component has {} pins",
                    ports.len()
                ),
            ));
        }
        let joined = self
            .nets_of
            .get(instance.path.as_str())
            .is_some_and(|nets| {
                nets.iter()
                    .any(|net| net.ports.contains(&a.id) && net.ports.contains(&b.id))
            });
        if !joined {
            return Err(refuse(
                instance,
                format!(
                    "no net of its own joins {} to {}, so nothing is conducted",
                    ends.a, ends.b
                ),
            ));
        }
        Ok((
            self.end(&ends.a, &a.net, &instance.path),
            self.end(&ends.b, &b.net, &instance.path),
        ))
    }
}

/// Every conductor of a design, in path order, with its two ends resolved
/// and what each lands on. The viewer, `pf connections` and the harness
/// crate all read this and nothing else. A conductor whose ends do not
/// exist, are the same, or are not joined through it is refused.
pub fn conductors(design: &Design) -> Result<Vec<Conductor>, AspectError> {
    let mut stated = vec![];
    for instance in &design.instances {
        if let Some(ends) = aspect::<ConductorEnds>(instance, "conductor")? {
            stated.push((instance, ends));
        }
    }
    if stated.is_empty() {
        return Ok(vec![]);
    }
    let tables = Tables::new(design);
    let mut found: Vec<Conductor> = Vec::with_capacity(stated.len());
    for (instance, ends) in &stated {
        // A conductor carries one circuit between two places: a wire, a
        // core, a screen, a tube. A module carries several or none; how a
        // wire's ends are finished is a termination, not a module around it.
        if instance.kind == InstanceKind::Module {
            return Err(refuse(
                instance,
                "a conductor is a component with two pins; a module is not one",
            ));
        }
        let (a, b) = tables.component(instance, ends)?;
        found.push(Conductor {
            instance: instance.path.clone(),
            a,
            b,
            attributes: instance.attributes.clone(),
        });
    }
    found.sort_by(|a, b| a.instance.cmp(&b.instance));
    Ok(found)
}
