//! Building the four records while a design evaluates. Nothing here is a
//! rule of the kernel: `Design::validate` checks the result. These are the
//! authoring rules, reported where the author can fix them.
//!
//! # What a conductor's end is given
//!
//! A sheet states a conductor or a pipe by its two ends, each a port, a net
//! or nothing, and the evaluator works out the one net it builds:
//!
//! - **A port** is that end. Its net counts as stated unless nobody wrote it:
//!   a port given nothing gets a net of its own, which is no statement.
//! - **A net** lands on the one port of that net inside the module that
//!   states the conductor, other than the other end's. With none inside, the
//!   module's own io field on that net is the end, a flying lead. With
//!   several, the sheet names the port.
//! - **Nothing** is a free end, which lands nowhere.
//!
//! Then the net: two free ports make one net the conductor implies, owned
//! by the sheet's module and named after the conductor; a free port joins a
//! stated net, or the net an earlier conductor implied; two different stated
//! nets are an error that names both. An io net a child was given by nobody
//! counts as free in the module that made it: that module joins it to
//! whatever its conductors reach. A net that is
//! joined to another is gone, and every port, io field and connection on it
//! moves to the other.
//!
//! An end at an io field leaves the module there, onto the field's net
//! outside. A cable's two sides may both leave: a conductor between two io
//! fields builds a net of the module, implied by it, that names both fields
//! and joins them inside, while each field keeps its own net outside. A port
//! inside that reaches two fields sits on a net the sheet states: a
//! conductor from a stated net of the module to an io field makes that net
//! name the field, and reaching a second field from a port on no stated net
//! is an error that says to state one. Two stated nets outside, reached
//! through one net of the module, are a short and an error naming both. A
//! single conductor with both ends at io fields has no reason to be in the
//! module, and is an error.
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

/// What one end of a connection is given in the sheet.
pub(crate) enum Given {
    Port(String),
    /// A parameter over several ports: the end is one of them.
    OneOf(Vec<String>),
    Net(String),
    Free,
}

