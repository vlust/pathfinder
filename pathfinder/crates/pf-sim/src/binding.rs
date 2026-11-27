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
        }
    }
}

/// The two domains a simulation knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Domain {
    Fluidic,
    Electrical,
}

impl Domain {
    pub const ALL: [Domain; 2] = [Domain::Fluidic, Domain::Electrical];

    /// The word the design uses for it.
    pub fn as_str(self) -> &'static str {
        match self {
            Domain::Fluidic => "fluidic",
            Domain::Electrical => "electrical",
        }
    }

    /// The suffix of a Modelica instance that is this domain's behaviour.
    pub fn suffix(self) -> &'static str {
        match self {
            Domain::Fluidic => "fluid",
            Domain::Electrical => "el",
        }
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
    #[serde(default)]
    pub inputs: Vec<String>,
    #[serde(default)]
    pub outputs: Vec<String>,
    /// A display role to the variable that shows it.
    #[serde(default)]
    pub show: BTreeMap<String, String>,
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
        for input in &self.inputs {
            if !class.inputs.contains(input) {
                return fail(format!("has no input {input}"));
            }
        }
        for output in &self.outputs {
            if !class.outputs.contains(output) {
                return fail(format!("has no output {output}"));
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
}

impl Circuit {
    pub fn variable(&self) -> &str {
        match self {
            Circuit::Drive { variable }
            | Circuit::Measure { variable, .. }
            | Circuit::Pt100 { variable }
            | Circuit::Contact { variable } => variable,
        }
    }

    /// The channel kind that reads or drives it.
    pub fn read_by(&self) -> ChannelKind {
        match self {
            Circuit::Drive { .. } => ChannelKind::DigitalOut,
            Circuit::Measure { .. } => ChannelKind::Loop,
            Circuit::Pt100 { .. } => ChannelKind::Rtd,
            Circuit::Contact { .. } => ChannelKind::DigitalIn,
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

/// The range of a Measure circuit.
pub fn range(lo: &Value, hi: &Value, at: &str) -> Result<Range, Error> {
    let bad = || {
        Error::Binding(format!(
            "{at}: a Measure's lo and hi are numbers or quantities"
        ))
    };
    let (lo, lo_unit) = units::quantity(lo).ok_or_else(bad)?;
    let (hi, hi_unit) = units::quantity(hi).ok_or_else(bad)?;
    if lo_unit != hi_unit {
        return Err(Error::Binding(format!(
            "{at}: a Measure's lo is in {lo_unit:?} and its hi in {hi_unit:?}; give both in one unit"
        )));
    }
    if hi == lo {
        return Err(Error::Binding(format!("{at}: a Measure's range is empty")));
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

/// A fluid as the simulation needs it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(non_snake_case)]
pub struct Medium {
    pub name: String,
    pub rho: f64,
    pub R_gas: f64,
    pub T_boil: f64,
    pub h_vap: f64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
}

impl Medium {
    pub fn property(&self, name: &str) -> Option<f64> {
        Some(match name {
            "rho" => self.rho,
            "R_gas" => self.R_gas,
            "T_boil" => self.T_boil,
            "h_vap" => self.h_vap,
            _ => return None,
        })
    }
}

/// A parameter value as a binding states it.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    /// A number in SI.
    Number(f64),
    /// The instance's attribute, in SI, times a scale.
    Attribute { name: String, scale: f64 },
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
            return Ok(Param::Attribute {
                name: name.into(),
                scale,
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
}

impl ChannelKind {
    /// The kind of a channel speaking `interface`.
    pub fn of(interface: &str) -> Option<ChannelKind> {
        Some(match interface {
            "DigitalOut24V" => ChannelKind::DigitalOut,
            "DigitalIn24V" => ChannelKind::DigitalIn,
            "Loop420" => ChannelKind::Loop,
            "Rtd2Wire" => ChannelKind::Rtd,
            _ => return None,
        })
    }

    /// Whether the channel is driven, and so has a `set`.
    pub fn is_driven(self) -> bool {
        self == ChannelKind::DigitalOut
    }

    /// The unit of its `actual`.
    pub fn unit(self) -> &'static str {
        match self {
            ChannelKind::DigitalOut | ChannelKind::DigitalIn => "",
            ChannelKind::Loop => "A",
            ChannelKind::Rtd => "ohm",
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
