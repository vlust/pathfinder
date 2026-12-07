//! Terminations as a sheet holds them: a type the library defines once, and
//! that type applied to the end or ends it goes on.
//!
//! A termination is not a component and adds nothing to connectivity: it is
//! said of the end of a connection where the end is passed into a port or
//! an io, and recorded on that end. Applied to a net instead, it says how
//! whatever conductor a crate derives to the port it is passed to ends.
//!
//! In a layout sheet it is applied to the port an end lands on,
//! `FERRULE_075(f1.p2)`: given as a conductor's end it finishes that end,
//! and stated on its own it finishes what is derived to the port.
use std::fmt;

use allocative::Allocative;
use anyhow::{anyhow, bail, ensure};
use starlark::{
    eval::{Arguments, Evaluator},
    starlark_simple_value,
    values::{
        starlark_value, Heap, NoSerialize, ProvidesStaticType, StarlarkPagablePanic, StarlarkValue,
        Value,
    },
};

use crate::{
    build::{Applied, Item},
    globals,
    interfaces::alloc_json,
};

/// A termination type: a form, the parts it puts on, how many ends it takes
/// and the conductor sizes it is for. Called with the end or ends it goes
/// on, or with a net, it is applied.
#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct TerminationType {
    /// Where it was defined, which names it once it is assigned.
    pub key: String,
    pub form: String,
    #[allocative(skip)]
    pub parts: Vec<serde_json::Value>,
    pub takes: usize,
    /// The conductor sizes it is for, as a landing lists them: a size, or a
    /// range, in the unit the product states. Units are never converted.
    #[allocative(skip)]
    pub gauge: Vec<pf_aspects::Size>,
    pub doc: Option<String>,
}
starlark_simple_value!(TerminationType);

impl fmt::Display for TerminationType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "termination_type({})", self.form)
    }
}

impl TerminationType {
    fn name(&self, eval: &Evaluator) -> String {
        globals::store(eval)
            .ok()
            .and_then(|store| store.termination_names.borrow().get(&self.key).cloned())
            .unwrap_or_else(|| self.form.clone())
    }

    fn sizes(&self) -> String {
        let all: Vec<String> = self.gauge.iter().map(ToString::to_string).collect();
        all.join(" or ")
    }
}

