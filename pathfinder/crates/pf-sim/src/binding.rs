//! The `model` and `device` aspects as `@pf/sim.star` writes them, read
//! into Rust and checked against the PF library.
//!
//! The kernel reserves both names and stores them unread; this crate owns
//! their contents. Anything it does not understand is an error that names
//! the type it is stated on.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::library::Class;
use crate::units;
use crate::Error;

/// A type's `model` aspect.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    #[serde(default)]
    pub fluidic: Option<Behaviour>,
    #[serde(default)]
    pub electrical: Option<Behaviour>,
    #[serde(default)]
    pub mechanical: Option<Behaviour>,
    /// What the part does that is in no physical network: a drive's ramp
    /// and its ready signal. It has no connectors, is always simulated, and
    /// is coupled to the part's other behaviours by its variables' names.
    #[serde(default)]
    pub function: Option<Behaviour>,
    /// Each circuit parameter of the type to what it is to a simulation that
    /// leaves the electrical domain out.
    #[serde(default)]
    pub circuits: BTreeMap<String, Circuit>,
    /// The medium a supply puts on its line.
    #[serde(default)]
    pub medium: Option<Medium>,
}

impl Model {
    pub fn behaviour(&self, domain: Domain) -> Option<&Behaviour> {
        match domain {
            Domain::Fluidic => self.fluidic.as_ref(),
            Domain::Electrical => self.electrical.as_ref(),
            Domain::Mechanical => self.mechanical.as_ref(),
            Domain::Function => self.function.as_ref(),
        }
    }
}

/// The domains a simulation knows: the design's three, whose behaviours sit
/// on its ports, and a part's function, which sits on none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Domain {
    Fluidic,
    Electrical,
    Mechanical,
    Function,
}

impl Domain {
    pub const ALL: [Domain; 4] = [
        Domain::Fluidic,
        Domain::Electrical,
        Domain::Mechanical,
        Domain::Function,
    ];

    /// The word the design uses for it.
    pub fn as_str(self) -> &'static str {
        match self {
            Domain::Fluidic => "fluidic",
            Domain::Electrical => "electrical",
            Domain::Mechanical => "mechanical",
            Domain::Function => "function",
        }
    }

    /// The suffix of a Modelica instance that is this domain's behaviour.
    pub fn suffix(self) -> &'static str {
        match self {
            Domain::Fluidic => "fluid",
            Domain::Electrical => "el",
            Domain::Mechanical => "mech",
            Domain::Function => "fn",
        }
    }

    /// Whether the plant simulates it at every depth: all but the
    /// electrical domain, which [`crate::Electrical`] chooses.
    pub fn always(self) -> bool {
        self != Domain::Electrical
    }
}

/// One domain's behaviour: a PF class, its connectors on the type's
/// markings, its parameter values, and its coupling variables.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Behaviour {
    pub class: String,
    #[serde(default)]
    pub ports: BTreeMap<String, String>,
    #[serde(default)]
    pub params: BTreeMap<String, Value>,
    /// The class's inputs another behaviour of the same part produces,
    /// each to the variable it is: the same name, unless the part's model
    /// says otherwise, as `{"closed": "clogged"}` makes a filter's
    /// indicator close its contact.
    #[serde(default, deserialize_with = "couplings")]
    pub inputs: BTreeMap<String, String>,
    #[serde(default)]
    pub outputs: Vec<String>,
    /// A display role to the variable that shows it.
    #[serde(default)]
    pub show: BTreeMap<String, String>,
    /// Start values of the class's variables, each a parameter value
    /// (number, quantity, `attribute(...)`): a pivot's angle as the sheet
    /// draws it. An attribute the instance does not give states nothing. A
    /// run's own start values win.
    #[serde(default)]
    pub start: BTreeMap<String, Value>,
}

