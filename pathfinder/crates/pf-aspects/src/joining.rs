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
//! through a module net whose every port is a `construction` port, one
//! joined by mounting (power contacts, a bridge's shaft), or through a rail
//! at a stated potential, which joins the feet of the parts on it. Ports in
//! one group are interchangeable places to land a conductor.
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
                    if classes.contains_key(crate::PROTECTIVE_EARTH) {
                        format!(
                            "one node carries {}: a circuit bonded to earth stays a net of its own, \
                             joined to PE through a part that opens between them, `Bond(zero_v, pe, \
                             via = x9)`",
                            stated.join(" and ")
                        )
                    } else {
                        format!("one node carries {}", stated.join(" and "))
                    },
                ));
            }
        }
    }
    (carried, findings)
}

/// Groups: ports joined through a part's own net, through a module net
/// that only construction ports sit on, or through a rail at a stated
/// potential, by the feet of the parts on it. Named by their smallest port;
/// a port joined to nothing is a group of one.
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
    // A rail at a stated potential joins the feet of every part on it; a
    // rail that states none joins nothing.
    let feet = crate::feet(design);
    for rail in crate::rails(design)
        .iter()
        .filter(|r| r.potential.is_some())
    {
        let on: Vec<usize> = (crate::feet_on(&feet, rail).iter())
            .filter_map(|(_, foot)| at.get(foot.as_str()).copied())
            .collect();
        for pair in on.windows(2) {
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

/// Names in a sentence: `X1`, `X1 and X2`, `X1, X2 and X3`.
fn and(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The same, as a choice: `bridge or rail`.
fn joined_or(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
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
    // What the sheet calls each mounted port: its parameter, else its
    // marking, on the part's name.
    let parameter = |port: &pf_ir::Port| -> String {
        let part = port
            .instance
            .rsplit_once('/')
            .map_or(port.instance.as_str(), |(_, n)| n);
        let given = (parts.get(port.instance.as_str()).copied().flatten())
            .and_then(|ty| design.types.get(ty))
            .and_then(|record| record.get("ports")?.get(&port.name)?.get("parameter"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or(port.name.as_str())
            .to_owned();
        format!("{part}.{given}")
    };
    let mut given: Vec<String> = on.iter().map(|p| parameter(p)).collect();
    given.dedup();
    let param = given[0].rsplit_once('.').map_or("", |(_, p)| p).to_owned();
    let lands = if loose.len() == 1 {
        "a conductor lands on"
    } else {
        "conductors land on"
    };
    let mut cause = format!(
        "mounting joins {} by their contacts, side by side, only on a net nothing else is on, and \
         {net_name} also has {}, which {lands}",
        listed(&on),
        listed(&loose),
    );
    // A part whose own metal joins a point on this net to ports it mounts
    // by, a PE block's foot, joins the mounted ports' own net back to this
    // one. Where the sheet already gave one of those a net, that is the
    // net to give them.
    let mut feet: Vec<&pf_ir::Port> = vec![];
    for port in &loose {
        let found = (design.nets.iter())
            .filter(|own| own.owner == port.instance && own.ports.contains(&port.id))
            .flat_map(|own| own.ports.iter())
            .filter_map(|id| design.ports.iter().find(|p| p.id == *id))
            .filter(|p| p.net != net && mounted(p));
        for foot in found {
            if !feet.iter().any(|f| f.id == foot.id) {
                feet.push(foot);
            }
        }
    }
    let named_net = |foot: &pf_ir::Port| {
        let part = foot
            .instance
            .rsplit_once('/')
            .map_or(foot.instance.as_str(), |(_, n)| n);
        (design.nets.iter())
            .find(|n| n.id == foot.net)
            .filter(|n| n.name != format!("{part}.{}", foot.name))
            .map(|n| n.name.clone())
    };
    let part_of = |foot: &pf_ir::Port| {
        let named = parameter(foot);
        named
            .rsplit_once('.')
            .map_or(named.clone(), |(p, _)| p.to_owned())
    };
    match feet.iter().find_map(|foot| Some((foot, named_net(foot)?))) {
        Some((foot, rail)) => {
            cause += &format!(
                ": put {} on {rail}, the net {} is on, which {}'s own metal joins to {net_name}",
                and(&given),
                parameter(foot),
                part_of(foot),
            );
        }
        None => {
            cause += &format!(
                ": put {} on another net, or give {} a net of their own, `rail = Net()` and \
                 `{param} = rail`",
                listed(&loose),
                and(&given)
            );
            if let Some(first) = feet.first() {
                let ports: Vec<String> = (feet.iter())
                    .filter(|f| f.instance == first.instance)
                    .map(|f| {
                        parameter(f)
                            .rsplit_once('.')
                            .map_or(String::new(), |(_, p)| p.to_owned())
                    })
                    .collect();
                cause += &format!(
                    ", and give it to {}'s {} as well, which its own metal joins to {net_name}",
                    part_of(first),
                    joined_or(&ports)
                );
            }
        }
    }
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
