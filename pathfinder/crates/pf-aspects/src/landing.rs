//! What a port takes: the landing table a component type states for each
//! port a conductor lands on. A terminal block's clamping point and a crimp
//! contact behind a connector cavity say the same things, so they are one
//! record, read by the check that verifies a wire against it and by the pass
//! that chooses how a wire end is finished.
//!
//! Everything here is what a datasheet states, in its own units. What is
//! absent is absent: a landing with no insulation range has not said, which
//! is different from one that states it takes any insulation.
use std::collections::BTreeMap;

use pf_ir::Design;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{AspectError, Quantity};

/// One accepted conductor size: a size as listed, or a range.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Size {
    Size(Quantity),
    Range([Quantity; 2]),
}

impl Size {
    pub fn unit(&self) -> &str {
        match self {
            Self::Size(size) => &size.unit,
            Self::Range([low, _]) => &low.unit,
        }
    }

    /// Whether `size` is this entry. Units are never converted, and a range
    /// in AWG runs whichever way its two ends are written.
    pub fn accepts(&self, size: &Quantity) -> bool {
        match self {
            Self::Size(one) => one.unit == size.unit && one.value == size.value,
            Self::Range([a, b]) => {
                let (low, high) = (a.value.min(b.value), a.value.max(b.value));
                a.unit == size.unit && (low..=high).contains(&size.value)
            }
        }
    }
}

impl std::fmt::Display for Size {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Size(size) => write!(f, "{} {}", size.value, size.unit),
            Self::Range([low, high]) => write!(f, "{}–{} {}", low.value, high.value, low.unit),
        }
    }
}

/// The insulation a landing closes over.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(untagged)]
pub enum Insulation {
    /// Smallest and largest diameter.
    Range([Quantity; 2]),
    /// Stated to take any: a clamp, not a crimp barrel.
    Unlimited(Unlimited),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum Unlimited {
    Unlimited,
}

/// One termination type a landing names: its sizes and the parts it puts
/// on, as the type states them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gauge: Vec<Size>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Value>,
}

impl Offer {
    /// Whether it is for a conductor of `size`: one with no sizes is for
    /// any the form takes.
    pub fn fits(&self, size: Option<&Quantity>) -> bool {
        self.gauge.is_empty() || size.is_some_and(|q| self.gauge.iter().any(|g| g.accepts(q)))
    }
}

/// One way a conductor end may be finished to land here, and the
/// termination types that serve it: bare if solid, in one of the ferrules
/// if fine-stranded, two in a twin ferrule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Form {
    pub termination: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stranding: Option<String>,
    /// How many conductors this form puts into the landing, when not one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub conductors: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gauge: Vec<Size>,
    /// The termination types that serve it, in the order they are tried.
    #[serde(default)]
    // An aspect is read as it was written, and it may leave this out.
    #[ts(optional, as = "Option<_>")]
    pub terminations: Vec<Offer>,
}

/// The contact a connector brings to a cavity: a termination type, put on
/// every end that lands there and billed with the connector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub termination: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gauge: Vec<Size>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Value>,
}

/// What one port takes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Landing {
    /// Separate conductors the port takes, each finished on its own.
    #[serde(default = "one")]
    // An aspect is read as it was written, and it may leave this out.
    #[ts(optional, as = "Option<_>")]
    pub conductors: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gauge: Vec<Size>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub insulation: Option<Insulation>,
    /// Strip length, shortest and longest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub strip: Option<[Quantity; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<Form>,
    /// The contact the connector brings: the port then takes a net or a
    /// conductor, never a termination a sheet states.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub contact: Option<Contact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<String>,
}

fn one() -> u32 {
    1
}

impl Landing {
    /// The most conductors any stated way of landing puts here.
    pub fn capacity(&self) -> u32 {
        (self.forms.iter())
            .filter_map(|form| form.conductors)
            .fold(self.conductors, u32::max)
    }
}

/// Each type's landing table, by type name and then by physical port. This
/// crate owns the type record's `landing` key.
pub fn landings(design: &Design) -> Result<BTreeMap<&str, BTreeMap<String, Landing>>, AspectError> {
    let mut out = BTreeMap::new();
    for (name, record) in &design.types {
        let Some(table) = record.get("landing") else {
            continue;
        };
        let fail =
            |message: String| AspectError::new("landing", message).on(&format!("type {name}"));
        let table = BTreeMap::<String, Landing>::deserialize(table)
            .map_err(|error| fail(error.to_string()))?;
        let pins = record.get("ports").and_then(Value::as_object);
        if let Some(pin) = table
            .keys()
            .find(|pin| pins.is_some_and(|pins| !pins.contains_key(*pin)))
        {
            return Err(fail(format!("port {pin} is not a port of the type")));
        }
        if let Some((pin, _)) =
            (table.iter()).find(|(_, l)| l.contact.is_some() && !l.forms.is_empty())
        {
            return Err(fail(format!(
                "port {pin} states the contact its connector brings and forms a sheet may state; a landing states one or the other"
            )));
        }
        out.insert(name.as_str(), table);
    }
    Ok(out)
}
