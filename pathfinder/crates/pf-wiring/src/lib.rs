//! Wiring by rule: the conductors a sheet did not state, derived from the
//! potentials it did.
//!
//! A sheet says which points share a potential. Inside an assembly with a
//! wiring policy, a module net whose points fall into two or more groups
//! (points joined without a conductor, see `pf_assemblies::groups`) needs
//! wires: one end on a free landing point of each group, joined as a star
//! from a hub or as a chain. The net is replaced by one joint net per point a
//! wire lands on, and each wire is an instance of the policy's wire type, the
//! same record an authored wire is, marked as derived by this tool.
//!
//! The pass is trusted because one check runs after it: the derived design
//! has the nodes of the sheet, port for port, once its own wires are set
//! aside. Realization only ever splits a net into joints joined by wires, so
//! any difference is a bug in the pass, never a property of the design.
//!
//! What is left alone: a net any conductor already lands on (the sheet wired
//! it), a net with a mating face on it (a mate is physical by mating), a net
//! some module's io names (where the outside conductor enters is design 15's
//! question), and every net outside an assembly with a policy.
use std::collections::{BTreeMap, BTreeSet};

use pf_assemblies::{
    aspect, groups, landings, potentials, AspectError, ConductorEnds, Finding, Mating, Outcome,
    Part,
};
use pf_ir::{Design, InstanceKind, Net, Port, Provenance};
use serde::Deserialize;
use serde_json::{json, Value};

/// The name this tool's derived records and values carry.
pub const TOOL: &str = "pf-wiring";

#[derive(Debug, Clone, Deserialize)]
struct Described {
    #[serde(rename = "type")]
    ty: Value,
    #[serde(default)]
    aspects: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Strategy {
    Star { hub: String },
    Chain,
}

mod terminate;
pub use terminate::{terminate, terminate_locked};

/// One part a policy may choose: the form it serves and the conductor size.
#[derive(Debug, Clone, Deserialize)]
struct Entry {
    form: String,
    #[serde(default)]
    gauge: Option<Value>,
    part: Value,
}

fn ferrule_if_stranded() -> String {
    "ferrule-if-stranded".into()
}

/// The `wiring` aspect, as `WiringPolicy(...)` writes it.
#[derive(Debug, Clone, Deserialize)]
struct Policy {
    #[serde(default = "ferrule_if_stranded")]
    ends: String,
    #[serde(default)]
    catalogue: Vec<Entry>,
    wire: Described,
    gauge: Value,
    #[serde(default)]
    colour: BTreeMap<String, String>,
    #[serde(default)]
    default_colour: Option<String>,
    strategy: Strategy,
    designators: String,
}

/// What a lock file is called beside the sheet whose assemblies it pins:
/// `cabinet.star` has `cabinet.wiring.lock.json`.
pub const LOCK_SUFFIX: &str = ".wiring.lock.json";

/// One wire as built: its two end points, relative to the module that owns
/// it, and the name and values it was given.
#[derive(Debug, Clone, PartialEq, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedWire {
    pub name: String,
    pub a: String,
    pub b: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    pub gauge: Value,
}

/// The wiring a sheet's assemblies were built with. `pf lock` writes it from
/// a build; every later build reads it as input, keeps the names and values
/// of the wires the rule still derives, and reports every difference.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    pub wires: Vec<LockedWire>,
    /// How each derived wire's ends were finished: a catalogue that would now
    /// pick another part is a finding, never a new part on the shop floor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terminations: Vec<LockedTermination>,
}

/// One termination as built, at a contact, its ends and the contact relative
/// to the module that owns them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedTermination {
    pub at: String,
    pub ends: Vec<String>,
    pub form: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Value>,
}

impl Lock {
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }
}

