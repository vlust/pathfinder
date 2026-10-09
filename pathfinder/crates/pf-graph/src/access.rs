//! Module access: where a module's io is physically reached. An access is
//! resolved once, when the module is evaluated (`Builder::expose`); a saved
//! design is only checked. Resolution never uses transitive electrical
//! continuity and never changes the connection graph.
use std::collections::{BTreeMap, BTreeSet};

use crate::derive::{invalid, unknown};
use crate::*;

fn within(path: &str, scope: &str) -> bool {
    path == scope || path.starts_with(&format!("{scope}/"))
}

fn access_name(name: &str, at: &str) -> Result<(), GraphError> {
    if name.trim().is_empty()
        || name != name.trim()
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '.' | '/' | ':' | '#'))
    {
        return Err(invalid(
            at,
            "access name must be nonempty and contain no '.', '/', ':', '#' or control characters",
        ));
    }
    Ok(())
}

fn label(label: &str, at: &str) -> Result<(), GraphError> {
    if label.trim().is_empty() || label != label.trim() || label.chars().any(char::is_control) {
        return Err(invalid(
            at,
            "access contact designation must be nonempty and trimmed",
        ));
    }
    Ok(())
}

/// A scalar io field has no relative name; a generic contact is labelled by
/// its io instead.
fn field_label(io: &str, field: &str) -> String {
    if field.is_empty() {
        io.to_owned()
    } else {
        field.to_owned()
    }
}

/// What `expose` is asked to reach the io through.
#[derive(Debug, Clone, PartialEq)]
pub enum AccessTarget {
    /// No hardware: the io is reachable, but nothing says how.
    Generic,
    /// A physical group, as (designation, port id) pairs. `group` names the
    /// hardware the group belongs to when it is one component's own port
    /// group (`X10.face`), so the access keeps that identity.
    Contacts {
        contacts: Vec<(String, String)>,
        group: Option<AccessRef>,
    },
    /// A child module, by path: re-export whichever of its accesses carry
    /// this io's nets.
    Child(String),
}

struct Index<'a> {
    ports: BTreeMap<&'a str, &'a Port>,
    nets: BTreeSet<&'a str>,
    bundles: BTreeMap<&'a str, &'a Bundle>,
}

impl<'a> Index<'a> {
    fn new(design: &'a Design) -> Self {
        Self {
            ports: design.ports.iter().map(|p| (p.id.as_str(), p)).collect(),
            nets: design.nets.iter().map(|n| n.id.as_str()).collect(),
            bundles: design.bundles.iter().map(|b| (b.id.as_str(), b)).collect(),
        }
    }

    fn flatten(
        &self,
        binding: &Binding,
        path: &str,
        out: &mut BTreeMap<String, String>,
        seen: &mut BTreeSet<String>,
    ) -> Result<(), GraphError> {
        match binding {
            Binding::Ref(id) if self.nets.contains(id.as_str()) => {
                if out.insert(path.into(), id.clone()).is_some() {
                    return Err(invalid(path, "ambiguous IO field path"));
                }
            }
            Binding::Ref(id) => {
                let bundle = self
                    .bundles
                    .get(id.as_str())
                    .ok_or_else(|| unknown(path, "IO bundle", id))?;
                if !seen.insert(id.clone()) {
                    return Err(invalid(path, "cyclic IO bundle"));
                }
                self.flatten(&Binding::Fields(bundle.fields.clone()), path, out, seen)?;
                seen.remove(id);
            }
            Binding::Fields(fields) => {
                for (name, binding) in fields {
                    self.flatten(binding, &format!("{path}.{}", escape(name)), out, seen)?;
                }
            }
            Binding::Array(items) => {
                for (n, binding) in items.iter().enumerate() {
                    self.flatten(binding, &format!("{path}.{n}"), out, seen)?;
                }
            }
        }
        Ok(())
    }

