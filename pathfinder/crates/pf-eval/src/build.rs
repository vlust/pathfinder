//! Building the four records while a design evaluates. Nothing here is a
//! rule of the kernel: `Design::validate` checks the result. These are the
//! authoring rules, reported where the author can fix them.
//!
//! # What a sheet passes
//!
//! A sheet connects in one way: it passes a value where a net is wanted, into
//! a component's port, an io of its module, a child module's parameter or an
//! interface field. The value is a net, a conductor (or one end of a cable's
//! conductor), or a termination applied to ends; each is exactly one net,
//! and a port takes one. Two ends reach one port only as one termination
//! over both, a twin ferrule.
//!
//! - **A net** puts the port on it. A port stands for the net it is on.
//! - **A conductor** puts one of its ends there and the port on its net. A
//!   conductor stated on a net is a span of it; one stated on none makes
//!   its own, owned by the module that states it and named after it, the
//!   first time it is passed. Its ends are interchangeable: the first place
//!   gets end a, the second end b, and a third is an error naming the two
//!   places that have them. A cable's conductor is passed by end, `w.a1`,
//!   since the cable cannot be turned round conductor by conductor; passing
//!   one end twice is an error.
//! - **A termination** on ends places those ends, and is recorded on each of
//!   them, with the port when it was passed into one. On a net it says how
//!   whatever a crate derives to that port ends: a statement of the module.
//!
//! The nets of one value are made one: conductors given no net share one, a
//! conductor given none joins one the sheet stated, and two nets the sheet
//! stated are an error naming both. A net that is joined to another is
//! gone, and every port, io field and connection on it moves to the other.
//!
//! An end passed to an io leaves the module there. An end handed to a child
//! or into an interface field lands, when the module closes, on the one port
//! of that net inside the module, as a lead lands. Where the child's sheet
//! passes the field into several ports, the end lands on the first: each
//! module records, under `pf.entries`, where each such io field enters it,
//! and a lead from outside lands there too.
//!
//! # What a layout sheet states
//!
//! A layout sheet connects nothing ([`crate::layout`]). A conductor it
//! states names the ports its two ends land on, end a first: both must be
//! on one net already, and the conductor is a span of it; two ports on two
//! nets stop the build at that line. An end given no port is free, as one
//! passed nowhere is. Where the sheet names a parameter over several ports
//! one net goes on, the end takes the first of them no conductor lands on
//! yet. A termination on a port, `FERRULE_075(f1.p2)`, given as an end,
//! finishes that end there; stated on its own, it finishes whatever the
//! wiring policy derives to that port, as one on a net passed into a port
//! does. One of several ends, a twin ferrule, is given as an end to each
//! conductor it takes, and is placed once all have: one left short when
//! the sheet is done holds an end that lands nowhere, an error at the
//! line of the first.
//!
//! # When a module closes
//!
//! Every conductor it states is checked: one passed nowhere is an error, a
//! cable's spare excepted; one passed once has a free end, which the open
//! check reports.
//! Then each net its conductors leave at io fields: a net nobody stated that
//! reaches one field is the net outside; a net the sheet stated names the
//! fields it reaches and joins them inside, while each keeps its own net
//! outside, and two stated nets outside reached through it are a short and
//! an error naming both. A net nobody stated that reaches two fields is one
//! only where a cable's two sides leave with no port on it; from a port it
//! is an error that says to state the net. A single conductor with
//! both ends at io fields belongs in the sheet above, and is an error. Two
//! conductor ends that meet on a net of the module with no port are an
//! error at the line that made the child they come from: they need a part
//! between them. A termination applied and passed nowhere finishes nothing,
//! and is an error at the line that applied it.
use std::collections::{BTreeMap, BTreeSet};

use anyhow::{bail, ensure};
use pf_ir::{escape, unescape, valid_name, Attributes, Design, Instance, InstanceKind, Net, Port};
use serde_json::Value;

use crate::values::NetValue;

/// The aspect a connection records which of its ends the evaluator chose
/// among the ports of a parameter, by end name.
pub(crate) const CHOSEN: &str = "pf.chosen";

/// The aspect a component's deliberately open ports are recorded under.
pub(crate) const NOT_CONNECTED: &str = "pf.not_connected";

/// The aspect a module records, by io field, the port inside where the
/// field enters it, when its sheet passes the field into several: the first
/// it passes it into. Read by `pf_aspects::conductors`.
pub(crate) const ENTRIES: &str = pf_aspects::ENTRIES;

/// What a component's port is given.
pub(crate) enum PortNet {
    /// An existing net: the port joins it.
    On(NetValue),
    /// Nothing: a fresh single-port net of a net type, and whether that was
    /// on purpose.
    Fresh {
        domain: String,
        class: Option<String>,
        open: bool,
    },
}

/// One of a component's own nets, by the names of the ports it joins.
pub(crate) struct OwnNet {
    pub name: Option<String>,
    pub pins: Vec<String>,
}

pub(crate) struct ComponentSpec {
    pub name: String,
    pub pins: BTreeMap<String, PortNet>,
    pub nets: Vec<OwnNet>,
    pub ty: Option<String>,
    pub attributes: Attributes,
    pub aspects: BTreeMap<String, Value>,
}

pub(crate) struct Built {
    pub path: String,
    /// Port name to its port id and the module net it sits on.
    pub ports: BTreeMap<String, (String, NetValue)>,
}

/// What a sheet passes where a net is wanted, one value of it: a net, a
/// conductor, one end of a cable's conductor, or a termination applied to
/// one or more of those. Each is exactly one net.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Item {
    /// A net, by id: a port stands for the net it is on.
    Net(String),
    /// A conductor: its next free end goes where it is passed.
    Conductor(String),
    /// One end of a cable's conductor: the connection's id and 0 for a, 1
    /// for b.
    End(String, usize),
    Termination(Box<Applied>),
}

/// A termination type applied in a sheet to the ends it goes on, or to a
/// net, where it says how whatever a crate derives to the port ends.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Applied {
    /// Which application this is, so one passed nowhere is found.
    pub id: usize,
    /// The type's name in messages, `FERRULE_05`.
    pub name: String,
    pub form: String,
    pub parts: Vec<Value>,
    /// How many ends it takes: one, or two for a twin ferrule.
    pub takes: usize,
    /// The conductor sizes it is for; none when its type states none.
    pub sizes: Vec<pf_aspects::Size>,
    pub targets: Vec<Item>,
}

/// One end of a conductor a layout sheet states: the ports it may land on,
/// one, or the ports of a parameter one net goes on, and the termination
/// stated on it.
#[derive(Debug, Clone)]
pub(crate) struct EndAt {
    pub ports: Vec<String>,
    pub termination: Option<Applied>,
}

impl Item {
    /// Whether it puts a conductor's end where it is passed.
    pub fn leads(&self) -> bool {
        match self {
            Item::Net(_) => false,
            Item::Conductor(_) | Item::End(..) => true,
            Item::Termination(applied) => applied.targets.iter().any(Item::leads),
        }
    }
}

/// Where a conductor's end is placed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum To {
    /// A port of a component, by id.
    Port(String),
    /// An io field of the module that states the conductor: the end leaves
    /// the module there.
    Io(String),
    /// A net handed to a child module, by the child's path: the end lands
    /// on the one port of that net inside the child.
    Net(String, String),
    /// Nowhere, on purpose: `NotConnected(end)`.
    Open,
}

/// One end of a stated conductor, once it is passed somewhere.
#[derive(Debug, Clone)]
pub(crate) struct Placement {
    pub to: To,
    /// The sheet line that passed it.
    pub at: String,
}

/// A conductor or pipe a sheet stated, while the module that states it is
/// open: its connection is in the design from the start, and its ends are
/// filled in as it is passed.
#[derive(Debug, Clone)]
pub(crate) struct Stated {
    pub id: String,
    pub shown: String,
    /// Its own name, composed: the net it makes when given none is named so.
    pub name: String,
    pub owner: String,
    pub domain: String,
    /// The sheet line that stated it.
    pub at: String,
    /// The cable it is one conductor of: its ends are on sides, and one
    /// whose ends are never passed is a spare.
    pub cable: Option<String>,
    pub ends: [Option<Placement>; 2],
}

/// What a sheet states about a conductor or pipe.
pub(crate) struct ConductorSpec {
    pub name: String,
    pub net: Option<String>,
    pub domain: String,
    pub by: String,
    pub designator: Option<String>,
    pub ty: Option<String>,
    pub cable: Option<String>,
    pub attributes: Attributes,
    pub aspects: BTreeMap<String, Value>,
}