/// The two ends of a wire as a key, the smaller first, relative to `module`.
fn ends(module: &str, a: &str, b: &str) -> (String, String) {
    let relative = |p: &str| {
        p.strip_prefix(module)
            .map_or(p, |r| r.trim_start_matches('/'))
            .to_owned()
    };
    let (a, b) = (relative(a), relative(b));
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

/// The lock for `module` as this design has it wired.
pub fn lock_of(design: &Design, module: &str) -> Lock {
    let derived = Some(Provenance::Derived { tool: TOOL.into() });
    let mut wires = vec![];
    for instance in design
        .instances
        .iter()
        .filter(|i| i.parent.as_deref() == Some(module))
    {
        if instance.origin != derived
            && !instance
                .provenance
                .values()
                .any(|p| matches!(p, Provenance::Input { source } if source.ends_with(LOCK_SUFFIX)))
        {
            continue;
        }
        let end = |pin: &str| {
            let net = &design
                .ports
                .iter()
                .find(|p| p.id == format!("{}:{pin}", instance.path))?
                .net;
            design
                .ports
                .iter()
                .find(|p| p.net == *net && p.instance != instance.path)
                .map(|p| p.id.clone())
        };
        let (Some(a), Some(b)) = (end("a"), end("b")) else {
            continue;
        };
        let (a, b) = ends(module, &a, &b);
        wires.push(LockedWire {
            name: instance.name().to_owned(),
            a,
            b,
            colour: instance
                .attributes
                .get("colour")
                .and_then(Value::as_str)
                .map(str::to_owned),
            gauge: instance
                .attributes
                .get("gauge")
                .cloned()
                .unwrap_or(Value::Null),
        });
    }
    wires.sort_by(|x, y| (&x.a, &x.b, &x.name).cmp(&(&y.a, &y.b, &y.name)));
    let relative = |p: &str| {
        p.strip_prefix(module)
            .map_or(p, |r| r.trim_start_matches('/'))
            .to_owned()
    };
    let mut terminations = vec![];
    let own = design
        .instance(module)
        .and_then(|m| m.aspects.get("terminations"));
    for entry in own.and_then(Value::as_array).into_iter().flatten() {
        let origin = entry.get("origin").and_then(Value::as_str);
        let (Some(at), Some("derived" | "input")) =
            (entry.get("at").and_then(Value::as_str), origin)
        else {
            continue;
        };
        let ends = entry
            .get("ends")
            .and_then(Value::as_array)
            .into_iter()
            .flatten();
        terminations.push(LockedTermination {
            at: relative(at),
            ends: ends.filter_map(Value::as_str).map(relative).collect(),
            form: entry
                .get("form")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            parts: entry
                .get("parts")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
        });
    }
    terminations.sort_by(|x, y| (&x.at, &x.ends).cmp(&(&y.at, &y.ends)));
    Lock {
        wires,
        terminations,
    }
}

/// A wiring aspect that does not say what this tool needs, or a pass that
/// broke the design it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WiringError {
    Aspect(AspectError),
    /// The derived design does not have the nodes of the sheet: a bug in the
    /// pass, reported with the first port whose node changed.
    Equivalence(String),
}

impl std::fmt::Display for WiringError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Aspect(error) => write!(f, "{error}"),
            Self::Equivalence(port) => write!(
                f,
                "wiring changed the circuit at {port}; the derived design must have the nodes of the sheet"
            ),
        }
    }
}

impl From<AspectError> for WiringError {
    fn from(error: AspectError) -> Self {
        Self::Aspect(error)
    }
}

/// The policy each module wires by: its own, or its nearest ancestor's.
pub(crate) fn policies(design: &Design) -> Result<BTreeMap<String, Policy>, WiringError> {
    let index = design.index();
    let mut own = BTreeMap::new();
    for instance in design
        .instances
        .iter()
        .filter(|i| i.kind == InstanceKind::Module)
    {
        if let Some(value) = instance.aspects.get("wiring") {
            let policy = Policy::deserialize(value)
                .map_err(|e| AspectError::new("wiring", e.to_string()))?;
            own.insert(instance.path.clone(), policy);
        }
    }
    let mut out = BTreeMap::new();
    for instance in design
        .instances
        .iter()
        .filter(|i| i.kind == InstanceKind::Module)
    {
        let mut at = Some(instance.path.as_str());
        while let Some(path) = at {
            if let Some(policy) = own.get(path) {
                out.insert(instance.path.clone(), policy.clone());
                break;
            }
            at = index.instance(path).and_then(|i| i.parent.as_deref());
        }
    }
    Ok(out)
}

/// The nodes of a design as sets of ports, leaving out the ports of `skip`.
fn circuit(design: &Design, skip: &BTreeSet<String>) -> Result<BTreeSet<Vec<String>>, WiringError> {
    let nodes = design
        .nodes()
        .map_err(|e| WiringError::Equivalence(e.to_string()))?;
    Ok(nodes
        .into_iter()
        .map(|node| {
            (node.ports.into_iter())
                .filter(|p| !skip.iter().any(|path| p.starts_with(&format!("{path}:"))))
                .collect::<Vec<_>>()
        })
        .filter(|ports| !ports.is_empty())
        .collect())
}

