//! The five invariants. Nothing else is one: whether a net is built, whether
//! a conductor fits a port or two housings mate is a check, which produces
//! a finding and never stops a build.
use std::collections::{BTreeMap, BTreeSet};

use crate::{valid_name, within, Design, End, InstanceKind, IrError, ASPECTS, IR_VERSION};

fn index<'a, T>(
    records: &'a [T],
    kind: &str,
    id: impl Fn(&T) -> &str,
) -> Result<BTreeMap<&'a str, &'a T>, IrError> {
    let mut result = BTreeMap::new();
    for record in records {
        let key = id(record);
        if result.insert(key, record).is_some() {
            return Err(IrError::new(key, format!("duplicate {kind}")));
        }
    }
    Ok(result)
}

fn namespaced(key: &str) -> bool {
    key.split_once('.')
        .is_some_and(|(library, name)| !library.is_empty() && !name.is_empty())
}

impl Design {
    /// Check an evaluated or loaded design against the kernel's invariants.
    pub fn validate(&self) -> Result<(), IrError> {
        if self.version != IR_VERSION {
            return Err(IrError::new(
                &self.root,
                format!(
                    "unsupported IR version {}; this build reads version {IR_VERSION}, so rebuild the design from its source",
                    self.version
                ),
            ));
        }
        let instances = index(&self.instances, "instance", |x| &x.path)?;
        let nets = index(&self.nets, "net", |x| &x.id)?;
        let ports = index(&self.ports, "port", |x| &x.id)?;
        index(&self.connections, "connection", |x| &x.id)?;
        let kind = |path: &str| instances.get(path).map(|i| i.kind);

        // 1. Paths form a tree rooted at a module. A component has no
        // children; a module has no ports.
        let root = instances
            .get(self.root.as_str())
            .ok_or_else(|| IrError::new(&self.root, "the root instance is missing"))?;
        if root.parent.is_some() || root.kind != InstanceKind::Module || !valid_name(&root.path) {
            return Err(IrError::new(
                &self.root,
                "the root is a module with no parent",
            ));
        }
        for instance in &self.instances {
            let at = &instance.path;
            if *at != self.root {
                let parent = instance.parent.as_deref().ok_or_else(|| {
                    IrError::new(at, "an instance other than the root has a parent")
                })?;
                match kind(parent) {
                    None => return Err(IrError::new(at, format!("unknown parent {parent}"))),
                    Some(InstanceKind::Component) => {
                        return Err(IrError::new(at, "a component has no children"))
                    }
                    Some(InstanceKind::Module) => {}
                }
                let local = at.strip_prefix(parent).and_then(|r| r.strip_prefix('/'));
                if !local.is_some_and(valid_name) {
                    return Err(IrError::new(
                        at,
                        "a path is its parent's path, '/', and a name without '/', ':' or '#'",
                    ));
                }
            }
            if instance.kind == InstanceKind::Component && !instance.io.is_empty() {
                return Err(IrError::new(at, "only a module declares io"));
            }
            if let Some(key) = instance
                .aspects
                .keys()
                .find(|key| !ASPECTS.contains(&key.as_str()) && !namespaced(key))
            {
                return Err(IrError::new(
                    at,
                    format!("aspect {key:?} is not a kernel aspect and needs a namespaced name such as library.name"),
                ));
            }
            if let Some(key) = instance
                .provenance
                .keys()
                .find(|key| !instance.attributes.contains_key(*key))
            {
                return Err(IrError::new(
                    at,
                    format!("provenance names {key:?}, which is not an attribute of the instance"),
                ));
            }
        }

        for net in &self.nets {
            if kind(&net.owner).is_none() {
                return Err(IrError::new(
                    &net.id,
                    format!("unknown owner {}", net.owner),
                ));
            }
            let local = net
                .id
                .strip_prefix(net.owner.as_str())
                .and_then(|rest| rest.strip_prefix("/net:"));
            if !local.is_some_and(valid_name) || !valid_name(&net.name) {
                return Err(IrError::new(
                    &net.id,
                    "a net is identified by its owner's path, '/net:', and a name",
                ));
            }
        }

        // 3. A port names exactly one net, owned by an ancestor module.
        for port in &self.ports {
            let at = &port.id;
            match kind(&port.instance) {
                None => {
                    return Err(IrError::new(
                        at,
                        format!("unknown instance {}", port.instance),
                    ))
                }
                Some(InstanceKind::Module) => {
                    return Err(IrError::new(at, "a module has no ports"))
                }
                Some(InstanceKind::Component) => {}
            }
            if !valid_name(&port.name) || *at != format!("{}:{}", port.instance, port.name) {
                return Err(IrError::new(
                    at,
                    "a port is identified by its component's path, ':', and its name",
                ));
            }
            let net = nets
                .get(port.net.as_str())
                .ok_or_else(|| IrError::new(at, format!("unknown net {}", port.net)))?;
            if kind(&net.owner) != Some(InstanceKind::Module) || !within(&port.instance, &net.owner)
            {
                return Err(IrError::new(
                    at,
                    format!("{} is not owned by a module this port lies within", net.id),
                ));
            }
            if port.domain != net.domain {
                return Err(IrError::new(
                    at,
                    format!(
                        "a {} port cannot sit on {} net {}",
                        port.domain, net.domain, net.id
                    ),
                ));
            }
        }

        // 2. A net's ports all lie within its owner, and a net never mixes
        // domains. For a module's net the ports say so themselves, above; a
        // component's net names its own ports, here. A module's net may name
        // io fields of the module, each in its domain.
        let mut joined = BTreeSet::new();
        for net in &self.nets {
            if kind(&net.owner) == Some(InstanceKind::Module) {
                if !net.ports.is_empty() {
                    return Err(IrError::new(
                        &net.id,
                        "a module's net is named by the ports on it and lists none itself",
                    ));
                }
                let owner = instances[net.owner.as_str()];
                for field in &net.io {
                    let named = (owner.io.get(field))
                        .and_then(|id| nets.get(id.as_str()))
                        .ok_or_else(|| {
                            IrError::new(
                                &net.id,
                                format!("names io {field}, which {} does not have", owner.path),
                            )
                        })?;
                    if named.domain != net.domain {
                        return Err(IrError::new(
                            &net.id,
                            format!(
                                "a {} net cannot join io {field}, which is {}",
                                net.domain, named.domain
                            ),
                        ));
                    }
                }
                continue;
            }
            if !net.io.is_empty() {
                return Err(IrError::new(&net.id, "only a module's net names io fields"));
            }
            if net.ports.len() < 2 {
                return Err(IrError::new(
                    &net.id,
                    "a component's net joins at least two of its ports",
                ));
            }
            for id in &net.ports {
                let port = ports
                    .get(id.as_str())
                    .ok_or_else(|| IrError::new(&net.id, format!("unknown port {id}")))?;
                if port.instance != net.owner {
                    return Err(IrError::new(
                        &net.id,
                        format!("{id} is not a port of {}", net.owner),
                    ));
                }
                if port.domain != net.domain {
                    return Err(IrError::new(
                        &net.id,
                        format!("a {} net cannot join {} port {id}", net.domain, port.domain),
                    ));
                }
                // One junction is one net.
                if !joined.insert(id.as_str()) {
                    return Err(IrError::new(
                        id,
                        "a port is named by at most one net of its own component",
                    ));
                }
            }
        }

        // 4. A module's io fields name distinct nets owned by the module or
        // by an ancestor.
        for instance in &self.instances {
            let mut named = BTreeSet::new();
            for (field, id) in &instance.io {
                let net = nets.get(id.as_str()).ok_or_else(|| {
                    IrError::new(&instance.path, format!("io {field} names unknown net {id}"))
                })?;
                if kind(&net.owner) != Some(InstanceKind::Module)
                    || !within(&instance.path, &net.owner)
                {
                    return Err(IrError::new(
                        &instance.path,
                        format!(
                            "io {field} names {id}, which neither the module nor an ancestor owns"
                        ),
                    ));
                }
                if !named.insert(id.as_str()) {
                    return Err(IrError::new(
                        &instance.path,
                        format!("io {field} names {id}, which another io field already names; a junction is exposed under one name"),
                    ));
                }
            }
        }

        // 5. A connection belongs to one module and builds one net of that
        // module or an ancestor, between two different ends of that net.
        for connection in &self.connections {
            let at = &connection.id;
            let owner = match instances.get(connection.owner.as_str()) {
                Some(owner) if owner.kind == InstanceKind::Module => *owner,
                Some(_) => return Err(IrError::new(at, "a connection belongs to a module")),
                None => {
                    return Err(IrError::new(
                        at,
                        format!("unknown owner {}", connection.owner),
                    ))
                }
            };
            let local = at
                .strip_prefix(connection.owner.as_str())
                .and_then(|rest| rest.strip_prefix("/connection:"));
            if !local.is_some_and(valid_name) {
                return Err(IrError::new(
                    at,
                    "a connection is identified by its owner's path, '/connection:', and a name",
                ));
            }
            let net = nets
                .get(connection.net.as_str())
                .ok_or_else(|| IrError::new(at, format!("unknown net {}", connection.net)))?;
            if kind(&net.owner) != Some(InstanceKind::Module) || !within(&owner.path, &net.owner) {
                return Err(IrError::new(
                    at,
                    format!(
                        "{} is owned neither by {} nor by an ancestor of it",
                        net.id, owner.path
                    ),
                ));
            }
            for (name, end) in [("a", &connection.a), ("b", &connection.b)] {
                match end {
                    End::Port(id) => {
                        let port = ports.get(id.as_str()).ok_or_else(|| {
                            IrError::new(at, format!("end {name} names unknown port {id}"))
                        })?;
                        if port.net != net.id {
                            return Err(IrError::new(
                                at,
                                format!(
                                    "end {name} is port {id}, which is on {}, not on {}",
                                    port.net, net.id
                                ),
                            ));
                        }
                        if !within(&port.instance, &owner.path) {
                            return Err(IrError::new(
                                at,
                                format!(
                                    "end {name} is port {id}, which is not within {}",
                                    owner.path
                                ),
                            ));
                        }
                    }
                    End::Io(field) => {
                        let joins = net.owner == owner.path && net.io.contains(field);
                        if owner.io.get(field) != Some(&net.id) && !joins {
                            return Err(IrError::new(
                                at,
                                format!(
                                    "end {name} is io {field}, which {} neither has on {} nor joins to it",
                                    owner.path, net.id
                                ),
                            ));
                        }
                    }
                    End::Free => {}
                }
            }
            if connection.a == End::Free && connection.b == End::Free {
                return Err(IrError::new(
                    at,
                    "both ends are free; a connection that lands nowhere joins nothing",
                ));
            }
            if connection.a == connection.b {
                return Err(IrError::new(
                    at,
                    "both ends are the same; a connection joins two different ends",
                ));
            }
            if let Some(cable) = &connection.cable {
                if kind(cable) != Some(InstanceKind::Component) || !within(cable, &owner.path) {
                    return Err(IrError::new(
                        at,
                        format!("cable {cable} is not a component within {}", owner.path),
                    ));
                }
            }
            if let Some(key) = connection
                .aspects
                .keys()
                .find(|key| !ASPECTS.contains(&key.as_str()) && !namespaced(key))
            {
                return Err(IrError::new(
                    at,
                    format!("aspect {key:?} is not a kernel aspect and needs a namespaced name such as library.name"),
                ));
            }
            if let Some(key) = connection
                .provenance
                .keys()
                .find(|key| !connection.attributes.contains_key(*key))
            {
                return Err(IrError::new(
                    at,
                    format!(
                        "provenance names {key:?}, which is not an attribute of the connection"
                    ),
                ));
            }
        }
        Ok(())
    }
}
