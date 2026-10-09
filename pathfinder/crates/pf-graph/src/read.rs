//! The derived read model: facts a renderer would otherwise infer from kind
//! strings and repeated graph walks. Like the boundary model it is recomputed
//! on every build and ignored when a saved graph is loaded, so it can never
//! disagree with the records it was derived from.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::*;

/// Bumped when the shape of the read model changes. A viewer that does not
/// know a version ignores the model and works from the records alone.
pub const READ_MODEL_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ReadModel {
    pub version: u32,
    /// Mated connector pairs, as `Design::mates` derives them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mates: Vec<Mate>,
    /// Facts about each instance, by path.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub instances: BTreeMap<String, InstanceFacts>,
}

impl ReadModel {
    pub fn is_empty(&self) -> bool {
        self.mates.is_empty() && self.instances.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstanceFacts {
    /// What the instance is, for display: its presentation kind, else its
    /// part kind, else its assembly kind, else "Module" or "Component".
    pub display: String,
    /// The connection domains it reaches: its own and its descendants'
    /// ports, and a module's io.
    pub domains: Vec<Domain>,
    /// Made only of conducting material: every port is the end of a link.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub conductive: bool,
    /// Conductor links owned by it or its descendants.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub conductors: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// "terminal strip" and "lead-ends" read as "Terminal strip" and "Lead ends".
fn humanize(value: &str) -> String {
    let words: Vec<&str> = value
        .split(|c: char| c == '-' || c == '_' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .collect();
    let joined = words.join(" ");
    let mut chars = joined.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

impl Design {
    /// What an instance is, for display, from its own records.
    pub fn display_type(&self, instance: &Instance) -> String {
        let presented = instance
            .presentation
            .as_ref()
            .and_then(|p| p.kind.as_deref())
            .map(humanize)
            .filter(|s| !s.is_empty());
        let part = instance
            .part
            .as_ref()
            .and_then(|p| p.attrs.get("kind"))
            .and_then(|k| k.as_str())
            .map(humanize)
            .filter(|s| !s.is_empty());
        let assembly = instance.assembly.as_ref().map(|a| {
            match a.kind {
                AssemblyKind::Board => "PCB",
                AssemblyKind::Cabinet => "Cabinet",
                AssemblyKind::Harness => "Harness",
                AssemblyKind::Skid => "Skid",
            }
            .to_owned()
        });
        presented.or(part).or(assembly).unwrap_or_else(|| {
            match instance.kind {
                InstanceKind::Module => "Module",
                InstanceKind::Component => "Component",
            }
            .into()
        })
    }

    /// Recompute the read model from this design's records.
    pub fn derive_read(&mut self) {
        let within =
            |path: &str, scope: &str| path == scope || path.starts_with(&format!("{scope}/"));
        let nets: BTreeMap<&str, Domain> = self
            .nets
            .iter()
            .map(|n| (n.id.as_str(), n.domain))
            .collect();
        let bundles: BTreeMap<&str, &Bundle> =
            self.bundles.iter().map(|b| (b.id.as_str(), b)).collect();
        fn binding_domains(
            binding: &Binding,
            nets: &BTreeMap<&str, Domain>,
            bundles: &BTreeMap<&str, &Bundle>,
            out: &mut BTreeSet<Domain>,
            depth: usize,
        ) {
            if depth > 64 {
                return;
            }
            match binding {
                Binding::Ref(id) => {
                    if let Some(domain) = nets.get(id.as_str()) {
                        out.insert(*domain);
                    } else if let Some(bundle) = bundles.get(id.as_str()) {
                        for field in bundle.fields.values() {
                            binding_domains(field, nets, bundles, out, depth + 1);
                        }
                    }
                }
                Binding::Array(items) => items
                    .iter()
                    .for_each(|b| binding_domains(b, nets, bundles, out, depth + 1)),
                Binding::Fields(fields) => fields
                    .values()
                    .for_each(|b| binding_domains(b, nets, bundles, out, depth + 1)),
            }
        }
        let mut instances = BTreeMap::new();
        for instance in &self.instances {
            let mut domains = BTreeSet::new();
            for port in self
                .ports
                .iter()
                .filter(|p| within(&p.instance, &instance.path))
            {
                domains.insert(port.domain);
            }
            for binding in instance.io.values() {
                binding_domains(binding, &nets, &bundles, &mut domains, 0);
            }
            let conductors = self
                .links
                .iter()
                .filter(|l| l.role.is_conductor() && within(&l.component, &instance.path))
                .count();
            instances.insert(
                instance.path.clone(),
                InstanceFacts {
                    display: self.display_type(instance),
                    domains: domains.into_iter().collect(),
                    conductive: instance.edge,
                    conductors,
                },
            );
        }
        self.read = ReadModel {
            version: READ_MODEL_VERSION,
            mates: self.mates(),
            instances,
        };
    }
}