impl Behaviour {
    /// Check the behaviour against its class: every connector, parameter,
    /// input, output and shown variable is the class's.
    pub fn check(&self, class: &Class, at: &str) -> Result<(), Error> {
        let fail = |what: String| Err(Error::Binding(format!("{at}: {}: {what}", self.class)));
        for connector in self.ports.keys() {
            if !class.connectors.contains_key(connector) {
                return fail(format!(
                    "has no connector {connector}; it has {}",
                    list(class.connectors.keys())
                ));
            }
        }
        for parameter in self.params.keys() {
            if !class.parameters.contains(parameter) {
                return fail(format!(
                    "has no parameter {parameter}; it has {}",
                    list(class.parameters.iter())
                ));
            }
        }
        for input in self.inputs.keys() {
            if !class.inputs.contains(input) {
                return fail(format!("has no input {input}"));
            }
        }
        for output in &self.outputs {
            if !class.outputs.contains(output) {
                return fail(format!("has no output {output}"));
            }
        }
        for variable in self.start.keys() {
            if !class.variables.contains(variable) {
                return fail(format!("starts {variable}, which it does not declare"));
            }
        }
        for (role, variable) in &self.show {
            let head = variable.split('.').next().unwrap_or(variable);
            if !class.variables.contains(head) && !class.connectors.contains_key(head) {
                return fail(format!(
                    "shows {role} as {variable}, which it does not declare"
                ));
            }
        }
        Ok(())
    }
}

/// `inputs` as a list of names, each its own source, or a map of an input
/// to the variable it is.
fn couplings<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<String, String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Given {
        Names(Vec<String>),
        Map(BTreeMap<String, String>),
    }
    Ok(match Given::deserialize(d)? {
        Given::Names(names) => names.into_iter().map(|n| (n.clone(), n)).collect(),
        Given::Map(map) => map,
    })
}

fn list<'a>(names: impl Iterator<Item = &'a String>) -> String {
    let names: Vec<&str> = names.map(String::as_str).collect();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

/// What a circuit is to the abstraction, and the scaling between a channel's
/// electrical quantity and the signal an operator reads.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Circuit {
    /// Energised is 1: a valve's coil.
    Drive { variable: String },
    /// A 4–20 mA loop carrying `variable` linearly, `lo` at 4 mA.
    Measure {
        variable: String,
        lo: Value,
        hi: Value,
    },
    /// A Pt100 element carrying the temperature `variable`.
    Pt100 { variable: String },
    /// A switch a digital input reads; `variable` is set by hand.
    Contact { variable: String },
    /// A voltage input carrying `variable` linearly, `lo` at `v_lo` and
    /// `hi` at `v_hi`: a valve's ±10 V command, a drive's 0–10 V reference.
    /// The mirror of `Measure`.
    Command {
        variable: String,
        lo: Value,
        hi: Value,
        v_lo: Value,
        v_hi: Value,
    },
    /// A contact a digital input reads whose state the model computes, 1
    /// closed: a drive's ready relay, a filter's clogging switch.
    Status { variable: String },
    /// The power a part puts out on a three-phase circuit, `variable` its
    /// frequency: a drive's motor terminals. Traced along the wiring to the
    /// `Fed` circuit it reaches, never simulated as a waveform.
    Feed { variable: String },
    /// The power a part takes on a three-phase circuit, `variable` the
    /// input it is fed at: a motor's winding.
    Fed { variable: String },
}

impl Circuit {
    pub fn variable(&self) -> &str {
        match self {
            Circuit::Drive { variable }
            | Circuit::Measure { variable, .. }
            | Circuit::Pt100 { variable }
            | Circuit::Contact { variable }
            | Circuit::Command { variable, .. }
            | Circuit::Status { variable }
            | Circuit::Feed { variable }
            | Circuit::Fed { variable } => variable,
        }
    }

    /// The channel kind that reads or drives it; none for a power circuit,
    /// which only another part's power circuit reaches.
    pub fn read_by(&self) -> Option<ChannelKind> {
        Some(match self {
            Circuit::Drive { .. } => ChannelKind::DigitalOut,
            Circuit::Measure { .. } => ChannelKind::Loop,
            Circuit::Pt100 { .. } => ChannelKind::Rtd,
            Circuit::Contact { .. } | Circuit::Status { .. } => ChannelKind::DigitalIn,
            Circuit::Command { .. } => ChannelKind::AnalogOut,
            Circuit::Feed { .. } | Circuit::Fed { .. } => return None,
        })
    }

