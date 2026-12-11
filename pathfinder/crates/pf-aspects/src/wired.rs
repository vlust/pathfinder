//! What a layout sheet says about the conductors a wiring policy derives on
//! one of its nets: `Wired(fused_k1, gauge = mm2(1.5))`, the `pf.wired` aspect.
//!
//! A policy sizes and colours a derived conductor by the class of the net it
//! builds. Where the class is not enough, a fused branch heavier than the
//! rest of its class, the sheet gives the net its own size or colour. It
//! states no conductor, so it means something only where a policy derives
//! them; and it is what the sheet says about the net, so one net is given in
//! one statement at most.
use std::collections::BTreeMap;

use pf_ir::Design;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{parse, AspectError};

/// One `Wired(...)` statement: the nets it names, and the size and colour
/// every conductor derived on them takes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wired {
    /// The nets, by id.
    pub nets: Vec<String>,
    /// The size, as the conductor's `gauge` attribute is written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gauge: Option<Value>,
    /// The colour, as the conductor's `colour` attribute is written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
}

/// The `pf.wired` aspect of a module: each of its layout sheet's statements.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WiredNets(pub Vec<Wired>);

impl TryFrom<&Value> for WiredNets {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        parse("pf.wired", value)
    }
}

/// What every `Wired` of a design gives each net it names, by net id.
///
/// A statement in a module that no wiring policy governs, its own or an
/// enclosing assembly's, sizes nothing; and a net given twice is given two
/// answers. Either is an error that names the one statement, `pf.wired#n`, so
/// it is reported on the line that stated it.
pub fn wired(design: &Design) -> Result<BTreeMap<String, Wired>, AspectError> {
    let index = design.index();
    let mut out: BTreeMap<String, Wired> = BTreeMap::new();
    for instance in &design.instances {
        let Some(WiredNets(list)) = crate::aspect::<WiredNets>(instance, "pf.wired")? else {
            continue;
        };
        let mut governed = false;
        let mut at = Some(instance);
        while let Some(module) = at {
            if module.aspects.contains_key("wiring") {
                governed = true;
                break;
            }
            at = module.parent.as_deref().and_then(|p| index.instance(p));
        }
        for (n, statement) in list.iter().enumerate() {
            let fail = |message: String| {
                Err(AspectError::new(format!("pf.wired#{n}"), message).on(&instance.path))
            };
            if !governed {
                return fail(format!(
                    "Wired sizes the conductors a wiring policy derives, and no policy wires {}: \
                     give it one, Cabinet(wiring = WiringPolicy(...)), or state its conductors",
                    instance.path
                ));
            }
            for net in &statement.nets {
                let name = (design.nets.iter())
                    .find(|one| one.id == *net)
                    .map_or(net.as_str(), |one| one.name.as_str());
                if out.contains_key(net) {
                    return fail(format!(
                        "{name} is given in another Wired already; a net is given in one at most"
                    ));
                }
                out.insert(
                    net.clone(),
                    Wired {
                        nets: vec![net.clone()],
                        ..statement.clone()
                    },
                );
            }
        }
    }
    Ok(out)
}
