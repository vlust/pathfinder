//! How parts join their ports, and what that gives: the class each node
//! carries, and groups.
//!
//! A part joins ports only where they are the same metal or the same volume,
//! by a net of its own: a terminal's clamps, a tee's branches. A fuse joins
//! nothing, so the ports either side of it are two nodes, and the node is the
//! only thing derived from joining.
//!
//! A net class belongs to the node its net is part of: one node carrying two
//! classes is a finding.
//!
//! A **group** is ports joined without a conductor: through a part's own net,
//! or through a module net whose every port is a `construction` port, one
//! joined by mounting (power contacts, a rail foot). Ports in one group are
//! interchangeable places to land a conductor.
use std::collections::{BTreeMap, BTreeSet};

use pf_ir::{Design, InstanceKind, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{AspectError, Finding, Outcome};

/// What a component type says about how it is mounted: the ports joined by
/// mounting rather than by a conductor, a key of a type record this crate
/// owns.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Joining {
    /// Ports joined by mounting rather than by a conductor.
    pub construction: BTreeSet<String>,
}

impl TryFrom<&Value> for Joining {
    type Error = AspectError;
    fn try_from(record: &Value) -> Result<Self, AspectError> {
        let construction = match record.get("construction") {
            None => BTreeSet::new(),
            Some(value) => Vec::<String>::deserialize(value)
                .map_err(|_| AspectError::new("construction", "expected a list of port names"))?
                .into_iter()
                .collect(),
        };
        if let Some(ports) = record.get("ports").and_then(Value::as_object) {
            if let Some(port) = construction.iter().find(|port| !ports.contains_key(*port)) {
                return Err(AspectError::new(
                    "construction",
                    format!("port {port} is not a port of the type"),
                ));
            }
        }
        Ok(Self { construction })
    }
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

/// The type of each component.
fn components(design: &Design) -> BTreeMap<&str, Option<&str>> {
    (design.instances.iter())
        .filter(|i| i.kind == InstanceKind::Component)
        .map(|i| (i.path.as_str(), i.ty.as_deref()))
        .collect()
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

/// The class each node carries, by node id, where one of its nets states
/// one, and a finding for each node that carries two.
pub fn classes(design: &Design, nodes: &[Node]) -> (BTreeMap<String, String>, Vec<Finding>) {
    let class_of: BTreeMap<&str, &str> = (design.nets.iter())
        .filter_map(|net| Some((net.id.as_str(), net.class.as_deref()?)))
        .collect();
    let index = design.index();
    let mut carried = BTreeMap::new();
    let mut findings = vec![];
    for node in nodes {
        let mut classes: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for net in &node.nets {
            if let Some(class) = class_of.get(net.as_str()) {
                classes.entry(class).or_default().push(net);
            }
        }
        match classes.len() {
            0 => {}
            1 => {
                carried.insert(node.id.clone(), classes.keys().next().unwrap().to_string());
            }
            _ => {
                let stated: Vec<String> = (classes.iter())
                    .map(|(class, on)| format!("{class} ({})", on.join(", ")))
                    .collect();
                let subjects = classes
                    .values()
                    .flatten()
                    .map(|id| (*id).to_owned())
                    .collect();
                findings.push(Finding::new(
                    &index,
                    "net-class",
                    &node.id,
                    Outcome::Fail,
                    subjects,
                    format!("one node carries {}", stated.join(" and ")),
                ));
            }
        }
    }
    (carried, findings)
}

/// Groups: ports joined through a part's own net, or through a module net
/// that only construction ports sit on. Named by their smallest port; a port joined to nothing is a group
/// of one.
pub fn groups(design: &Design) -> Result<Vec<Group>, AspectError> {
    let joining = joining(design)?;
    let parts = components(design);
    let type_of = |instance: &str| parts.get(instance).copied().flatten();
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
            Some(_) => net.ports.iter().map(|p| at[p.as_str()]).collect(),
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

/// Why a net that would be joined by mounting is not, in words, or none.
///
/// Mounting joins the ports of a module net only while every port on it is
/// one joined by mounting (a rail foot, a power contact), as [`groups`]
/// says. A port on it that is not, a clamp given the rail's net, keeps the
/// mounting from joining any of them, and the net then needs conductors
/// that nothing derives. This names that port, and says where its own part
/// already joins it to the net through a mounted port. A net with fewer
/// than two mounted ports, or none that is not, has no such cause.
pub fn unmounted(design: &Design, net: &str) -> Result<Option<String>, AspectError> {
    let joining = joining(design)?;
    let parts = components(design);
    if parts.contains_key(
        (design.nets.iter())
            .find(|n| n.id == net)
            .map_or("", |n| n.owner.as_str()),
    ) {
        return Ok(None);
    }
    let mounted = |port: &pf_ir::Port| {
        (parts.get(port.instance.as_str()).copied().flatten())
            .and_then(|ty| joining.get(ty))
            .is_some_and(|j| j.construction.contains(&port.name))
    };
    let (on, loose): (Vec<&pf_ir::Port>, Vec<&pf_ir::Port>) = (design.ports.iter())
        .filter(|p| p.net == net)
        .partition(|p| mounted(p));
    if on.len() < 2 || loose.is_empty() {
        return Ok(None);
    }
    let name = |port: &pf_ir::Port| {
        let part = port
            .instance
            .rsplit_once('/')
            .map_or(port.instance.as_str(), |(_, n)| n);
        format!("{part}:{}", port.name)
    };
    let net_name = (design.nets.iter())
        .find(|n| n.id == net)
        .map_or(net, |n| n.name.as_str());
    let listed = |ports: &[&pf_ir::Port]| match ports {
        [one] => name(one),
        [first, rest @ ..] => format!("{} and {} more", name(first), rest.len()),
        [] => String::new(),
    };
    // A loose port its own part joins to a mounted port on this net.
    let already: Vec<(String, String)> = (loose.iter())
        .filter_map(|port| {
            let through = (design.nets.iter())
                .filter(|own| own.owner == port.instance && own.ports.contains(&port.id))
                .flat_map(|own| own.ports.iter())
                .find_map(|id| on.iter().find(|p| p.id == *id))?;
            Some((name(port), name(through)))
        })
        .collect();
    let mut cause = if let [one] = &loose[..] {
        format!(
            "mounting joins the ports on {net_name} ({}) only while every port on it is joined by \
             mounting, and {} is a point a conductor lands on: put it on another net",
            listed(&on),
            name(one)
        )
    } else {
        format!(
            "mounting joins the ports on {net_name} ({}) only while every port on it is joined by \
             mounting, and {} are points conductors land on: put them on other nets",
            listed(&on),
            listed(&loose)
        )
    };
    match &already[..] {
        [] => {}
        [(port, through)] => {
            cause +=
                &format!("; its own part joins {port} to {net_name} already, through {through}")
        }
        _ => {
            cause += &format!(
                "; their own parts join {} to {net_name} already",
                already
                    .iter()
                    .map(|(port, _)| port.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    }
    Ok(Some(cause))
}
