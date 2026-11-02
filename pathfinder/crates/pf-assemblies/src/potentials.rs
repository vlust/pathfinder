//! Potentials and groups: two ways of cutting a node, both derived from what
//! component types say about how they join their pins.
//!
//! A **potential** is a node split at every part whose type `separates` its
//! own net: a fuse joins its two sides, so the node runs through it, but the
//! two sides are different potentials. A net class belongs to a potential.
//!
//! A **group** is ports joined without a conductor: through a part's own net,
//! or through a module net whose every port is a `construction` port, one
//! joined by mounting (power contacts, a rail foot). Points in one group are
//! interchangeable places to land a wire.
use std::collections::{BTreeMap, BTreeSet};

use pf_ir::{Design, InstanceKind, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{aspect, AspectError, ConductorEnds, Finding, Outcome};

/// What a component type says about how it joins its pins: the two keys of
/// a type record this crate owns.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Joining {
    /// Its own net joins two sides that are different potentials: a fuse.
    pub separates: bool,
    /// Pins joined by mounting rather than by a conductor.
    pub construction: BTreeSet<String>,
}

impl TryFrom<&Value> for Joining {
    type Error = AspectError;
    fn try_from(record: &Value) -> Result<Self, AspectError> {
        let separates = match record.get("separates") {
            None => false,
            Some(Value::Bool(value)) => *value,
            Some(_) => return Err(AspectError::new("separates", "expected true or false")),
        };
        let construction = match record.get("construction") {
            None => BTreeSet::new(),
            Some(value) => Vec::<String>::deserialize(value)
                .map_err(|_| AspectError::new("construction", "expected a list of pin names"))?
                .into_iter()
                .collect(),
        };
        if let Some(pins) = record.get("pins").and_then(Value::as_object) {
            if let Some(pin) = construction.iter().find(|pin| !pins.contains_key(*pin)) {
                return Err(AspectError::new(
                    "construction",
                    format!("pin {pin} is not a pin of the type"),
                ));
            }
        }
        Ok(Self {
            separates,
            construction,
        })
    }
}

/// Each component type's joining, by type name.
pub fn joining(design: &Design) -> Result<BTreeMap<&str, Joining>, AspectError> {
    (design.types.iter())
        .map(|(name, record)| {
            Joining::try_from(record)
                .map(|joining| (name.as_str(), joining))
                .map_err(|error| error.on(&format!("type {name}")))
        })
        .collect()
}

/// One potential: the ports and nets it joins, the node it is part of, and
/// what it carries when one of its nets says so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Potential {
    pub id: String,
    pub node: String,
    pub nets: Vec<String>,
    pub ports: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
}

/// Ports joined without a conductor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub ports: Vec<String>,
}

struct Sets(Vec<usize>);
impl Sets {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }
    fn find(&mut self, i: usize) -> usize {
        let parent = self.0[i];
        if parent == i {
            return i;
        }
        let root = self.find(parent);
        self.0[i] = root;
        root
    }
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a.max(b)] = a.min(b);
    }
}

/// The type of each component, and whether it is a conductor.
fn components(design: &Design) -> Result<BTreeMap<&str, (Option<&str>, bool)>, AspectError> {
    let mut out = BTreeMap::new();
    for instance in (design.instances.iter()).filter(|i| i.kind == InstanceKind::Component) {
        let conductor = aspect::<ConductorEnds>(instance, "conductor")?.is_some();
        out.insert(instance.path.as_str(), (instance.ty.as_deref(), conductor));
    }
    Ok(out)
}

