//! Boundary declarations reference existing IO and ports. Resolution never uses
//! transitive electrical continuity and never changes the connection graph.
use std::collections::{BTreeMap, BTreeSet};

use crate::derive::{invalid, unknown};
use crate::*;

fn within(path: &str, scope: &str) -> bool {
    path == scope || path.starts_with(&format!("{scope}/"))
}

fn group_name(name: &str, at: &str) -> Result<(), GraphError> {
    if name.trim().is_empty()
        || name != name.trim()
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '.' | '/' | ':' | '#'))
    {
        return Err(invalid(at, "endpoint name must be nonempty and contain no '.', '/', ':', '#' or control characters"));
    }
    Ok(())
}

pub(crate) struct Resolver<'a> {
    instances: BTreeMap<&'a str, &'a Instance>,
    ports: BTreeMap<&'a str, &'a Port>,
    nets: BTreeSet<&'a str>,
    bundles: BTreeMap<&'a str, &'a Bundle>,
    cache: BTreeMap<String, Vec<ExternalInterface>>,
}

impl<'a> Resolver<'a> {
    pub(crate) fn new(design: &'a Design) -> Self {
        Self {
            instances: design
                .instances
                .iter()
                .map(|i| (i.path.as_str(), i))
                .collect(),
            ports: design.ports.iter().map(|p| (p.id.as_str(), p)).collect(),
            nets: design.nets.iter().map(|n| n.id.as_str()).collect(),
            bundles: design.bundles.iter().map(|b| (b.id.as_str(), b)).collect(),
            cache: BTreeMap::new(),
        }
    }

