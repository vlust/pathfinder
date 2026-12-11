//! Earthing as the sheets state it: which circuit is bonded to which earth,
//! through which part, and the potential a rail is at.
//!
//! A schematic states a bond, `Bond(zero_v, pe, via = x9)`, as the
//! `pf.bonds` aspect of its module: two nets that stay two nets, each with
//! its class, and the part between them. A layout sheet states a rail's
//! potential, `Rail(..., potential = pe)`, in its `panel` (or a rack's
//! `rack`) requirement. A part whose type names a `foot`, a PE block,
//! stands on a rail by it: a rail that states its potential joins the feet
//! of every part on it, which [`crate::groups`] reads as one group; a rail
//! that states none joins nothing.
//!
//! Protective earth is the class `pe`: an exposed conductive part's earth
//! point, a pin whose type says what it `earths`, is checked against the
//! nodes that carry it.
use std::collections::BTreeMap;

use pf_ir::{within, Design, InstanceKind};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{aspect, AspectError, Requirements};

/// The aspect a schematic's `Bond(...)` statements are kept in.
pub const BONDS: &str = "pf.bonds";

/// The class of protective earth.
pub const PROTECTIVE_EARTH: &str = "pe";

/// One `Bond(circuit, earth, via = part)`: net ids and the part's path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Bond {
    /// The net that is bonded, a PELV circuit's 0 V.
    pub circuit: String,
    /// The net it is bonded to, PE.
    pub earth: String,
    /// The part the bond is made through.
    pub via: String,
}

/// The `pf.bonds` aspect: every bond a module's schematic states, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(transparent)]
pub struct Bonds(pub Vec<Bond>);

impl TryFrom<&Value> for Bonds {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        crate::parse(BONDS, value)
    }
}

/// A bond as a module states it: the module, where among its bonds it
/// stands, from 0, and the bond.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatedBond {
    pub module: String,
    pub nth: usize,
    pub bond: Bond,
}

/// Every bond the design's modules state, each checked against the design:
/// two nets that exist and a part that does, or an error that names the
/// statement, `pf.bonds#n`.
pub fn bonds(design: &Design) -> Result<Vec<StatedBond>, AspectError> {
    let index = design.index();
    let mut out = vec![];
    for instance in &design.instances {
        let Some(Bonds(list)) = aspect::<Bonds>(instance, BONDS)? else {
            continue;
        };
        for (nth, bond) in list.into_iter().enumerate() {
            let at = || format!("{BONDS}#{nth}");
            for net in [&bond.circuit, &bond.earth] {
                if !design.nets.iter().any(|n| n.id == *net) {
                    return Err(AspectError::new(
                        at(),
                        format!("{net} is not a net of this design"),
                    )
                    .on(&instance.path));
                }
            }
            if index.instance(&bond.via).map(|i| i.kind) != Some(InstanceKind::Component) {
                return Err(AspectError::new(
                    at(),
                    format!("{} is not a part of this design", bond.via),
                )
                .on(&instance.path));
            }
            out.push(StatedBond {
                module: instance.path.clone(),
                nth,
                bond,
            });
        }
    }
    Ok(out)
}

/// One rail a layout sheet states: the module that states it, which of its
/// rails it is, from 1 in the order they are stated, the parts on it as
/// placed (components or assemblies), and the net it is at, if it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rail {
    pub module: String,
    pub nth: usize,
    pub parts: Vec<String>,
    pub potential: Option<String>,
}

impl Rail {
    /// The rail in words, by the parts at its ends: `the rail of X0.L to K4`.
    pub fn named(&self) -> String {
        let name = |p: &String| p.rsplit_once('/').map_or(p.clone(), |(_, n)| n.to_owned());
        match (self.parts.first(), self.parts.last()) {
            (Some(first), Some(last)) if first != last => {
                format!("the rail of {} to {}", name(first), name(last))
            }
            (Some(one), _) => format!("the rail of {}", name(one)),
            _ => format!("rail {}", self.nth),
        }
    }
}

/// Every rail the design's layout sheets state, in a cabinet's `Panel` or a
/// rack's `Elevation`.
pub fn rails(design: &Design) -> Vec<Rail> {
    fn walk(value: &Value, module: &str, out: &mut Vec<Rail>) {
        match value {
            Value::Object(entry) => {
                if let Some(Value::Array(along)) = entry.get("rail") {
                    let parts: Vec<String> = (along.iter())
                        .filter_map(|item| item.get("row")?.as_array())
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect();
                    let nth = out.iter().filter(|r| r.module == module).count() + 1;
                    out.push(Rail {
                        module: module.to_owned(),
                        nth,
                        parts,
                        potential: entry
                            .get("potential")
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                    });
                    return;
                }
                for value in entry.values() {
                    walk(value, module, out);
                }
            }
            Value::Array(items) => items.iter().for_each(|v| walk(v, module, out)),
            _ => {}
        }
    }
    let mut out = vec![];
    for instance in &design.instances {
        let Ok(Some(stated)) = aspect::<Requirements>(instance, "requirements") else {
            continue;
        };
        for requirement in stated.0 {
            if matches!(requirement.check.as_str(), "panel" | "rack") {
                for value in requirement.params.values() {
                    walk(value, &instance.path, &mut out);
                }
            }
        }
    }
    out
}

/// Each part's foot, the port the rail it stands on joins, by the part's
/// path: what its type names as its `foot`.
pub fn feet(design: &Design) -> BTreeMap<&str, String> {
    (design.instances.iter())
        .filter(|i| i.kind == InstanceKind::Component)
        .filter_map(|i| {
            let foot = design.types.get(i.ty.as_deref()?)?.get("foot")?.as_str()?;
            Some((i.path.as_str(), format!("{}:{foot}", i.path)))
        })
        .collect()
}

/// The feet on one rail, each with its part, in the order the rail holds
/// them: a part placed on it, or one inside an assembly placed on it.
pub fn feet_on<'d>(feet: &BTreeMap<&'d str, String>, rail: &Rail) -> Vec<(&'d str, String)> {
    let mut out: Vec<(&str, String)> = vec![];
    for placed in &rail.parts {
        for (part, foot) in feet {
            if within(part, placed) && !out.iter().any(|(p, _)| p == part) {
                out.push((part, foot.clone()));
            }
        }
    }
    out
}

/// The exposed conductive parts' earth points: each pin whose type says
/// what it `earths`, by port id, with what it earths.
pub fn earth_points(design: &Design) -> Vec<(String, String)> {
    let index = design.index();
    (design.ports.iter())
        .filter_map(|port| {
            let ty = index.instance(&port.instance)?.ty.as_deref()?;
            let earths = design
                .types
                .get(ty)?
                .get("ports")?
                .get(&port.name)?
                .get("earths")?;
            Some((port.id.clone(), earths.as_str()?.to_owned()))
        })
        .collect()
}
