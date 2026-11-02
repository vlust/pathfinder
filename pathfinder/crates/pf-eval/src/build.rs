//! Assembling the three records while a design evaluates. Nothing here is a
//! rule of the kernel: `Design::validate` checks the result. These are the
//! authoring rules, reported where the author can fix them.
use std::collections::{BTreeMap, BTreeSet};

use anyhow::{bail, ensure};
use pf_ir::{escape, unescape, valid_name, Attributes, Design, Instance, InstanceKind, Net, Port};
use serde_json::Value;

use crate::values::NetValue;

/// The aspect a component's deliberately open pins are recorded under.
pub(crate) const NOT_CONNECTED: &str = "pf.not_connected";

/// What a component's pin is given.
pub(crate) enum PinNet {
    /// An existing net: the pin joins it.
    On(NetValue),
    /// Nothing: a fresh single-port net of a net type, and whether that was
    /// on purpose.
    Fresh {
        domain: String,
        class: Option<String>,
        open: bool,
    },
}

/// One of a component's own nets, by the names of the pins it joins.
pub(crate) struct OwnNet {
    pub name: Option<String>,
    pub pins: Vec<String>,
    /// The state the net joins its pins in, when not always.
    pub when: Option<serde_json::Value>,
}

pub(crate) struct ComponentSpec {
    pub name: String,
    pub pins: BTreeMap<String, PinNet>,
    pub nets: Vec<OwnNet>,
    pub ty: Option<String>,
    pub attributes: Attributes,
    pub aspects: BTreeMap<String, Value>,
}

pub(crate) struct Built {
    pub path: String,
    /// Pin name to its port id and the module net it sits on.
    pub ports: BTreeMap<String, (String, NetValue)>,
}

pub(crate) struct Build {
    pub design: Design,
    /// The modules being evaluated, outermost first, as instance indices.
    stack: Vec<usize>,
    paths: BTreeSet<String>,
    net_ids: BTreeSet<String>,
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
            when: None,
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
            check_name("pin", pin)?;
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
                "{name}: a component's net joins at least two of its pins"
            );
            let mut domain = None;
            for pin in &net.pins {
                let on = pins.get(pin).ok_or_else(|| {
                    anyhow::anyhow!("{name}: a net names pin {pin:?}, which is not one of this component's pins")
                })?;
                let pin_domain = match on {
                    PinNet::On(net) => &net.domain,
                    PinNet::Fresh { domain, .. } => domain,
                };
                ensure!(
                    *domain.get_or_insert(pin_domain) == pin_domain,
                    "{name}: a net cannot join {} pin {pin:?} to a {} one",
                    pin_domain,
                    domain.unwrap()
                );
                ensure!(
                    net.when.is_some() || joined.insert(pin.clone()),
                    "{name}: pin {pin:?} is on two of the component's own nets without a condition; one junction is one net"
                );
            }
            let net_name = net.name.unwrap_or_else(|| net.pins[0].clone());
            check_name("net", &net_name)?;
            ensure!(
                own_names.insert(net_name.clone()),
                "{name}: duplicate net name {net_name:?}"
            );
            own.push((net_name, net.pins, domain.unwrap().clone(), net.when));
        }
        for aspect in aspects.keys() {
            check_aspect_name(aspect)?;
        }
        let open: Vec<&str> = pins
            .iter()
            .filter(|(_, on)| matches!(on, PinNet::Fresh { open: true, .. }))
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
                PinNet::On(net) => net,
                PinNet::Fresh { domain, class, .. } => {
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
        for (net_name, pins, domain, when) in own {
            self.design.nets.push(Net {
                id: format!("{path}/net:{net_name}"),
                owner: path.clone(),
                domain,
                class: None,
                name: net_name,
                origin: None,
                ports: pins.iter().map(|pin| format!("{path}:{pin}")).collect(),
                when,
            });
        }
        Ok(Built { path, ports })
    }
}
