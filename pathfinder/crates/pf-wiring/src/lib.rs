//! Wiring by rule: the conductors a sheet did not state, derived from the
//! nets it did.
//!
//! A sheet says which ports must be one. Inside an assembly with a wiring
//! policy, a module net whose ports fall into two or more groups (ports joined
//! without a conductor, see `pf_aspects::groups`) needs conductors: one end
//! on a free landing point of each group, joined as a star from a hub or as
//! a chain. Each is a connection of the net, of the policy's conductor type,
//! the same record an authored one is, marked as derived by this tool. Only a
//! sheet changes a net: the policy lands only on ports already on the net,
//! and the net stays exactly as the sheet stated it.
//!
//! A derived conductor is named by the policy's designators, skipping every
//! name already taken in its assembly, a part's or a cable's as well as a
//! conductor's: a module inside an assembly that is no assembly of its own
//! numbers its wires with the assembly's, so a designator names one wire of
//! the unit as built.
//!
//! A net that crosses an assembly's edge, one its `io` names, is wired as
//! any other inside it: its ports inside the assembly are joined by derived
//! conductors the assembly owns. The conductor from outside is not the
//! policy's business. It lands where its own sheet passes it, which for a
//! lead arriving through an io field is the port the assembly's sheet first
//! passes that field into (`pf_aspects::ENTRIES`); the policy counts that
//! point as taken and wires onward from it.
//!
//! A conductor a sheet states on a net is part of how the net is built,
//! not a reason to leave it: it joins the groups its two ends are in, and
//! takes the points it lands on, and the policy wires the groups that are
//! still apart. A net whose stated conductors join all its groups gets
//! nothing derived. What is left alone: a mating face, which is joined by
//! what mates with it (the rest of its net is wired, from the connector's
//! other side, the contacts behind a panel connector's face), and every
//! port outside an assembly with a policy. A system's policy is the one its assemblies follow, so a net a
//! system owns is wired inside each assembly it reaches and never between
//! them: that is a harness's or a field cable's job.
//!
//! A derived conductor's size and colour are what the layout sheet's
//! `Wired` gives its net, else what the policy gives the class of the node
//! the net is part of, else the policy's default (`pf_aspects::wired`). A
//! net left with neither is a finding, and so is a locked conductor whose
//! rule now gives another.
use std::collections::{BTreeMap, BTreeSet};

use pf_aspects::{aspect, classes, groups, landings, AspectError, Finding, Mating, Outcome, Part};
use pf_ir::{Connection, Design, End, InstanceKind, Port, Provenance};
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

/// The `wiring` aspect, as `WiringPolicy(...)` writes it.
#[derive(Debug, Clone, Deserialize)]
struct Policy {
    conductor: Described,
    /// A class to the size of a conductor on a node of it.
    #[serde(default)]
    gauge: BTreeMap<String, Value>,
    #[serde(default)]
    default_gauge: Option<Value>,
    #[serde(default)]
    colour: BTreeMap<String, String>,
    #[serde(default)]
    default_colour: Option<String>,
    strategy: Strategy,
    designators: String,
}

/// What a lock file is called beside the sheet whose assemblies it ports:
/// `cabinet.star` has `cabinet.wiring.lock.json`.
pub const LOCK_SUFFIX: &str = ".wiring.lock.json";

/// One conductor as built: its two end points, relative to the module that
/// owns it, and the name and values it was given.
#[derive(Debug, Clone, PartialEq, serde::Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct LockedConductor {
    pub name: String,
    pub a: String,
    pub b: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub colour: Option<String>,
    pub gauge: Value,
}

/// The wiring a sheet's assemblies were built with. `pf lock` writes it from
/// a build; every later build reads it as input, keeps the names and values
/// of the conductors the rule still derives, and reports every difference.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    pub conductors: Vec<LockedConductor>,
    /// How each derived conductor's ends were finished: a port type that
    /// would now choose another part is a finding, never a new part on the
    /// shop floor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terminations: Vec<LockedTermination>,
}

/// One termination as built, at a port, its ends and the port relative
/// to the module that owns them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, Deserialize, ts_rs::TS)]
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

/// The two ends of a conductor as a key, the smaller first, relative to
/// `module`.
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
    let mut conductors = vec![];
    for connection in (design.connections.iter()).filter(|c| c.owner == module) {
        let locked = connection
            .provenance
            .values()
            .any(|p| matches!(p, Provenance::Input { source } if source.ends_with(LOCK_SUFFIX)));
        if connection.origin != derived && !locked {
            continue;
        }
        let (Some(a), Some(b)) = (connection.a.port(), connection.b.port()) else {
            continue;
        };
        let (a, b) = ends(module, a, b);
        conductors.push(LockedConductor {
            name: connection.name().to_owned(),
            a,
            b,
            colour: connection
                .attributes
                .get("colour")
                .and_then(Value::as_str)
                .map(str::to_owned),
            gauge: connection
                .attributes
                .get("gauge")
                .cloned()
                .unwrap_or(Value::Null),
        });
    }
    conductors.sort_by(|x, y| (&x.a, &x.b, &x.name).cmp(&(&y.a, &y.b, &y.name)));
    let relative = |p: &str| {
        p.strip_prefix(module)
            .map_or(p, |r| r.trim_start_matches('/'))
            .to_owned()
    };
    // The terminations this module's policy chose, or a lock kept, as
    // recorded on the ends they finish.
    let found = pf_aspects::conductors(design)
        .and_then(|conductors| pf_aspects::terminations(design, &conductors))
        .unwrap_or_default();
    let mut terminations: Vec<LockedTermination> = (found.into_iter())
        .filter(|t| t.module == module && matches!(t.origin.as_str(), "derived" | "input"))
        .filter_map(|t| {
            // The sheet above can land a field cable outside this module.
            // That port belongs to the surrounding design and cannot be
            // replayed as a path relative to this sheet.
            let at = t.at.as_deref().filter(|at| pf_ir::within(at, module))?;
            Some(LockedTermination {
                at: relative(at),
                ends: t.ends.iter().map(|e| relative(e)).collect(),
                form: t.form,
                parts: t.parts,
            })
        })
        .collect();
    terminations.sort_by(|x, y| (&x.at, &x.ends).cmp(&(&y.at, &y.ends)));
    Lock {
        conductors,
        terminations,
    }
}

