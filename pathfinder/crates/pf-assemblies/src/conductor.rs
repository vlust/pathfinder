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

/// The aspect as stored: what the circuit runs between. For a component,
/// the names of two of its pins; for a module, the nets of two of its io.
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
    /// The pin or io field the conductor calls this end.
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
    /// The nearest conductor this one is part of: the wire inside a wire
    /// with ferrules. A connection table lists the ones that have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<String>,
    /// The instance's attributes. A conductor that contains exactly one
    /// conductor reads that one's through, under its own.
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
    children: HashMap<&'a str, Vec<&'a Instance>>,
}

impl<'a> Tables<'a> {
    fn new(design: &'a Design) -> Self {
        let mut tables = Tables {
            ports_of: HashMap::new(),
            on_net: HashMap::new(),
            nets_of: HashMap::new(),
            children: HashMap::new(),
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
        for instance in &design.instances {
            if let Some(parent) = &instance.parent {
                tables.children.entry(parent).or_default().push(instance);
            }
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

    /// A module's two ends: its only two io fields, each one net, one node
    /// through what the module contains. The aspect names each end by its
    /// net, as a sheet that passes the io itself has it written; the end is
    /// called by the io field that net is.
    fn module(&self, instance: &Instance, ends: &ConductorEnds) -> Result<(End, End), AspectError> {
        let missing = |end: &str, net: &str| {
            refuse(
                instance,
                format!("end {end} is {net:?}, which is not one of this module's io nets"),
            )
        };
        // A parent may land both ends on one net. The two io are then told
        // apart by their order, which changes nothing about where they land.
        let (a, _) = (instance.io.iter())
            .find(|(_, net)| **net == ends.a)
            .ok_or_else(|| missing("a", &ends.a))?;
        let (b, _) = (instance.io.iter().rev())
            .find(|(_, net)| **net == ends.b)
            .ok_or_else(|| missing("b", &ends.b))?;
        if a == b {
            return Err(refuse(
                instance,
                format!("both ends are io {a}; a conductor has two"),
            ));
        }
        if instance.io.len() != 2 {
            return Err(refuse(
                instance,
                format!(
                    "a conductor carries one circuit between two ends, and this module's io is {}",
                    instance
                        .io
                        .keys()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
        if !self.joined_inside(instance, &ends.a, &ends.b) {
            return Err(refuse(
                instance,
                format!("nothing inside joins {a} to {b}, so nothing is conducted"),
            ));
        }
        Ok((
            self.end(a, &ends.a, &instance.path),
            self.end(b, &ends.b, &instance.path),
        ))
    }

    /// Whether two nets are one node counting only what `module` contains:
    /// its descendants' ports and their own nets. What the nets meet outside
    /// the module says nothing about the module.
    fn joined_inside(&self, module: &Instance, a: &str, b: &str) -> bool {
        let mut sets = Sets::default();
        let mut pending = vec![module];
        while let Some(instance) = pending.pop() {
            let path = instance.path.as_str();
            pending.extend(self.children.get(path).into_iter().flatten());
            for port in self.ports_of.get(path).into_iter().flatten() {
                sets.union(&port.id, &port.net);
            }
            if instance.kind == InstanceKind::Component {
                for net in self.nets_of.get(path).into_iter().flatten() {
                    for port in net.ports.iter().skip(1) {
                        sets.union(&net.ports[0], port);
                    }
                }
            }
        }
        sets.find(a) == sets.find(b)
    }
}

/// Union-find over names, small enough to live beside its one user.
#[derive(Default)]
struct Sets<'a> {
    ids: HashMap<&'a str, usize>,
    parent: Vec<usize>,
}

impl<'a> Sets<'a> {
    fn find(&mut self, name: &'a str) -> usize {
        let next = self.parent.len();
        let mut at = *self.ids.entry(name).or_insert(next);
        if at == next {
            self.parent.push(next);
        }
        while self.parent[at] != at {
            self.parent[at] = self.parent[self.parent[at]];
            at = self.parent[at];
        }
        at
    }

    fn union(&mut self, a: &'a str, b: &'a str) {
        let (a, b) = (self.find(a), self.find(b));
        self.parent[a] = b;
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
        let (a, b) = match instance.kind {
            InstanceKind::Component => tables.component(instance, ends)?,
            InstanceKind::Module => tables.module(instance, ends)?,
        };
        found.push(Conductor {
            instance: instance.path.clone(),
            a,
            b,
            inside: None,
            attributes: instance.attributes.clone(),
        });
    }
    found.sort_by(|a, b| a.instance.cmp(&b.instance));

    // The nearest conductor each one is part of, then, deepest first, the
    // attributes a conductor reads through from the only one it contains.
    let at: HashMap<String, usize> = found
        .iter()
        .enumerate()
        .map(|(i, c)| (c.instance.clone(), i))
        .collect();
    let mut contains: Vec<Vec<usize>> = vec![vec![]; found.len()];
    for (i, conductor) in found.iter_mut().enumerate() {
        let mut path = conductor.instance.as_str();
        while let Some((parent, _)) = path.rsplit_once('/') {
            if let Some(&outer) = at.get(parent) {
                conductor.inside = Some(parent.to_owned());
                contains[outer].push(i);
                break;
            }
            path = parent;
        }
    }
    let mut deepest: Vec<usize> = (0..found.len()).collect();
    deepest.sort_by_key(|&i| std::cmp::Reverse(found[i].instance.matches('/').count()));
    for outer in deepest {
        if let [inner] = contains[outer][..] {
            let mut read = found[inner].attributes.clone();
            read.append(&mut found[outer].attributes);
            found[outer].attributes = read;
        }
    }
    Ok(found)
}
