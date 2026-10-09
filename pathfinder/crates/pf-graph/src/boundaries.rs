//! The resolved boundary read model the offline viewer reads.
//!
//! The browser cannot check access against the graph, so the resolved answer
//! has to travel with the graph. Everything here is derived on every build and
//! never authored: it points back at the original ports and components rather
//! than copying hardware, and it invents no connector where none was declared.

use std::collections::BTreeMap;

use crate::*;

/// Bumped when the shape of this model changes. A viewer that does not know a
/// version reads no boundaries at all rather than guessing at missing fields.
pub const BOUNDARY_MODEL_VERSION: u32 = 1;

impl Design {
    /// Turn every module's declared access into this design's own read model.
    /// Recomputed per snapshot: two snapshots are never merged before
    /// deriving, because a removed connector must resolve to its own old ports
    /// rather than to whatever now stands in its place.
    pub fn derive_boundaries(&mut self) -> Result<(), GraphError> {
        self.validate_access()?;
        let ports: BTreeMap<&str, &Port> = self.ports.iter().map(|p| (p.id.as_str(), p)).collect();
        let nets: BTreeMap<&str, &Net> = self.nets.iter().map(|n| (n.id.as_str(), n)).collect();
        // What a group physically is: the kind the module that declared its
        // contacts gave it. Re-exports sit higher in the tree, so the deepest
        // module naming an origin is the one that declared it.
        let mut terminations: BTreeMap<&AccessRef, (usize, &str)> = BTreeMap::new();
        for instance in &self.instances {
            let depth = instance.path.matches('/').count();
            for access in &instance.access {
                if let Some(origin) = &access.origin {
                    let entry = terminations.entry(origin).or_insert((depth, &access.kind));
                    if depth > entry.0 {
                        *entry = (depth, &access.kind);
                    }
                }
            }
        }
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
            for declared in &instance.access {
                let id = access_id(&instance.path, declared);
                // Two exposures of one io at one group under one access kind
                // describe the same boundary access in two statements. Grouping
                // them by physical identity adds no second connector.
                let access = found.entry(id.clone()).or_insert_with(|| {
                    order.push(id.clone());
                    let contacts: Vec<BoundaryContact> = declared
                        .contacts
                        .iter()
                        .map(|contact| {
                            let port = contact.port.as_deref().and_then(|id| ports.get(id));
                            let net = port.map(|p| p.net.clone()).or_else(|| contact.net.clone());
                            BoundaryContact {
                                label: contact.label.clone(),
                                field: None,
                                wired: wired(net.as_deref(), port.map(|p| p.instance.as_str())),
                                net,
                                port: contact.port.clone(),
                                instance: port.map(|p| p.instance.clone()),
                            }
                        })
                        .collect();
                    let owners: Vec<String> = contacts
                        .iter()
                        .filter_map(|c| c.instance.clone())
                        .collect::<std::collections::BTreeSet<_>>()
                        .into_iter()
                        .collect();
                    BoundaryAccess {
                        id,
                        scope: instance.path.clone(),
                        io: declared.io.clone(),
                        kind: declared.kind.clone(),
                        endpoint: declared.origin.clone(),
                        termination: declared
                            .origin
                            .as_ref()
                            .and_then(|o| terminations.get(o))
                            .map(|(_, k)| k.to_string()),
                        owners,
                        contacts,
                    }
                });
                // Which contacts this access actually exposes, matched by the
                // physical port rather than by position.
                for contact in &declared.contacts {
                    let Some(field) = &contact.field else {
                        continue;
                    };
                    let row = access.contacts.iter_mut().find(|row| match &contact.port {
                        Some(port) => row.port.as_deref() == Some(port.as_str()),
                        None => row.label == contact.label,
                    });
                    if let Some(row) = row {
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

/// A stable scoped identity, built from what the access is rather than from
/// where it sits in a list. `endpoint: null` is not an identity, so a boundary
/// with no physical target is still told apart by its scope, io, and kind.
fn access_id(scope: &str, access: &Access) -> String {
    let at = match &access.origin {
        Some(at) => format!("{}:{}", at.instance, at.name),
        None => String::new(),
    };
    format!("boundary:{scope}#{}@{at}~{}", access.io, access.kind)
}