/// A new net of `module`, named `name` or, when that is taken, with a
/// number after it; derived by this tool, carrying the logical net's class.
fn fresh_net(design: &mut Design, module: &str, name: &str, logical: &Net) -> String {
    let mut candidate = name.to_owned();
    let mut n = 1;
    loop {
        let id = format!("{module}/net:{}", pf_ir::escape(&candidate));
        if !design.nets.iter().any(|net| net.id == id) {
            design.nets.push(Net {
                id: id.clone(),
                owner: module.into(),
                domain: logical.domain.clone(),
                class: logical.class.clone(),
                name: candidate,
                origin: Some(Provenance::Derived { tool: TOOL.into() }),
                ports: vec![],
                when: None,
            });
            return id;
        }
        n += 1;
        candidate = format!("{name}~{n}");
    }
}

/// What one logical net becomes: its id, the module that owns it, the wires
/// that replace it, the policy they follow, and the hub group, if a star.
struct Plan<'p>(String, String, Vec<Wire>, &'p Policy, Option<String>);

/// One wire to make: from a point to a point, in a module.
struct Wire {
    from: String,
    to: String,
}

/// Put back the sheet a previous run of [`realize`] wired: every point on
/// the net it was on, and every net it replaced, then forget the wires,
/// joints and values the run derived. A saved build is wired again from its
/// sheet's potentials, never from its own answer.
pub fn restore(design: &mut Design) {
    let mut moves: BTreeMap<String, String> = BTreeMap::new();
    let mut nets: Vec<(String, Value)> = vec![];
    for instance in design.instances.iter_mut() {
        // Terminations the terminate pass made are made again.
        if let Some(Value::Array(items)) = instance.aspects.get_mut("terminations") {
            items.retain(|t| t.get("origin").and_then(Value::as_str) != Some("derived"));
            if items.is_empty() {
                instance.aspects.remove("terminations");
            }
        }
        let Some(Value::Object(realized)) = instance.aspects.remove("realized") else {
            continue;
        };
        for entry in realized.values() {
            for (port, net) in entry
                .get("was")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                moves.insert(port.clone(), net.as_str().unwrap_or_default().to_owned());
            }
            for (id, net) in entry
                .get("nets")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                nets.push((id.clone(), net.clone()));
            }
        }
    }
    for (id, net) in nets {
        if design.nets.iter().any(|n| n.id == id) {
            continue;
        }
        let text = |key: &str| net.get(key).and_then(Value::as_str).map(str::to_owned);
        design.nets.push(Net {
            id,
            owner: text("owner").unwrap_or_default(),
            domain: "electrical".into(),
            class: text("class"),
            name: text("name").unwrap_or_default(),
            origin: None,
            ports: vec![],
            when: None,
        });
    }
    for port in design.ports.iter_mut() {
        if let Some(net) = moves.get(&port.id) {
            port.net = net.clone();
        }
    }
    design.clear_derived(TOOL);
    design.canonicalize();
}

/// Derive the wires every assembly with a policy needs, write them into the
/// design, and check the result against the sheet. Returns what could not be
/// wired, as findings.
pub fn realize(design: &mut Design) -> Result<Vec<Finding>, WiringError> {
    realize_locked(design, &BTreeMap::new(), &BTreeMap::new())
}

/// [`realize`], with where each instance is, in mm, in assemblies that have
/// a measured layout: among free points, a wire lands on the nearest.
pub fn realize_within(
    design: &mut Design,
    positions: &BTreeMap<String, [f64; 2]>,
) -> Result<Vec<Finding>, WiringError> {
    realize_locked(design, positions, &BTreeMap::new())
}

