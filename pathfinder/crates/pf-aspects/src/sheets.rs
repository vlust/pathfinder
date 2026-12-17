//! Two views of one set of instances. Hardware lives under its physical
//! parent. A moved part also records the sheet that authored it.
use std::collections::{BTreeSet, HashMap};

use pf_ir::{Boundary, Design, Instance, InstanceKind};
use serde_json::Value;

use crate::AspectError;

pub fn sheet_of(instance: &Instance) -> Option<&str> {
    instance
        .aspects
        .get("pf.sheet")
        .and_then(Value::as_str)
        .or(instance.parent.as_deref())
}

/// Product and location boundaries follow the physical tree. For a
/// function, partition the same reached ports by their authoring sheets.
pub fn function_boundaries(design: &Design, boundaries: &mut [Boundary]) {
    let index = design.index();
    for b in boundaries {
        if !index
            .instance(&b.module)
            .is_some_and(|i| i.aspects.contains_key("pf.function"))
        {
            continue;
        }
        let mut ports = std::mem::take(&mut b.inside);
        ports.append(&mut b.outside);
        ports.sort();
        (b.inside, b.outside) = ports.into_iter().partition(|port| {
            let mut at = port.split_once(':').map(|(owner, _)| owner);
            while let Some(path) = at {
                if path == b.module {
                    return true;
                }
                at = index.instance(path).and_then(sheet_of);
            }
            false
        });
    }
}

/// Check both trees and all references again when reading a saved design.
pub(super) fn check(design: &Design) -> Result<(), AspectError> {
    let index = design.index();
    let ports: HashMap<_, _> = design.ports.iter().map(|p| (p.id.as_str(), p)).collect();
    for i in &design.instances {
        let fail = |key: &str, why: &str| AspectError::new(key, why).on(&i.path);
        let module = i.kind == InstanceKind::Module;
        let assembly = i.aspects.contains_key("assembly");
        if let Some(key) = i.aspects.get("pf.location") {
            if !module
                || !assembly
                || !key
                    .as_str()
                    .is_some_and(|k| !k.is_empty() && !k.contains(['/', '\\']))
            {
                return Err(fail(
                    "pf.location",
                    "expected a local name on a physical assembly",
                ));
            }
        }
        if let Some(function) = i.aspects.get("pf.function") {
            if !module || assembly || function != true {
                return Err(fail("pf.function", "expected a function module"));
            }
        }
        if let Some(sheet) = i.aspects.get("pf.sheet") {
            if !sheet
                .as_str()
                .and_then(|path| index.instance(path))
                .is_some_and(|s| {
                    s.kind == InstanceKind::Module && !s.aspects.contains_key("pf.location")
                })
            {
                return Err(fail(
                    "pf.sheet",
                    "expected the module that authored this part",
                ));
            }
            let mut visited = BTreeSet::new();
            let mut at = Some(i);
            while let Some(part) = at {
                if !visited.insert(&part.path) {
                    return Err(fail("pf.sheet", "cycle in authoring sheets"));
                }
                at = sheet_of(part).and_then(|p| index.instance(p));
            }
        }
        if let Some(shown) = i.aspects.get("pf.show") {
            let references = shown
                .as_object()
                .filter(|_| i.aspects.contains_key("pf.function"))
                .ok_or_else(|| fail("pf.show", "expected shared devices on a function"))?;
            for (path, nets) in references {
                let part = index
                    .instance(path)
                    .filter(|p| p.path != i.path && !p.aspects.contains_key("pf.location"))
                    .ok_or_else(|| fail("pf.show", "expected another device or product"))?;
                let nets = nets
                    .as_array()
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| fail("pf.show", "expected interface nets"))?;
                for net in nets {
                    if !i.io.values().any(|id| net == id)
                        || !(part.io.values().any(|id| net == id)
                            || design
                                .ports
                                .iter()
                                .any(|p| p.instance == *path && net == &p.net))
                    {
                        return Err(fail(
                            "pf.show",
                            "a shared circuit must reach both interfaces",
                        ));
                    }
                }
            }
        }
        if let Some(product) = i.aspects.get("pf.product") {
            if !module || assembly || product != true || i.aspects.contains_key("pf.function") {
                return Err(fail(
                    "pf.product",
                    "expected a product with a bound interface",
                ));
            }
        }
        if let Some(entries) = i.aspects.get(crate::ENTRIES) {
            let entries = entries
                .as_object()
                .filter(|_| module)
                .ok_or_else(|| fail(crate::ENTRIES, "expected an io field to port map"))?;
            for (field, entry) in entries {
                let port = entry.as_str().and_then(|id| ports.get(id));
                if !port.is_some_and(|p| {
                    pf_ir::within(&p.instance, &i.path) && i.io.get(field) == Some(&p.net)
                }) {
                    return Err(fail(
                        crate::ENTRIES,
                        "an entry must be an internal port on its io net",
                    ));
                }
            }
        }
    }
    Ok(())
}
