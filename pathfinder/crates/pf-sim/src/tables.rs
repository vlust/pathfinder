//! The tables a compiled plant is written as, beside `Plant.mo` and `PF.mo`.
//! Each is a serde type a later process reads back.
//!
//! - `bus.json`, a [`pf_bus::Layout`]: every value the running plant has.
//! - `plant.json`, a [`PlantFile`]: how Rumoca is run, and which model
//!   variable is which slot.
//! - `io.json`, `Vec<pf_bus::Row>`: the simulated drivers, between the
//!   devices' channels and the model.
//! - `signals.json`, `Vec<pf_bus::Row>`: the scaling between channels and
//!   the signals an operator reads, the same in every mode and on real
//!   hardware.
//! - `view.json`, a [`View`]: what an operator screen shows where.
//! - `report.json`, a [`Report`]: what was simulated, and what was not.

use std::collections::BTreeMap;

use pf_aspects::Finding;
use serde::{Deserialize, Serialize};

use crate::trace::Link;
use crate::Electrical;

/// How Rumoca runs the plant, and the model's names for the bus's slots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlantFile {
    /// The top-level class: `Plant`.
    pub model: String,
    /// The Modelica files, the first being the model's.
    pub files: Vec<String>,
    pub electrical: Electrical,
    /// The step a run advances by, in seconds.
    pub dt: f64,
    pub solver: Solver,
    /// Slots the model reads: each written to a model input before a step.
    pub inputs: Vec<Input>,
    /// Model variables the bus reads: each written to its slot after a
    /// step, times `gain`.
    pub outputs: Vec<Output>,
}

/// The solver settings a run passes to `rumoca sim`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Solver {
    /// `auto`, `bdf` or `rk-like`.
    pub name: String,
    /// The initial horizon, `--t-end`; a session extends it on demand.
    pub t_end: f64,
}

/// A model input and the slot it is read from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Input {
    pub slot: String,
    /// The input's name in `Plant`.
    pub input: String,
    /// Its value at initialisation, `--input name=value`.
    pub initial: f64,
}

/// A model variable and the slot it is written to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Output {
    /// The variable's name as Rumoca lists it: `VEHICLE__TK_101_fluid.level`.
    pub variable: String,
    pub slot: String,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub gain: f64,
}

fn one() -> f64 {
    1.0
}

fn is_one(gain: &f64) -> bool {
    *gain == 1.0
}

/// What an operator screen shows where: by instance, by port and by node.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub instances: BTreeMap<String, ViewInstance>,
    pub ports: BTreeMap<String, ViewPort>,
    /// Per electrical or fluidic node id, a slot holding its potential.
    pub nodes: BTreeMap<String, String>,
    /// What each slot named above is a reading of, beyond the unit the bus
    /// states: a pressure's reference and a transmitter's range, which a
    /// screen cannot tell from `bar` or `Pa` alone.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub slots: BTreeMap<String, ViewSlot>,
    /// Every mechanical behaviour, by instance path: what a screen needs to
    /// draw the mechanism moving.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mechanism: BTreeMap<String, ViewMechanical>,
}

/// One mechanical part as a screen draws it. A body is drawn from its
/// frames: each at its local coordinates, placed by the body's pose; or
/// directly from each frame's port, whose `values` in [`View::ports`] are
/// its `x`, `y` and `phi`. A pivot, an actuator or a sensor is drawn
/// between its two frames' ports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewMechanical {
    /// `ground` (frames at fixed places), `body` (a link or a payload),
    /// `pivot`, `actuator` (a force between two frames: a cylinder),
    /// `sensor`, or `shaft` (a rotating part: a motor, a pump's shaft).
    pub kind: String,
    pub class: String,
    /// Each frame by its connector: the mount it is on (a port id) and its
    /// coordinates in metres, local to the body, or in the world for the
    /// ground.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub frames: BTreeMap<String, ViewFrame>,
    /// The slots of a body's pose: its local origin's `x`, `y` and its
    /// orientation `phi`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pose: BTreeMap<String, String>,
}

/// One frame of a mechanical part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewFrame {
    /// The port it is on: its slots are `View::ports[port].values`.
    pub port: String,
    /// Local coordinates, `[x, y]` in metres, on a body or the ground.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    /// Where the start pose puts it, `[x, y, phi]` in metres and radians in
    /// the world: the pose the compile solved, which the plant starts from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<[f64; 3]>,
}