    /// The word a sheet writes it with.
    pub fn word(&self) -> &'static str {
        match self {
            Circuit::Drive { .. } => "Drive",
            Circuit::Measure { .. } => "Measure",
            Circuit::Pt100 { .. } => "Pt100",
            Circuit::Contact { .. } => "Contact",
            Circuit::Command { .. } => "Command",
            Circuit::Status { .. } => "Status",
            Circuit::Feed { .. } => "Feed",
            Circuit::Fed { .. } => "Fed",
        }
    }
}

/// A Measure's range: its two ends in SI, and the unit and factor of the
/// signal it is read in (`bar`, 1e5).
#[derive(Debug, Clone, PartialEq)]
pub struct Range {
    pub lo: f64,
    pub hi: f64,
    pub unit: String,
    pub factor: f64,
}

/// The range of a Measure or Command circuit: `lo` and `hi`, each a number,
/// a quantity, or `attribute(...)` of `instance`, a cylinder's stroke.
pub fn range(
    lo: &Value,
    hi: &Value,
    instance: Option<&pf_ir::Instance>,
    at: &str,
) -> Result<Range, Error> {
    let bad = || {
        Error::Binding(format!(
            "{at}: a range's lo and hi are numbers, quantities in a unit pf-sim knows, or attribute(...)"
        ))
    };
    let read = |value: &Value| -> Result<(f64, String), Error> {
        if let Some(found) = units::quantity(value) {
            return Ok(found);
        }
        let name = value
            .get("attribute")
            .and_then(Value::as_str)
            .ok_or_else(bad)?;
        let scale = value.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
        let plus = value
            .get("plus")
            .and_then(units::quantity)
            .map_or(0.0, |(n, _)| n);
        let attribute = instance
            .and_then(|i| i.attributes.get(name))
            .ok_or_else(|| {
                Error::Binding(format!(
                    "{at}: its range reads the attribute {name}, which it does not have"
                ))
            })?;
        let (n, unit) = units::quantity(attribute).ok_or_else(bad)?;
        Ok((n * scale + plus, unit))
    };
    let (lo, lo_unit) = read(lo)?;
    let (hi, hi_unit) = read(hi)?;
    let (lo_unit, hi_unit) = match (lo_unit.as_str(), hi_unit.as_str()) {
        // A bare zero is zero in any unit: `Measure("s", 0, attribute("stroke"))`.
        ("", u) if lo == 0.0 => (u.to_owned(), hi_unit.clone()),
        (u, "") if hi == 0.0 => (lo_unit.clone(), u.to_owned()),
        _ => (lo_unit, hi_unit),
    };
    if lo_unit != hi_unit {
        return Err(Error::Binding(format!(
            "{at}: a range's lo is in {lo_unit:?} and its hi in {hi_unit:?}; give both in one unit"
        )));
    }
    if hi == lo {
        return Err(Error::Binding(format!("{at}: a range is empty")));
    }
    let factor = if lo_unit.is_empty() {
        1.0
    } else {
        units::si(1.0, &lo_unit).unwrap_or(1.0)
    };
    Ok(Range {
        lo,
        hi,
        unit: lo_unit,
        factor,
    })
}

/// A fluid as the simulation needs it: a liquid's density, and what else
/// its source states. A cryogen states its boiling point, latent heat and
/// vapour's gas constant; a hydraulic oil its bulk modulus and viscosity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(non_snake_case)]
pub struct Medium {
    pub name: String,
    pub rho: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub R_gas: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub T_boil: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h_vap: Option<f64>,
    /// Bulk modulus, Pa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub K: Option<f64>,
    /// Dynamic viscosity, Pa·s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mu: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
}

