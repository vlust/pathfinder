//! Terminations as a sheet holds them: a type the library defines once, and
//! that type applied to the end or ends it goes on.
//!
//! A termination is not a component and adds nothing to connectivity: it is
//! said of a conductor's end, and recorded on it. It is stated in a layout
//! sheet, on the port an end lands on, `FERRULE_075(f1.p2)`: given as a
//! conductor's end it finishes that end, and stated on its own it says how
//! whatever conductor a crate derives to that port ends. On a lead's free
//! end, `FERRULE_05(w1.b1)`, it finishes the lead where it is built.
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
/// on, or with the port an end lands on, it is applied.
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
            let name = self.name(eval);
            let store = globals::store(eval)?;
            store.layout_only(|layout| {
                format!("{name} is how an end is finished: it is stated in the layout sheet, {layout}, on the port the end lands on, {name}(x1.p1)")
            })?;
            args.no_named_args().map_err(|e| e.into_anyhow())?;
            store.require_instance()?;
            let positions: Vec<Value> = (args.positions(eval.heap()))
                .map_err(|e| e.into_anyhow())?
                .collect();
            ensure!(!positions.is_empty(), "{name} is applied to nothing");
            // On the free ends of leads, which land where the sheet above
            // says; or on the one port an end lands on.
            let ends: Vec<(String, Option<usize>)> = positions
                .iter()
                .filter_map(|v| globals::end_of(*v))
                .collect();
            let free = ends.len() == positions.len();
            let mut at_ports = vec![];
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
            let ends_word = |n: usize| format!("{n} end{}", if n == 1 { "" } else { "s" });
            ensure!(
                !free || ends.len() == self.takes,
                "{name} takes {}, and is given {}",
                ends_word(self.takes),
                ends.len()
            );
            let mut state = store.state.borrow_mut();
            if !self.gauge.is_empty() {
                for (id, _) in &ends {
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
            let applied = Applied {
                id: state.build.applied_at(),
                name: name.clone(),
                form: self.form.clone(),
                parts: self.parts.clone(),
                takes: self.takes,
                sizes: self.gauge.clone(),
                targets: ends
                    .into_iter()
                    .map(|(id, end)| match end {
                        Some(end) => Item::End(id, end),
                        None => Item::Conductor(id),
                    })
                    .collect(),
            };
            if free {
                state.build.finish_free(&applied)?;
            } else {
                (state.build).stated_at_ports(applied.clone(), at_ports.clone());
            }
            Ok(TerminationValue {
                applied,
                at: at_ports,
            })
        })();
        result
            .map(|value| eval.heap().alloc(value))
            .map_err(starlark::Error::new_other)
    }
}

/// A termination type applied in a layout sheet: to the port an end lands
/// on, which a conductor is given as that end, or to the free ends of
/// leads.
#[derive(
    Debug, Clone, PartialEq, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic,
)]
pub(crate) struct TerminationValue {
    #[allocative(skip)]
    pub applied: Applied,
    /// The ports it is stated on: one, or a parameter's; none on free ends.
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
            _ => None,
        }
    }

    fn dir_attr(&self) -> Vec<String> {
        vec!["form".into()]
    }
}