    /// The fields of `io` on `module`, relative to `io`, with their nets. `io`
    /// may name a whole io or a field path inside one.
    fn fields(&self, module: &Instance, io: &str) -> Result<BTreeMap<String, String>, GraphError> {
        let mut all = BTreeMap::new();
        for (name, binding) in &module.io {
            self.flatten(binding, &escape(name), &mut all, &mut BTreeSet::new())?;
        }
        let prefix = format!("{io}.");
        let fields: BTreeMap<_, _> = all
            .into_iter()
            .filter_map(|(field, net)| {
                if field == io {
                    Some((String::new(), net))
                } else {
                    field.strip_prefix(&prefix).map(|f| (f.to_owned(), net))
                }
            })
            .collect();
        if fields.is_empty() {
            return Err(unknown(&module.path, "exposed IO", io));
        }
        Ok(fields)
    }

    fn contact_net(&self, contact: &AccessContact) -> Option<String> {
        match (&contact.port, &contact.net) {
            (Some(port), _) => self.ports.get(port.as_str()).map(|p| p.net.clone()),
            (None, net) => net.clone(),
        }
    }
}

/// An io field and a physical port are exposed at most once per module.
#[derive(Default)]
struct Used {
    fields: BTreeSet<String>,
    ports: BTreeSet<String>,
}

impl Used {
    fn claim(&mut self, scope: &str, access: &Access) -> Result<(), GraphError> {
        for contact in &access.contacts {
            let Some(field) = &contact.field else {
                continue;
            };
            let full = if field.is_empty() {
                access.io.clone()
            } else {
                format!("{}.{field}", access.io)
            };
            if !self.fields.insert(full.clone()) {
                return Err(invalid(
                    scope,
                    format!("IO field {full} is exposed more than once"),
                ));
            }
            if let Some(port) = &contact.port {
                if !self.ports.insert(port.clone()) {
                    return Err(invalid(
                        scope,
                        format!("physical port {port} is exposed more than once"),
                    ));
                }
            }
        }
        Ok(())
    }
}