impl Medium {
    /// Every property a medium may state.
    pub const PROPERTIES: [&'static str; 6] = ["rho", "R_gas", "T_boil", "h_vap", "K", "mu"];

    /// A property, where this medium states it.
    pub fn property(&self, name: &str) -> Option<f64> {
        match name {
            "rho" => Some(self.rho),
            "R_gas" => self.R_gas,
            "T_boil" => self.T_boil,
            "h_vap" => self.h_vap,
            "K" => self.K,
            "mu" => self.mu,
            _ => None,
        }
    }
}

/// A parameter value as a binding states it.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    /// A number in SI.
    Number(f64),
    /// The instance's attribute, in SI, times a scale, plus an offset in SI.
    Attribute { name: String, scale: f64, plus: f64 },
    /// A property of the medium on the part's line.
    Medium(String),
}

impl Param {
    pub fn parse(value: &Value, at: &str) -> Result<Param, Error> {
        if let Some((number, _)) = units::quantity(value) {
            return Ok(Param::Number(number));
        }
        if let Some(name) = value.get("attribute").and_then(Value::as_str) {
            let scale = value.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
            let plus = match value.get("plus") {
                None => 0.0,
                Some(plus) => units::quantity(plus).map(|(n, _)| n).ok_or_else(|| {
                    Error::Binding(format!(
                        "{at}: attribute {name}'s plus is a number or a quantity in a unit pf-sim knows; got {plus}"
                    ))
                })?,
            };
            return Ok(Param::Attribute {
                name: name.into(),
                scale,
                plus,
            });
        }
        if let Some(name) = value.get("medium").and_then(Value::as_str) {
            return Ok(Param::Medium(name.into()));
        }
        Err(Error::Binding(format!(
            "{at}: a parameter is a number, a quantity in a unit pf-sim knows, attribute(...) or from_medium(...); got {value}"
        )))
    }
}

/// A type's `device` aspect.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Device {
    pub channels: BTreeMap<String, Channel>,
}

/// One channel: the interface it speaks and the marking each field is on.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    pub interface: String,
    pub fields: BTreeMap<String, String>,
}

/// What a channel is, from its interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    /// `DigitalOut24V`: a `set` (0 or 1) and an `actual` read-back.
    DigitalOut,
    /// `DigitalIn24V`: an `actual`, 0 or 1.
    DigitalIn,
    /// `Loop420`: an `actual` in ampere.
    Loop,
    /// `Rtd2Wire`: an `actual` in ohm.
    Rtd,
    /// `AnalogOut10V`: a `set` in volt and its `actual` read-back.
    AnalogOut,
}

impl ChannelKind {
    /// The kind of a channel speaking `interface`.
    pub fn of(interface: &str) -> Option<ChannelKind> {
        Some(match interface {
            "DigitalOut24V" => ChannelKind::DigitalOut,
            "DigitalIn24V" => ChannelKind::DigitalIn,
            "Loop420" => ChannelKind::Loop,
            "Rtd2Wire" => ChannelKind::Rtd,
            "AnalogOut10V" => ChannelKind::AnalogOut,
            _ => return None,
        })
    }

    /// Whether the channel is driven, and so has a `set`.
    pub fn is_driven(self) -> bool {
        matches!(self, ChannelKind::DigitalOut | ChannelKind::AnalogOut)
    }

    /// Whether its values are on or off.
    pub fn is_binary(self) -> bool {
        matches!(self, ChannelKind::DigitalOut | ChannelKind::DigitalIn)
    }

    /// The unit of its `actual`.
    pub fn unit(self) -> &'static str {
        match self {
            ChannelKind::DigitalOut | ChannelKind::DigitalIn => "",
            ChannelKind::Loop => "A",
            ChannelKind::Rtd => "ohm",
            ChannelKind::AnalogOut => "V",
        }
    }
}

/// Read an aspect, naming the instance and its type when it does not parse.
pub fn aspect<T: for<'de> Deserialize<'de>>(
    instance: &pf_ir::Instance,
    name: &str,
) -> Result<Option<T>, Error> {
    let Some(value) = instance.aspects.get(name) else {
        return Ok(None);
    };
    serde_json::from_value(value.clone())
        .map(Some)
        .map_err(|error| {
            Error::Binding(format!(
                "{} ({}): its {name} aspect does not read: {error}",
                instance.path,
                instance.ty.as_deref().unwrap_or("no type")
            ))
        })
}