/// A wiring aspect that does not say what this tool needs, or a pass that
/// broke the design it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WiringError {
    Aspect(AspectError),
    /// The derived design breaks a kernel invariant: a bug in the pass.
    Invalid(String),
}

impl std::fmt::Display for WiringError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Aspect(error) => write!(f, "{error}"),
            Self::Invalid(error) => write!(f, "wiring broke the design: {error}"),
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

/// The conductor a policy lands on one net, as the termination pass reads
/// it: its size and its stranding.
struct Finish {
    size: Option<pf_aspects::Quantity>,
    stranding: Option<String>,
}

impl Finish {
    /// The policy's conductor on a net the layout sheet gives `wired`, of
    /// `class`: its size as the plan gives it, its stranding as its type
    /// defaults it.
    fn of(
        policy: &Policy,
        wired: Option<&pf_aspects::Wired>,
        class: Option<&Option<String>>,
    ) -> Self {
        let class = class.cloned().flatten();
        let size = (wired.and_then(|w| w.gauge.clone()))
            .or_else(|| {
                (class.as_deref().and_then(|c| policy.gauge.get(c)))
                    .or(policy.default_gauge.as_ref())
                    .cloned()
            })
            .and_then(|v| serde_json::from_value(v).ok());
        let stranding = (policy.conductor.ty.get("attributes"))
            .and_then(|a| a.get("stranding"))
            .and_then(|s| s.get("default"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        Self { size, stranding }
    }

    /// Whether `ends` of it in one `form` land on a port with `landing`,
    /// as the termination pass finishes them: a form of the landing takes
    /// that many, and one of its termination types fits. A landing with no
    /// form leaves that to the sheet, and a port with no landing takes none.
    fn finished(&self, landing: Option<&pf_aspects::Landing>, form: &str, ends: usize) -> bool {
        let Some(landing) = landing else { return false };
        landing.forms.is_empty()
            || (landing.forms.iter()).any(|f| {
                f.termination == form
                    && f.finishes(ends, self.stranding.as_deref(), self.size.as_ref())
            })
    }
}

/// Names in a sentence: `X1`, `X1 and X2`, `X1, X2 and X3`.
fn and(names: &[String]) -> String {
    joined(names, "and")
}

/// The same, as a choice: `X1 or X2`.
fn or(names: &[String]) -> String {
    joined(names, "or")
}

fn joined(names: &[String], word: &str) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {word} {last}", rest.join(", ")),
    }
}

/// A conductor size in words, as a finding names it: `1.5 mm2`.
fn sized(gauge: Option<&Value>) -> String {
    gauge
        .and_then(|g| serde_json::from_value::<pf_aspects::Quantity>(g.clone()).ok())
        .map_or("with no size".into(), |q| {
            pf_aspects::Size::Size(q).to_string()
        })
}

/// What one net becomes: its id, the module that owns it, the conductors
/// that build it, the policy they follow, and the hub group, if a star.
struct Plan<'p>(String, String, Vec<Span>, &'p Policy, Option<String>);

/// One conductor to make: from a point to a point.
struct Span {
    from: String,
    to: String,
}

/// Forget what a previous run of [`realize`] and the terminate pass made:
/// their connections, terminations and values. A saved build is wired again
/// from its sheet's nets, never from its own answer.
pub fn restore(design: &mut Design) {
    pf_aspects::forget(design);
    for instance in design.instances.iter_mut() {
        // Terminations the terminate pass made are made again.
        if let Some(Value::Array(items)) = instance.aspects.get_mut("terminations") {
            items.retain(|t| t.get("origin").and_then(Value::as_str) != Some("derived"));
            if items.is_empty() {
                instance.aspects.remove("terminations");
            }
        }
        instance.aspects.remove("realized");
    }
    design.clear_derived(TOOL);
    design.canonicalize();
}

/// Derive the conductors every assembly with a policy needs and write them
/// into the design. Returns what could not be wired, as findings.
pub fn realize(design: &mut Design) -> Result<Vec<Finding>, WiringError> {
    realize_locked(design, &BTreeMap::new(), &BTreeMap::new())
}