/// Resolve one `expose` on `module` against the design built so far.
pub(crate) fn resolve(
    design: &Design,
    module: &Instance,
    name: Option<&str>,
    io: &str,
    kind: Option<&str>,
    target: &AccessTarget,
    pins: &BTreeMap<String, String>,
) -> Result<Vec<Access>, GraphError> {
    let scope = module.path.as_str();
    if module.kind != InstanceKind::Module {
        return Err(invalid(scope, "access belongs to modules"));
    }
    if kind.is_some_and(|k| k.trim().is_empty()) {
        return Err(invalid(scope, "access kind must not be blank"));
    }
    let index = Index::new(design);
    let fields = index.fields(module, io)?;
    for field in pins.keys() {
        if !fields.contains_key(field) {
            return Err(unknown(scope, "exposed IO field", field));
        }
    }
    let mut groups: Vec<Access> = match target {
        AccessTarget::Generic => {
            if !pins.is_empty() {
                return Err(invalid(scope, "pins requires an access target"));
            }
            vec![Access {
                io: io.into(),
                kind: kind.unwrap_or("interface").into(),
                origin: None,
                contacts: fields
                    .iter()
                    .map(|(field, net)| AccessContact {
                        label: field_label(io, field),
                        field: None,
                        port: None,
                        net: Some(net.clone()),
                    })
                    .collect(),
            }]
        }
        AccessTarget::Contacts { contacts, group } => {
            // A component's own port group is named for that hardware. An
            // otherwise unnamed access is named for its io; `field.p` becomes
            // `field-p`, since a dot would read as a path.
            let origin = match (name, group) {
                (None, Some(group)) => group.clone(),
                _ => AccessRef {
                    instance: scope.into(),
                    name: name.map_or_else(|| io.replace('.', "-"), str::to_owned),
                },
            };
            access_name(&origin.name, scope)?;
            if origin.instance != scope {
                let owner = design.instances.iter().find(|i| i.path == origin.instance);
                if !owner
                    .is_some_and(|o| o.kind == InstanceKind::Component && within(&o.path, scope))
                    || contacts.iter().any(|(_, id)| {
                        index
                            .ports
                            .get(id.as_str())
                            .is_some_and(|p| p.instance != origin.instance)
                    })
                {
                    return Err(invalid(
                        scope,
                        "a port group belongs to one component inside this module",
                    ));
                }
            }
            if contacts.is_empty() {
                return Err(invalid(scope, "access needs physical contacts"));
            }
            let mut labels = BTreeSet::new();
            let mut ports = BTreeSet::new();
            for (designation, id) in contacts {
                label(designation, scope)?;
                let port = index
                    .ports
                    .get(id.as_str())
                    .ok_or_else(|| unknown(scope, "access port", id))?;
                if !within(&port.instance, scope) {
                    return Err(invalid(scope, "access port must belong to this module"));
                }
                if !labels.insert(designation) {
                    return Err(invalid(
                        scope,
                        format!("access repeats contact designation {designation:?}; name the contacts with a dictionary"),
                    ));
                }
                if !ports.insert(id) {
                    return Err(invalid(scope, "access repeats a physical port"));
                }
            }
            vec![Access {
                io: io.into(),
                kind: kind.unwrap_or("interface").into(),
                origin: Some(origin),
                contacts: contacts
                    .iter()
                    .map(|(label, port)| AccessContact {
                        label: label.clone(),
                        field: None,
                        port: Some(port.clone()),
                        net: None,
                    })
                    .collect(),
            }]
        }
        AccessTarget::Child(child) => {
            if name.is_some() {
                return Err(invalid(
                    scope,
                    "a re-exported access keeps its own name; name= applies to physical contacts",
                ));
            }
            if child == scope || !within(child, scope) {
                return Err(invalid(scope, "access target must be inside this module"));
            }
            let child = design
                .instances
                .iter()
                .find(|i| &i.path == child)
                .ok_or_else(|| unknown(scope, "access instance", child))?;
            let wanted: BTreeSet<&String> = fields.values().collect();
            // Re-export only what the child already offers, never the
            // child's io itself: a child that declared no access has none.
            let found: Vec<Access> = child
                .access
                .iter()
                .filter(|access| {
                    access.contacts.iter().any(|c| {
                        index
                            .contact_net(c)
                            .is_some_and(|net| wanted.contains(&net))
                    })
                })
                .map(|access| Access {
                    io: io.into(),
                    kind: kind.unwrap_or(&access.kind).into(),
                    origin: access.origin.clone(),
                    contacts: access
                        .contacts
                        .iter()
                        .map(|c| AccessContact {
                            field: None,
                            ..c.clone()
                        })
                        .collect(),
                })
                .collect();
            if found.is_empty() {
                return Err(invalid(
                    scope,
                    format!("{} declares no access carrying io {io}", child.path),
                ));
            }
            found
        }
    };
    for (field, net) in &fields {
        if !pins.is_empty() && !pins.contains_key(field) {
            continue;
        }
        let full = if field.is_empty() {
            io.to_owned()
        } else {
            format!("{io}.{field}")
        };
        let mut candidates = vec![];
        for (g, group) in groups.iter().enumerate() {
            for (c, contact) in group.contacts.iter().enumerate() {
                let matches = match pins.get(field) {
                    Some(pin) => &contact.label == pin,
                    None => index.contact_net(contact).as_ref() == Some(net),
                };
                if matches {
                    candidates.push((g, c));
                }
            }
        }
        if candidates.len() != 1 {
            return Err(invalid(scope, format!("IO field {full} needs exactly one access contact; found {} (use pins for an explicit mapping)", candidates.len())));
        }
        let (g, c) = candidates[0];
        let contact = &mut groups[g].contacts[c];
        if index.contact_net(contact).as_ref() != Some(net) {
            return Err(invalid(
                scope,
                format!("access contact does not carry IO field {full}"),
            ));
        }
        contact.field = Some(field.clone());
    }
    // A generic access has no group: it is exactly the fields it exposes.
    for group in &mut groups {
        if group.origin.is_none() {
            group.contacts.retain(|c| c.field.is_some());
        }
    }
    groups.retain(|g| g.contacts.iter().any(|c| c.field.is_some()));
    let mut used = Used::default();
    for access in module.access.iter().chain(&groups) {
        used.claim(scope, access)?;
    }
    Ok(groups)
}

