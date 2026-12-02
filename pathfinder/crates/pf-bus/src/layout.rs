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
    /// The value the slot holds when the bus is created.
    #[serde(default)]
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
