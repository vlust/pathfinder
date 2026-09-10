//! The resolved boundary read model the offline viewer reads.
//!
//! The browser cannot run the resolver, so the resolved answer has to travel
//! with the graph. Everything here is derived on every build and never
//! authored: it points back at the original ports and components rather than
//! copying hardware, and it invents no connector where none was declared.

use std::collections::BTreeMap;

use crate::endpoints::Resolver;
use crate::*;

/// Bumped when the shape of this model changes. A viewer that does not know a
/// version reads no boundaries at all rather than guessing at missing fields.
pub const BOUNDARY_MODEL_VERSION: u32 = 1;

impl Design {
    /// Resolve every module's declared boundary access into this design's own
    /// read model. Recomputed per snapshot: two snapshots are never merged
    /// before resolving, because a removed connector must resolve to its own
    /// old ports rather than to whatever now stands in its place.
    pub fn derive_boundaries(&mut self) -> Result<(), GraphError> {
        let mut resolver = Resolver::new(self);
        resolver.groups()?;
        let ports: BTreeMap<&str, &Port> = self.ports.iter().map(|p| (p.id.as_str(), p)).collect();
        let nets: BTreeMap<&str, &Net> = self.nets.iter().map(|n| (n.id.as_str(), n)).collect();
        let instances: BTreeMap<&str, &Instance> = self
            .instances
            .iter()
            .map(|i| (i.path.as_str(), i))
            .collect();
        // Something other than a contact's own component is on its net. A spare
        // terminal is wired to nothing; a used one has the field wire on it.
        // A connector contact reaches its own other face without that counting.
        let wired = |net: Option<&str>, owner: Option<&str>| match net.and_then(|id| nets.get(id)) {
            Some(net) => net
                .ports
                .iter()
                .any(|id| match (owner, ports.get(id.as_str())) {
                    (Some(owner), Some(port)) => port.instance != owner,
                    _ => true,
                }),
            None => false,
        };

        let mut order: Vec<String> = vec![];
        let mut found: BTreeMap<String, BoundaryAccess> = BTreeMap::new();
        for instance in &self.instances {
            if instance.exposures.is_empty() {
                continue;
            }
            for resolved in resolver.resolve(&instance.path)? {
                let id = access_id(&instance.path, &resolved);
                // Two exposures of one IO at one endpoint under one access kind
                // describe the same boundary access in two statements. Grouping
                // them by physical identity adds no second connector.
                let access = found.entry(id.clone()).or_insert_with(|| {
                    order.push(id.clone());
                    let group = resolved.endpoint.as_ref().and_then(|at| {
                        instances.get(at.instance.as_str())?.endpoints.get(&at.name)
                    });
                    let contacts: Vec<BoundaryContact> = match group {
                        // The whole physical group is offered for inspection,
                        // including the contacts this access does not expose.
                        Some(group) => group
                            .contacts
                            .iter()
                            .map(|(label, id)| {
                                let port = ports.get(id.as_str());
                                BoundaryContact {
                                    label: label.clone(),
                                    field: None,
                                    net: port.map(|p| p.net.clone()),
                                    port: Some(id.clone()),
                                    instance: port.map(|p| p.instance.clone()),
                                    wired: wired(
                                        port.map(|p| p.net.as_str()),
                                        port.map(|p| p.instance.as_str()),
                                    ),
                                }
                            })
                            .collect(),
                        // No physical target was declared, so there are no
                        // contacts to show — only the IO and the nets it names.
                        None => resolved
                            .contacts
                            .iter()
                            .map(|(field, contact)| BoundaryContact {
                                label: field_label(&resolved.io, field),
                                field: None,
                                net: Some(contact.net.clone()),
                                port: None,
                                instance: None,
                                wired: wired(Some(&contact.net), None),
                            })
                            .collect(),
                    };
                    let mut owners: Vec<String> = contacts
                        .iter()
                        .filter_map(|c| c.instance.clone())
                        .collect::<std::collections::BTreeSet<_>>()
                        .into_iter()
                        .collect();
                    owners.sort();
                    BoundaryAccess {
                        id,
                        scope: instance.path.clone(),
                        io: resolved.io.clone(),
                        kind: resolved.kind,
                        endpoint: resolved.endpoint.clone(),
                        termination: group.map(|g| g.kind),
                        owners,
                        contacts,
                    }
                });
                // Which contacts this access actually exposes, matched by the
                // physical port the resolver chose rather than by position.
                for (field, contact) in &resolved.contacts {
                    let found = access.contacts.iter_mut().find(|row| match &contact.port {
                        Some(port) => row.port.as_deref() == Some(port.as_str()),
                        None => row.label == field_label(&resolved.io, field),
                    });
                    if let Some(row) = found {
                        row.field = Some(field.clone());
                    }
                }
            }
        }
        self.boundaries = Boundaries {
            version: BOUNDARY_MODEL_VERSION,
            access: order
                .into_iter()
                .filter_map(|id| found.remove(&id))
                .collect(),
        };
        Ok(())
    }
}

/// A scalar IO field has no relative name; the access is named by its IO.
fn field_label(io: &str, field: &str) -> String {
    if field.is_empty() {
        io.to_owned()
    } else {
        field.to_owned()
    }
}

/// A stable scoped identity, built from what the access is rather than from
/// where it sits in a list. `endpoint: null` is not an identity, so a boundary
/// with no physical target is still told apart by its scope, IO, and kind.
fn access_id(scope: &str, resolved: &ExternalInterface) -> String {
    let at = match &resolved.endpoint {
        Some(at) => format!("{}:{}", at.instance, at.name),
        None => String::new(),
    };
    format!(
        "boundary:{scope}#{}@{at}~{}",
        resolved.io,
        kind_name(resolved.kind)
    )
}

fn kind_name(kind: EndpointKind) -> &'static str {
    match kind {
        EndpointKind::Interface => "interface",
        EndpointKind::Connector => "connector",
        EndpointKind::Terminals => "terminals",
        EndpointKind::Leads => "leads",
        EndpointKind::Entry => "entry",
        EndpointKind::Pads => "pads",
        EndpointKind::Port => "port",
    }
}
