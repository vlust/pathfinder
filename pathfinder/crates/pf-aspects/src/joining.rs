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

/// The ports mounting joins on each module net, by net id, as runs: each
/// run is ports that touch, so mounting joins them.
///
/// Mounting joins the mounted ports of a net among themselves, whatever
/// else is on it: a clamp a conductor lands on shares the net, and its own
/// part joins it to a mounted port where its type says so. Two parts on a
/// rail touch side by side, so their mounted ports on one net join only
/// while no part stands between them that has none on it: the power
/// contacts of a terminal block run from one end of a segment to the other.
/// A part not on a rail, a bridge, a pin busbar, a gland plate, is fitted
/// into what it joins, and joins every mounted port on its net, and so does
/// a part every port of which is mounted, a jumper bar, wherever it is
/// placed; so does every part of a sheet whose layout places nothing on a
/// rail. A net that only mounted ports are on, one the sheet gave them of
/// their own, is one run as it always was: what stands between them is the
/// sheet's to know. A net with fewer than two mounted ports has no run.
fn runs<'d>(
    design: &'d Design,
    mounted: impl Fn(&pf_ir::Port) -> bool,
) -> BTreeMap<&'d str, Vec<Run<'d>>> {
    let parts = components(design);
    // Where each part stands: its rail and its place along it, among the
    // things placed on it.
    let rails = crate::rails(design);
    let mut stands: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (r, rail) in rails.iter().enumerate() {
        for (i, placed) in rail.parts.iter().enumerate() {
            for part in parts.keys() {
                if pf_ir::within(part, placed) {
                    stands.entry(part).or_insert((r, i));
                }
            }
        }
    }
    let mut on: BTreeMap<&str, Vec<&pf_ir::Port>> = BTreeMap::new();
    // Nets a port that is not mounted is on, and parts with such a port.
    let mut wired: BTreeSet<&str> = BTreeSet::new();
    let mut loose: BTreeSet<&str> = BTreeSet::new();
    for port in &design.ports {
        if mounted(port) {
            on.entry(port.net.as_str()).or_default().push(port);
        } else {
            wired.insert(port.net.as_str());
            loose.insert(port.instance.as_str());
        }
    }
    let owned_by_part: BTreeSet<&str> = (design.nets.iter())
        .filter(|n| parts.contains_key(n.owner.as_str()))
        .map(|n| n.id.as_str())
        .collect();
    let mut out = BTreeMap::new();
    for (net, ports) in on {
        if ports.len() < 2 || owned_by_part.contains(net) {
            continue;
        }
        let fitted = (ports.iter()).any(|p| {
            !stands.contains_key(p.instance.as_str()) || !loose.contains(p.instance.as_str())
        });
        if fitted || !wired.contains(net) {
            out.insert(net, vec![Run { ports, rail: None }]);
            continue;
        }
        let mut sorted = ports;
        sorted.sort_by_key(|p| (stands[p.instance.as_str()], p.id.clone()));
        let mut runs: Vec<Run> = vec![];
        let mut last: Option<(usize, usize)> = None;
        for port in sorted {
            let (r, i) = stands[port.instance.as_str()];
            let touches = last.is_some_and(|(lr, li)| lr == r && i <= li + 1);
            match runs.last_mut() {
                Some(run) if touches => {
                    run.ports.push(port);
                    if let Some(rail) = &mut run.rail {
                        rail.2 = i;
                    }
                }
                _ => runs.push(Run {
                    ports: vec![port],
                    rail: Some((r, i, i)),
                }),
            }
            last = Some((r, i));
        }
        out.insert(net, runs);
    }
    out
}

/// Ports mounting joins, side by side: where they stand, as the rail and
/// the first and last place along it, for a run on a rail.
struct Run<'d> {
    ports: Vec<&'d pf_ir::Port>,
    rail: Option<(usize, usize, usize)>,
}

/// Groups: ports joined through a part's own net, through mounting (the
/// mounted ports of a module net that touch, see [`runs`]), or through a
/// rail at a stated potential, by the feet of the parts on it. Named by
/// their smallest port; a port joined to nothing is a group of one.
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
    for net in design
        .nets
        .iter()
        .filter(|n| parts.contains_key(n.owner.as_str()))
    {
        let joined: Vec<usize> = net.ports.iter().map(|p| at[p.as_str()]).collect();
        for pair in joined.windows(2) {
            sets.join(pair[0], pair[1]);
        }
    }
    for run in runs(design, construction).values().flatten() {
        for pair in run.ports.windows(2) {
            sets.join(at[pair[0].id.as_str()], at[pair[1].id.as_str()]);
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

/// Why the ports mounting joins on a net are not all one, in words, or
/// none: they stand in two or more runs (see [`runs`]), apart on one rail
/// or on two. Each run is named by its parts, and what stands between
/// two runs on one rail is named, so the sheet sees which contacts do not
/// touch and why.
pub fn unmounted(design: &Design, net: &str) -> Result<Option<String>, AspectError> {
    let joining = joining(design)?;
    let parts = components(design);
    let mounted = |port: &pf_ir::Port| {
        (parts.get(port.instance.as_str()).copied().flatten())
            .and_then(|ty| joining.get(ty))
            .is_some_and(|j| j.construction.contains(&port.name))
    };
    let mut all = runs(design, mounted);
    let Some(runs) = all.remove(net).filter(|runs| runs.len() > 1) else {
        return Ok(None);
    };
    let rails = crate::rails(design);
    let short = |path: &str| path.rsplit_once('/').map_or(path, |(_, n)| n).to_owned();
    let net_name = (design.nets.iter())
        .find(|n| n.id == net)
        .map_or(net, |n| n.name.as_str());
    // Each pair of runs side by side in rail order: what stands between
    // them on one rail, or the two rails.
    let mut why: Vec<String> = vec![];
    for k in 1..runs.len() {
        let (Some((ra, _, last)), Some((rb, first, _))) = (runs[k - 1].rail, runs[k].rail) else {
            continue;
        };
        let left = short(&runs[k - 1].ports.last().unwrap().instance);
        let right = short(&runs[k].ports[0].instance);
        if ra == rb {
            let between: Vec<String> = (rails[ra].parts[last + 1..first].iter())
                .map(|p| short(p))
                .collect();
            why.push(format!(
                "{} {} between {left} and {right} with no port on {net_name}",
                and(&between),
                if between.len() == 1 {
                    "stands"
                } else {
                    "stand"
                },
            ));
        } else {
            why.push(format!(
                "{left} is on {} and {right} on {}",
                rails[ra].named(),
                rails[rb].named()
            ));
        }
    }
    Ok(Some(format!(
        "mounting joins the ports of a net only where their parts stand side by side: {}; stand them \
         side by side on one rail, or a {} joins them",
        why.join(", and "),
        crate::words("electrical").built(),
    )))
}