pub(crate) struct Build {
    pub design: Design,
    /// The modules being evaluated, outermost first, as instance indices.
    stack: Vec<usize>,
    paths: BTreeSet<String>,
    net_ids: BTreeSet<String>,
    connection_ids: BTreeSet<String>,
    /// Nets nobody wrote: a port's own when it was given nothing, and an io
    /// field's when the parent passed none.
    unstated: BTreeSet<String>,
    /// Where each net that was joined to another went. A value a sheet holds
    /// still names the old one, and is read through this.
    joined: BTreeMap<String, String>,
    /// The conductors of the modules still open.
    stated: Vec<Stated>,
    /// Each termination applied, by id: where, and whether it was passed.
    applied: Vec<(String, String, bool)>,
    /// Where each module instance was made, by path.
    calls: BTreeMap<String, String>,
    /// Terminations a layout sheet stated on ports, by application id, with
    /// the ports: one given to no conductor finishes what is derived there.
    at_ports: Vec<(Applied, Vec<String>)>,
    /// The modules whose layout sheet says what they expose, by path.
    exposing: BTreeSet<String>,
    /// Terminations of several ends a layout sheet gave to conductors as
    /// an end, by application id: the port they are on, and the ends given
    /// so far with the line that gave each. They are placed when full.
    shared: BTreeMap<usize, Shared>,
}

/// A termination of several ends being given them: its port, its name, and
/// each end so far with the line that gave it.
type Shared = (String, String, Vec<(Item, String)>);

fn check_name(what: &str, value: &str) -> anyhow::Result<()> {
    ensure!(
        valid_name(value),
        "{what} name {value:?} must be nonempty and contain no '/', ':', '#', or control characters"
    );
    Ok(())
}

pub(crate) fn check_aspect_name(name: &str) -> anyhow::Result<()> {
    let namespaced = name
        .split_once('.')
        .is_some_and(|(library, rest)| !library.is_empty() && !rest.is_empty());
    ensure!(
        pf_ir::ASPECTS.contains(&name) || namespaced,
        "unknown aspect {name:?}; the kernel's are {}, and a library's own needs a namespaced name such as library.name",
        pf_ir::ASPECTS.join(", ")
    );
    Ok(())
}

impl Build {
    pub fn new(root: &str, ty: &str) -> anyhow::Result<Self> {
        check_name("design", root)?;
        let mut design = Design::new(root);
        design.instances[0].ty = Some(ty.into());
        Ok(Self {
            design,
            stack: vec![0],
            paths: BTreeSet::from([root.to_owned()]),
            net_ids: BTreeSet::new(),
            connection_ids: BTreeSet::new(),
            unstated: BTreeSet::new(),
            joined: BTreeMap::new(),
            stated: vec![],
            applied: vec![],
            calls: BTreeMap::new(),
            at_ports: vec![],
            exposing: BTreeSet::new(),
            shared: BTreeMap::new(),
        })
    }

    pub fn current(&self) -> &Instance {
        &self.design.instances[*self.stack.last().expect("the root is always open")]
    }

    pub fn current_mut(&mut self) -> &mut Instance {
        let index = *self.stack.last().expect("the root is always open");
        &mut self.design.instances[index]
    }

    /// The module that owns a net the current module creates for an io field
    /// nobody passed: its parent, which is what joins the net to anything
    /// outside; the root has no parent and owns its own.
    pub fn outer(&self) -> &Instance {
        let depth = self.stack.len();
        &self.design.instances[self.stack[depth.saturating_sub(2)]]
    }

    pub fn is_root(&self) -> bool {
        self.stack.len() == 1
    }

    fn child(&mut self, name: &str, kind: InstanceKind) -> anyhow::Result<Instance> {
        check_name("instance", name)?;
        let parent = self.current().path.clone();
        let path = format!("{parent}/{name}");
        ensure!(
            self.paths.insert(path.clone()),
            "{parent} already has an instance named {name}"
        );
        Ok(Instance::new(path, Some(&parent), kind))
    }

    pub fn begin_module(&mut self, name: &str, ty: &str, at: &str) -> anyhow::Result<String> {
        let mut module = self.child(name, InstanceKind::Module)?;
        module.ty = Some(ty.into());
        let path = module.path.clone();
        self.calls.insert(path.clone(), at.to_owned());
        self.stack.push(self.design.instances.len());
        self.design.instances.push(module);
        Ok(path)
    }

    pub fn end_module(&mut self) {
        debug_assert!(self.stack.len() > 1, "the root is closed by finish");
        self.stack.pop();
    }

    /// A net in `owner`. `id_name` is what identifies it: an authored name as
    /// written, or a composed one whose parts were escaped before joining so
    /// `a.b:c` and `a:b.c` cannot meet. That escaping is identity, not language:
    /// the name anyone is shown reads the way the author wrote it.
    fn net(
        &mut self,
        owner: &str,
        domain: &str,
        id_name: &str,
        composed: bool,
    ) -> anyhow::Result<NetValue> {
        check_name("net", id_name)?;
        let name = if composed {
            unescape(id_name)
        } else {
            id_name.to_owned()
        };
        let id = format!("{owner}/net:{id_name}");
        ensure!(
            self.net_ids.insert(id.clone()),
            "duplicate net name {name:?} in {owner}"
        );
        self.design.nets.push(Net {
            id: id.clone(),
            owner: owner.into(),
            domain: domain.into(),
            class: None,
            name,
            origin: None,
            ports: vec![],
            io: vec![],
        });
        Ok(NetValue {
            id,
            domain: domain.into(),
        })
    }

    /// Give a net its class. A net keeps the first class stated for it; a
    /// different one later is refused with the class it already has, which
    /// the caller reports on the line that stated it.
    pub fn classify(&mut self, net: &str, class: &str) -> Result<(), String> {
        let net = &self.resolve(net);
        let record = (self.design.nets.iter_mut().rev())
            .find(|n| n.id == *net)
            .expect("a net value always names a net of the design");
        match &record.class {
            None => {
                record.class = Some(class.to_owned());
                Ok(())
            }
            Some(held) if held == class => Ok(()),
            Some(held) => Err(held.clone()),
        }
    }

    /// A net of the current module under a name the author wrote.
    pub fn authored_net(&mut self, domain: &str, name: &str) -> anyhow::Result<NetValue> {
        let owner = self.current().path.clone();
        self.net(&owner, domain, name, false)
    }

    /// A net of the current module under a name Pathfinder composed from
    /// already escaped parts.
    pub fn composed_net(&mut self, domain: &str, composed: &str) -> anyhow::Result<NetValue> {
        let owner = self.current().path.clone();
        self.net(&owner, domain, composed, true)
    }

    /// The net for an io field the parent did not pass.
    pub fn io_net(&mut self, domain: &str, field: &str) -> anyhow::Result<NetValue> {
        if self.is_root() {
            return self.composed_net(domain, field);
        }
        let owner = self.outer().path.clone();
        let child = escape(self.current().name());
        let net = self.net(&owner, domain, &format!("{child}.{field}"), true)?;
        self.unstated.insert(net.id.clone());
        Ok(net)
    }

    /// The net a value names now: itself, or the net it was joined to.
    pub fn resolve(&self, net: &str) -> String {
        let mut at = net;
        while let Some(next) = self.joined.get(at) {
            at = next;
        }
        at.to_owned()
    }

    /// Every net that was joined to another, and the one it is now.
    pub fn joins(&self) -> BTreeMap<String, String> {
        (self.joined.keys())
            .map(|net| (net.clone(), self.resolve(net)))
            .collect()
    }

    /// Whether `net` is one nobody wrote, as seen from the module being
    /// evaluated: that module's own io is its interface, and stated.
    fn unstated_here(&self, net: &str) -> bool {
        self.unstated.contains(net) && !self.current().io.values().any(|id| id == net)
    }

    /// Move everything on `from` to `into`, and forget `from`.
    fn join(&mut self, from: &str, into: &str) -> anyhow::Result<()> {
        let class_of = |id: &str| {
            (self.design.nets.iter())
                .find(|n| n.id == id)
                .and_then(|n| n.class.clone())
        };
        match (class_of(from), class_of(into)) {
            (Some(a), Some(b)) if a != b => bail!(
                "{} carries {a} and {} carries {b}; one net carries one class",
                self.net_name(from),
                self.net_name(into)
            ),
            (Some(class), None) => {
                self.classify(into, &class).expect("the net had no class");
            }
            _ => {}
        }
        for port in &mut self.design.ports {
            if port.net == from {
                port.net = into.to_owned();
            }
        }
        for instance in &mut self.design.instances {
            for id in instance.io.values_mut() {
                if id == from {
                    *id = into.to_owned();
                }
            }
        }
        for connection in &mut self.design.connections {
            if connection.net == from {
                connection.net = into.to_owned();
            }
        }
        self.design.nets.retain(|n| n.id != from);
        self.unstated.remove(from);
        // The id stays taken, so no later net is mistaken for the old one.
        self.joined.insert(from.to_owned(), into.to_owned());
        Ok(())
    }