    pub(crate) fn groups(&self) -> Result<(), GraphError> {
        for instance in self.instances.values() {
            if (!instance.endpoints.is_empty() || !instance.exposures.is_empty())
                && instance.kind != InstanceKind::Module
            {
                return Err(invalid(
                    &instance.path,
                    "endpoint groups and exposures belong to modules",
                ));
            }
            for (name, group) in &instance.endpoints {
                group_name(name, &instance.path)?;
                if group.contacts.is_empty() {
                    return Err(invalid(
                        &instance.path,
                        "endpoint group needs physical contacts",
                    ));
                }
                let mut used = BTreeSet::new();
                for (label, id) in &group.contacts {
                    if label.trim().is_empty()
                        || label != label.trim()
                        || label.chars().any(char::is_control)
                    {
                        return Err(invalid(
                            &instance.path,
                            "endpoint contact designation must be nonempty and trimmed",
                        ));
                    }
                    let port = self
                        .ports
                        .get(id.as_str())
                        .ok_or_else(|| unknown(&instance.path, "endpoint port", id))?;
                    if !within(&port.instance, &instance.path) {
                        return Err(invalid(
                            &instance.path,
                            "endpoint port must belong to this module",
                        ));
                    }
                    if !used.insert(id) {
                        return Err(invalid(&instance.path, "endpoint repeats a physical port"));
                    }
                }
            }
        }
        Ok(())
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

    fn target(
        &mut self,
        scope: &str,
        target: &EndpointRef,
    ) -> Result<Vec<ExternalInterface>, GraphError> {
        if !within(&target.instance, scope) {
            return Err(invalid(scope, "exposure target must belong to this module"));
        }
        let instance = *self
            .instances
            .get(target.instance.as_str())
            .ok_or_else(|| unknown(scope, "endpoint instance", &target.instance))?;
        // Re-export only what the child explicitly exposes. Strict descent
        // prevents cycles; a local reference can only name a physical group.
        if target.instance != scope && instance.exposures.iter().any(|e| e.io == target.name) {
            return Ok(self
                .resolve(&target.instance)?
                .into_iter()
                .filter(|e| e.io == target.name)
                .collect());
        }
        let group = instance
            .endpoints
            .get(&target.name)
            .ok_or_else(|| unknown(scope, "endpoint group or exposed IO", &target.name))?;
        let contacts = group
            .contacts
            .iter()
            .map(|(name, id)| {
                let port = self
                    .ports
                    .get(id.as_str())
                    .ok_or_else(|| unknown(scope, "endpoint port", id))?;
                Ok((
                    name.clone(),
                    ExternalContact {
                        net: port.net.clone(),
                        port: Some(id.clone()),
                    },
                ))
            })
            .collect::<Result<_, GraphError>>()?;
        Ok(vec![ExternalInterface {
            io: target.name.clone(),
            kind: group.kind,
            endpoint: Some(target.clone()),
            contacts,
        }])
    }

    pub(crate) fn resolve(&mut self, scope: &str) -> Result<Vec<ExternalInterface>, GraphError> {
        if let Some(result) = self.cache.get(scope) {
            return Ok(result.clone());
        }
        let instance = *self
            .instances
            .get(scope)
            .ok_or_else(|| unknown(scope, "instance", scope))?;
        if instance.exposures.is_empty() {
            return Ok(vec![]);
        }
        let mut io = BTreeMap::new();
        for (name, binding) in &instance.io {
            self.flatten(binding, &escape(name), &mut io, &mut BTreeSet::new())?;
        }
        let mut used_fields = BTreeSet::new();
        let mut used_ports = BTreeSet::new();
        let mut result = vec![];
        for exposure in &instance.exposures {
            let prefix = format!("{}.", exposure.io);
            let fields: BTreeMap<_, _> = io
                .iter()
                .filter_map(|(field, net)| {
                    if field == &exposure.io {
                        Some((String::new(), net.clone()))
                    } else {
                        field
                            .strip_prefix(&prefix)
                            .map(|f| (f.to_owned(), net.clone()))
                    }
                })
                .collect();
            if fields.is_empty() {
                return Err(unknown(scope, "exposed IO", &exposure.io));
            }
            for field in exposure.pins.keys() {
                if !fields.contains_key(field) {
                    return Err(unknown(scope, "exposed IO field", field));
                }
            }
            let targets = if let Some(target) = &exposure.at {
                self.target(scope, target)?
            } else {
                if !exposure.pins.is_empty() {
                    return Err(invalid(scope, "pins requires an endpoint target"));
                }
                let kind = exposure.kind.unwrap_or(EndpointKind::Interface);
                if !matches!(
                    kind,
                    EndpointKind::Interface | EndpointKind::Leads | EndpointKind::Entry
                ) {
                    return Err(invalid(
                        scope,
                        "this exposure kind requires physical contacts",
                    ));
                }
                vec![ExternalInterface {
                    io: exposure.io.clone(),
                    kind,
                    endpoint: None,
                    contacts: fields
                        .iter()
                        .map(|(f, n)| {
                            (
                                f.clone(),
                                ExternalContact {
                                    net: n.clone(),
                                    port: None,
                                },
                            )
                        })
                        .collect(),
                }]
            };
            let mut resolved: Vec<_> = targets
                .iter()
                .map(|target| ExternalInterface {
                    io: exposure.io.clone(),
                    kind: exposure.kind.unwrap_or(target.kind),
                    endpoint: target.endpoint.clone(),
                    contacts: BTreeMap::new(),
                })
                .collect();
            for (i, target) in targets.iter().enumerate() {
                if resolved[i].kind != target.kind
                    && !matches!(
                        resolved[i].kind,
                        EndpointKind::Interface | EndpointKind::Entry | EndpointKind::Leads
                    )
                {
                    return Err(invalid(
                        scope,
                        "exposure kind cannot change the physical endpoint type",
                    ));
                }
            }
            for (field, net) in &fields {
                if !exposure.pins.is_empty() && !exposure.pins.contains_key(field) {
                    continue;
                }
                let full = if field.is_empty() {
                    exposure.io.clone()
                } else {
                    format!("{}.{field}", exposure.io)
                };
                if !used_fields.insert(full.clone()) {
                    return Err(invalid(
                        scope,
                        format!("IO field {full} is exposed more than once"),
                    ));
                }
                let mut candidates = vec![];
                for (i, target) in targets.iter().enumerate() {
                    for (label, contact) in &target.contacts {
                        let matches = if let Some(pin) = exposure.pins.get(field) {
                            label == pin
                        } else if exposure.at.is_none() {
                            label == field
                        } else {
                            &contact.net == net
                        };
                        if matches {
                            candidates.push((i, contact.clone()));
                        }
                    }
                }
                if candidates.len() != 1 {
                    return Err(invalid(scope, format!("IO field {full} needs exactly one endpoint contact; found {} (use pins for an explicit mapping)", candidates.len())));
                }
                let (i, contact) = candidates.pop().unwrap();
                if &contact.net != net {
                    return Err(invalid(
                        scope,
                        format!("endpoint contact does not carry IO field {full}"),
                    ));
                }
                if let Some(port) = &contact.port {
                    if !used_ports.insert(port.clone()) {
                        return Err(invalid(
                            scope,
                            format!("physical port {port} is exposed more than once"),
                        ));
                    }
                }
                resolved[i].contacts.insert(field.clone(), contact);
            }
            result.extend(resolved.into_iter().filter(|e| !e.contacts.is_empty()));
        }
        self.cache.insert(scope.into(), result.clone());
        Ok(result)
    }
}

impl Design {
    pub(crate) fn validate_endpoints(&self) -> Result<(), GraphError> {
        let mut resolver = Resolver::new(self);
        resolver.groups()?;
        for instance in &self.instances {
            resolver.resolve(&instance.path)?;
        }
        Ok(())
    }

    /// Resolve explicitly exposed interfaces to original port/net IDs. Ordinary
    /// IO stays available in `Instance::io`; absence here means no physical
    /// access was declared. Consumers may group entries by `endpoint` identity.
    pub fn external_interfaces(&self, scope: &str) -> Result<Vec<ExternalInterface>, GraphError> {
        let mut resolver = Resolver::new(self);
        resolver.groups()?;
        resolver.resolve(scope)
    }
}
