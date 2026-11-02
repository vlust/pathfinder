//! Conditions: when a part's own net joins its pins (design 07).
//!
//! The kernel stores a net's `when` and never reads it; its nodes are what is
//! always joined. This is where a condition means something: which nets are
//! joined in a state, and which coil actuates which contact.
//!
//! A state is what an instance has unless told otherwise: a coil is
//! de-energised, and a type's declared state is the instance's attribute of
//! that name, its as-shipped value. An assumption overrides either, per
//! instance: `{"plant/K12": {"energised": true}, "plant/HV-001": {"open": false}}`.
use std::collections::BTreeMap;

use pf_ir::{Design, Instance, InstanceKind, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::AspectError;

/// A net's condition, as `conditions.star` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Condition {
    /// The coil between these two pins carries current.
    Energised([String; 2]),
    /// One of the type's declared states.
    State(String),
    Not(Box<Condition>),
    All(Vec<Condition>),
    Any(Vec<Condition>),
}

/// Per instance path, a state's name and its value. `energised` alone
/// stands for every coil of the instance; `energised:A1-A2` for one.
pub type Assumptions = BTreeMap<String, BTreeMap<String, bool>>;

impl Condition {
    /// Whether the condition holds for `instance`, under its assumptions.
    pub fn holds(&self, instance: &Instance, assume: Option<&BTreeMap<String, bool>>) -> bool {
        let told = |key: &str| assume.and_then(|a| a.get(key)).copied();
        match self {
            Self::Energised([a, b]) => told(&format!("energised:{a}-{b}"))
                .or_else(|| told("energised"))
                .unwrap_or(false),
            Self::State(name) => told(name)
                .or_else(|| instance.attributes.get(name).and_then(Value::as_bool))
                .unwrap_or(false),
            Self::Not(inner) => !inner.holds(instance, assume),
            Self::All(all) => all.iter().all(|c| c.holds(instance, assume)),
            Self::Any(any) => any.iter().any(|c| c.holds(instance, assume)),
        }
    }

    /// Every coil the condition names.
    pub fn coils(&self, out: &mut Vec<[String; 2]>) {
        match self {
            Self::Energised(pins) => {
                if !out.contains(pins) {
                    out.push(pins.clone());
                }
            }
            Self::State(_) => {}
            Self::Not(inner) => inner.coils(out),
            Self::All(all) | Self::Any(all) => all.iter().for_each(|c| c.coils(out)),
        }
    }

    fn states<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Self::State(name) => out.push(name),
            Self::Energised(_) => {}
            Self::Not(inner) => inner.states(out),
            Self::All(all) | Self::Any(all) => all.iter().for_each(|c| c.states(out)),
        }
    }
}

/// Every conditional net with its condition, checked against its component:
/// the coil's pins are the component's, and the states are its type's.
pub fn conditions(design: &Design) -> Result<Vec<(String, Condition)>, AspectError> {
    let index = design.index();
    let mut out = vec![];
    for net in design.nets.iter().filter(|n| n.when.is_some()) {
        let fail = |message: String| AspectError::new("when", message).on(&net.id);
        let condition =
            Condition::deserialize(net.when.as_ref().unwrap()).map_err(|e| fail(e.to_string()))?;
        let Some(owner) = index
            .instance(&net.owner)
            .filter(|i| i.kind == InstanceKind::Component)
        else {
            return Err(fail("a condition belongs to a component's own net".into()));
        };
        let mut coils = vec![];
        condition.coils(&mut coils);
        for pin in coils.iter().flatten() {
            if !design
                .ports
                .iter()
                .any(|p| p.instance == owner.path && p.name == *pin)
            {
                return Err(fail(format!(
                    "energised names pin {pin}, which {} does not have",
                    owner.path
                )));
            }
        }
        let declared: Vec<&str> = (owner.ty.as_deref())
            .and_then(|ty| design.types.get(ty))
            .and_then(|record| record.get("states"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let mut named = vec![];
        condition.states(&mut named);
        if let Some(state) = named.iter().find(|s| !declared.contains(s)) {
            return Err(fail(format!(
                "state {state} is not one of the type's states"
            )));
        }
        out.push((net.id.clone(), condition));
    }
    Ok(out)
}

/// The nodes of a design in a state: every unconditional net, and every
/// conditional one whose condition holds under `assume`. With no
/// assumptions, the as-shipped state. Named like the kernel's nodes.
pub fn nodes_under(design: &Design, assume: &Assumptions) -> Result<Vec<Node>, AspectError> {
    let held: BTreeMap<String, bool> = {
        let index = design.index();
        let mut held = BTreeMap::new();
        for (net, condition) in conditions(design)? {
            let owner = &design.nets.iter().find(|n| n.id == net).unwrap().owner;
            let instance = index.instance(owner).unwrap();
            held.insert(net, condition.holds(instance, assume.get(owner)));
        }
        held
    };
    let mut state = design.clone();
    state
        .nets
        .retain(|n| held.get(&n.id).copied().unwrap_or(true));
    for net in &mut state.nets {
        net.when = None;
    }
    state
        .nodes()
        .map_err(|e| AspectError::new("when", e.to_string()))
}

/// What one coil does: the contacts it closes and the ones it opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Actuation {
    /// The component, and its coil's two ports.
    pub instance: String,
    pub coil: [String; 2],
    /// Nets joined when the coil is energised and not as shipped.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub closes: Vec<String>,
    /// Nets joined as shipped and not when the coil is energised.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub opens: Vec<String>,
}

/// Every coil of the design, and what energising it changes. A path from an
/// output to the load it switches steps from the coil's node through these
/// to the contact's.
pub fn actuations(design: &Design) -> Result<Vec<Actuation>, AspectError> {
    let index = design.index();
    let mut by_coil: BTreeMap<(String, [String; 2]), Actuation> = BTreeMap::new();
    for (net, condition) in conditions(design)? {
        let owner = &design.nets.iter().find(|n| n.id == net).unwrap().owner;
        let instance = index.instance(owner).unwrap();
        let mut coils = vec![];
        condition.coils(&mut coils);
        for coil in coils {
            let key = format!("energised:{}-{}", coil[0], coil[1]);
            let on = condition.holds(instance, Some(&BTreeMap::from([(key, true)])));
            let off = condition.holds(
                instance,
                Some(&BTreeMap::from([(
                    format!("energised:{}-{}", coil[0], coil[1]),
                    false,
                )])),
            );
            let entry = by_coil
                .entry((owner.clone(), coil.clone()))
                .or_insert_with(|| Actuation {
                    instance: owner.clone(),
                    coil: [
                        format!("{owner}:{}", coil[0]),
                        format!("{owner}:{}", coil[1]),
                    ],
                    closes: vec![],
                    opens: vec![],
                });
            match (off, on) {
                (false, true) => entry.closes.push(net.clone()),
                (true, false) => entry.opens.push(net.clone()),
                _ => {}
            }
        }
    }
    Ok(by_coil.into_values().collect())
}