pub(crate) struct ConnectionSpec {
    pub name: String,
    pub a: Given,
    pub b: Given,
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
}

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

    pub fn begin_module(&mut self, name: &str, ty: &str) -> anyhow::Result<String> {
        let mut module = self.child(name, InstanceKind::Module)?;
        module.ty = Some(ty.into());
        let path = module.path.clone();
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

    fn ports_on(&self, net: &str) -> usize {
        self.design.ports.iter().filter(|p| p.net == net).count()
    }

    fn owner_of(&self, net: &str) -> String {
        (self.design.nets.iter())
            .find(|n| n.id == net)
            .map(|n| n.owner.clone())
            .unwrap_or_default()
    }

    /// A connection of the module being evaluated: its ends resolved from
    /// what the sheet gave, the nets they are on joined where the rules in
    /// this file's doc comment say so.
    pub fn connection(&mut self, spec: ConnectionSpec) -> anyhow::Result<(String, String)> {
        let ConnectionSpec {
            name,
            a,
            b,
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
            !self.connection_ids.contains(&id),
            "{owner} already has a connection named {name}"
        );
        // A parameter over several ports lands on one with no conductor yet,
        // and the connection says the evaluator chose it.
        let mut chosen = vec![];
        let a = self.pick(&shown, "a", a, None, &mut chosen)?;
        let a_pin = match &a {
            Given::Port(pin) => Some(pin.clone()),
            _ => None,
        };
        let b = self.pick(&shown, "b", b, a_pin.as_deref(), &mut chosen)?;
        let (a_end, a_net) = self.end(&shown, "a", a, None)?;
        let other = a_pin.or_else(|| a_end.port().map(str::to_owned));
        let (b_end, b_net) = self.end(&shown, "b", b, other.as_deref())?;
        let net = match (a_net, b_net) {
            (None, None) => {
                bail!("{shown}: both ends are free, so it lands nowhere; give at least one end")
            }
            (Some(net), None) | (None, Some(net)) => net,
            (Some(a), Some(b)) => self
                .doors(&shown, &name, (&a_end, &a), (&b_end, &b), cable.is_some())?
                .map_or_else(|| self.meet(&shown, &name, &a, &b), Ok)?,
        };
        ensure!(
            a_end != b_end,
            "{shown}: both ends are the same; a connection joins two different ends"
        );
        if let Some(cable) = &cable {
            ensure!(
                pf_ir::within(cable, &owner),
                "{shown}: its cable {cable} is not inside {owner}"
            );
        }
        let mut connection = pf_ir::Connection::new(&owner, &name, &net, &by, a_end, b_end);
        connection.designator = designator;
        connection.ty = ty;
        connection.cable = cable;
        connection.attributes = attributes;
        connection.aspects = aspects;
        if !chosen.is_empty() {
            connection
                .aspects
                .insert(CHOSEN.into(), serde_json::json!(chosen));
        }
        self.connection_ids.insert(id.clone());
        self.design.connections.push(connection);
        Ok((id, net))
    }

    /// A port for an end given a parameter over several: the first of them
    /// no connection ends on yet, and not the other end's.
    fn pick(
        &self,
        shown: &str,
        which: &str,
        given: Given,
        other: Option<&str>,
        chosen: &mut Vec<String>,
    ) -> anyhow::Result<Given> {
        let Given::OneOf(ports) = given else {
            return Ok(given);
        };
        let taken = |id: &str| {
            Some(id) == other
                || (self.design.connections.iter())
                    .any(|c| c.ends().iter().any(|end| end.port() == Some(id)))
        };
        let free = ports.iter().find(|id| !taken(id)).ok_or_else(|| {
            anyhow::anyhow!(
                "{shown}: end {which} is given {}, and every one of those ports has a connection already",
                ports.join(", ")
            )
        })?;
        chosen.push(which.to_owned());
        Ok(Given::Port(free.clone()))
    }

    /// One end: what it is, and the net it is on, from what it was given.
    fn end(
        &self,
        shown: &str,
        which: &str,
        given: Given,
        other: Option<&str>,
    ) -> anyhow::Result<(pf_ir::End, Option<String>)> {
        let owner = &self.current().path;
        match given {
            Given::Free => Ok((pf_ir::End::Free, None)),
            Given::OneOf(_) => unreachable!("a parameter over several ports is picked first"),
            Given::Port(pin) => {
                let port = (self.design.ports.iter())
                    .find(|p| p.id == pin)
                    .ok_or_else(|| {
                        anyhow::anyhow!("{shown}: end {which} is {pin}, which is no port")
                    })?;
                ensure!(
                    pf_ir::within(&port.instance, owner),
                    "{shown}: end {which} is {pin}, which is not inside {owner}"
                );
                let open = (self.design.instances.iter())
                    .find(|i| i.path == port.instance)
                    .and_then(|i| i.aspects.get(NOT_CONNECTED))
                    .and_then(Value::as_array)
                    .is_some_and(|pins| pins.iter().any(|p| p.as_str() == Some(&port.name)));
                ensure!(
                    !open,
                    "{shown}: end {which} is {pin}, which the sheet marks NotConnected()"
                );
                Ok((pf_ir::End::Port(pin), Some(port.net.clone())))
            }
            Given::Net(net) => {
                let net = self.resolve(&net);
                let inside: Vec<&Port> = (self.design.ports.iter())
                    .filter(|p| p.net == net && pf_ir::within(&p.instance, owner))
                    .filter(|p| Some(p.id.as_str()) != other)
                    .collect();
                match inside[..] {
                    [one] => Ok((pf_ir::End::Port(one.id.clone()), Some(net))),
                    [] => {
                        let field = (self.current().io.iter())
                            .find(|(_, id)| **id == net)
                            .map(|(field, _)| field.clone());
                        match field {
                            Some(field) => Ok((pf_ir::End::Io(field), Some(net))),
                            None => bail!(
                                "{shown}: end {which} is net {}, and nothing in {owner} is on it to land on",
                                self.net_name(&net)
                            ),
                        }
                    }
                    _ => bail!(
                        "{shown}: end {which} is net {}, which has {} ports in {owner} ({}); give the port instead",
                        self.net_name(&net),
                        inside.len(),
                        inside.iter().map(|p| p.id.as_str()).collect::<Vec<_>>().join(", ")
                    ),
                }
            }
        }
    }

    /// The io field of the module being evaluated that names `net`.
    fn field_on(&self, net: &str) -> Option<String> {
        (self.current().io.iter())
            .find(|(_, id)| **id == net)
            .map(|(field, _)| field.clone())
    }

    /// The net a conductor builds where an end leaves its module at an io
    /// field and the other is inside on a net of the module, or leaves too:
    /// a net of the module that names those fields, joining them inside
    /// while each field keeps its own net outside. None where neither end
    /// is at a field, and the nets meet as anywhere else.
    fn doors(
        &mut self,
        shown: &str,
        name: &str,
        (a_end, a): (&pf_ir::End, &str),
        (b_end, b): (&pf_ir::End, &str),
        cable: bool,
    ) -> anyhow::Result<Option<String>> {
        let here = self.current().path.clone();
        let (a_field, b_field) = (self.field_on(a), self.field_on(b));
        // A net this module's sheet stated, one a field can be joined to.
        let stated_here =
            |s: &Self, net: &str| s.owner_of(net) == here && !s.unstated.contains(net);
        match (a_end, b_end) {
            (pf_ir::End::Io(x), pf_ir::End::Io(y)) => {
                ensure!(
                    cable,
                    "{shown}: both ends leave {here}, at io {x} and io {y}; a single conductor \
                     between two io fields belongs in the sheet above"
                );
                if x == y {
                    return Ok(None);
                }
                // The two sides of a cable leaving at two doors: the net
                // the conductor implies, owned here, names both.
                let domain = (self.design.nets.iter())
                    .find(|n| n.id == a)
                    .map(|n| n.domain.clone())
                    .unwrap_or_default();
                let implied = self.net(&here, &domain, name, true)?;
                self.unstated.insert(implied.id.clone());
                self.name_field(shown, &implied.id, x)?;
                self.name_field(shown, &implied.id, y)?;
                Ok(Some(implied.id))
            }
            (pf_ir::End::Io(field), _) if stated_here(self, b) => {
                self.name_field(shown, b, field)?;
                Ok(Some(b.to_owned()))
            }
            (_, pf_ir::End::Io(field)) if stated_here(self, a) => {
                self.name_field(shown, a, field)?;
                Ok(Some(a.to_owned()))
            }
            // A port that already leaves at one door reaching another.
            _ => match (a_field, b_field) {
                (Some(x), Some(y)) if x != y => bail!(
                    "{shown}: this reaches io {x} and io {y} of {here} from a port on no net this \
                     sheet states; state a net here, put the port on it, and run each conductor \
                     from that net"
                ),
                _ => Ok(None),
            },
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
        for other in &named {
            let there = outside(other);
            ensure!(
                self.unstated.contains(&this) || self.unstated.contains(&there) || this == there,
                "{shown}: it joins net {} and net {} through {}; two nets the sheet above \
                 stated are two, and a conductor between them is a short",
                self.net_name(&there),
                self.net_name(&this),
                self.net_name(net)
            );
        }
        if let Some(found) = self.design.nets.iter_mut().find(|n| n.id == net) {
            found.io.push(field.to_owned());
        }
        Ok(())
    }

    /// The one net two ends on `a` and `b` are on once the conductor is
    /// built: see the rules in this file's doc comment.
    fn meet(&mut self, shown: &str, name: &str, a: &str, b: &str) -> anyhow::Result<String> {
        if a == b {
            return Ok(a.to_owned());
        }
        let domain = |id: &str| {
            (self.design.nets.iter())
                .find(|n| n.id == id)
                .map(|n| n.domain.clone())
                .unwrap_or_default()
        };
        ensure!(
            domain(a) == domain(b),
            "{shown}: joins {} net {} to {} net {}",
            domain(a),
            self.net_name(a),
            domain(b),
            self.net_name(b)
        );
        let (free_a, free_b) = (self.unstated_here(a), self.unstated_here(b));
        let (owner_a, owner_b) = (self.owner_of(a), self.owner_of(b));
        let here = self.current().path.clone();
        let survivor = match (free_a, free_b) {
            (false, false) => bail!(
                "{shown} runs from net {} to net {}; a connection builds one net, and these are two",
                self.net_name(a),
                self.net_name(b)
            ),
            (true, false) | (false, true) => {
                let (free, stated) = if free_a { (a, b) } else { (b, a) };
                let (owner_free, owner_stated) = if free_a {
                    (&owner_a, &owner_b)
                } else {
                    (&owner_b, &owner_a)
                };
                ensure!(
                    pf_ir::within(owner_free, owner_stated),
                    "{shown}: net {} is stated inside {owner_stated}, and its other end reaches beyond it",
                    self.net_name(stated)
                );
                let (free, stated) = (free.to_owned(), stated.to_owned());
                self.join(&free, &stated)?;
                stated
            }
            (true, true) if owner_a == owner_b && owner_a == here && self.ports_on(a) + self.ports_on(b) > 2 => {
                // A port joins the net an earlier conductor implied: the
                // one with more ports on it keeps them all.
                let (from, into) = if self.ports_on(a) >= self.ports_on(b) {
                    (b, a)
                } else {
                    (a, b)
                };
                let (from, into) = (from.to_owned(), into.to_owned());
                self.join(&from, &into)?;
                into
            }
            (true, true) if owner_a == owner_b && owner_a == here => {
                // Two ports nobody joined: the conductor implies their net.
                let implied = self.net(&here, &domain(a), name, true)?;
                self.unstated.insert(implied.id.clone());
                self.join(a, &implied.id)?;
                self.join(b, &implied.id)?;
                implied.id
            }
            (true, true) => {
                // The one owned further out keeps everything inside it.
                let (from, into) = if pf_ir::within(&owner_a, &owner_b) {
                    (a, b)
                } else {
                    (b, a)
                };
                let (from, into) = (from.to_owned(), into.to_owned());
                self.join(&from, &into)?;
                into
            }
        };
        Ok(survivor)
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
