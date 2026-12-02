//! What a design does: its model for a simulation, compiled from the design
//! and the models its types state.
//!
//! [`compile`] turns a built design into one Modelica model, `Plant`, that
//! Rumoca steps, and the tables that connect it to the rest of a running
//! system ([`tables`]). The models are library data on the types
//! (`@pf/sim.star`, read by [`binding`]); the component models are the PF
//! Modelica library ([`library`]); [`rumoca::Session`] drives a compiled
//! plant as a child process.
//!
//! Running it is three more pieces. [`plant::run_plant`] is the compiled
//! plant as the clock of a bus. An [`experiment`] is a Starlark file beside
//! the plant that says what one run is: the depth, the starting state and a
//! predefined sequence, checked against the compiled plant before anything
//! runs. [`run::run`] starts the plant and the operations of `pf-ops` around
//! it, each a process of its own, and ends them all.
//!
//! # What is simulated
//!
//! The fluidic domain always is. The electrical domain is chosen per run
//! ([`Electrical`]):
//!
//! - `Off`: no electrical model at all. Each coupling variable the
//!   electrical side would produce is an input of `Plant`, each it would
//!   consume an output, and the device channels reach them through
//!   `io.json` with the scaling the circuit's record states: a valve's
//!   coil is a copy of its channel's set, a 4–20 mA loop a linear map of
//!   its pressure, a Pt100 its temperature as IEC 60751 resistance.
//! - `Ideal`: every electrical behaviour on an island that has a device
//!   channel and a component circuit, joined as the design is wired, every
//!   conductor an ideal join.
//! - `Resistive`: the same, every conductor a copper wire of its gauge and
//!   length.
//!
//! The design's own continuity is the zero-order model: a part with no
//! behaviour in a simulated domain is the junctions its own nets state, and
//! open everywhere else ([`graph`]). Which circuit a channel reaches is
//! derived from the wiring, never declared ([`trace`]).
//!
//! # Names
//!
//! A Modelica name is derived from the instance path below the root, each
//! level joined by `__` and every character that is not a letter or digit
//! made `_`: `plant/VEHICLE/FV-101` is `VEHICLE__FV_101`. A behaviour adds
//! its domain, `VEHICLE__FV_101_fluid`, `VEHICLE__FV_101_el`; a tube or a
//! wire adds `_tube` or `_wire` to its connection's owner and name. Two
//! paths that make one name are told apart by `_2`, `_3`, in path order.
//!
//! A bus slot is named by whose value it is: `sig/<tag>.<field>`,
//! `ch/<device path>.<channel>.<set|actual>`, `model/<path>.<variable>`,
//! `model/<port id>.<p|m|v|i|T|Q>`, `world/<path>.<variable>`, and
//! `sim/time`, `sim/run`, `sim/pace`.
mod compile;

pub mod binding;
pub mod experiment;
pub mod graph;
pub mod library;
pub mod plant;
pub mod rumoca;
pub mod run;
pub mod tables;
pub mod trace;
pub mod units;

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub use compile::{compile, mangle};
pub use tables::{PlantFile, Report, View};

/// How deep the electrical domain is simulated.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Electrical {
    /// Not at all: abstracted to the channels' signals.
    #[default]
    Off,
    /// As wired, every conductor an ideal join.
    Ideal,
    /// As wired, every conductor its copper resistance.
    Resistive,
}

impl Electrical {
    pub fn as_str(self) -> &'static str {
        match self {
            Electrical::Off => "off",
            Electrical::Ideal => "ideal",
            Electrical::Resistive => "resistive",
        }
    }
}

/// What one compile is asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Options {
    pub electrical: Electrical,
    /// Start values, by tag or instance path, then by variable: a tank's
    /// `m_liq`, a valve's `pos`.
    #[serde(default)]
    pub start: BTreeMap<String, BTreeMap<String, f64>>,
    /// Parameter values, the same way, over what the binding states.
    #[serde(default)]
    pub params: BTreeMap<String, BTreeMap<String, f64>>,
    /// The step a run advances by, in seconds.
    pub dt: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            electrical: Electrical::Off,
            start: BTreeMap::new(),
            params: BTreeMap::new(),
            dt: 0.02,
        }
    }
}

/// Why a design did not compile. Each message names the sheet's instance
/// and type at fault.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A `model` or `device` aspect that does not fit its class or its type.
    #[error("{0}")]
    Binding(String),
    /// A design whose network a simulation cannot be made of.
    #[error("{0}")]
    Network(String),
    /// An option naming something the design does not have.
    #[error("{0}")]
    Option(String),
}

/// A compiled plant: the Modelica model and every table beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Compiled {
    /// `Plant.mo`.
    pub model: String,
    pub bus: pf_bus::Layout,
    pub plant: PlantFile,
    pub io: Vec<pf_bus::Row>,
    pub signals: Vec<pf_bus::Row>,
    pub view: View,
    pub report: Report,
}

impl Compiled {
    /// Write the plant into `dir`: `Plant.mo`, `PF.mo` and the tables.
    pub fn write(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let json = |name: &str, value: &dyn erased::Json| -> std::io::Result<()> {
            let mut text = value.json().map_err(std::io::Error::other)?;
            text.push('\n');
            std::fs::write(dir.join(name), text)
        };
        std::fs::write(dir.join("Plant.mo"), &self.model)?;
        std::fs::write(dir.join("PF.mo"), library::PF_MO)?;
        json("bus.json", &self.bus)?;
        json("plant.json", &self.plant)?;
        json("io.json", &self.io)?;
        json("signals.json", &self.signals)?;
        json("view.json", &self.view)?;
        json("report.json", &self.report)?;
        Ok(())
    }

    /// What was simulated and what was not, for a person reading a
    /// terminal.
    pub fn summary(&self) -> String {
        let report = &self.report;
        let mut out = format!(
            "electrical {}: {} behaviours, {} tubes, {} wires, {} inputs, {} outputs\n",
            report.electrical.as_str(),
            report.size.behaviours,
            report.size.tubes,
            report.size.wires,
            report.size.inputs,
            report.size.outputs
        );
        for island in &report.islands {
            out += &format!(
                "island grounded at {}: {} parts, {} wires\n",
                island.ground,
                island.parts.len(),
                island.wires
            );
        }
        for line in &report.lines {
            out += &format!(
                "line of {} from {}: {} parts, {} tubes\n",
                line.medium.as_deref().unwrap_or("no medium"),
                line.from.as_deref().unwrap_or("no supply"),
                line.parts.len(),
                line.tubes
            );
        }
        for open in &report.open {
            out += &format!(
                "not simulated: {} ({}), {} domain: {}\n",
                open.instance, open.ty, open.domain, open.reason
            );
        }
        for left in &report.left_out {
            out += &format!(
                "left out: {} {} ({}), on an island with no device channel and component circuit\n",
                left.instance, left.domain, left.class
            );
        }
        for finding in &report.findings {
            out += &format!("{}: {}\n", finding.check, finding.message);
        }
        out
    }
}

mod erased {
    /// A table that writes itself as pretty JSON.
    pub trait Json {
        fn json(&self) -> serde_json::Result<String>;
    }

    impl<T: serde::Serialize> Json for T {
        fn json(&self) -> serde_json::Result<String> {
            serde_json::to_string_pretty(self)
        }
    }
}