impl Design {
    /// Invariant 6: every access contact lies inside its module and carries
    /// the io field it claims, and nothing is exposed twice.
    pub(crate) fn validate_access(&self) -> Result<(), GraphError> {
        let index = Index::new(self);
        let instances: BTreeMap<&str, &Instance> = self
            .instances
            .iter()
            .map(|i| (i.path.as_str(), i))
            .collect();
        for module in &self.instances {
            if module.access.is_empty() {
                continue;
            }
            let scope = module.path.as_str();
            if module.kind != InstanceKind::Module {
                return Err(invalid(scope, "access belongs to modules"));
            }
            let mut used = Used::default();
            for access in &module.access {
                if access.kind.trim().is_empty() {
                    return Err(invalid(scope, "access kind must not be blank"));
                }
                let fields = index.fields(module, &access.io)?;
                if let Some(origin) = &access.origin {
                    access_name(&origin.name, scope)?;
                    if !within(&origin.instance, scope) {
                        return Err(invalid(scope, "access origin must be inside this module"));
                    }
                    // The origin is this module, one of its components whose
                    // own port group this is, or an access a descendant
                    // module really declared and this one re-exports.
                    let valid = origin.instance == scope
                        || instances
                            .get(origin.instance.as_str())
                            .is_some_and(|i| match i.kind {
                                InstanceKind::Component => access.contacts.iter().all(|c| {
                                    c.port
                                        .as_deref()
                                        .and_then(|p| index.ports.get(p))
                                        .is_some_and(|p| p.instance == i.path)
                                }),
                                InstanceKind::Module => {
                                    i.access.iter().any(|a| a.origin.as_ref() == Some(origin))
                                }
                            });
                    if !valid {
                        return Err(unknown(
                            scope,
                            "access origin",
                            &format!("{}:{}", origin.instance, origin.name),
                        ));
                    }
                }
                if !access.contacts.iter().any(|c| c.field.is_some()) {
                    return Err(invalid(scope, "access exposes no io field"));
                }
                for contact in &access.contacts {
                    label(&contact.label, scope)?;
                    match (&contact.port, &contact.net, &access.origin) {
                        (Some(id), None, Some(_)) => {
                            let port = index
                                .ports
                                .get(id.as_str())
                                .ok_or_else(|| unknown(scope, "access port", id))?;
                            if !within(&port.instance, scope) {
                                return Err(invalid(
                                    scope,
                                    "access port must belong to this module",
                                ));
                            }
                        }
                        (None, Some(net), None) => {
                            if !index.nets.contains(net.as_str()) {
                                return Err(unknown(scope, "access net", net));
                            }
                        }
                        _ => {
                            return Err(invalid(
                                scope,
                                "a physical access contact names a port, a generic one a net",
                            ))
                        }
                    }
                    if let Some(field) = &contact.field {
                        let net = fields
                            .get(field)
                            .ok_or_else(|| unknown(scope, "exposed IO field", field))?;
                        if index.contact_net(contact).as_ref() != Some(net) {
                            return Err(invalid(
                                scope,
                                format!("access contact does not carry IO field {field}"),
                            ));
                        }
                    }
                }
                used.claim(scope, access)?;
            }
        }
        Ok(())
    }
}
