//! The table a bus is laid out from: one slot per value, in the order given.
//!
//! A slot's name says whose value it is, and the part before the first `/`
//! is its section: `sig/` a signal by tag, in the unit an operator reads;
//! `ch/` a field of a device's channel, as the device has it; `model/` what a
//! simulation knows and a real system does not; `world/` what someone does to
//! the hardware by hand; `sim/` the simulation's own clock and controls.
//! The bus reads none of this: a name is a name.

use serde::{Deserialize, Serialize};

/// Everything a bus needs to exist: its slots and how many past frames it
/// keeps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// The slots, in the order they lie in memory.
    pub slots: Vec<Slot>,
    /// How many committed frames the ring keeps before the oldest is
    /// overwritten.
    pub ring: u32,
}

/// One value on the bus. Every value is stored as an `f64`; the kind says how
/// to read it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub name: String,
    #[serde(default)]
    pub kind: Kind,
    /// The unit the value is in, as text: `Pa`, `bar`, `A`, `K`; empty for
    /// none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// The value the slot holds when the bus is created. NaN, "nothing yet",
    /// is written as JSON's `null` and read back as NaN.
    #[serde(default, deserialize_with = "nan_from_null")]
    pub initial: f64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doc: String,
}

/// How a slot's number is read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Real,
    /// 0 or 1.
    Bool,
    /// An index into `labels`.
    Enum { labels: Vec<String> },
}

/// A number, or `null` for NaN: what `serde_json` writes for a non-finite
/// float, so a layout with a slot that starts as "nothing yet" reads back.
fn nan_from_null<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    Ok(Option::<f64>::deserialize(d)?.unwrap_or(f64::NAN))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_that_starts_as_nan_reads_back() {
        let slot = Slot {
            name: "ctl/boom.error".into(),
            kind: Kind::Real,
            unit: "mm".into(),
            initial: f64::NAN,
            doc: String::new(),
        };
        let text = serde_json::to_string(&slot).unwrap();
        assert!(text.contains("\"initial\":null"), "{text}");
        let back: Slot = serde_json::from_str(&text).unwrap();
        assert!(back.initial.is_nan());
        let none: Slot = serde_json::from_str(r#"{"name": "a"}"#).unwrap();
        assert_eq!(none.initial, 0.0);
    }
}