#[starlark_value(type = "termination_type")]
impl<'v> StarlarkValue<'v> for TerminationType {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match attribute {
            "form" => Some(heap.alloc(self.form.as_str())),
            "takes" => Some(heap.alloc(self.takes as i32)),
            "parts" => Some(alloc_json(&serde_json::json!(self.parts), heap, false)),
            // The part a catalogue lists it by: its first.
            "part" => Some(
                self.parts
                    .first()
                    .map_or_else(Value::new_none, |part| alloc_json(part, heap, false)),
            ),
            "gauge" => Some(alloc_json(
                &serde_json::to_value(&self.gauge).expect("JSON"),
                heap,
                false,
            )),
            _ => None,
        }
    }

    fn dir_attr(&self) -> Vec<String> {
        ["form", "takes", "parts", "part", "gauge"]
            .map(str::to_owned)
            .to_vec()
    }

    fn export_as(&self, name: &str, eval: &mut Evaluator<'v, '_, '_>) -> starlark::Result<()> {
        globals::store(eval)
            .map_err(starlark::Error::new_other)?
            .termination_names
            .borrow_mut()
            .entry(self.key.clone())
            .or_insert_with(|| name.into());
        Ok(())
    }

    fn invoke(
        &self,
        _me: Value<'v>,
        args: &Arguments<'v, '_>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> starlark::Result<Value<'v>> {
        let result = (|| -> anyhow::Result<TerminationValue> {
            args.no_named_args().map_err(|e| e.into_anyhow())?;
            let name = self.name(eval);
            // In a layout sheet, a termination is stated on the port an end
            // lands on, or on the free ends of leads, which land where the
            // sheet above says.
            let mut at_ports = vec![];
            let mut free = false;
            if globals::store(eval)?.reading_layout().is_some() {
                let positions: Vec<Value> = (args.positions(eval.heap()))
                    .map_err(|e| e.into_anyhow())?
                    .collect();
                let leads = |value: &Value| globals::item(*value).is_some_and(|item| item.leads());
                free = !positions.is_empty() && positions.iter().all(leads);
                if !free {
                    at_ports = match positions[..] {
                        [one] => globals::ports_of(one)?.ok_or_else(|| {
                            anyhow!(
                                "{name} is stated on a port in a layout sheet, {name}(x1.p1), or on a lead's free end, {name}(w1.b1); got {}",
                                one.get_type()
                            )
                        })?,
                        _ => bail!(
                            "{name} is stated on one port in a layout sheet, {name}(x1.p1), or on the free ends of leads; it is given {}",
                            positions.len()
                        ),
                    };
                }
            }
            let targets: Vec<Item> = args
                .positions(eval.heap())
                .map_err(|e| e.into_anyhow())?
                .map(|value| match globals::item(value) {
                    Some(Item::Termination(_)) => {
                        bail!("{name} is applied to a termination; apply it to the end itself")
                    }
                    Some(item) => Ok(item),
                    None => bail!(
                        "{name} is applied to an end of a conductor, or to a net; got {}",
                        value.get_type()
                    ),
                })
                .collect::<anyhow::Result<_>>()?;
            let leads = targets.iter().filter(|t| t.leads()).count();
            let nets = targets.len() - leads;
            let ends = |n: usize| format!("{n} end{}", if n == 1 { "" } else { "s" });
            ensure!(!targets.is_empty(), "{name} is applied to nothing");
            ensure!(
                nets == 0 || (nets == 1 && leads == 0),
                "{name} is applied to {} and {}; it goes on the ends of conductors, or on one net for a crate to derive them",
                ends(leads),
                if nets == 1 { "a net".into() } else { format!("{nets} nets") }
            );
            ensure!(
                leads == 0 || leads == self.takes,
                "{name} takes {}, and is given {}",
                ends(self.takes),
                leads
            );
            let store = globals::store(eval)?;
            store.require_instance()?;
            let at = globals::sheet_line(eval);
            let mut state = store.state.borrow_mut();
            if !self.gauge.is_empty() {
                for target in &targets {
                    let (Item::Conductor(id) | Item::End(id, _)) = target else {
                        continue;
                    };
                    let Some(gauge) = state.build.gauge_of(id) else {
                        continue;
                    };
                    let size: pf_aspects::Quantity = serde_json::from_value(gauge)
                        .map_err(|e| anyhow!("the gauge of {id} is no size: {e}"))?;
                    ensure!(
                        self.gauge.iter().any(|g| g.accepts(&size)),
                        "{name} is for {}; {} is {} {}, which it does not state it takes",
                        self.sizes(),
                        state.build.shown(id),
                        size.value,
                        size.unit
                    );
                }
            }
            let id = state.build.applied_at(&at);
            let applied = Applied {
                id,
                name: name.clone(),
                form: self.form.clone(),
                parts: self.parts.clone(),
                takes: self.takes,
                sizes: self.gauge.clone(),
                targets,
            };
            if !at_ports.is_empty() {
                (state.build).stated_at_ports(applied.clone(), at_ports.clone());
            }
            if free {
                state.build.finish_free(&applied)?;
            }
            // Every value is one net: the ends it goes on are made one, and
            // two different nets a sheet stated are refused here.
            let net = state
                .build
                .unite_items(&[Item::Termination(Box::new(applied.clone()))], &name)?;
            Ok(TerminationValue {
                applied,
                domain: net.domain,
                at: at_ports,
            })
        })();
        result
            .map(|value| eval.heap().alloc(value))
            .map_err(starlark::Error::new_other)
    }
}

/// A termination type applied to the ends it goes on, or to a net: passed
/// into a port or an io like the ends themselves, and one net like them.
#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct TerminationValue {
    #[allocative(skip)]
    pub applied: Applied,
    /// The domain of the net it is on.
    pub domain: String,
    /// In a layout sheet, the ports it is stated on: one, or a parameter's.
    pub at: Vec<String>,
}
starlark_simple_value!(TerminationValue);

impl fmt::Display for TerminationValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}(…)", self.applied.name)
    }
}

#[starlark_value(type = "termination")]
impl<'v> StarlarkValue<'v> for TerminationValue {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match attribute {
            "form" => Some(heap.alloc(self.applied.form.as_str())),
            "domain" => Some(heap.alloc(self.domain.as_str())),
            _ => None,
        }
    }

    fn dir_attr(&self) -> Vec<String> {
        vec!["form".into(), "domain".into()]
    }
}