/// [`realize_within`], held to the locks of the modules that have one, by
/// module path, with the file each came from.
pub fn realize_locked(
    design: &mut Design,
    positions: &BTreeMap<String, [f64; 2]>,
    locks: &BTreeMap<String, (String, Lock)>,
) -> Result<Vec<Finding>, WiringError> {
    let policies = policies(design)?;
    if policies.is_empty() {
        return Ok(vec![]);
    }
    let before = circuit(design, &BTreeSet::new())?;
    let nodes = design
        .nodes()
        .map_err(|e| WiringError::Equivalence(e.to_string()))?;
    let (potentials, _) = potentials(design, &nodes)?;
    let class_of: BTreeMap<&str, Option<String>> = (potentials.iter())
        .flat_map(|p| {
            p.nets
                .iter()
                .map(move |net| (net.as_str(), p.class.clone()))
        })
        .collect();
    let groups = groups(design)?;
    let group_of: BTreeMap<&str, usize> = (groups.iter().enumerate())
        .flat_map(|(i, g)| g.ports.iter().map(move |p| (p.as_str(), i)))
        .collect();
    let tables = landings(design)?;
    let index = design.index();

    // What a point is: the instance it belongs to, whether a conductor or a
    // mating face, and what it takes.
    let mut conductor_paths = BTreeSet::new();
    let mut faces = BTreeSet::new();
    let mut kinds: BTreeMap<&str, String> = BTreeMap::new();
    for instance in &design.instances {
        if aspect::<ConductorEnds>(instance, "conductor")?.is_some() {
            conductor_paths.insert(instance.path.clone());
        }
        if let Some(mating) = aspect::<Mating>(instance, "mating")? {
            for face in mating.faces {
                faces.extend(
                    face.ports
                        .iter()
                        .map(|pin| format!("{}:{pin}", instance.path)),
                );
            }
        }
        if let Some(part) = aspect::<Part>(instance, "part")? {
            if let Some(kind) = part.0.get("kind").and_then(Value::as_str) {
                kinds.insert(instance.path.as_str(), kind.to_owned());
            }
        }
    }
    let in_conductor = |instance: &str| conductor_paths.iter().any(|c| pf_ir::within(instance, c));
    let takes = |port: &Port| -> u32 {
        (index.instance(&port.instance))
            .and_then(|i| i.ty.as_deref())
            .and_then(|ty| tables.get(ty))
            .and_then(|table| table.get(&port.name))
            .map_or(0, |landing| landing.conductors)
    };
    let io_nets: BTreeSet<&str> = (design.instances.iter())
        .flat_map(|i| i.io.values().map(String::as_str))
        .collect();
    let mut on: BTreeMap<&str, Vec<&Port>> = BTreeMap::new();
    for port in &design.ports {
        on.entry(port.net.as_str()).or_default().push(port);
    }

    let mut findings = vec![];
    // Planned per net: the wires, and the point each lands on.
    let mut plans: Vec<Plan> = vec![];
    let mut used: BTreeSet<String> = BTreeSet::new();
    for net in &design.nets {
        let Some(policy) = policies.get(&net.owner) else {
            continue;
        };
        if net.domain != "electrical" || net.origin.is_some() || io_nets.contains(net.id.as_str()) {
            continue;
        }
        let ports = on.get(net.id.as_str()).cloned().unwrap_or_default();
        if ports
            .iter()
            .any(|p| in_conductor(&p.instance) || faces.contains(&p.id))
        {
            continue;
        }
        let mut order: Vec<usize> = vec![];
        for port in &ports {
            let g = group_of[port.id.as_str()];
            if !order.contains(&g) {
                order.push(g);
            }
        }
        if order.len() < 2 {
            continue;
        }
        // The free points of each group: the ones on this net first, in pin
        // order, then those nothing else is on.
        // Each free point with its tier: 0 for one the sheet named (on this
        // net), 1 for a spare one nothing else is on. Authored beats derived,
        // so a named point always comes first.
        let free = |g: usize| -> Vec<(String, u8)> {
            let mut named = vec![];
            let mut spare = vec![];
            for id in &groups[g].ports {
                let port = design.ports.iter().find(|p| p.id == *id).unwrap();
                if takes(port) == 0 || used.contains(id) {
                    continue;
                }
                if port.net == net.id {
                    named.push(id.clone());
                } else if on
                    .get(port.net.as_str())
                    .is_some_and(|here| here.len() == 1)
                {
                    spare.push(id.clone());
                }
            }
            (named.into_iter().map(|p| (p, 0)))
                .chain(spare.into_iter().map(|p| (p, 1)))
                .collect()
        };
        let points: Vec<Vec<(String, u8)>> = order.iter().map(|&g| free(g)).collect();
        if let Some(k) = points.iter().position(Vec::is_empty) {
            findings.push(Finding::new(
                &index,
                "wiring",
                &net.id,
                Outcome::Fail,
                vec![net.id.clone()],
                format!(
                    "{} needs a wire to the points of {}, and none of them is free to take one",
                    net.name, groups[order[k]].ports[0]
                ),
            ));
            continue;
        }
        let hub = match &policy.strategy {
            Strategy::Star { hub } => (0..order.len())
                .filter(|&k| {
                    groups[order[k]].ports.iter().any(|p| {
                        let instance = p.split_once(':').map_or(p.as_str(), |(i, _)| i);
                        kinds
                            .get(instance)
                            .is_some_and(|kind| kind.contains(hub.as_str()))
                    })
                })
                .max_by_key(|&k| (points[k].len(), std::cmp::Reverse(k))),
            Strategy::Chain => None,
        };
        // Which group each wire runs between.
        let pairs: Vec<(usize, usize)> = match hub {
            Some(h) => (0..order.len())
                .filter(|&k| k != h)
                .map(|k| (h, k))
                .collect(),
            None => (1..order.len()).map(|k| (k - 1, k)).collect(),
        };
        let mut needs = vec![0usize; order.len()];
        for (a, b) in &pairs {
            needs[*a] += 1;
            needs[*b] += 1;
        }
        if let Some(k) = (0..order.len()).find(|&k| points[k].len() < needs[k]) {
            findings.push(Finding::new(
                &index,
                "wiring",
                &net.id,
                Outcome::Fail,
                vec![net.id.clone()],
                format!(
                    "{} needs {} wires at the group of {}, which has {} free points",
                    net.name,
                    needs[k],
                    groups[order[k]].ports[0],
                    points[k].len()
                ),
            ));
            continue;
        }
        // Each wire takes the pair of remaining points it can: named points
        // first, then the nearest by layout distance where the assembly has
        // a measured layout, then pin order.
        let mut left = points.clone();
        let distance = |a: &str, b: &str| {
            let at = |p: &str| {
                positions
                    .get(p.rsplit_once(':').map_or(p, |(i, _)| i))
                    .copied()
            };
            match (at(a), at(b)) {
                (Some(a), Some(b)) => (a[0] - b[0]).abs() + (a[1] - b[1]).abs(),
                _ => 0.0,
            }
        };
        // A wire the lock has between two of these points keeps them: a
        // built wire does not move because another one changed.
        let locked: BTreeSet<(String, String)> = (locks.get(&net.owner))
            .map(|(_, lock)| {
                lock.wires
                    .iter()
                    .map(|w| (w.a.clone(), w.b.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let mut wires: Vec<Wire> = vec![];
        for &(a, b) in &pairs {
            let mut best: Option<(bool, u8, f64, usize, usize, usize)> = None;
            for (i, (pa, ta)) in left[a].iter().enumerate() {
                for (j, (pb, tb)) in left[b].iter().enumerate() {
                    let fresh = !locked.contains(&ends(&net.owner, pa, pb));
                    let key = (fresh, ta + tb, distance(pa, pb), i + j, i, j);
                    if best.is_none_or(|b| (key.0, key.1, key.2, key.3) < (b.0, b.1, b.2, b.3)) {
                        best = Some(key);
                    }
                }
            }
            let (_, _, _, _, i, j) = best.expect("every group has the points it needs");
            let from = left[a].remove(i).0;
            let to = left[b].remove(j).0;
            wires.push(Wire { from, to });
        }
        for wire in &wires {
            used.insert(wire.from.clone());
            used.insert(wire.to.clone());
        }
        let rule = match (&policy.strategy, hub) {
            (Strategy::Star { .. }, Some(h)) => Some(groups[order[h]].ports[0].clone()),
            _ => None,
        };
        plans.push(Plan(net.id.clone(), net.owner.clone(), wires, policy, rule));
    }
    drop(index);

    // Write the plans: joints, wires, and what each logical net became.
    let mut taken: BTreeSet<String> = design.instances.iter().map(|i| i.path.clone()).collect();
    // A locked wire's name is reserved, so a new wire never takes it; each
    // locked wire is claimed by the first planned wire between its ends.
    let mut claims: BTreeMap<(String, (String, String)), Vec<LockedWire>> = BTreeMap::new();
    for (module, (_, lock)) in locks {
        for wire in &lock.wires {
            taken.insert(format!("{module}/{}", wire.name));
            claims
                .entry((module.clone(), (wire.a.clone(), wire.b.clone())))
                .or_default()
                .push(wire.clone());
        }
    }
    let mut lock_findings = vec![];
    let mut made = BTreeSet::new();
    let mut realized: BTreeMap<String, serde_json::Map<String, Value>> = BTreeMap::new();
    for Plan(net_id, module, wires, policy, hub) in plans {
        let logical = design.nets.iter().find(|n| n.id == net_id).unwrap().clone();
        let class = class_of.get(net_id.as_str()).cloned().flatten();
        // One joint per point a wire lands on, then a net of its own for every
        // point of the logical net no wire lands on: it is joined through its
        // part, and nothing lands there.
        let mut joints: BTreeMap<String, String> = BTreeMap::new();
        let points: BTreeSet<String> = wires
            .iter()
            .flat_map(|w| [w.from.clone(), w.to.clone()])
            .collect();
        let mut old_nets: BTreeSet<String> = BTreeSet::from([net_id.clone()]);
        // What every point was on, and what those nets were, so that a
        // rebuild can put the sheet back before it wires it again.
        let mut was = serde_json::Map::new();
        let mut nets = serde_json::Map::new();
        let mut n = 0;
        for port in design.ports.clone() {
            let name = if points.contains(&port.id) {
                n += 1;
                format!("{}.{n}", logical.name)
            } else if port.net == net_id {
                format!(
                    "{}.{}",
                    logical.name,
                    port.id.rsplit_once(':').map_or("", |(_, pin)| pin)
                )
            } else {
                continue;
            };
            let id = fresh_net(design, &module, &name, &logical);
            if let Some(old) = design.nets.iter().find(|n| n.id == port.net) {
                nets.insert(
                    old.id.clone(),
                    json!({"owner": old.owner, "name": old.name, "class": old.class}),
                );
            }
            was.insert(port.id.clone(), json!(port.net));
            old_nets.insert(port.net.clone());
            design
                .ports
                .iter_mut()
                .find(|p| p.id == port.id)
                .unwrap()
                .net = id.clone();
            joints.insert(port.id.clone(), id);
        }
        // Nets left with no point, the logical net among them, go, unless an
        // io still names one.
        let now_used: BTreeSet<String> = design.ports.iter().map(|p| p.net.clone()).collect();
        let referenced: BTreeSet<String> = (design.instances.iter())
            .flat_map(|i| i.io.values().cloned())
            .collect();
        design.nets.retain(|n| {
            !old_nets.contains(&n.id)
                || !n.ports.is_empty()
                || now_used.contains(&n.id)
                || referenced.contains(&n.id)
        });

        let colour = class
            .as_deref()
            .and_then(|c| policy.colour.get(c))
            .or(policy.default_colour.as_ref())
            .cloned();
        let record_name = (policy.wire.ty.get("name").and_then(Value::as_str))
            .unwrap_or("pf.Wire")
            .to_owned();
        design
            .types
            .entry(record_name.clone())
            .or_insert_with(|| policy.wire.ty.clone());
        let mut paths = vec![];
        for wire in &wires {
            let key = (module.clone(), ends(&module, &wire.from, &wire.to));
            let locked = claims
                .get_mut(&key)
                .and_then(|c| (!c.is_empty()).then(|| c.remove(0)));
            let path = match &locked {
                Some(locked) => format!("{module}/{}", locked.name),
                None => {
                    let mut n = 1;
                    loop {
                        let name = policy.designators.replace("{n}", &n.to_string());
                        let path = format!("{module}/{name}");
                        if !taken.contains(&path) {
                            break path;
                        }
                        n += 1;
                    }
                }
            };
            taken.insert(path.clone());
            if locked.is_none() {
                if let Some((file, _)) = locks.get(&module) {
                    let (a, b) = &key.1;
                    lock_findings.push((path.clone(), format!(
                        "the rule derives a wire from {a} to {b} that {file} does not have; run pf lock to keep it")));
                }
            }
            made.insert(path.clone());
            let mut instance = pf_ir::Instance::new(&path, Some(&module), InstanceKind::Component);
            instance.ty = Some(record_name.clone());
            instance.aspects = policy.wire.aspects.clone();
            instance.origin = Some(Provenance::Derived { tool: TOOL.into() });
            let derived = Provenance::Derived { tool: TOOL.into() };
            // A locked wire keeps the values it was built with, as inputs; a
            // rule that now says otherwise is a finding, never a silent change.
            let (colour, gauge, source) = match &locked {
                Some(locked) => {
                    let file = locks[&module].0.clone();
                    let name = locked.name.clone();
                    if locked.colour != colour {
                        lock_findings.push((
                            path.clone(),
                            format!(
                                "{name} is locked {}; the rule now makes it {}",
                                locked.colour.as_deref().unwrap_or("no colour"),
                                colour.as_deref().unwrap_or("no colour")
                            ),
                        ));
                    }
                    if locked.gauge != policy.gauge {
                        lock_findings.push((
                            path.clone(),
                            format!("{name}'s gauge is locked; the rule now gives another"),
                        ));
                    }
                    (
                        locked.colour.clone(),
                        locked.gauge.clone(),
                        Provenance::Input { source: file },
                    )
                }
                None => (colour.clone(), policy.gauge.clone(), derived),
            };
            if let Some(colour) = &colour {
                instance.attributes.insert("colour".into(), json!(colour));
                instance.provenance.insert("colour".into(), source.clone());
            }
            instance.attributes.insert("gauge".into(), gauge);
            instance.provenance.insert("gauge".into(), source);
            // Anything else the wire type defaults, as any instance of it has.
            for (key, schema) in (policy.wire.ty.get("attributes").and_then(Value::as_object))
                .into_iter()
                .flatten()
            {
                if let Some(default) = schema.get("default").filter(|d| !d.is_null()) {
                    instance
                        .attributes
                        .entry(key.clone())
                        .or_insert_with(|| default.clone());
                }
            }
            design.instances.push(instance);
            for (pin, point) in [("a", &wire.from), ("b", &wire.to)] {
                design.ports.push(Port {
                    id: format!("{path}:{pin}"),
                    instance: path.clone(),
                    name: pin.into(),
                    domain: logical.domain.clone(),
                    net: joints[point].clone(),
                });
            }
            design.nets.push(Net {
                id: format!("{path}/net:a"),
                owner: path.clone(),
                domain: logical.domain.clone(),
                class: None,
                name: "a".into(),
                origin: None,
                ports: vec![format!("{path}:a"), format!("{path}:b")],
                when: None,
            });
            paths.push(path);
        }
        let mut entry = serde_json::Map::new();
        entry.insert(
            "rule".into(),
            json!(if hub.is_some() { "star" } else { "chain" }),
        );
        if let Some(hub) = hub {
            entry.insert("hub".into(), json!(hub));
        }
        entry.insert("conductors".into(), json!(paths));
        let joint_ids: BTreeSet<&String> = joints.values().collect();
        entry.insert("joints".into(), json!(joint_ids));
        entry.insert("was".into(), Value::Object(was));
        entry.insert("nets".into(), Value::Object(nets));
        if colour.is_none() {
            findings.push(Finding::new(
                &design.index(),
                "wiring",
                &net_id,
                Outcome::Insufficient,
                paths.clone(),
                format!(
                    "{} carries {}, and the policy gives that no colour",
                    logical.name,
                    class.as_deref().unwrap_or("no class")
                ),
            ));
        }
        realized
            .entry(module.clone())
            .or_default()
            .insert(net_id, Value::Object(entry));
    }
    for ((module, (a, b)), left) in claims {
        let file = &locks[&module].0;
        for wire in left {
            lock_findings.push((
                module.clone(),
                format!(
                    "{file} has {} from {a} to {b}, and the rule no longer derives it",
                    wire.name
                ),
            ));
        }
    }
    let index = design.index();
    for (n, (subject, message)) in lock_findings.into_iter().enumerate() {
        findings.push(Finding::new(
            &index,
            "wiring-lock",
            format_args!("{subject}#{n}"),
            Outcome::Fail,
            vec![subject.clone()],
            message,
        ));
    }
    drop(index);
    for (module, entries) in realized {
        let instance = design
            .instances
            .iter_mut()
            .find(|i| i.path == module)
            .unwrap();
        instance
            .aspects
            .insert("realized".into(), Value::Object(entries));
    }
    design.canonicalize();
    design
        .validate()
        .map_err(|e| WiringError::Equivalence(e.to_string()))?;
    let after = circuit(design, &made)?;
    if after != before {
        let first = before
            .symmetric_difference(&after)
            .next()
            .and_then(|n| n.first().cloned());
        return Err(WiringError::Equivalence(first.unwrap_or_default()));
    }
    Ok(findings)
}