/// What a slot on the screen is a reading of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewSlot {
    /// `pressure`, `temperature`, `mass flow`, `volume flow`, `heat flow`,
    /// `power`, `voltage`, `current`, `resistance`, `length`, `angle`,
    /// `speed`, `angular speed`, `force`, `torque`, `frequency`, `level` (0
    /// empty to 1 full), `position` (0 shut to 1 open), `spool` (-1 to 1),
    /// `command` (a command's signal with no unit, over its range) or
    /// `state` (0 or 1).
    pub quantity: String,
    /// For a pressure: `absolute`, or `gauge` when it is read against
    /// ambient, as a transmitter's signal is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// The span a reading is scaled over, in the slot's unit: a
    /// transmitter's calibrated range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<[f64; 2]>,
    /// For a mass flow on a line whose medium is a liquid held at its bulk
    /// modulus (it states `K`): the medium's density in kg/m³, so a screen
    /// can say the flow in l/min as a hydraulic circuit is read. A gas, or a
    /// liquid that boils, has no one density and gets none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<f64>,
}

/// One instance on the screen.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ViewInstance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// Its signals by field: `set`, `actual`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub signals: BTreeMap<String, String>,
    /// Its display roles, `level`, `position`, to their slots.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub show: BTreeMap<String, String>,
    /// What can be done to it by hand, by variable.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub world: BTreeMap<String, String>,
}

/// One simulated port: its potential's slot, and its flow's where known.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewPort {
    /// The slot of its first potential: a pin's voltage, a frame's `x`.
    pub potential: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<String>,
    /// Every value's slot by variable, for a connector of several
    /// potentials, a frame: `x`, `y`, `phi`, and `fx`, `fy`, `tau` where
    /// its flows are known.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, String>,
}

/// What a compile simulated, and what it did not and why.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub electrical: Electrical,
    /// Every behaviour in the plant: instance, domain and class.
    pub simulated: Vec<Simulated>,
    /// Instances with no behaviour in a domain whose ports there join
    /// nothing: not simulated, and open wherever they sit on a simulated
    /// net.
    pub open: Vec<Open>,
    /// Behaviours left out: on an electrical island with no device channel
    /// or no component circuit.
    pub left_out: Vec<Simulated>,
    /// Every channel and what it reaches.
    pub channels: Vec<Link>,
    /// Each simulated electrical island: where its ground is, and what is
    /// on it.
    pub islands: Vec<Island>,
    /// Each fluid line: its medium and what is on it.
    pub lines: Vec<Line>,
    pub findings: Vec<Finding>,
    /// Each power circuit traced part to part, never simulated: the
    /// phases that arrive, and whether it is fed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub power: Vec<crate::trace::Power>,
    /// Each mechanical junction nothing positions, and where it is held.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anchors: Vec<Anchored>,
    /// The mechanism's pose at the start: each pivot's angle and each
    /// actuator's stroke, and who stated it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pose: Vec<Coordinate>,
    /// What this depth leaves out, as a sentence each, then what each
    /// simulated class leaves out, as its PF class states it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leaves_out: Vec<LeftOut>,
    pub size: Size,
}

/// A mechanical junction the compile holds to the world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Anchored {
    /// The first port on it, where the anchor is said to be.
    pub at: String,
    pub ports: Vec<String>,
    pub x: f64,
    pub y: f64,
}

/// One coordinate of the start pose.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Coordinate {
    pub instance: String,
    /// `angle` (rad) or `s` (m), or a cylinder chamber's start pressure
    /// `pA` or `pB` (Pa, absolute).
    pub variable: String,
    pub value: f64,
    /// `run` (an experiment's start), `drawn` (the sheet's), `solved`
    /// (what the others make it), or `statics` (a chamber's pressure that
    /// holds the pose).
    pub stated: String,
}

/// What a simulation leaves out: of the whole plant at this depth, or of
/// one class.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeftOut {
    /// `depth`, or the PF class.
    pub of: String,
    /// The instances it is about, for a class.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub instances: Vec<String>,
    pub what: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Simulated {
    pub instance: String,
    pub domain: String,
    pub class: String,
    /// Its name in `Plant`.
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Open {
    pub instance: String,
    pub domain: String,
    #[serde(rename = "type")]
    pub ty: String,
    /// `open on a simulated net`, `on no simulated net`, or `no
    /// electrical model` when the electrical domain is off.
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Island {
    /// The port the island's Ground is on.
    pub ground: String,
    pub parts: Vec<String>,
    /// How many conductors are wires on it.
    pub wires: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medium: Option<String>,
    /// The supply it is from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub parts: Vec<String>,
    pub tubes: usize,
}

/// The plant's size as compiled: behaviours, elements and connect sets.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Size {
    pub behaviours: usize,
    pub tubes: usize,
    pub wires: usize,
    pub connects: usize,
    pub inputs: usize,
    pub outputs: usize,
}