/// Potentials, one per set of nets joined through everything but a
/// separating part's own net, and a finding for each that carries two
/// classes. Named like nodes, by their smallest module-owned net.
pub fn potentials(
    design: &Design,
    nodes: &[Node],
) -> Result<(Vec<Potential>, Vec<Finding>), AspectError> {
    let joining = joining(design)?;
    let parts = components(design)?;
    let separates = |owner: &str| {
        parts
            .get(owner)
            .and_then(|(ty, _)| joining.get((*ty)?))
            .is_some_and(|j| j.separates)
    };
    let mut nets: Vec<_> = design.nets.iter().collect();
    nets.sort_by(|a, b| a.id.cmp(&b.id));
    let at: BTreeMap<&str, usize> = (nets.iter().enumerate())
        .map(|(i, net)| (net.id.as_str(), i))
        .collect();
    let sits: BTreeMap<&str, usize> = (design.ports.iter())
        .map(|p| (p.id.as_str(), at[p.net.as_str()]))
        .collect();
    let mut sets = Sets::new(nets.len());
    for (i, net) in nets.iter().enumerate() {
        // A fuse's net separates two potentials; a relay contact's or a
        // valve's joins only in a state, and a potential is always.
        if separates(&net.owner) || net.when.is_some() {
            continue;
        }
        for port in &net.ports {
            sets.join(i, sits[port.as_str()]);
        }
    }
    let node_of: BTreeMap<&str, &str> = (nodes.iter())
        .flat_map(|node| {
            node.nets
                .iter()
                .map(move |net| (net.as_str(), node.id.as_str()))
        })
        .collect();
    let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..nets.len() {
        members.entry(sets.find(i)).or_default().push(i);
    }
    let mut ports: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for port in &design.ports {
        let root = sets.find(sits[port.id.as_str()]);
        ports.entry(root).or_default().push(port.id.clone());
    }
    let index = design.index();
    let index = &index;
    let mut potentials = vec![];
    let mut findings = vec![];
    for (root, members) in members {
        // A fuse's own net is what separates two potentials; it is part of
        // neither.
        if members
            .iter()
            .all(|&i| separates(&nets[i].owner) || nets[i].when.is_some())
        {
            continue;
        }
        let module = |i: &&usize| index.is(&nets[**i].owner, InstanceKind::Module);
        let first = members.iter().find(module).unwrap_or(&members[0]);
        let id = format!("potential:{}", nets[*first].id);
        let mut classes: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for &i in &members {
            if let Some(class) = &nets[i].class {
                classes.entry(class).or_default().push(&nets[i].id);
            }
        }
        if classes.len() > 1 {
            let stated: Vec<String> = (classes.iter())
                .map(|(class, on)| format!("{class} ({})", on.join(", ")))
                .collect();
            let subjects = classes
                .values()
                .flatten()
                .map(|id| (*id).to_owned())
                .collect();
            findings.push(Finding::new(
                index,
                "net-class",
                &id,
                Outcome::Fail,
                subjects,
                format!("one potential carries {}", stated.join(" and ")),
            ));
        }
        let mut ports = ports.remove(&root).unwrap_or_default();
        ports.sort();
        potentials.push(Potential {
            node: node_of[nets[*first].id.as_str()].to_owned(),
            class: (classes.len() == 1).then(|| classes.keys().next().unwrap().to_string()),
            nets: members.iter().map(|&i| nets[i].id.clone()).collect(),
            ports,
            id,
        });
    }
    potentials.sort_by(|a, b| a.id.cmp(&b.id));
    Ok((potentials, findings))
}

/// Groups: ports joined through a part's own net (not a conductor's, not a
/// separating part's), or through a module net that only construction ports
/// sit on. Named by their smallest port; a port joined to nothing is a group
/// of one.
pub fn groups(design: &Design) -> Result<Vec<Group>, AspectError> {
    let joining = joining(design)?;
    let parts = components(design)?;
    let type_of = |instance: &str| parts.get(instance).and_then(|(ty, _)| *ty);
    let construction = |port: &pf_ir::Port| {
        type_of(&port.instance)
            .and_then(|ty| joining.get(ty))
            .is_some_and(|j| j.construction.contains(&port.name))
    };
    let mut ports: Vec<&pf_ir::Port> = design.ports.iter().collect();
    ports.sort_by(|a, b| a.id.cmp(&b.id));
    let at: BTreeMap<&str, usize> = (ports.iter().enumerate())
        .map(|(i, port)| (port.id.as_str(), i))
        .collect();
    let mut sets = Sets::new(ports.len());
    let mut on: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, port) in ports.iter().enumerate() {
        on.entry(port.net.as_str()).or_default().push(i);
    }
    for net in &design.nets {
        let joined: Vec<usize> = match parts.get(net.owner.as_str()) {
            Some((ty, conductor)) => {
                let separating = ty
                    .and_then(|ty| joining.get(ty))
                    .is_some_and(|j| j.separates);
                if *conductor || separating || net.when.is_some() {
                    continue;
                }
                net.ports.iter().map(|p| at[p.as_str()]).collect()
            }
            None => {
                let here = on.get(net.id.as_str()).cloned().unwrap_or_default();
                if here.len() < 2 || !here.iter().all(|&i| construction(ports[i])) {
                    continue;
                }
                here
            }
        };
        for pair in joined.windows(2) {
            sets.join(pair[0], pair[1]);
        }
    }
    let mut members: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (i, port) in ports.iter().enumerate() {
        members
            .entry(sets.find(i))
            .or_default()
            .push(port.id.clone());
    }
    Ok(members
        .into_values()
        .map(|ports| Group {
            id: format!("group:{}", ports[0]),
            ports,
        })
        .collect())
}