/// [`realize`], with where each instance is, in mm, in assemblies that have
/// a measured layout: among free points, a conductor lands on the nearest.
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
    let nodes = design
        .nodes()
        .map_err(|e| WiringError::Invalid(e.to_string()))?;
    // A conductor's colour follows the class of the node its net is part of.
    let (carried, _) = classes(design, &nodes);
    let class_of: BTreeMap<&str, Option<String>> = (nodes.iter())
        .flat_map(|node| {
            let class = carried.get(&node.id).cloned();
            node.nets
                .iter()
                .map(move |net| (net.as_str(), class.clone()))
        })
        .collect();
    // What the layout sheets give one net, over what its class gets.
    let given = pf_aspects::wired(design)?;
    let groups = groups(design)?;
    let group_of: BTreeMap<&str, usize> = (groups.iter().enumerate())
        .flat_map(|(i, g)| g.ports.iter().map(move |p| (p.as_str(), i)))
        .collect();
    let tables = landings(design)?;
    let index = design.index();

    // What a point is: a mating face or not, the kind of part it is on, and
    // what it takes.
    let mut faces = BTreeSet::new();
    let mut kinds: BTreeMap<&str, Part> = BTreeMap::new();
    for instance in &design.instances {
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
            kinds.insert(instance.path.as_str(), part);
        }
    }
    let takes = |port: &Port| -> u32 {
        (index.instance(&port.instance))
            .and_then(|i| i.ty.as_deref())
            .and_then(|ty| tables.get(ty))
            .and_then(|table| table.get(&port.name))
            .map_or(0, |landing| landing.conductors)
    };
    // The termination a sheet states at a port alone, and how many ends one
    // of it takes: two for a twin ferrule.
    let mut stated: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for instance in &design.instances {
        if let Some(list) = aspect::<pf_aspects::Terminations>(instance, "terminations")? {
            for entry in list.0 {
                stated.insert(entry.at, (entry.form, entry.conductors.unwrap_or(1)));
            }
        }
    }
    let landing_of = |port: &Port| {
        (index.instance(&port.instance))
            .and_then(|i| i.ty.as_deref())
            .and_then(|ty| tables.get(ty))
            .and_then(|table| table.get(&port.name))
    };
    // How many conductors the policy lands on a port: as many separate ones
    // as its landing takes, each finished on its own; or, where a sheet
    // states a termination there, as many as the port takes so finished,
    // read as the termination pass reads it: one twin ferrule of two ends,
    // or two ferrules in one clamp where a form puts two there, of the
    // stranding and size the policy's conductor on the net has.
    let points_at = |id: &str, port: &Port, conductor: &Finish| -> usize {
        let separate = (takes(port) as usize).max(1);
        let Some((form, n)) = stated.get(id) else {
            return separate;
        };
        let several = (landing_of(port).into_iter())
            .flat_map(|landing| landing.forms.iter())
            .filter(|f| f.termination == *form)
            .map(|f| f.conductors.unwrap_or(1) as usize)
            .filter(|&k| conductor.finished(landing_of(port), form, k))
            .max()
            .unwrap_or(1);
        separate.max(*n).max(several)
    };
    // The conductors sheets state on each net: each joins the groups its
    // ends are in.
    let mut stated_on: BTreeMap<&str, Vec<&Connection>> = BTreeMap::new();
    for connection in &design.connections {
        stated_on
            .entry(connection.net.as_str())
            .or_default()
            .push(connection);
    }
    // Where each assembly is: a module stating a kind other than system.
    let assembly = |path: &str| {
        (index.instance(path))
            .and_then(|i| i.aspects.get("assembly"))
            .and_then(|a| a.get("kind"))
            .and_then(Value::as_str)
            .is_some_and(|kind| kind != "system")
    };
    let in_assembly = |path: &str| {
        let mut at = Some(path);
        while let Some(here) = at {
            if assembly(here) {
                return true;
            }
            at = index.instance(here).and_then(|i| i.parent.as_deref());
        }
        false
    };
    // A port on a board, below `owner`: the board's copper joins it, which
    // its layout lays, so no policy lands a conductor on it, whichever
    // assembly around the board states one.
    let on_board = |port: &Port, owner: &str| {
        let mut at = Some(port.instance.as_str());
        while let Some(here) = at {
            if here == owner {
                return false;
            }
            let kind = (index.instance(here))
                .and_then(|i| i.aspects.get("assembly"))
                .and_then(|a| a.get("kind"))
                .and_then(Value::as_str);
            if kind == Some("board") {
                return true;
            }
            at = index.instance(here).and_then(|i| i.parent.as_deref());
        }
        false
    };
    // The module that wires a port of a net its owner does not wire: the
    // outermost assembly with a policy that holds the port, below the owner.
    let wired_by = |port: &Port, owner: &str| -> Option<String> {
        if on_board(port, owner) {
            return None;
        }
        let mut found = None;
        let mut at = index
            .instance(&port.instance)
            .and_then(|i| i.parent.as_deref());
        while let Some(here) = at {
            if here == owner {
                break;
            }
            if assembly(here) && policies.contains_key(here) {
                found = Some(here.to_owned());
            }
            at = index.instance(here).and_then(|i| i.parent.as_deref());
        }
        found
    };
    let mut on: BTreeMap<&str, Vec<&Port>> = BTreeMap::new();
    for port in &design.ports {
        on.entry(port.net.as_str()).or_default().push(port);
    }

    let mut findings = vec![];
    // A part a conductor could land on, none of whose ports is on a net,
    // joined through another part, a bridge or a jumper, to ports that are:
    // only a sheet puts a port on a net, so the policy lands nothing there,
    // and says which part the sheet left off.
    let open: BTreeSet<String> = (design.instances.iter())
        .flat_map(|i| {
            (i.aspects.get("pf.not_connected").and_then(Value::as_array))
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(move |port| format!("{}:{port}", i.path))
        })
        .collect();
    // A port is on a net when another port is on it, when a conductor
    // already lands on it, or when its net goes on outside through a
    // module's io: a drain landed straight on its earth block is the only
    // port of its net in the cabinet, and so is a field's PE given to the
    // one clamp its cable lands on, and nothing was left off.
    let landed: BTreeSet<String> = pf_aspects::conductors(design)
        .map(|conductors| {
            (conductors.iter())
                .flat_map(|c| {
                    c.ends()
                        .into_iter()
                        .flat_map(|end| end.lands.iter().cloned())
                })
                .collect()
        })
        .unwrap_or_default();
    let outside: BTreeSet<&str> = (design.instances.iter())
        .flat_map(|i| i.io.values())
        .map(String::as_str)
        .collect();
    let on_a_net = |port: &Port| {
        landed.contains(&port.id)
            || outside.contains(port.net.as_str())
            || on.get(port.net.as_str()).is_some_and(|here| here.len() > 1)
    };
    // The conductors that land on each port, by the module that owns each:
    // a lead from outside an assembly takes the point it lands on.
    let mut arriving: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for conductor in pf_aspects::conductors(design).unwrap_or_default() {
        for end in conductor.ends() {
            for port in &end.lands {
                arriving
                    .entry(port.clone())
                    .or_default()
                    .push(conductor.owner.clone());
            }
        }
    }
    let mut landable: BTreeMap<&str, Vec<&Port>> = BTreeMap::new();
    for port in (design.ports.iter()).filter(|p| takes(p) > 0 && !open.contains(&p.id)) {
        landable
            .entry(port.instance.as_str())
            .or_default()
            .push(port);
    }
    for (part, ports) in &landable {
        let module = index.instance(part).and_then(|i| i.parent.as_deref());
        if module.is_none_or(|m| !policies.contains_key(m)) || ports.iter().any(|p| on_a_net(p)) {
            continue;
        }
        let reached = (ports.iter())
            .flat_map(|port| groups[group_of[port.id.as_str()]].ports.iter())
            .filter_map(|id| design.ports.iter().find(|p| p.id == *id))
            .find(|p| p.instance != *part && on_a_net(p) && takes(p) > 0);
        let Some(reached) = reached else { continue };
        let name = |path: &str| path.rsplit_once('/').map_or(path, |(_, n)| n).to_owned();
        let net = (design.nets.iter())
            .find(|n| n.id == reached.net)
            .map_or(reached.net.clone(), |n| n.name.clone());
        findings.push(Finding::new(
            &index,
            "wiring",
            format_args!("{part}#off-net"),
            Outcome::Insufficient,
            vec![(*part).to_owned()],
            format!(
                "{} is joined to {net} through {}, and none of its ports is on a net, so nothing lands on it; put {} on the net",
                name(part),
                name(&reached.instance),
                name(part)
            ),
        ));
    }
    // Where each conductor's ends land: a port, or for a flying lead the
    // point it is landed on.
    let lands_of: BTreeMap<String, Vec<String>> = pf_aspects::conductors(design)
        .unwrap_or_default()
        .into_iter()
        .map(|c| {
            let lands = (c.ends().into_iter())
                .flat_map(|end| end.lands.iter().cloned())
                .collect();
            (c.id, lands)
        })
        .collect();
    // Planned per net: the conductors, and the port each lands on.
    let mut plans: Vec<Plan> = vec![];
    let mut used: BTreeSet<String> = BTreeSet::new();
    // Each net, in the assemblies that wire it: its owner, where the owner
    // is in an assembly with a policy, or else each assembly with a policy
    // below the owner that holds some of its ports, for the ports it holds.
    // A location is a workshop boundary even when its enclosing
    // assembly supplies the policy. Split work before planning any wire.
    let locations: Vec<_> = design
        .instances
        .iter()
        .filter(|i| i.aspects.contains_key("pf.location"))
        .collect();
    let mut scopes: Vec<(&pf_ir::Net, String, Vec<&Port>)> = vec![];
    for net in &design.nets {
        if net.domain != "electrical" || net.origin.is_some() {
            continue;
        }
        let ports = on.get(net.id.as_str()).cloned().unwrap_or_default();
        let mut by: BTreeMap<String, Vec<&Port>> = BTreeMap::new();
        let local = policies.contains_key(&net.owner) && in_assembly(&net.owner);
        for port in ports {
            if on_board(port, &net.owner) {
                continue;
            }
            let location = locations
                .iter()
                .filter(|i| {
                    pf_ir::within(&port.instance, &i.path) && !pf_ir::within(&net.owner, &i.path)
                })
                .max_by_key(|i| i.path.len());
            let module = if let Some(location) = location {
                if policies.contains_key(&location.path) {
                    Some(location.path.clone())
                } else {
                    wired_by(port, &location.path)
                }
            } else if local {
                Some(net.owner.clone())
            } else {
                wired_by(port, &net.owner)
            };
            if let Some(module) = module {
                by.entry(module).or_default().push(port);
            }
        }
        scopes.extend(by.into_iter().map(|(module, ports)| (net, module, ports)));
    }
    for (net, module, mut ports) in scopes {
        let policy = &policies[&module];
        // A mating face is joined by what mates with it, not by a
        // conductor: the policy wires the rest of the net, from the
        // connector's other side, and lands nothing on the face.
        ports.retain(|p| !faces.contains(&p.id));
        let here: BTreeSet<&str> = ports.iter().map(|p| p.id.as_str()).collect();
        let mut groups_here: Vec<usize> = vec![];
        for port in &ports {
            let g = group_of[port.id.as_str()];
            if !groups_here.contains(&g) {
                groups_here.push(g);
            }
        }
        // The groups a stated conductor of this assembly joins are one: what
        // the policy joins is what is still apart. Each is named by its
        // first group, in port order.
        let mut joined: Vec<usize> = (0..groups_here.len()).collect();
        fn root(joined: &mut [usize], k: usize) -> usize {
            let mut at = k;
            while joined[at] != at {
                at = joined[at];
            }
            joined[k] = at;
            at
        }
        let position = |port: &str| {
            (here.contains(port))
                .then(|| group_of[port])
                .and_then(|g| groups_here.iter().position(|&h| h == g))
        };
        for connection in (stated_on.get(net.id.as_str()).into_iter().flatten())
            .filter(|c| pf_ir::within(&c.owner, &module))
        {
            // Its ends, or where a flying lead of it is landed: a harness's
            // open lead joins its connector's contact to the terminal it is
            // landed on as surely as a wire between two ports does.
            let ends: Vec<String> = match lands_of.get(&connection.id) {
                Some(lands) if !lands.is_empty() => lands.clone(),
                _ => [connection.a.port(), connection.b.port()]
                    .into_iter()
                    .flatten()
                    .map(str::to_owned)
                    .collect(),
            };
            let at: Vec<usize> = ends.iter().filter_map(|p| position(p)).collect();
            for pair in at.windows(2) {
                let (a, b) = (root(&mut joined, pair[0]), root(&mut joined, pair[1]));
                joined[a.max(b)] = a.min(b);
            }
        }
        let mut sets: Vec<Vec<usize>> = vec![];
        let mut set_of: BTreeMap<usize, usize> = BTreeMap::new();
        for (k, &g) in groups_here.iter().enumerate() {
            let r = root(&mut joined, k);
            let at = *set_of.entry(r).or_insert_with(|| {
                sets.push(vec![]);
                sets.len() - 1
            });
            sets[at].push(g);
        }
        if sets.len() < 2 {
            continue;
        }
        let order: Vec<usize> = sets.iter().map(|set| set[0]).collect();
        // The conductor the policy lands on this net: its size, as the plan
        // gives it, and its stranding, as its type defaults it.
        let conductor = Finish::of(policy, given.get(&net.id), class_of.get(net.id.as_str()));
        // The free points of each group, in port order: its ports on this net
        // that take a conductor and have none yet. A port of the group on no
        // net is not one: only a sheet puts a port on a net.
        // A port stated to take a twin is two points.
        // A conductor a sheet states takes the point it lands on, whether
        // its sheet is this assembly's or one outside it.
        let free = |g: usize| -> Vec<String> {
            (groups[g].ports.iter())
                .filter(|id| !used.contains(*id) && here.contains(id.as_str()))
                .filter(|id| {
                    let port = design.ports.iter().find(|p| p.id == **id).unwrap();
                    takes(port) > 0
                })
                .flat_map(|id| {
                    let port = design.ports.iter().find(|p| p.id == **id).unwrap();
                    let landed = arriving.get(id).map_or(0, Vec::len);
                    let points = points_at(id, port, &conductor);
                    std::iter::repeat_n(id.clone(), points.saturating_sub(landed))
                })
                .collect()
        };
        let points: Vec<Vec<String>> = (sets.iter())
            .map(|set| set.iter().flat_map(|&g| free(g)).collect())
            .collect();
        // Where mounting joins less of the net than the sheet put on it, the
        // net says why.
        let cause = pf_aspects::unmounted(design, &net.id)?
            .map(|cause| format!("; {cause}"))
            .unwrap_or_default();
        // A part or a port as its assembly names it.
        let relative = |id: &str| {
            (id.strip_prefix(module.as_str()))
                .and_then(|rest| rest.strip_prefix('/'))
                .unwrap_or(id)
                .to_owned()
        };
        // The parts of a set of groups on this net, in port order.
        let parts_of = |set: &[usize]| -> Vec<String> {
            let mut parts: Vec<String> = vec![];
            for id in set.iter().flat_map(|&g| &groups[g].ports) {
                if !here.contains(id.as_str()) {
                    continue;
                }
                let part = relative(id.rsplit_once(':').map_or(id.as_str(), |(i, _)| i));
                if !parts.contains(&part) {
                    parts.push(part);
                }
            }
            parts
        };
        let hub = match &policy.strategy {
            Strategy::Star { hub } => (0..order.len())
                .filter(|&k| {
                    (sets[k].iter().flat_map(|&g| &groups[g].ports)).any(|p| {
                        let instance = p.split_once(':').map_or(p.as_str(), |(i, _)| i);
                        kinds.get(instance).is_some_and(|part| part.is(hub))
                    })
                })
                .max_by_key(|&k| (points[k].len(), std::cmp::Reverse(k))),
            Strategy::Chain => None,
        };
        // Which group each wire runs between: a star from the hub, or a
        // chain in port order, as the policy states it. A group with fewer
        // free points than that shape lands on it is not fed from another
        // group: the net is a finding, and nothing is derived for it.
        let n = order.len();
        let pairs: Vec<(usize, usize)> = match hub {
            Some(h) => (0..n).filter(|&k| k != h).map(|k| (h, k)).collect(),
            None => (1..n).map(|k| (k - 1, k)).collect(),
        };
        let mut wanted = vec![0usize; n];
        for (a, b) in &pairs {
            wanted[*a] += 1;
            wanted[*b] += 1;
        }
        let caps: Vec<usize> = points.iter().map(Vec::len).collect();
        // The groups short of points, the hub first: each is said with the
        // ends the shape lands on it, the points it has, and how many more
        // it needs there, so that many more there settles the net.
        let short: Vec<usize> = (hub.into_iter())
            .chain((0..n).filter(|&k| Some(k) != hub))
            .filter(|&k| caps[k] < wanted[k])
            .collect();
        if !short.is_empty() {
            let words = pf_aspects::words(&net.domain);
            let built = words.built();
            let count =
                |k: usize, noun: &str| format!("{k} {noun}{}", if k == 1 { "" } else { "s" });
            let shown = |k: usize| -> String {
                match &parts_of(&sets[k])[..] {
                    [one] => one.clone(),
                    several => format!("({})", several.join(", ")),
                }
            };
            let landable = |k: usize| {
                (sets[k].iter().flat_map(|&g| &groups[g].ports))
                    .filter(|id| here.contains(id.as_str()))
                    .filter_map(|id| design.ports.iter().find(|p| p.id == *id))
                    .any(|port| takes(port) > 0)
            };
            // The hub first, where a star has one.
            let all: Vec<String> = (hub.into_iter())
                .chain((0..n).filter(|&k| Some(k) != hub))
                .map(shown)
                .collect();
            let shape = match hub {
                Some(h) => format!("a star from {}", shown(h)),
                None => "a chain in that order".to_owned(),
            };
            let mut said: Vec<String> = vec![];
            // What a star with no block for its hub still lacks, once each
            // group's terminations are stated.
            let mut unfed = 0;
            for &k in &short {
                let need = wanted[k] - caps[k];
                if !landable(k) {
                    said.push(format!(
                        "{} has no port on {} that takes a {built}, and needs {}",
                        shown(k),
                        net.name,
                        if wanted[k] == 1 {
                            "one".to_owned()
                        } else {
                            wanted[k].to_string()
                        },
                    ));
                    continue;
                }
                said.push(format!(
                    "{} land{} on {}, which has {}: {need} short",
                    count(wanted[k], "end"),
                    if wanted[k] == 1 { "s" } else { "" },
                    shown(k),
                    if caps[k] == 0 {
                        "no free point".to_owned()
                    } else {
                        count(caps[k], "free point")
                    },
                ));
                // More points where the sheet states how ends are finished:
                // a port of this group whose landing takes several ends in
                // one form, of the conductor this net is wired with, takes
                // that many once the form is stated there.
                let mut left = need;
                let mut several: Vec<(String, String, usize)> = vec![];
                for id in sets[k].iter().flat_map(|&g| &groups[g].ports) {
                    if left == 0 {
                        break;
                    }
                    let Some(port) = design.ports.iter().find(|p| p.id == *id) else {
                        continue;
                    };
                    if !here.contains(id.as_str()) || takes(port) == 0 {
                        continue;
                    }
                    let now = points_at(id, port, &conductor);
                    let Some(landing) = landing_of(port) else {
                        continue;
                    };
                    // Two bare ends in one clamp are what the clamp takes,
                    // not a part: a form with parts first.
                    let form = (landing.forms.iter())
                        .filter(|f| f.conductors.unwrap_or(1) as usize > now)
                        .filter(|f| {
                            conductor.finished(
                                Some(landing),
                                &f.termination,
                                f.conductors.unwrap_or(1) as usize,
                            )
                        })
                        .min_by_key(|f| f.termination == "bare");
                    if let Some(form) = form {
                        let more = form.conductors.unwrap_or(1) as usize;
                        several.push((relative(id), form.termination.clone(), more));
                        left = left.saturating_sub(more - now);
                    }
                }
                if !several.is_empty() {
                    let ports: Vec<String> = several.iter().map(|(p, _, _)| p.clone()).collect();
                    let alike = several
                        .iter()
                        .all(|(_, f, n)| (f, n) == (&several[0].1, &several[0].2));
                    let takes = if alike && several.len() > 1 {
                        format!(
                            "{} each take {} {built}s as {}",
                            and(&ports),
                            several[0].2,
                            several[0].1
                        )
                    } else {
                        let each: Vec<String> = (several.iter())
                            .map(|(p, f, n)| format!("{p} takes {n} {built}s as {f}"))
                            .collect();
                        and(&each)
                    };
                    let mut named: Vec<String> =
                        several.iter().map(|(_, f, _)| f.clone()).collect();
                    named.dedup();
                    said.push(format!(
                        "{takes}: state {} {} in the layout sheet for {} more point{}",
                        if named.len() == 1 {
                            format!("a {}", named[0])
                        } else {
                            "its termination".to_owned()
                        },
                        if several.len() == 1 {
                            "there"
                        } else {
                            "on each"
                        },
                        need - left,
                        if need - left == 1 { "" } else { "s" },
                    ));
                }
                if left == 0 {
                    continue;
                }
                // A jumper joins a block to a block: a star's hub blocks, or
                // a chain's terminal blocks. A group with none, a card whose
                // one point the shape lands two on, is said and no more.
                let ty = match &policy.strategy {
                    Strategy::Star { hub } => hub.as_str(),
                    Strategy::Chain => "terminal-block",
                };
                let blocks: Vec<String> = (parts_of(&sets[k]).into_iter())
                    .filter(|part| {
                        kinds
                            .get(format!("{module}/{part}").as_str())
                            .is_some_and(|part| part.is(ty))
                    })
                    .collect();
                if blocks.is_empty() {
                    unfed += left;
                    continue;
                }
                let lead = if several.is_empty() {
                    format!("for {} on {}", count(left, "more point"), shown(k))
                } else {
                    format!("that leaves {left} short, for more points on {}", shown(k))
                };
                said.push(format!(
                    "{lead}: a block with more clamps, or another block joined to {} by a jumper \
                     and put on {}",
                    or(&blocks),
                    net.name
                ));
                // What another block like the group's first takes on its rail.
                let path = format!("{module}/{}", blocks[0]);
                let clamps = (design.ports.iter())
                    .filter(|p| p.instance == path && p.net == net.id && takes(p) > 0)
                    .count();
                let width = (kinds.get(path.as_str()))
                    .and_then(|part| part.0.get("width"))
                    .and_then(|w| serde_json::from_value::<pf_aspects::Quantity>(w.clone()).ok());
                if let (Some(width), true) = (width, clamps > 0) {
                    let more = left.div_ceil(clamps);
                    let mut text = format!(
                        "another block like {} gives {} on {} and takes {} of rail",
                        blocks[0],
                        count(clamps, "point"),
                        net.name,
                        pf_aspects::Size::Size(width.clone()),
                    );
                    if more > 1 {
                        text += &format!(
                            ", so the {more} it needs take {}",
                            pf_aspects::Size::Size(pf_aspects::Quantity {
                                value: width.value * more as f64,
                                unit: width.unit.clone(),
                            })
                        );
                    }
                    said.push(text);
                }
            }
            // A star whose net has no block to be its hub is chained until
            // one is put on it: a block with a clamp for every group feeds
            // them all.
            if unfed > 0 && matches!(policy.strategy, Strategy::Star { .. }) && hub.is_none() {
                said.push(format!(
                    "a block on {} with {n} clamps or more is the star's hub, and lands one {built} on \
                     each",
                    net.name
                ));
            }
            findings.push(Finding::new(
                &index,
                "wiring",
                &net.id,
                Outcome::Fail,
                vec![net.id.clone()],
                format!(
                    "{} joins {} by {}, {shape}: {}{cause}",
                    net.name,
                    and(&all),
                    count(n - 1, built),
                    said.join("; ")
                ),
            ));
            continue;
        }
        // Each wire takes the pair of remaining points it can: named points
        // first, then the nearest by layout distance where the assembly has
        // a measured layout, then port order.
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
        let locked: BTreeSet<(String, String)> = (locks.get(&module))
            .map(|(_, lock)| {
                lock.conductors
                    .iter()
                    .map(|w| (w.a.clone(), w.b.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let mut wires: Vec<Span> = vec![];
        for &(a, b) in &pairs {
            let mut best: Option<(bool, f64, usize, usize, usize)> = None;
            for (i, pa) in left[a].iter().enumerate() {
                for (j, pb) in left[b].iter().enumerate() {
                    let fresh = !locked.contains(&ends(&module, pa, pb));
                    let key = (fresh, distance(pa, pb), i + j, i, j);
                    if best.is_none_or(|b| (key.0, key.1, key.2) < (b.0, b.1, b.2)) {
                        best = Some(key);
                    }
                }
            }
            let (_, _, _, i, j) = best.expect("every group has the points it needs");
            let from = left[a].remove(i);
            let to = left[b].remove(j);
            wires.push(Span { from, to });
        }
        for wire in &wires {
            used.insert(wire.from.clone());
            used.insert(wire.to.clone());
        }
        let rule = match (&policy.strategy, hub) {
            (Strategy::Star { .. }, Some(h)) => Some(groups[order[h]].ports[0].clone()),
            _ => None,
        };
        plans.push(Plan(net.id.clone(), module.clone(), wires, policy, rule));
    }
    // Wire designators are unique per assembly: a module inside one that is
    // no assembly of its own numbers its wires with the assembly's.
    let unit_of = |path: &str| -> String {
        let mut at = Some(path);
        while let Some(here) = at {
            if assembly(here) {
                return here.to_owned();
            }
            at = index.instance(here).and_then(|i| i.parent.as_deref());
        }
        path.to_owned()
    };
    let units: BTreeMap<String, String> = (design.instances.iter())
        .filter(|i| i.kind == InstanceKind::Module)
        .map(|i| (i.path.clone(), unit_of(&i.path)))
        .collect();
    drop(index);
    let unit = |module: &str| {
        units
            .get(module)
            .cloned()
            .unwrap_or_else(|| module.to_owned())
    };
    // Every name taken in an assembly: its conductors' and its parts', a
    // cable's among them, each by its path below the assembly.
    let mut names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for instance in &design.instances {
        let Some(parent) = instance.parent.as_deref() else {
            continue;
        };
        let unit = unit(parent);
        let name = (instance.path.strip_prefix(&unit))
            .and_then(|rest| rest.strip_prefix('/'))
            .unwrap_or(&instance.path)
            .to_owned();
        names.entry(unit).or_default().insert(name);
    }
    for connection in &design.connections {
        let shown = (connection.designator.clone()).unwrap_or_else(|| connection.name().to_owned());
        names
            .entry(unit(&connection.owner))
            .or_default()
            .insert(shown);
    }

    // Write the plans: the connections.
    let mut taken: BTreeSet<String> = (design.connections.iter()).map(|c| c.id.clone()).collect();
    // A locked conductor's name is reserved, so a new one never takes it;
    // each is claimed by the first planned conductor between its ends.
    let mut claims: BTreeMap<(String, (String, String)), Vec<LockedConductor>> = BTreeMap::new();
    for (module, (_, lock)) in locks {
        for locked in &lock.conductors {
            taken.insert(format!("{module}/connection:{}", locked.name));
            names
                .entry(unit(module))
                .or_default()
                .insert(locked.name.clone());
            claims
                .entry((module.clone(), (locked.a.clone(), locked.b.clone())))
                .or_default()
                .push(locked.clone());
        }
    }
    let mut lock_findings = vec![];
    let mut realized: BTreeMap<String, serde_json::Map<String, Value>> = BTreeMap::new();
    for Plan(net_id, module, spans, policy, hub) in plans {
        let net = design.nets.iter().find(|n| n.id == net_id).unwrap().clone();
        let class = class_of.get(net_id.as_str()).cloned().flatten();

        // The sheet's `Wired` first, then the class, then the policy's
        // default.
        let wired = given.get(&net_id);
        let colour = (wired.and_then(|w| w.colour.clone())).or_else(|| {
            (class.as_deref().and_then(|c| policy.colour.get(c)))
                .or(policy.default_colour.as_ref())
                .cloned()
        });
        let size = (wired.and_then(|w| w.gauge.clone())).or_else(|| {
            (class.as_deref().and_then(|c| policy.gauge.get(c)))
                .or(policy.default_gauge.as_ref())
                .cloned()
        });
        let record_name = (policy.conductor.ty.get("name").and_then(Value::as_str))
            .unwrap_or("pf.Conductor")
            .to_owned();
        design
            .types
            .entry(record_name.clone())
            .or_insert_with(|| policy.conductor.ty.clone());
        let mut made = vec![];
        for span in &spans {
            let key = (module.clone(), ends(&module, &span.from, &span.to));
            let locked = claims
                .get_mut(&key)
                .and_then(|c| (!c.is_empty()).then(|| c.remove(0)));
            let name = match &locked {
                Some(locked) => locked.name.clone(),
                None => {
                    let used = names.entry(unit(&module)).or_default();
                    let mut n = 1;
                    let name = loop {
                        let name = policy.designators.replace("{n}", &n.to_string());
                        if !taken.contains(&format!("{module}/connection:{name}"))
                            && !used.contains(&name)
                        {
                            break name;
                        }
                        n += 1;
                    };
                    used.insert(name.clone());
                    name
                }
            };
            let mut connection = Connection::new(
                &module,
                &name,
                &net_id,
                "conductor",
                End::Port(span.from.clone()),
                End::Port(span.to.clone()),
            );
            taken.insert(connection.id.clone());
            if locked.is_none() {
                if let Some((file, _)) = locks.get(&module) {
                    let (a, b) = &key.1;
                    lock_findings.push((connection.id.clone(), format!(
                        "the rule derives a {} from {a} to {b} that {file} does not have; run pf lock to keep it",
                        pf_aspects::words(pf_aspects::Domain::Electrical.as_str()).built())));
                }
            }
            connection.ty = Some(record_name.clone());
            connection.aspects = policy.conductor.aspects.clone();
            connection.origin = Some(Provenance::Derived { tool: TOOL.into() });
            let derived = Provenance::Derived { tool: TOOL.into() };
            // A locked conductor keeps the values it was built with, as
            // inputs; a rule that now says otherwise is a finding, never a
            // silent change.
            let (colour, gauge, source) = match &locked {
                Some(locked) => {
                    let file = locks[&module].0.clone();
                    if locked.colour != colour {
                        lock_findings.push((
                            connection.id.clone(),
                            format!(
                                "{name} is locked {}; the rule now makes it {}",
                                locked.colour.as_deref().unwrap_or("no colour"),
                                colour.as_deref().unwrap_or("no colour")
                            ),
                        ));
                    }
                    let locked_size = Some(&locked.gauge).filter(|g| !g.is_null());
                    if locked_size != size.as_ref() {
                        lock_findings.push((
                            connection.id.clone(),
                            format!(
                                "{name} is locked {}; the rule now makes it {}",
                                sized(locked_size),
                                sized(size.as_ref())
                            ),
                        ));
                    }
                    (
                        locked.colour.clone(),
                        locked_size.cloned(),
                        Provenance::Input { source: file },
                    )
                }
                None => (colour.clone(), size.clone(), derived),
            };
            if let Some(colour) = &colour {
                connection.attributes.insert("colour".into(), json!(colour));
                connection
                    .provenance
                    .insert("colour".into(), source.clone());
            }
            if let Some(gauge) = gauge {
                connection.attributes.insert("gauge".into(), gauge);
                connection.provenance.insert("gauge".into(), source);
            }
            // Anything else the conductor type defaults, as any one of it has.
            for (key, schema) in (policy
                .conductor
                .ty
                .get("attributes")
                .and_then(Value::as_object))
            .into_iter()
            .flatten()
            {
                if let Some(default) = schema.get("default").filter(|d| !d.is_null()) {
                    connection
                        .attributes
                        .entry(key.clone())
                        .or_insert_with(|| default.clone());
                }
            }
            made.push(connection.id.clone());
            design.connections.push(connection);
        }
        let mut entry = serde_json::Map::new();
        entry.insert(
            "rule".into(),
            json!(if hub.is_some() { "star" } else { "chain" }),
        );
        if let Some(hub) = hub {
            entry.insert("hub".into(), json!(hub));
        }
        entry.insert("conductors".into(), json!(made));
        let missing: Vec<&str> = [(colour.is_none(), "colour"), (size.is_none(), "size")]
            .into_iter()
            .filter_map(|(none, what)| none.then_some(what))
            .collect();
        if !missing.is_empty() {
            findings.push(Finding::new(
                &design.index(),
                "wiring",
                &net_id,
                Outcome::Insufficient,
                made.clone(),
                format!(
                    "{} carries {}, and the policy gives that no {}",
                    net.name,
                    class.as_deref().unwrap_or("no class"),
                    missing.join(" and no ")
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
        for locked in left {
            lock_findings.push((
                module.clone(),
                format!(
                    "{file} has {} from {a} to {b}, and the rule no longer derives it",
                    locked.name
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
        .map_err(|e| WiringError::Invalid(e.to_string()))?;
    Ok(findings)
}
