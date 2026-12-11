//! Building the four records while a design evaluates. Nothing here is a
//! rule of the kernel: `Design::validate` checks the result. These are the
//! authoring rules, reported where the author can fix them.
//!
//! # What a schematic passes
//!
//! A schematic connects in one way: it passes a net where a net is wanted,
//! into a component's port, an io of its module, a child module's parameter
//! or an interface field. A port stands for the net it is on. A port takes
//! one net, and nothing else; how a net is built is its layout sheet's to
//! say.
//!
//! # What a layout sheet states
//!
//! A layout sheet connects nothing ([`crate::layout`]). A conductor it
//! states names the ports its two ends land on, end a first: both must be
//! on one net already, and the conductor is a span of it; two ports on two
//! nets stop the build at that line, and so does a conductor that names
//! no port at all, a cable's spare excepted. An end given no port is free:
//! a lead, when the sheet exposes it. Where the sheet names a parameter
//! over several ports one net goes on, the end takes the first of them no
//! conductor lands on yet. A termination on a port, `FERRULE_075(f1.p2)`,
//! given as an end, finishes that end there; stated on its own, it finishes
//! whatever the wiring policy derives to that port. One of several ends, a
//! twin ferrule, is given as an end to each conductor it takes, and is
//! placed once all have: one left short when the sheet is done holds an end
//! that lands nowhere, an error at the line of the first.
//!
//! # When a module closes
//!
//! A cable's conductor that lands nowhere is a spare, and no connection.
//! Two leads that meet on a net of the module with no port are an error at
//! the line that made the child they come from: they need a part between
//! them.
use std::collections::{BTreeMap, BTreeSet};

use anyhow::{bail, ensure};
use pf_ir::{escape, unescape, valid_name, Attributes, Design, Instance, InstanceKind, Net, Port};
use serde_json::Value;

use crate::values::NetValue;

/// The aspect a connection records which of its ends the evaluator chose
/// among the ports of a parameter, by end name.
pub(crate) const CHOSEN: &str = "pf.chosen";

/// The aspect a component's deliberately open ports are recorded under.
pub(crate) const NOT_CONNECTED: &str = pf_aspects::NOT_CONNECTED;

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

/// What a layout sheet places at a port or finishes: a conductor, one end
/// of a cable's conductor, or a termination applied to those.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Item {
    /// A conductor: its next free end.
    Conductor(String),
    /// One end of a cable's conductor: the connection's id and 0 for a, 1
    /// for b.
    End(String, usize),
    Termination(Box<Applied>),
}

/// A termination type applied in a layout sheet to the ends it goes on, or
/// to a port, where it says how whatever a crate derives there ends.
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

/// Where a conductor's end is placed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum To {
    /// A port of a component, by id.
    Port(String),
    /// An io field of the module that states the conductor: a lead, which
    /// leaves the module there.
    Io(String),
    /// Nowhere, on purpose: `NotConnected(end)`.
    Open,
}

/// A conductor or pipe a layout sheet stated, while the module that states
/// it is open: its connection is in the design from the start, and where
/// each end is placed is filled in as the sheet goes.
#[derive(Debug, Clone)]
pub(crate) struct Stated {
    pub id: String,
    pub shown: String,
    /// The name it was stated under, one per sheet.
    pub name: String,
    /// The module whose layout sheet stated it, which is open as long as
    /// that sheet is. Its connection's owner is another where its net is a
    /// plain module's below.
    pub by: String,
    pub domain: String,
    /// The cable it is one conductor of: one whose ends land nowhere is a
    /// spare.
    pub cable: Option<String>,
    pub ends: [Option<To>; 2],
}