    fn net_name(&self, id: &str) -> String {
        (self.design.nets.iter())
            .find(|n| n.id == id)
            .map_or_else(|| id.to_owned(), |n| n.name.clone())
    }

    fn owner_of(&self, net: &str) -> String {
        (self.design.nets.iter())
            .find(|n| n.id == net)
            .map(|n| n.owner.clone())
            .unwrap_or_default()
    }

    /// Record where each io field of the module being closed enters it: the
    /// first port inside, in the order its sheet passes the field, where
    /// the sheet passes it into more than one. A conductor from outside
    /// lands there, and a wiring policy wires onward from it to the rest.
    /// The sheet reads in that order too: the strip a field arrives on is
    /// written before the parts it feeds.
    fn record_entries(&mut self) {
        // An assembly says where each field enters it: what it exposes.
        if self.exposing.contains(&self.current().path) {
            return;
        }
        let here = self.current().path.clone();
        let io = self.current().io.clone();
        let mut entries = serde_json::Map::new();
        for (field, net) in io {
            let net = self.resolve(&net);
            // Ports are in the design in the order the sheets made them.
            let inside: Vec<&Port> = (self.design.ports.iter())
                .filter(|p| p.net == net && pf_ir::within(&p.instance, &here))
                .collect();
            if let [first, _, ..] = inside[..] {
                entries.insert(field, Value::String(first.id.clone()));
            }
        }
        if !entries.is_empty() {
            (self.current_mut().aspects).insert(ENTRIES.into(), Value::Object(entries));
        }
    }

    /// Where an end handed to `child` as `net` lands: on the one port of
    /// that net inside the child, as a lead lands, or where the child's
    /// sheet has the net enter when it has several.
    fn land(&self, shown: &str, which: &str, net: &str, child: &str) -> anyhow::Result<pf_ir::End> {
        let net = self.resolve(net);
        let inside: Vec<&Port> = (self.design.ports.iter())
            .filter(|p| p.net == net && pf_ir::within(&p.instance, child))
            .collect();
        let entry = (self.design.instances.iter())
            .find(|i| i.path == child)
            .and_then(|i| i.aspects.get(ENTRIES))
            .and_then(Value::as_object)
            .and_then(|entries| {
                (entries.values().filter_map(Value::as_str))
                    .find(|port| inside.iter().any(|p| p.id == *port))
            });
        if let Some(entry) = entry {
            return Ok(pf_ir::End::Port(entry.to_owned()));
        }
        match inside[..] {
            [one] => Ok(pf_ir::End::Port(one.id.clone())),
            [] => bail!(
                "{shown} end {which} is handed to {child} on net {}, and nothing in {child} is on it to land on",
                self.net_name(&net)
            ),
            _ => bail!(
                "{shown} end {which} is handed to {child} on net {}, which has {} ports there ({}); an end lands on one",
                self.net_name(&net),
                inside.len(),
                inside.iter().map(|p| p.id.as_str()).collect::<Vec<_>>().join(", ")
            ),
        }
    }

    /// Make a net of the module being evaluated name one of its io fields.
    /// Two stated nets outside, reached through it, are a short across it.
    fn name_field(&mut self, shown: &str, net: &str, field: &str) -> anyhow::Result<()> {
        let io = self.current().io.clone();
        let outside = |f: &str| io.get(f).cloned().unwrap_or_default();
        let named = (self.design.nets.iter())
            .find(|n| n.id == net)
            .map(|n| n.io.clone())
            .unwrap_or_default();
        if named.iter().any(|f| f == field) {
            return Ok(());
        }
        let this = outside(field);
        let domain = |id: &str| {
            (self.design.nets.iter())
                .find(|n| n.id == id)
                .map(|n| n.domain.clone())
                .unwrap_or_default()
        };
        ensure!(
            domain(net) == domain(&this),
            "{shown}: joins {} net {} to io {field}, which is {}",
            domain(net),
            self.net_name(net),
            domain(&this)
        );
        // The nets the parent passes for the two sides are two nets, joined
        // through this one as a harness joins them. Two that carry different
        // classes are a short.
        let class = |id: &str| {
            let id = self.resolve(id);
            (self.design.nets.iter())
                .find(|n| n.id == id)
                .and_then(|n| n.class.clone())
        };
        for other in &named {
            let there = outside(other);
            if let (Some(a), Some(b)) = (class(&there), class(&this)) {
                ensure!(
                    a == b,
                    "{shown}: it joins net {} ({a}) and net {} ({b}) through {}; a conductor between two nets of different classes is a short",
                    self.net_name(&there),
                    self.net_name(&this),
                    self.net_name(net)
                );
            }
        }
        if let Some(found) = self.design.nets.iter_mut().find(|n| n.id == net) {
            found.io.push(field.to_owned());
        }
        Ok(())
    }

    /// Register a library record once. One name is one record: a second
    /// definition has to say the same thing.
    pub fn declare_type(&mut self, name: &str, record: Value) -> anyhow::Result<()> {
        ensure!(!name.trim().is_empty(), "a type needs a name");
        match self.design.types.get(name) {
            Some(existing) if *existing != record => {
                bail!("type {name:?} is defined twice, with different records")
            }
            Some(_) => {}
            None => {
                self.design.types.insert(name.into(), record);
            }
        }
        Ok(())
    }

    pub fn component(&mut self, spec: ComponentSpec) -> anyhow::Result<Built> {
        let ComponentSpec {
            name,
            pins,
            nets,
            ty,
            attributes,
            mut aspects,
        } = spec;
        for pin in pins.keys() {
            check_name("port", pin)?;
        }
        // What the call itself can get wrong is checked before the first
        // record is written, so the message is about the call and not about
        // a half-made component.
        let mut joined = BTreeSet::new();
        let mut own_names = BTreeSet::new();
        let mut own = vec![];
        for net in nets {
            ensure!(
                net.pins.len() >= 2,
                "{name}: a component's net joins at least two of its ports"
            );
            let mut domain = None;
            for pin in &net.pins {
                let on = pins.get(pin).ok_or_else(|| {
                    anyhow::anyhow!("{name}: a net names port {pin:?}, which is not one of this component's ports")
                })?;
                let pin_domain = match on {
                    PortNet::On(net) => &net.domain,
                    PortNet::Fresh { domain, .. } => domain,
                };
                ensure!(
                    *domain.get_or_insert(pin_domain) == pin_domain,
                    "{name}: a net cannot join {} port {pin:?} to a {} one",
                    pin_domain,
                    domain.unwrap()
                );
                ensure!(
                    joined.insert(pin.clone()),
                    "{name}: port {pin:?} is on two of the component's own nets; one junction is one net"
                );
            }
            let net_name = net.name.unwrap_or_else(|| net.pins[0].clone());
            check_name("net", &net_name)?;
            ensure!(
                own_names.insert(net_name.clone()),
                "{name}: duplicate net name {net_name:?}"
            );
            own.push((net_name, net.pins, domain.unwrap().clone()));
        }
        for aspect in aspects.keys() {
            check_aspect_name(aspect)?;
        }
        let open: Vec<&str> = pins
            .iter()
            .filter(|(_, on)| matches!(on, PortNet::Fresh { open: true, .. }))
            .map(|(pin, _)| pin.as_str())
            .collect();
        if !open.is_empty() {
            ensure!(
                !aspects.contains_key(NOT_CONNECTED),
                "{name}: {NOT_CONNECTED} is written by NotConnected(), not by hand"
            );
            aspects.insert(NOT_CONNECTED.into(), serde_json::json!(open));
        }

        let mut instance = self.child(&name, InstanceKind::Component)?;
        let path = instance.path.clone();
        instance.ty = ty;
        instance.attributes = attributes;
        instance.aspects = aspects;
        self.design.instances.push(instance);
        let mut ports = BTreeMap::new();
        for (pin, on) in pins {
            let net = match on {
                PortNet::On(net) => NetValue {
                    id: self.resolve(&net.id),
                    domain: net.domain,
                },
                PortNet::Fresh { domain, class, .. } => {
                    let net =
                        self.composed_net(&domain, &format!("{}.{}", escape(&name), escape(&pin)))?;
                    if let Some(class) = class {
                        self.classify(&net.id, &class)
                            .expect("a fresh net has no class yet");
                    }
                    self.unstated.insert(net.id.clone());
                    net
                }
            };
            let id = format!("{path}:{pin}");
            self.design.ports.push(Port {
                id: id.clone(),
                instance: path.clone(),
                name: pin.clone(),
                domain: net.domain.clone(),
                net: net.id.clone(),
            });
            ports.insert(pin, (id, net));
        }
        for (net_name, pins, domain) in own {
            self.design.nets.push(Net {
                id: format!("{path}/net:{net_name}"),
                owner: path.clone(),
                domain,
                class: None,
                name: net_name,
                origin: None,
                ports: pins.iter().map(|pin| format!("{path}:{pin}")).collect(),
                io: vec![],
            });
        }
        Ok(Built { path, ports })
    }
}

