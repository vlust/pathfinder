//! Overlays: values supplied from outside the source, such as a layout a
//! formboard tool exported or lengths measured on the bench. An overlay is
//! merged after evaluation and before derivation, so a solver that later
//! replaces a hand-written `Layout(...)` produces the same records, and every
//! value it supplies says where it came from.
use serde::Deserialize;
use std::collections::BTreeMap;

use crate::derive::{invalid, unknown};
use crate::*;

/// An overlay file: instance paths relative to the design root (`""` is the
/// root itself) and what each supplies.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overlay {
    /// What produced this overlay, recorded as each value's provenance.
    /// Defaults to the file it was read from.
    #[serde(default)]
    pub source: Option<String>,
    pub instances: BTreeMap<String, OverlayEntry>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverlayEntry {
    /// Merged into the instance's attributes, one value at a time.
    #[serde(default)]
    pub attributes: Attributes,
    /// Replaces the instance's layout aspect.
    #[serde(default)]
    pub layout: Option<Layout>,
    /// Merged into the instance's extension aspects.
    #[serde(default)]
    pub extensions: Attributes,
}

impl Design {
    /// Merge `overlay`, read from `file`, into this design. Overlaid values
    /// replace authored ones and record `overlay` provenance; the design is
    /// validated as usual when it is derived.
    pub fn apply_overlay(&mut self, overlay: &Overlay, file: &str) -> Result<(), GraphError> {
        let by = overlay.source.clone().unwrap_or_else(|| file.to_owned());
        if by.trim().is_empty() {
            return Err(invalid(file, "overlay source must not be blank"));
        }
        let provenance = || Provenance {
            origin: Origin::Overlay,
            by: by.clone(),
        };
        for (relative, entry) in &overlay.instances {
            let path = match relative.as_str() {
                "" | "." => self.root.clone(),
                relative => format!("{}/{relative}", self.root),
            };
            let instance = self
                .instances
                .iter_mut()
                .find(|i| i.path == path)
                .ok_or_else(|| unknown(file, "overlay instance", &path))?;
            for (name, value) in &entry.attributes {
                instance.attributes.insert(name.clone(), value.clone());
                instance
                    .provenance
                    .insert(format!("attributes.{name}"), provenance());
            }
            if let Some(layout) = &entry.layout {
                instance.layout = Some(layout.clone());
                instance.provenance.insert("layout".into(), provenance());
            }
            for (name, value) in &entry.extensions {
                instance.extensions.insert(name.clone(), value.clone());
                instance
                    .provenance
                    .insert(format!("extensions.{name}"), provenance());
            }
        }
        Ok(())
    }

    /// Invariant 8: provenance names a value the instance really has.
    pub(crate) fn validate_provenance(&self) -> Result<(), GraphError> {
        for instance in &self.instances {
            for (key, provenance) in &instance.provenance {
                if provenance.by.trim().is_empty() {
                    return Err(invalid(
                        &instance.path,
                        format!("provenance of {key} names no source"),
                    ));
                }
                let present = match key.split_once('.') {
                    Some(("attributes", name)) => instance.attributes.contains_key(name),
                    Some(("extensions", name)) => instance.extensions.contains_key(name),
                    _ => match key.as_str() {
                        "part" => instance.part.is_some(),
                        "type" => instance.component_type.is_some(),
                        "presentation" => instance.presentation.is_some(),
                        "assembly" => instance.assembly.is_some(),
                        "layout" => instance.layout.is_some(),
                        "mating" => instance.mating.is_some(),
                        "requirements" => !instance.requirements.is_empty(),
                        _ => false,
                    },
                };
                if !present {
                    return Err(invalid(
                        &instance.path,
                        format!("provenance names {key}, which this instance does not have"),
                    ));
                }
            }
        }
        Ok(())
    }

    /// A requirement belongs to a module, names its check, and is about
    /// instances, ports, or nets inside that module.
    pub(crate) fn validate_requirements(&self) -> Result<(), GraphError> {
        let within =
            |path: &str, scope: &str| path == scope || path.starts_with(&format!("{scope}/"));
        for module in self.instances.iter().filter(|i| !i.requirements.is_empty()) {
            if module.kind != InstanceKind::Module {
                return Err(invalid(&module.path, "requirements belong to modules"));
            }
            for requirement in &module.requirements {
                if requirement.check.trim().is_empty() {
                    return Err(invalid(&module.path, "a requirement names its check"));
                }
                if requirement.at.is_empty() {
                    return Err(invalid(
                        &module.path,
                        format!("requirement {} has no subjects", requirement.check),
                    ));
                }
                for subject in &requirement.at {
                    let owner = if let Some(i) = self.instances.iter().find(|i| &i.path == subject)
                    {
                        Some(i.path.as_str())
                    } else if let Some(p) = self.ports.iter().find(|p| &p.id == subject) {
                        Some(p.instance.as_str())
                    } else {
                        self.nets
                            .iter()
                            .find(|n| &n.id == subject)
                            .map(|n| n.owner.as_str())
                    };
                    match owner {
                        None => return Err(unknown(&module.path, "requirement subject", subject)),
                        Some(owner) if !within(owner, &module.path) => {
                            return Err(invalid(
                                &module.path,
                                format!("requirement subject {subject} is outside this module"),
                            ))
                        }
                        Some(_) => {}
                    }
                }
            }
        }
        Ok(())
    }
}