/// What a layout sheet states about a conductor or pipe.
pub(crate) struct ConductorSpec {
    pub name: String,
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
    /// The conductors of the modules still open.
    stated: Vec<Stated>,
    /// Each termination applied, by id: whether it finishes an end yet.
    applied: Vec<bool>,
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
            !(self.stated.iter()).any(|s| s.by == parent && s.name == name),
            "{parent} already has a conductor named {name}; a part and a conductor of one sheet are named apart"
        );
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
        let record = (self.design.nets.iter_mut().rev())
            .find(|n| n.id == net)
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
        self.net(&owner, domain, &format!("{child}.{field}"), true)
    }

    fn net_name(&self, id: &str) -> String {
        (self.design.nets.iter())
            .find(|n| n.id == id)
            .map_or_else(|| id.to_owned(), |n| n.name.clone())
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

    /// Register a library record once. One name is one record: a second
    /// definition has to say the same thing.
    ///
    /// The design keeps the attributes the type declares itself: what its
    /// parents declare is theirs, and the library's database has the whole
    /// table (`pf library show`).
    pub fn declare_type(&mut self, name: &str, mut record: Value) -> anyhow::Result<()> {
        ensure!(!name.trim().is_empty(), "a type needs a name");
        if let Some(attributes) = record.get_mut("attributes").and_then(Value::as_object_mut) {
            attributes.retain(|_, field| field.get("declared").is_none_or(|by| by == name));
        }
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

        // A link joins two jacks: a cord plugs into each, and a third
        // would need a second cord on one of them.
        for (pin, on) in &pins {
            let PortNet::On(net) = on else { continue };
            if net.domain != pf_aspects::Domain::Network.as_str() {
                continue;
            }
            let on_it: Vec<String> = (self.design.ports.iter())
                .filter(|p| p.net == net.id)
                .map(|p| self.port_name(&p.id))
                .collect();
            ensure!(
                on_it.len() < 2,
                "{name}: jack {pin} is given link {}, which already joins {}: a link joins two jacks, each with a cord's plug in it; a switch joins several links, one at each of its jacks",
                self.net_name(&net.id),
                on_it.join(" and ")
            );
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
                PortNet::On(net) => net,
                PortNet::Fresh { domain, class, .. } => {
                    let net =
                        self.composed_net(&domain, &format!("{}.{}", escape(&name), escape(&pin)))?;
                    if let Some(class) = class {
                        self.classify(&net.id, &class)
                            .expect("a fresh net has no class yet");
                    }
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
    /// Several parts as one group, `Strip(...)`, by the ports they
    /// reach: those on io nets.
    Parts(Vec<String>),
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
            .map(|(field, net)| (field.clone(), net.clone()))
            .collect();
        let on_io = |net: &str| io.iter().any(|(_, id)| id == net);
        let net_of = |port: &str| {
            (self.design.ports.iter())
                .find(|p| p.id == port)
                .map(|p| p.net.clone())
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
        // The cores of exposed cables that leave on a net no io is: where
        // the statement is, the cable, the core and the net.
        let mut off: Vec<(String, String, String, String)> = vec![];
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
                    // Every core that leaves on a net no io is: said once,
                    // with every other cable's, below.
                    for id in &with {
                        let Some(record) = self.design.connections.iter().find(|c| c.id == *id) else {
                            continue;
                        };
                        if !on_io(&record.net) {
                            let shown =
                                (record.designator.clone()).unwrap_or_else(|| record.name().to_owned());
                            off.push((at.clone(), self.port_name(path), shown, self.net_name(&record.net)));
                        }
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
        // Every cable that leaves on nets no io is, said at once at the
        // first one's line: each net it carries out is one.
        if let Some((at, ..)) = off.first() {
            let mut cables: Vec<String> = off.iter().map(|(_, cable, ..)| cable.clone()).collect();
            cables.dedup();
            let mut nets: Vec<String> = vec![];
            for (.., net) in &off {
                if !nets.contains(net) {
                    nets.push(net.clone());
                }
            }
            let cores: Vec<String> = off.iter().map(|(_, _, core, net)| format!("{core} on {net}")).collect();
            return Err(fail(
                at,
                format!(
                    "{} {} {here} with {} free ends, and a net the outside reaches is an io of {here}, so \
                     the sheet above passes it and lands the ends on it: {} {}. Declare {} an io in the \
                     schematic, `name = io(Net)`, or of its net type, where it says `name = Net(...)`; a \
                     sheet checked on its own gets a net for each, as its parent would pass one",
                    and_list(&cables),
                    if cables.len() == 1 { "leaves" } else { "leave" },
                    if cables.len() == 1 { "its" } else { "their" },
                    and_list(&cores),
                    if cores.len() == 1 { "is not" } else { "are not" },
                    match &nets[..] {
                        [one] => format!("{one} as"),
                        _ => format!("each of {}", and_list(&nets)),
                    },
                ),
            ));
        }
        let exposed = &exposed[..];
        // Every part exposed on no io net, said at once at the first's line:
        // each with the nets its ports are on, and what a sheet writes.
        let off_io: Vec<(&String, &String)> = (exposed.iter())
            .filter_map(|(item, at)| match item {
                Exposed::Part(path) => Some((path, at)),
                _ => None,
            })
            .filter(|(path, _)| {
                !(self.design.ports.iter()).any(|p| p.instance == **path && on_io(&p.net))
            })
            .collect();
        if let Some((_, at)) = off_io.first() {
            let net_name = |id: &str| {
                (self.design.nets.iter())
                    .find(|n| n.id == id)
                    .map_or(id.to_owned(), |n| n.name.clone())
            };
            let parts: Vec<String> = (off_io.iter())
                .map(|(path, _)| {
                    let on: Vec<String> = (self.design.ports.iter())
                        .filter(|p| p.instance == **path)
                        .map(|p| format!("{} on {}", p.name, net_name(&p.net)))
                        .collect();
                    format!("{} ({})", self.port_name(path), on.join(", "))
                })
                .collect();
            let first = self.port_name(off_io[0].0);
            // The net the first part's first port is on, as the schematic
            // names it, is the one to make an io; a net it names no
            // variable by gets a name the sheet chooses.
            let onto = (self.design.ports.iter())
                .find(|p| p.instance == *off_io[0].0)
                .map(|p| net_name(&p.net))
                .filter(|n| {
                    n.starts_with(|c: char| c.is_ascii_alphabetic())
                        && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                })
                .map_or_else(
                    || "`outside = io(Net)`, given to the port the outside lands on".to_owned(),
                    |n| format!("`{n} = io(Net)` where it says `{n} = Net(...)`"),
                );
            let declared = if io.is_empty() {
                format!("{here} declares no io")
            } else {
                let fields: Vec<&str> = io.iter().map(|(f, _)| f.as_str()).collect();
                format!("{here}'s io are {}", fields.join(", "))
            };
            return Err(fail(
                at,
                format!(
                    "{} {} on no io net of {here}, and the outside reaches a module only through its io; \
                     {declared}. Make the net the outside lands on an io in the schematic, {onto}, one io \
                     for each connection the outside makes, or leave {first} out of expose(...). A sheet \
                     checked on its own gets a net for each io it declares, as its parent would pass one",
                    match &parts[..] {
                        [one] => one.clone(),
                        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
                        [] => String::new(),
                    },
                    if parts.len() == 1 { "is" } else { "are" },
                ),
            ));
        }
        for (item, at) in exposed {
            match item {
                Exposed::Cable(..) => unreachable!("read as its conductors above"),
                Exposed::Part(path) => {
                    let found: Vec<String> = (self.design.ports.iter())
                        .filter(|p| p.instance == *path && on_io(&p.net))
                        .map(|p| p.id.clone())
                        .collect();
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
                Exposed::Parts(several) => {
                    let found: Vec<String> = (several.iter())
                        .filter(|port| on_io(&net_of(port)))
                        .cloned()
                        .collect();
                    if found.is_empty() {
                        return Err(fail(
                            at,
                            format!(
                                "these parts reach nothing on an io net of {here}: expose what the outside lands on or mates with"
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
                    let net = record.net.clone();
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
                    // io field its net is, the first where the module was
                    // given the net at several, and lands where the sheet
                    // above says, or where the net is reached outside.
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
                .filter(|p| p.net == *net && pf_ir::within(&p.instance, &here))
                .collect();
            if let Some(port) = ports.iter().find(|p| net_of(p) == *net) {
                entries.insert(field.clone(), Value::String(port.clone()));
                continue;
            }
            let reached = (conductors.iter())
                .any(|id| (self.design.connections.iter()).any(|c| c.id == *id && c.net == *net));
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
            self.place_end(&id, None, &To::Io(field))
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
            .cloned()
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
        let net = record_port.net.clone();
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
            &Item::End(id.to_owned(), end),
        )?;
        let lands = (self.current_mut().aspects)
            .entry(pf_aspects::LANDS.to_owned())
            .or_insert_with(|| serde_json::json!({}));
        lands[&key] = Value::String(port);
        Ok(())
    }
}

/// Names in a sentence: `a`, `a and b`, `a, b and c`.
fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// End a or b, by index.
pub(crate) fn side(end: usize) -> &'static str {
    ["a", "b"][end]
}

/// Stating a conductor, its ends and its terminations: the rules this
/// file's doc gives under "What a layout sheet states".
impl Build {
    /// State a conductor or a pipe of the module being evaluated, a span of
    /// `net`, or of none yet for a cable's conductor that lands nowhere.
    /// Its connection is in the design from here on; where its ends are is
    /// filled in as they are placed.
    fn state(
        &mut self,
        spec: ConductorSpec,
        net: Option<String>,
    ) -> anyhow::Result<(String, String)> {
        let ConductorSpec {
            name,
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
        let here = self.current().path.clone();
        // A connection builds a net of its owner or of an ancestor. A net
        // of a plain module below, between two of its parts, `m1.q1.t1` to
        // `m1.k1.l1`, is built in that module, as a conductor the policy
        // derives on it is; the sheet that states it still names it, once.
        let owner = (net.as_ref())
            .and_then(|net| self.design.nets.iter().find(|n| n.id == *net))
            .map(|net| net.owner.clone())
            .filter(|owner| *owner != here && pf_ir::within(owner, &here))
            .unwrap_or_else(|| here.clone());
        let id = format!("{owner}/connection:{name}");
        ensure!(
            !self.paths.contains(&format!("{here}/{name}")),
            "{here} already has a part named {name}; a conductor and a part of one sheet are named apart"
        );
        ensure!(
            self.connection_ids.insert(id.clone())
                && !(self.stated.iter()).any(|s| s.by == here && s.name == name),
            "{here} already has a connection named {name}"
        );
        if let Some(net) = &net {
            let on = self.domain_of(net);
            ensure!(
                on == domain,
                "{shown} is a {} {}, and net {} is {on}",
                domain,
                pf_aspects::words(&domain).built(),
                self.net_name(net)
            );
        }
        let mut connection = pf_ir::Connection::new(
            &owner,
            &name,
            net.as_deref().unwrap_or_default(),
            &by,
            pf_ir::End::Free,
            pf_ir::End::Free,
        );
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
            by: here,
            domain,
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

    /// How a place reads in a message.
    fn place_name(&self, to: &To) -> String {
        match to {
            To::Port(id) => self.port_name(id),
            To::Io(field) => format!("io {field}"),
            To::Open => "NotConnected()".into(),
        }
    }

    /// Put the end `item` is at `to`, and record a termination on the ends
    /// it finishes; with `chosen`, the connection says which end the
    /// evaluator put on one of the ports of a parameter over several.
    fn place(&mut self, item: &Item, to: &To, chosen: bool) -> anyhow::Result<()> {
        let keys = match item {
            Item::Conductor(id) => vec![self.place_end(id, None, to)?],
            Item::End(id, end) => vec![self.place_end(id, Some(*end), to)?],
            Item::Termination(applied) => {
                self.applied[applied.id] = true;
                let mut keys = vec![];
                for target in &applied.targets {
                    match target {
                        Item::Conductor(id) => keys.push(self.place_end(id, None, to)?),
                        Item::End(id, end) => keys.push(self.place_end(id, Some(*end), to)?),
                        Item::Termination(_) => unreachable!("a termination goes on ends"),
                    }
                }
                let port = match to {
                    To::Port(port) => Some(port.clone()),
                    _ => None,
                };
                self.record_termination(applied, &keys, port)?;
                keys
            }
        };
        if chosen {
            for key in keys {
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

    /// Finish the free ends `applied` goes on: a lead crimped where it is
    /// built, `FERRULE_05(w1.b1)`, which lands where the sheet above says.
    /// An end that lands here is finished where it lands instead.
    pub fn finish_free(&mut self, applied: &Applied) -> anyhow::Result<()> {
        let mut keys = vec![];
        for target in &applied.targets {
            let (id, which) = match target {
                Item::End(id, end) => (id, Some(*end)),
                Item::Conductor(id) => (id, None),
                Item::Termination(_) => unreachable!("a termination goes on ends"),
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
                    self.place_name(there),
                    applied.name,
                    self.place_name(there)
                );
            }
            keys.push(format!("{id}#{}", side(end)));
        }
        self.applied[applied.id] = true;
        self.record_termination(applied, &keys, None)
    }

    /// A termination on a port: what every conductor a crate derives to
    /// that port ends in, stated for the module's crate to keep.
    fn constrain(&mut self, applied: &Applied, port: &str) -> anyhow::Result<()> {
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
    /// one. Its key, `id#a`.
    fn place_end(&mut self, id: &str, which: Option<usize>, to: &To) -> anyhow::Result<String> {
        let stated = self.stated(id)?.clone();
        let shown = &stated.shown;
        let end = match which {
            Some(end) => {
                if let Some(there) = &stated.ends[end] {
                    bail!(
                        "{shown} end {} is at {} already",
                        side(end),
                        self.place_name(there)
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
                        "{shown} has no free end: it ends at {} and at {}",
                        self.place_name(a),
                        self.place_name(b),
                    );
                }
            },
        };
        if let (To::Port(x), Some(To::Port(y))) = (to, &stated.ends[1 - end]) {
            ensure!(
                x != y,
                "{shown}: both ends are at {}; a connection joins two different ends",
                self.port_name(x)
            );
        }
        let index = (self.stated.iter())
            .position(|s| s.id == id)
            .expect("found above");
        self.stated[index].ends[end] = Some(to.clone());
        let record_end = match to {
            To::Port(port) => pf_ir::End::Port(port.clone()),
            To::Io(field) => pf_ir::End::Io(field.clone()),
            To::Open => pf_ir::End::Free,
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
    pub fn leave_open(&mut self, id: &str, which: Option<usize>) -> anyhow::Result<()> {
        let key = self.place_end(id, which, &To::Open)?;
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

    /// Give a termination applied in a layout sheet its id.
    pub fn applied_at(&mut self) -> usize {
        self.applied.push(false);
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
        spec: ConductorSpec,
        ends: [Option<EndAt>; 2],
        at: &str,
    ) -> anyhow::Result<(String, String)> {
        let shown = spec.designator.clone().unwrap_or_else(|| spec.name.clone());
        ensure!(
            ends.iter().any(Option::is_some) || spec.cable.is_some(),
            "{shown} lands on no port: a {} names the port each of its ends lands on, and an end it leaves free is a lead it exposes",
            pf_aspects::words(&spec.domain).built()
        );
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
                .map(|p| p.net.clone())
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
        if spec.by == pf_aspects::CORD {
            self.plugged(&shown, spec.ty.as_deref(), &chosen)?;
        }
        let net = chosen.iter().flatten().next().map(|(_, net)| net.clone());
        let (id, shown) = self.state(spec, net)?;
        for (k, end) in ends.into_iter().enumerate() {
            let (Some(end), Some((port, _))) = (end, chosen[k].clone()) else {
                continue;
            };
            let item = match end.termination {
                None => Item::End(id.clone(), k),
                Some(applied) => {
                    if let (false, Some(gauge)) = (applied.sizes.is_empty(), self.gauge_of(&id)) {
                        let size: pf_aspects::Quantity = serde_json::from_value(gauge)
                            .map_err(|e| anyhow::anyhow!("the gauge of {shown} is no size: {e}"))?;
                        ensure!(
                            applied.sizes.iter().any(|s| s.accepts(&size)),
                            "{} is for {}; {shown} is {} {}, which it does not state it takes",
                            applied.name,
                            (applied.sizes.iter().map(ToString::to_string))
                                .collect::<Vec<_>>()
                                .join(" or "),
                            size.value,
                            size.unit
                        );
                    }
                    // A termination of several ends, a twin ferrule, is
                    // placed once every conductor it takes has given it one.
                    if applied.takes > 1 {
                        let (.., given) = (self.shared)
                            .entry(applied.id)
                            .or_insert_with(|| (port.clone(), applied.name.clone(), vec![]));
                        given.push((Item::End(id.clone(), k), at.to_owned()));
                        if given.len() < applied.takes {
                            continue;
                        }
                        let (.., given) = self.shared.remove(&applied.id).expect("just filled");
                        Item::Termination(Box::new(Applied {
                            targets: given.into_iter().map(|(item, _)| item).collect(),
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
                &item,
            )?;
            self.place(&item, &To::Port(port), end.ports.len() > 1)?;
        }
        Ok((id, shown))
    }

    /// Whether a cord goes between the jacks its ends name: one at each
    /// end, each of its plug's face and taking no other cord, and its
    /// category carrying what the slower of the two runs.
    fn plugged(
        &self,
        shown: &str,
        ty: Option<&str>,
        chosen: &[Option<(String, String)>; 2],
    ) -> anyhow::Result<()> {
        let cord = match ty {
            Some(ty) => pf_aspects::Cord::of_type(&self.design, ty)?,
            None => None,
        }
        .ok_or_else(|| {
            anyhow::anyhow!(
                "{shown} is a cord of no cord type: a cord's type says its plugs, CordType(...)"
            )
        })?;
        let mut jacks = vec![];
        for (k, end) in chosen.iter().enumerate() {
            let Some((port, _)) = end else {
                bail!(
                    "{shown}'s end {} plugs into no jack: a cord plugs into a jack at each end",
                    side(k)
                );
            };
            let record = (self.design.ports.iter())
                .find(|p| p.id == *port)
                .expect("chosen from the design's ports");
            let named = self.port_name(port);
            let ty = (self.design.instances.iter())
                .find(|i| i.path == record.instance)
                .and_then(|i| i.ty.clone());
            let jack = match ty.as_deref() {
                Some(ty) => pf_aspects::jack(&self.design, ty, &record.name)?,
                None => None,
            }
            .ok_or_else(|| {
                anyhow::anyhow!("{shown}'s end {} is given {named}, which is no jack: a cord plugs into a jack a type states, Jack(...)", side(k))
            })?;
            if let Some(other) = (self.design.connections.iter()).find(|c| {
                c.by == pf_aspects::CORD
                    && [&c.a, &c.b].into_iter().any(|end| end.port() == Some(port))
            }) {
                bail!(
                    "{named} already takes {}: a jack takes one cord",
                    self.shown(&other.id)
                );
            }
            cord.plugs(k, &jack)
                .map_err(|why| anyhow::anyhow!("{shown} does not plug into {named}: {why}"))?;
            jacks.push(jack);
        }
        cord.carries(&jacks.iter().collect::<Vec<_>>())
            .map_err(|why| {
                anyhow::anyhow!(
                    "{shown} between {} and {}: {why}; take a cord of a category that carries it",
                    self.port_name(&chosen[0].as_ref().expect("both ends checked").0),
                    self.port_name(&chosen[1].as_ref().expect("both ends checked").0)
                )
            })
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
            if self.applied[applied.id] {
                continue;
            }
            self.applied[applied.id] = true;
            for port in ports {
                self.constrain(&applied, &port)?;
            }
        }
        Ok(())
    }

    /// Whether a port takes a conductor's end, by the landing its type
    /// states there. A port with no landing takes a net only, as a mating
    /// face does: nothing a conductor could land on is stated. A landing
    /// with a contact takes a conductor, and refuses a termination, because
    /// the connector brings its own. Anything else takes a termination too.
    /// A pipe is not a conductor that lands, so it is never asked.
    pub fn admits(
        &self,
        component: &str,
        ty: Option<&str>,
        port: &str,
        item: &Item,
    ) -> anyhow::Result<()> {
        let electrical = |id: &str| match self.stated(id) {
            Ok(stated) => stated.domain == pf_aspects::Domain::Electrical.as_str(),
            Err(_) => (self.design.connections.iter())
                .find(|c| c.id == id)
                .is_none_or(|c| c.by == "conductor"),
        };
        let termination = match item {
            Item::Conductor(id) | Item::End(id, _) if !electrical(id) => return Ok(()),
            Item::Conductor(_) | Item::End(..) => None,
            Item::Termination(applied) => Some(applied),
        };
        let landing = ty
            .and_then(|ty| self.design.types.get(ty))
            .and_then(|record| record.get("landing"))
            .and_then(|table| table.get(port));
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
                "{component}: port {port} brings its own {form}{part}, so it takes no {}: land the conductor there alone",
                applied.name
            );
        }
        Ok(())
    }

    /// The gauge a stated conductor declares, if any.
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

    /// Close the module being evaluated: where each io field enters it is
    /// recorded, a cable's conductor that lands nowhere is dropped as a
    /// spare, and two leads that meet with no port between them are an
    /// error at the line that made the child they come from.
    pub fn close(&mut self) -> Result<(), crate::EvalError> {
        let here = self.current().path.clone();
        self.record_entries();
        let (mine, rest): (Vec<Stated>, Vec<Stated>) = std::mem::take(&mut self.stated)
            .into_iter()
            .partition(|s| s.by == here);
        self.stated = rest;
        for stated in &mine {
            let lands = (stated.ends.iter().flatten()).any(|to| *to != To::Open);
            if !lands && stated.cable.is_some() {
                // A spare: no connection; the cable's record lists it.
                self.design.connections.retain(|c| c.id != stated.id);
            }
        }
        // Two leads that meet on a net of this module with no port between
        // them: one from each of two children, say. A lead of this module's
        // own conductors leaves it, to where the sheet above lands it: it
        // meets nothing here, though several share an io net, as the cores
        // of two sensor cables carry one 0 V out.
        let owned: Vec<String> = (self.design.nets.iter())
            .filter(|n| n.owner == here)
            .map(|n| n.id.clone())
            .collect();
        for net in owned {
            let mut meeting = vec![];
            for connection in self.design.connections.iter().filter(|c| c.owner != here) {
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
                return Err(crate::EvalError::new(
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
        Ok(())
    }
}