/// What a layout sheet exposes, `expose(...)`: what the outside of its
/// assembly may land on or mate with.
#[derive(Debug, Clone)]
pub(crate) enum Exposed {
    /// A part, by path: its ports on the assembly's io nets.
    Part(String),
    /// A port, or the ports of a parameter one net goes on.
    Ports(Vec<String>),
    /// A conductor, by its connection's id: its free end.
    Conductor(String),
    /// A cable, by its path and its conductors' ids: the free end of each
    /// that has one.
    Cable(String, Vec<String>),
    /// A module, by its path, and the ports it reaches: those on io nets.
    Within(String, Vec<String>),
}

/// What an assembly exposes, checked against its io: the rules of
/// [`crate::layout`]'s `expose`.
impl Build {
    /// Check what the layout sheet of the module being evaluated exposes,
    /// each with the line that exposed it, and record where each io field
    /// enters it: the first port exposed on its net. `sheet` is where an
    /// error about the whole of it stands. Returns the ports and the
    /// conductors exposed.
    pub fn expose(
        &mut self,
        exposed: &[(Exposed, String)],
        sheet: &str,
    ) -> Result<(Vec<String>, Vec<String>), crate::EvalError> {
        let here = self.current().path.clone();
        self.exposing.insert(here.clone());
        let fail = |at: &str, message: String| crate::EvalError::new(at, message);
        let io: Vec<(String, String)> = (self.current().io.iter())
            .map(|(field, net)| (field.clone(), self.resolve(net)))
            .collect();
        let on_io = |net: &str| io.iter().any(|(_, id)| id == net);
        let net_of = |port: &str| {
            (self.design.ports.iter())
                .find(|p| p.id == port)
                .map(|p| self.resolve(&p.net))
                .unwrap_or_default()
        };
        let mut ports: Vec<String> = vec![];
        let mut conductors: Vec<String> = vec![];
        let mut leads: Vec<(String, String, String)> = vec![];
        // A cable exposes each of its conductors with one free end; a core
        // free at both is a spare, which leads nowhere.
        let free = |id: &String| {
            (self.design.connections.iter())
                .any(|c| c.id == *id && ((c.a == pf_ir::End::Free) != (c.b == pf_ir::End::Free)))
        };
        let exposed: Vec<(Exposed, String)> = (exposed.iter())
            .map(|(item, at)| match item {
                Exposed::Cable(path, ids) => {
                    let with: Vec<String> = ids.iter().filter(|id| free(id)).cloned().collect();
                    if with.is_empty() {
                        return Err(fail(
                            at,
                            format!(
                                "{} has no free end for the outside to land",
                                self.port_name(path)
                            ),
                        ));
                    }
                    Ok(with
                        .into_iter()
                        .map(|id| (Exposed::Conductor(id), at.clone()))
                        .collect())
                }
                _ => Ok(vec![(item.clone(), at.clone())]),
            })
            .collect::<Result<Vec<Vec<_>>, _>>()?
            .into_iter()
            .flatten()
            .collect();
        let exposed = &exposed[..];
        for (item, at) in exposed {
            match item {
                Exposed::Cable(..) => unreachable!("read as its conductors above"),
                Exposed::Part(path) => {
                    let found: Vec<String> = (self.design.ports.iter())
                        .filter(|p| p.instance == *path && on_io(&self.resolve(&p.net)))
                        .map(|p| p.id.clone())
                        .collect();
                    if found.is_empty() {
                        return Err(fail(
                            at,
                            format!(
                                "{} is on no io net of {here}: expose what the outside lands on or mates with",
                                self.port_name(path)
                            ),
                        ));
                    }
                    ports.extend(found);
                }
                Exposed::Within(path, several) => {
                    let found: Vec<String> = (several.iter())
                        .filter(|port| on_io(&net_of(port)))
                        .cloned()
                        .collect();
                    if found.is_empty() {
                        return Err(fail(
                            at,
                            format!(
                                "{} reaches nothing on an io net of {here}: expose what the outside lands on or mates with",
                                self.port_name(path)
                            ),
                        ));
                    }
                    ports.extend(found);
                }
                Exposed::Ports(several) => {
                    for port in several {
                        let net = net_of(port);
                        if !on_io(&net) {
                            return Err(fail(
                                at,
                                format!(
                                    "{} is on net {}, which no io of {here} is: expose what the outside lands on or mates with",
                                    self.port_name(port),
                                    self.net_name(&net)
                                ),
                            ));
                        }
                        ports.push(port.clone());
                    }
                }
                Exposed::Conductor(id) => {
                    let record = (self.design.connections.iter())
                        .find(|c| c.id == *id)
                        .ok_or_else(|| fail(at, format!("{id} is no conductor of {here}")))?;
                    let shown = record
                        .designator
                        .clone()
                        .unwrap_or_else(|| record.name().to_owned());
                    let net = self.resolve(&record.net);
                    if !on_io(&net) {
                        return Err(fail(
                            at,
                            format!(
                                "{shown} is on net {}, which no io of {here} is: expose what the outside lands on or mates with",
                                self.net_name(&net)
                            ),
                        ));
                    }
                    if ![&record.a, &record.b]
                        .iter()
                        .any(|end| **end == pf_ir::End::Free)
                    {
                        return Err(fail(
                            at,
                            format!("{shown} has no free end for the outside to land"),
                        ));
                    }
                    // Its free end is a lead: it leaves the assembly at the
                    // io field its net is, and lands where the sheet above
                    // says, or where the net is reached outside.
                    let field = (io.iter())
                        .find(|(_, id)| *id == net)
                        .map(|(field, _)| field.clone())
                        .expect("on an io net");
                    leads.push((id.clone(), field, at.clone()));
                    conductors.push(id.clone());
                }
            }
        }
        // Every io net that reaches a port inside is reached at something
        // exposed.
        let first = exposed.first().map_or(sheet, |(_, at)| at.as_str());
        let mut entries = serde_json::Map::new();
        for (field, net) in &io {
            let inside: Vec<&Port> = (self.design.ports.iter())
                .filter(|p| self.resolve(&p.net) == *net && pf_ir::within(&p.instance, &here))
                .collect();
            if let Some(port) = ports.iter().find(|p| net_of(p) == *net) {
                entries.insert(field.clone(), Value::String(port.clone()));
                continue;
            }
            let reached = (conductors.iter()).any(|id| {
                (self.design.connections.iter())
                    .any(|c| c.id == *id && self.resolve(&c.net) == *net)
            });
            if reached || inside.is_empty() {
                continue;
            }
            return Err(fail(
                first,
                format!(
                    "io {field} reaches {} inside {here}, and nothing on it is exposed: expose the part or the port the outside lands on",
                    (inside.iter().map(|p| self.port_name(&p.id)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
        if !entries.is_empty() {
            (self.current_mut().aspects).insert(ENTRIES.into(), Value::Object(entries));
        }
        for (id, field, at) in leads {
            self.place_end(&id, None, &To::Io(field), &at)
                .map_err(|e| fail(&at, e.to_string()))?;
        }
        Ok((ports, conductors))
    }
}

/// Where a lead of an assembly below lands, `land(...)`: stated in the
/// layout sheet above both, since the assemblies it joins are siblings.
impl Build {
    /// Land the lead end `which` of the conductor `id`, or its one lead end,
    /// on the first of `ports` nothing lands on yet: a lead an assembly
    /// inside the module being evaluated exposes, onto a port this module
    /// reaches on the net the lead leaves on.
    pub fn land_lead(
        &mut self,
        id: &str,
        which: Option<usize>,
        ports: &[String],
    ) -> anyhow::Result<()> {
        let here = self.current().path.clone();
        let record = (self.design.connections.iter())
            .find(|c| c.id == id)
            .ok_or_else(|| anyhow::anyhow!("{id} is no conductor of this design"))?
            .clone();
        let shown = record
            .designator
            .clone()
            .unwrap_or_else(|| record.name().to_owned());
        let owner = record.owner.clone();
        ensure!(
            owner != here && pf_ir::within(&owner, &here),
            "{shown} is this sheet's own conductor: name the port it lands on as its end"
        );
        let ends = [&record.a, &record.b];
        let end = match which {
            Some(end) => end,
            None => (ends.iter())
                .position(|end| matches!(end, pf_ir::End::Io(_)))
                .ok_or_else(|| anyhow::anyhow!("{shown} has no lead that leaves {owner}"))?,
        };
        let field = match ends[end] {
            pf_ir::End::Io(field) => field.clone(),
            pf_ir::End::Free => bail!(
                "{shown} end {} is free inside {owner}, and not exposed: its layout sheet exposes it, expose(...), for the sheet above to land it",
                side(end)
            ),
            pf_ir::End::Port(port) => bail!(
                "{shown} end {} lands on {port} inside {owner}; it is no lead",
                side(end)
            ),
        };
        let key = format!("{id}#{}", side(end));
        let lands = |build: &Build| -> Vec<(String, String)> {
            (build.design.instances.iter())
                .filter_map(|i| Some((i, i.aspects.get(pf_aspects::LANDS)?.as_object()?)))
                .flat_map(|(_, lands)| lands.iter())
                .map(|(end, port)| (end.clone(), port.as_str().unwrap_or_default().to_owned()))
                .collect()
        };
        let landed = lands(self);
        if let Some((_, port)) = landed.iter().find(|(end, _)| *end == key) {
            bail!(
                "{shown} end {} already lands on {}",
                side(end),
                self.port_name(port)
            );
        }
        let outside = (self.design.instances.iter())
            .find(|i| i.path == owner)
            .and_then(|i| i.io.get(&field))
            .map(|net| self.resolve(net))
            .unwrap_or_default();
        let taken = |port: &String| landed.iter().any(|(_, p)| p == port);
        let port = (ports.iter())
            .find(|port| !taken(port))
            .or(ports.first())
            .ok_or_else(|| anyhow::anyhow!("{shown} is landed on no port"))?
            .clone();
        let record_port = (self.design.ports.iter())
            .find(|p| p.id == port)
            .ok_or_else(|| anyhow::anyhow!("{port} is no port of this design"))?
            .clone();
        let net = self.resolve(&record_port.net);
        ensure!(
            net == outside,
            "{shown} end {} leaves {owner} on net {}, and {} is on net {}: a layout sheet connects nothing, and these are two nets",
            side(end),
            self.net_name(&outside),
            self.port_name(&port),
            self.net_name(&net)
        );
        ensure!(
            !pf_ir::within(&record_port.instance, &owner),
            "{} is inside {owner}, where {shown} is built: a lead lands outside the assembly it leaves",
            self.port_name(&port)
        );
        let ty = (self.design.instances.iter())
            .find(|i| i.path == record_port.instance)
            .and_then(|i| i.ty.clone());
        self.admits(
            &self.port_name(&record_port.instance),
            ty.as_deref(),
            &record_port.name,
            &[Item::End(id.to_owned(), end)],
        )?;
        let lands = (self.current_mut().aspects)
            .entry(pf_aspects::LANDS.to_owned())
            .or_insert_with(|| serde_json::json!({}));
        lands[&key] = Value::String(port);
        Ok(())
    }
}

/// End a or b, by index.
pub(crate) fn side(end: usize) -> &'static str {
    ["a", "b"][end]
}

/// Passing a conductor, an end or a termination: the rules this file's doc
/// comment gives under "What a sheet passes".
impl Build {
    /// State a conductor or a pipe of the module being evaluated. Its
    /// connection is in the design from here on; where its ends are is
    /// filled in as the sheet passes it, and checked when the module closes.
    pub fn state(&mut self, spec: ConductorSpec, at: &str) -> anyhow::Result<(String, String)> {
        let ConductorSpec {
            name,
            net,
            domain,
            by,
            designator,
            ty,
            cable,
            attributes,
            aspects,
        } = spec;
        check_name("connection", &name)?;
        for aspect in aspects.keys() {
            check_aspect_name(aspect)?;
        }
        let shown = designator.clone().unwrap_or_else(|| name.clone());
        let owner = self.current().path.clone();
        let id = format!("{owner}/connection:{name}");
        ensure!(
            self.connection_ids.insert(id.clone()),
            "{owner} already has a connection named {name}"
        );
        let net = match net {
            Some(net) => {
                let net = self.resolve(&net);
                let on = self.domain_of(&net);
                ensure!(
                    on == domain,
                    "{shown} is a {} {}, and net {} is {on}",
                    domain,
                    pf_aspects::words(&domain).built(),
                    self.net_name(&net)
                );
                net
            }
            None => String::new(),
        };
        let mut connection =
            pf_ir::Connection::new(&owner, &name, &net, &by, pf_ir::End::Free, pf_ir::End::Free);
        connection.designator = designator;
        connection.ty = ty;
        connection.cable = cable.clone();
        connection.attributes = attributes;
        connection.aspects = aspects;
        self.design.connections.push(connection);
        self.stated.push(Stated {
            id: id.clone(),
            shown: shown.clone(),
            name,
            owner,
            domain,
            at: at.to_owned(),
            cable,
            ends: [None, None],
        });
        Ok((id, shown))
    }

    fn domain_of(&self, net: &str) -> String {
        (self.design.nets.iter())
            .find(|n| n.id == net)
            .map(|n| n.domain.clone())
            .unwrap_or_default()
    }

    fn stated(&self, id: &str) -> anyhow::Result<&Stated> {
        (self.stated.iter())
            .find(|s| s.id == id)
            .ok_or_else(|| anyhow::anyhow!("{id} belongs to a sheet that is already closed"))
    }

    fn record_of(&mut self, id: &str) -> &mut pf_ir::Connection {
        (self.design.connections.iter_mut())
            .find(|c| c.id == id)
            .expect("a stated conductor's connection is in the design")
    }

    /// The net a conductor is on: the one it was stated on, or the one it
    /// makes for itself the first time it is needed, named after it.
    fn conductor_net(&mut self, id: &str) -> anyhow::Result<String> {
        let held = self.record_of(id).net.clone();
        if !held.is_empty() {
            return Ok(self.resolve(&held));
        }
        let stated = self.stated(id)?.clone();
        let made = self.net(&stated.owner, &stated.domain, &stated.name, true)?;
        self.unstated.insert(made.id.clone());
        self.record_of(id).net = made.id.clone();
        Ok(made.id)
    }

    /// The net one item is on.
    fn net_of(&mut self, item: &Item, what: &str) -> anyhow::Result<String> {
        match item {
            Item::Net(id) => Ok(self.resolve(id)),
            Item::Conductor(id) | Item::End(id, _) => self.conductor_net(id),
            Item::Termination(applied) => {
                let mut net: Option<String> = None;
                for target in &applied.targets {
                    let here = self.net_of(target, what)?;
                    net = Some(match net {
                        None => here,
                        Some(before) => self.unite(&before, &here, what)?,
                    });
                }
                net.ok_or_else(|| anyhow::anyhow!("{} is applied to nothing", applied.name))
            }
        }
    }

    /// The one net a value given to `what` is: every item's, made one.
    /// Conductors given no net share one; a conductor given none joins a
    /// net that was; two nets the sheet stated are an error naming both.
    pub fn unite_items(&mut self, items: &[Item], what: &str) -> anyhow::Result<NetValue> {
        let mut net: Option<String> = None;
        for item in items {
            let here = self.net_of(item, what)?;
            net = Some(match net {
                None => here,
                Some(before) => self.unite(&before, &here, what)?,
            });
        }
        let id = net.ok_or_else(|| anyhow::anyhow!("{what} is given an empty list"))?;
        let id = self.resolve(&id);
        Ok(NetValue {
            domain: self.domain_of(&id),
            id,
        })
    }

    /// Make `a` and `b` one net, as one value says they are.
    fn unite(&mut self, a: &str, b: &str, what: &str) -> anyhow::Result<String> {
        let (a, b) = (self.resolve(a), self.resolve(b));
        if a == b {
            return Ok(a);
        }
        let (domain_a, domain_b) = (self.domain_of(&a), self.domain_of(&b));
        ensure!(
            domain_a == domain_b,
            "{what} is given {domain_a} net {} and {domain_b} net {}",
            self.net_name(&a),
            self.net_name(&b)
        );
        let (free_a, free_b) = (self.unstated_here(&a), self.unstated_here(&b));
        let (owner_a, owner_b) = (self.owner_of(&a), self.owner_of(&b));
        let (from, into) = match (free_a, free_b) {
            (false, false) => bail!(
                "{what} is given net {} and net {}; a value is one net, and these are two",
                self.net_name(&a),
                self.net_name(&b)
            ),
            (true, false) => (a, b),
            (false, true) => (b, a),
            // The one owned further out keeps everything; else the first.
            (true, true) if pf_ir::within(&owner_b, &owner_a) && owner_a != owner_b => (b, a),
            (true, true) if pf_ir::within(&owner_a, &owner_b) && owner_a != owner_b => (a, b),
            (true, true) => (b, a),
        };
        self.join(&from, &into)?;
        Ok(into)
    }

    /// How a place reads in a message.
    fn place_name(&self, to: &To) -> String {
        match to {
            To::Port(id) => id.clone(),
            To::Io(field) => format!("io {field}"),
            To::Net(net, child) => format!("net {} in {child}", self.net_name(&self.resolve(net))),
            To::Open => "NotConnected()".into(),
        }
    }

    /// Put every end `items` carries at `to`, and record each termination on
    /// the ends it finishes. `at` is the sheet line that passed them.
    pub fn place(&mut self, items: &[Item], to: &To, at: &str) -> anyhow::Result<()> {
        for item in items {
            self.place_item(item, to, at)?;
        }
        Ok(())
    }

    /// `place`, for ends the evaluator put on one of the ports of a
    /// parameter over several: each connection says which end it chose.
    pub fn place_chosen(&mut self, items: &[Item], to: &To, at: &str) -> anyhow::Result<()> {
        for item in items {
            for key in self.place_item(item, to, at)? {
                let (id, end) = key.rsplit_once('#').expect("an end key names its end");
                let record = self.record_of(id);
                match (record.aspects)
                    .entry(CHOSEN.to_owned())
                    .or_insert_with(|| serde_json::json!([]))
                {
                    Value::Array(chosen) => chosen.push(end.into()),
                    _ => unreachable!("written only here, as a list"),
                }
            }
        }
        Ok(())
    }

    fn place_item(&mut self, item: &Item, to: &To, at: &str) -> anyhow::Result<Vec<String>> {
        match item {
            Item::Net(_) => Ok(vec![]),
            Item::Conductor(id) => Ok(vec![self.place_end(id, None, to, at)?]),
            Item::End(id, end) => Ok(vec![self.place_end(id, Some(*end), to, at)?]),
            Item::Termination(applied) => {
                if let Some(slot) = self.applied.get_mut(applied.id) {
                    slot.2 = true;
                }
                if !applied.targets.iter().any(Item::leads) {
                    return self.constrain(applied, to).map(|()| vec![]);
                }
                let mut keys = vec![];
                for target in &applied.targets {
                    keys.extend(self.place_item(target, to, at)?);
                }
                let port = match to {
                    To::Port(port) => Some(port.clone()),
                    _ => None,
                };
                self.record_termination(applied, &keys, port)?;
                Ok(keys)
            }
        }
    }

    /// Record `applied` on each of the ends `keys` names, `<id>#a`, with
    /// the port they are on when they are on one.
    fn record_termination(
        &mut self,
        applied: &Applied,
        keys: &[String],
        port: Option<String>,
    ) -> anyhow::Result<()> {
        let module = self.current().path.clone();
        for key in keys {
            let (id, end) = key.rsplit_once('#').expect("an end key names its end");
            let mut on = serde_json::json!({
                "form": applied.form,
                "origin": "authored",
                "module": module,
            });
            if !applied.parts.is_empty() {
                on["parts"] = Value::Array(applied.parts.clone());
            }
            if let Some(port) = &port {
                on["at"] = port.clone().into();
            }
            let with: Vec<&String> = keys.iter().filter(|k| *k != key).collect();
            if !with.is_empty() {
                on["with"] = serde_json::json!(with);
            }
            let record = self.record_of(id);
            let slot = (record.aspects)
                .entry("terminations".to_owned())
                .or_insert_with(|| serde_json::json!({}));
            ensure!(
                slot.get(end).is_none(),
                "{key} already has a termination; an end is in one termination"
            );
            slot[end] = on;
        }
        Ok(())
    }

    /// Finish the free ends `applied` goes on, in a layout sheet: a lead
    /// crimped where it is built, `FERRULE_05(w1.b1)`, which lands where
    /// the sheet above says. An end that lands here is finished where it
    /// lands instead.
    pub fn finish_free(&mut self, applied: &Applied) -> anyhow::Result<()> {
        let mut keys = vec![];
        for target in &applied.targets {
            let (id, which) = match target {
                Item::End(id, end) => (id, Some(*end)),
                Item::Conductor(id) => (id, None),
                _ => bail!("{} goes on the free ends of conductors here", applied.name),
            };
            let stated = self.stated(id)?.clone();
            let end = match which {
                Some(end) => end,
                None => (stated.ends.iter())
                    .position(Option::is_none)
                    .ok_or_else(|| anyhow::anyhow!("{} has no free end", stated.shown))?,
            };
            if let Some(there) = &stated.ends[end] {
                bail!(
                    "{} end {} lands at {}: a termination there is given as that end, {}({})",
                    stated.shown,
                    side(end),
                    self.place_name(&there.to),
                    applied.name,
                    self.place_name(&there.to)
                );
            }
            keys.push(format!("{id}#{}", side(end)));
        }
        if let Some(slot) = self.applied.get_mut(applied.id) {
            slot.2 = true;
        }
        self.record_termination(applied, &keys, None)
    }

    /// A termination on a net: what every conductor a crate derives to
    /// this port ends in, stated for the module's crate to keep.
    fn constrain(&mut self, applied: &Applied, to: &To) -> anyhow::Result<()> {
        let To::Port(port) = to else {
            bail!(
                "{} is applied to a net and passed to {}; a termination on a net is made at a port",
                applied.name,
                self.place_name(to)
            );
        };
        let mut statement = serde_json::json!({
            "form": applied.form,
            "at": port,
        });
        if !applied.parts.is_empty() {
            statement["parts"] = Value::Array(applied.parts.clone());
        }
        if applied.takes > 1 {
            statement["conductors"] = applied.takes.into();
        }
        let module = self.current_mut();
        match (module.aspects)
            .entry("terminations".to_owned())
            .or_insert_with(|| serde_json::json!([]))
        {
            Value::Array(list) => list.push(statement),
            _ => bail!("{} states its terminations as one value", module.path),
        }
        Ok(())
    }

    /// Put one end of conductor `id` at `to`: end `which`, or the next free
    /// one of a conductor whose ends are interchangeable. Its key, `id#a`.
    fn place_end(
        &mut self,
        id: &str,
        which: Option<usize>,
        to: &To,
        at: &str,
    ) -> anyhow::Result<String> {
        let stated = self.stated(id)?.clone();
        let shown = &stated.shown;
        let end = match which {
            Some(end) => {
                if let Some(there) = &stated.ends[end] {
                    bail!(
                        "{shown} end {} is passed twice; it is already at {}",
                        side(end),
                        self.place_name(&there.to)
                    );
                }
                end
            }
            None => match stated.ends.iter().position(Option::is_none) {
                Some(end) => end,
                None => {
                    let [Some(a), Some(b)] = &stated.ends else {
                        unreachable!("both ends are placed")
                    };
                    bail!(
                        "{shown} is passed a third time; it already ends at {} and at {}, and a {} has two ends",
                        self.place_name(&a.to),
                        self.place_name(&b.to),
                        pf_aspects::words(&stated.domain).built()
                    );
                }
            },
        };
        if let (To::Io(x), Some(Placement { to: To::Io(y), .. })) = (to, &stated.ends[1 - end]) {
            ensure!(
                stated.cable.is_some(),
                "{shown}: both ends leave {}, at io {y} and io {x}; a single {} between two io fields belongs in the sheet above",
                stated.owner,
                pf_aspects::words(&stated.domain).built()
            );
        }
        if let (
            To::Port(x),
            Some(Placement {
                to: To::Port(y), ..
            }),
        ) = (to, &stated.ends[1 - end])
        {
            ensure!(
                x != y,
                "{shown}: both ends are at {x}; a connection joins two different ends"
            );
        }
        let place = Placement {
            to: to.clone(),
            at: at.to_owned(),
        };
        let index = (self.stated.iter())
            .position(|s| s.id == id)
            .expect("found above");
        self.stated[index].ends[end] = Some(place);
        let record_end = match to {
            To::Port(port) => pf_ir::End::Port(port.clone()),
            To::Io(field) => pf_ir::End::Io(field.clone()),
            To::Net(..) | To::Open => pf_ir::End::Free,
        };
        let record = self.record_of(id);
        if end == 0 {
            record.a = record_end;
        } else {
            record.b = record_end;
        }
        Ok(format!("{id}#{}", side(end)))
    }

    /// Leave an end of conductor `id` free on purpose: end `which`, or the
    /// next free one. The connection says so, and the open check does not
    /// report it.
    pub fn leave_open(&mut self, id: &str, which: Option<usize>, at: &str) -> anyhow::Result<()> {
        let key = self.place_end(id, which, &To::Open, at)?;
        let (_, end) = key.rsplit_once('#').expect("an end key names its end");
        let record = self.record_of(id);
        match (record.aspects)
            .entry(NOT_CONNECTED.to_owned())
            .or_insert_with(|| serde_json::json!([]))
        {
            Value::Array(open) => open.push(end.into()),
            _ => unreachable!("written only here, as a list"),
        }
        Ok(())
    }

    /// Record that `at` applied a termination, and give it its id.
    pub fn applied_at(&mut self, at: &str) -> usize {
        let module = self.current().path.clone();
        self.applied.push((module, at.to_owned(), false));
        self.applied.len() - 1
    }

    /// A port as a message names it: its id below the module being
    /// evaluated, `F1:2`.
    fn port_name(&self, port: &str) -> String {
        let here = format!("{}/", self.current().path);
        port.strip_prefix(&here).unwrap_or(port).to_owned()
    }

    /// State a conductor of a layout sheet between the ports its ends name:
    /// the rules this file's doc gives under "What a layout sheet states".
    pub fn state_between(
        &mut self,
        mut spec: ConductorSpec,
        ends: [Option<EndAt>; 2],
        at: &str,
    ) -> anyhow::Result<(String, String)> {
        let shown = spec.designator.clone().unwrap_or_else(|| spec.name.clone());
        // Each end's port: of several, the first no conductor lands on yet.
        let landed = |port: &str| {
            (self.design.connections.iter())
                .any(|c| [&c.a, &c.b].into_iter().any(|end| end.port() == Some(port)))
        };
        let mut chosen: [Option<(String, String)>; 2] = [None, None];
        for (k, end) in ends.iter().enumerate() {
            let Some(end) = end else { continue };
            let shared = (end.termination.as_ref())
                .and_then(|applied| self.shared.get(&applied.id))
                .map(|(port, ..)| port.clone());
            let port = match shared {
                Some(port) => port,
                None => (end.ports.iter())
                    .find(|port| !landed(port))
                    .or(end.ports.first())
                    .ok_or_else(|| anyhow::anyhow!("{shown} end {} names no port", side(k)))?
                    .clone(),
            };
            let net = (self.design.ports.iter())
                .find(|p| p.id == port)
                .map(|p| self.resolve(&p.net))
                .ok_or_else(|| anyhow::anyhow!("{port} is no port of this design"))?;
            chosen[k] = Some((port, net));
        }
        if let [Some((a, x)), Some((b, y))] = &chosen {
            ensure!(
                x == y,
                "{shown} joins {} on net {} and {} on net {}: a layout sheet connects nothing, and these are two nets",
                self.port_name(a),
                self.net_name(x),
                self.port_name(b),
                self.net_name(y)
            );
        }
        spec.net = chosen.iter().flatten().next().map(|(_, net)| net.clone());
        let sizes_of = |applied: &Applied| applied.sizes.clone();
        let (id, shown) = self.state(spec, at)?;
        for (k, end) in ends.into_iter().enumerate() {
            let (Some(end), Some((port, _))) = (end, chosen[k].clone()) else {
                continue;
            };
            let item = match end.termination {
                None => Item::End(id.clone(), k),
                Some(applied) => {
                    let sizes = sizes_of(&applied);
                    if let (false, Some(gauge)) = (sizes.is_empty(), self.gauge_of(&id)) {
                        let size: pf_aspects::Quantity = serde_json::from_value(gauge)
                            .map_err(|e| anyhow::anyhow!("the gauge of {shown} is no size: {e}"))?;
                        ensure!(
                            sizes.iter().any(|s| s.accepts(&size)),
                            "{} is for {}; {shown} is {} {}, which it does not state it takes",
                            applied.name,
                            (sizes.iter().map(ToString::to_string))
                                .collect::<Vec<_>>()
                                .join(" or "),
                            size.value,
                            size.unit
                        );
                    }
                    // A termination of several ends, a twin ferrule, is
                    // placed once every conductor it takes has given it one.
                    if applied.takes > 1 {
                        let (.., ends) = (self.shared)
                            .entry(applied.id)
                            .or_insert_with(|| (port.clone(), applied.name.clone(), vec![]));
                        ends.push((Item::End(id.clone(), k), at.to_owned()));
                        if ends.len() < applied.takes {
                            continue;
                        }
                        let (.., ends) = self.shared.remove(&applied.id).expect("just filled");
                        Item::Termination(Box::new(Applied {
                            targets: ends.into_iter().map(|(item, _)| item).collect(),
                            ..applied
                        }))
                    } else {
                        Item::Termination(Box::new(Applied {
                            targets: vec![Item::End(id.clone(), k)],
                            ..applied
                        }))
                    }
                }
            };
            let record = (self.design.ports.iter())
                .find(|p| p.id == port)
                .expect("chosen from the design's ports")
                .clone();
            let ty = (self.design.instances.iter())
                .find(|i| i.path == record.instance)
                .and_then(|i| i.ty.clone());
            self.admits(
                &self.port_name(&record.instance),
                ty.as_deref(),
                &record.name,
                std::slice::from_ref(&item),
            )?;
            if end.ports.len() > 1 {
                self.place_chosen(&[item], &To::Port(port), at)?;
            } else {
                self.place(&[item], &To::Port(port), at)?;
            }
        }
        Ok((id, shown))
    }

    /// Keep a termination a layout sheet stated on `ports`: given to a
    /// conductor it finishes that end, and given to none, what is derived
    /// to the ports when the layout sheet is done.
    pub fn stated_at_ports(&mut self, applied: Applied, ports: Vec<String>) {
        self.at_ports.push((applied, ports));
    }

    /// A termination of several ends that a layout sheet gave fewer
    /// conductors than it takes, when that sheet is done: the line that gave
    /// the first, and the error. The end it holds would land nowhere.
    pub fn unfilled(&mut self) -> Option<(String, String)> {
        let shared = std::mem::take(&mut self.shared);
        let (port, name, ends) = shared.into_values().next()?;
        let given: Vec<String> = (ends.iter())
            .map(|(item, _)| match item {
                Item::End(id, _) => self.stated(id).map(|s| s.shown.clone()).unwrap_or_default(),
                _ => String::new(),
            })
            .collect();
        Some((
            ends[0].1.clone(),
            format!(
                "{name} at {} takes the end of more than one conductor, and only {} gives it one: give it one from each, or state it on its own at the port, {name}({}), and the policy lands them",
                self.port_name(&port),
                given.join(", "),
                self.port_name(&port)
            ),
        ))
    }

    /// The layout sheet of the module being evaluated is done: each
    /// termination it stated on a port and gave to no conductor finishes
    /// what a crate derives to that port.
    pub fn finish_layout(&mut self) -> anyhow::Result<()> {
        for (applied, ports) in std::mem::take(&mut self.at_ports) {
            let unused = self.applied.get(applied.id).is_some_and(|slot| !slot.2);
            if !unused {
                continue;
            }
            self.applied[applied.id].2 = true;
            for port in ports {
                self.constrain(&applied, &To::Port(port))?;
            }
        }
        Ok(())
    }

    /// The gauge a stated conductor declares, if any.
    /// Whether a port takes what a sheet passes into it, by the landing its
    /// type states there. A port with no landing takes a net only, as a
    /// mating face does: nothing a conductor could land on is stated. A
    /// landing with a contact takes a net or a conductor, and refuses a
    /// termination, because the connector brings its own. Anything else
    /// takes a termination too. A pipe is not a conductor that lands, so it
    /// is never asked.
    pub fn admits(
        &self,
        component: &str,
        ty: Option<&str>,
        port: &str,
        items: &[Item],
    ) -> anyhow::Result<()> {
        let electrical = |id: &str| match self.stated(id) {
            Ok(stated) => stated.domain == pf_aspects::Domain::Electrical.as_str(),
            Err(_) => (self.design.connections.iter())
                .find(|c| c.id == id)
                .is_none_or(|c| c.by == "conductor"),
        };
        let landing = ty
            .and_then(|ty| self.design.types.get(ty))
            .and_then(|record| record.get("landing"))
            .and_then(|table| table.get(port));
        for item in items {
            let termination = match item {
                Item::Net(_) => continue,
                Item::Conductor(id) | Item::End(id, _) if !electrical(id) => continue,
                Item::Conductor(_) | Item::End(..) => None,
                Item::Termination(applied) => Some(applied),
            };
            let Some(landing) = landing else {
                match ty {
                    Some(ty) => bail!(
                        "{component}: port {port} takes a net only: {ty} states nothing a conductor could land on there"
                    ),
                    None => bail!(
                        "{component}: port {port} takes a net only: {component} has no type to state that a conductor could land on it"
                    ),
                }
            };
            if let (Some(applied), Some(contact)) = (termination, landing.get("contact")) {
                let part = (contact.get("parts").and_then(|p| p.get(0)))
                    .and_then(|p| {
                        ["mpn", "spec", "kind"]
                            .iter()
                            .find_map(|k| p.get(*k)?.as_str())
                    })
                    .map(|p| format!(" ({p})"))
                    .unwrap_or_default();
                let form = contact
                    .get("termination")
                    .and_then(Value::as_str)
                    .unwrap_or("contact");
                bail!(
                    "{component}: port {port} brings its own {form}{part}, so it takes no {}: pass the conductor alone",
                    applied.name
                );
            }
        }
        Ok(())
    }

    pub fn gauge_of(&self, id: &str) -> Option<Value> {
        (self.design.connections.iter())
            .find(|c| c.id == id)
            .and_then(|c| c.attributes.get("gauge").cloned())
    }

    /// The name a conductor is shown by in messages.
    pub fn shown(&self, id: &str) -> String {
        self.stated(id)
            .map(|s| s.shown.clone())
            .unwrap_or_else(|_| id.to_owned())
    }

    /// Close the module being evaluated: each end handed on as a net lands,
    /// each conductor's ends are counted, the nets its ends leave on are
    /// joined to the io fields, and what was applied and never passed is
    /// reported. Errors point at the sheet line they are about.
    pub fn close(&mut self) -> Result<(), crate::EvalError> {
        let here = self.current().path.clone();
        self.record_entries();
        let fail = |at: &str, message: String| crate::EvalError::new(at, message);
        let (mine, rest): (Vec<Stated>, Vec<Stated>) = std::mem::take(&mut self.stated)
            .into_iter()
            .partition(|s| s.owner == here);
        self.stated = rest;
        // An end handed to a child or into an interface instance lands on
        // the one port of that net inside, as a net given for an end did.
        for stated in &mine {
            for end in 0..2 {
                let Some(Placement {
                    to: To::Net(net, child),
                    at,
                }) = &stated.ends[end]
                else {
                    continue;
                };
                let landed = self
                    .land(&stated.shown, side(end), net, child)
                    .map_err(|e| fail(at, e.to_string()))?;
                let record = self.record_of(&stated.id);
                if end == 0 {
                    record.a = landed;
                } else {
                    record.b = landed;
                }
            }
        }
        for stated in &mine {
            // An end left open on purpose is passed nowhere.
            let placed: Vec<&Placement> = (stated.ends.iter().flatten())
                .filter(|p| p.to != To::Open)
                .collect();
            match placed[..] {
                [] if stated.cable.is_some() => {
                    // A spare: no connection; the cable's record lists it.
                    self.design.connections.retain(|c| c.id != stated.id);
                }
                [] => {
                    return Err(fail(
                        &stated.at,
                        format!(
                        "{} is passed nowhere; pass it into a port, or into an io to leave {here}",
                        stated.shown
                    ),
                    ))
                }
                // One end free: the open check reports it.
                _ => {}
            }
        }
        // The io fields each net's conductor ends leave at.
        let mut leaving: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();
        for stated in &mine {
            let Some(record) = self.design.connections.iter().find(|c| c.id == stated.id) else {
                continue;
            };
            let net = self.resolve(&record.net);
            for placement in stated.ends.iter().flatten() {
                if let To::Io(field) = &placement.to {
                    leaving.entry(net.clone()).or_default().push((
                        field.clone(),
                        stated.shown.clone(),
                        placement.at.clone(),
                    ));
                }
            }
        }
        for (net, leaves) in leaving {
            let net = self.resolve(&net);
            let io = self.current().io.clone();
            let mut fields: Vec<&str> = leaves.iter().map(|(f, _, _)| f.as_str()).collect();
            fields.sort();
            fields.dedup();
            if self.owner_of(&net) != here {
                // Its net is the one outside: it can leave only at a field
                // on that net.
                for (field, shown, at) in &leaves {
                    let outside = self.resolve(io.get(field).map_or("", String::as_str));
                    if outside != net {
                        return Err(fail(
                            at,
                            format!(
                                "{shown} is on net {} and leaves at io {field}, which is net {}; these are two nets",
                                self.net_name(&net),
                                self.net_name(&outside)
                            ),
                        ));
                    }
                }
                continue;
            }
            let (_, shown, at) = &leaves[0];
            if self.unstated.contains(&net) && fields.len() == 1 {
                // A net nobody stated, reaching one field: it is the net
                // outside, as a lead is.
                let outside = self.resolve(io.get(fields[0]).map_or("", String::as_str));
                let (inside, there) = (self.domain_of(&net), self.domain_of(&outside));
                if inside != there {
                    return Err(fail(
                        at,
                        format!(
                            "{shown}: joins {inside} net {} to io {}, which is {there}",
                            self.net_name(&net),
                            fields[0]
                        ),
                    ));
                }
                self.join(&net, &outside)
                    .map_err(|e| fail(at, format!("{shown}: {e}")))?;
                continue;
            }
            // A port on a net nobody stated, reaching two fields: which of
            // the two nets outside it is on is the sheet's to say. A cable's
            // two sides leaving with no port between them are a net of this
            // module that names both fields.
            if self.unstated.contains(&net) && self.design.ports.iter().any(|p| p.net == net) {
                let (_, shown, at) = leaves.last().expect("two fields");
                return Err(fail(
                    at,
                    format!(
                        "{shown}: this reaches io {} and io {} of {here} from a port on no net this \
                         sheet states; state a net here, put the port on it, and run each conductor \
                         from that net",
                        fields[0], fields[1]
                    ),
                ));
            }
            for (field, shown, at) in &leaves {
                self.name_field(shown, &net, field)
                    .map_err(|e| fail(at, e.to_string()))?;
            }
        }
        // Two conductor ends that meet on a net of this module with no port
        // between them: a lead from each of two children, say.
        let owned: Vec<String> = (self.design.nets.iter())
            .filter(|n| n.owner == here)
            .map(|n| n.id.clone())
            .collect();
        for net in owned {
            let mut meeting = vec![];
            for connection in &self.design.connections {
                let leaves = |end: &pf_ir::End| match end {
                    pf_ir::End::Io(field) => (self.design.instances.iter())
                        .find(|i| i.path == connection.owner)
                        .is_some_and(|i| i.io.get(field) == Some(&net)),
                    _ => false,
                };
                for end in [&connection.a, &connection.b] {
                    if leaves(end) {
                        meeting.push(connection);
                    }
                }
            }
            // A port a lead could land on: one outside the modules the
            // leads come from, whose own parts are their other ends.
            let landing = (self.design.ports.iter()).any(|p| {
                p.net == net && !meeting.iter().any(|c| pf_ir::within(&p.instance, &c.owner))
            });
            if landing {
                continue;
            }
            if let [.., first, last] = &meeting[..] {
                let child = |owner: &str| {
                    let rest = owner.strip_prefix(&format!("{here}/")).unwrap_or(owner);
                    format!("{here}/{}", rest.split('/').next().unwrap_or(rest))
                };
                let at = self
                    .calls
                    .get(&child(&last.owner))
                    .cloned()
                    .unwrap_or_else(|| here.clone());
                let name =
                    |c: &pf_ir::Connection| c.designator.clone().unwrap_or_else(|| c.id.clone());
                return Err(fail(
                    &at,
                    format!(
                        "{} and {} meet on net {} with no port; two {} ends need a part between them, such as a terminal or a splice",
                        name(first),
                        name(last),
                        self.net_name(&net),
                        pf_aspects::words(&self.domain_of(&net)).built()
                    ),
                ));
            }
        }
        // A termination applied here is on a port or an io, or it is on
        // nothing.
        if let Some((_, at, _)) =
            (self.applied.iter()).find(|(module, _, used)| *module == here && !used)
        {
            return Err(fail(
                at,
                "this termination is passed nowhere: it is on no port and no io, so it finishes nothing"
                    .into(),
            ));
        }
        Ok(())
    }
}
