//! The PF Modelica library, compiled into `pf`, and what each of its classes
//! offers a binding: its connectors, inputs, outputs, parameters and
//! variables.
//!
//! The library is written for this reader as much as for Rumoca: one
//! declaration per line, `equation` before the equations, `end Name;` to
//! close. The reader takes declarations up to a class's `equation` and
//! nothing after it, so a binding is checked against the class before
//! Rumoca ever sees the model, and an error names the type that is wrong.

use std::collections::{BTreeMap, BTreeSet};

/// `PF.mo`, as `pf sim build` writes it beside `Plant.mo`.
pub const PF_MO: &str = include_str!("../../../models/PF.mo");

/// What a connector carries: which physical domain, and so which other
/// connectors it may be joined to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Connector {
    /// `PF.Interfaces.Fluid`: pressure and mass flow.
    Fluid,
    /// `PF.Interfaces.Heat`: temperature and heat flow.
    Heat,
    /// `PF.Interfaces.Pin`: potential and current.
    Pin,
}

impl Connector {
    /// The connector's potential and flow variables, as the bus names a
    /// port's values: `p`/`m`, `T`/`Q`, `v`/`i`.
    pub fn variables(self) -> (&'static str, &'static str) {
        match self {
            Connector::Fluid => ("p", "m"),
            Connector::Heat => ("T", "Q"),
            Connector::Pin => ("v", "i"),
        }
    }

    /// The units of [`Connector::variables`].
    pub fn units(self) -> (&'static str, &'static str) {
        match self {
            Connector::Fluid => ("Pa", "kg/s"),
            Connector::Heat => ("K", "W"),
            Connector::Pin => ("V", "A"),
        }
    }

    /// The domain a connector of this kind sits in: a thermowell is a
    /// fluidic port.
    pub fn domain(self) -> &'static str {
        match self {
            Connector::Fluid | Connector::Heat => "fluidic",
            Connector::Pin => "electrical",
        }
    }
}

/// One class's interface.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Class {
    pub name: String,
    pub connectors: BTreeMap<String, Connector>,
    pub inputs: BTreeSet<String>,
    pub outputs: BTreeSet<String>,
    pub parameters: BTreeSet<String>,
    /// Every Real it declares that is not a parameter, inputs and outputs
    /// too: what a start value or a display role may name.
    pub variables: BTreeSet<String>,
    /// The unit of each parameter and variable whose description states
    /// one, in brackets at its end: `"liquid mass [kg]"` is `kg`.
    pub units: BTreeMap<String, String>,
    /// The pressures it states relative to ambient: those whose description
    /// begins with `gauge`, as `"gauge pressure [Pa]"` does. Every other
    /// pressure in the library is absolute.
    pub gauge: BTreeSet<String>,
    /// The variables it integrates, `der(x)` in its equations: the only ones
    /// a start value holds for. Any other variable is computed from these,
    /// and a start value on it is at most a guess for the solver.
    pub states: BTreeSet<String>,
}

/// Every model of the library by its full name, `PF.Fluid.Tube`.
pub fn classes() -> BTreeMap<String, Class> {
    parse(PF_MO)
}

/// Read the classes of a library written in PF's style.
pub fn parse(source: &str) -> BTreeMap<String, Class> {
    let mut scope: Vec<String> = vec![];
    let mut classes = BTreeMap::new();
    // The model being read, until its `equation`.
    let mut open: Option<Class> = None;
    // The model whose equations are being read, until its `end`.
    let mut equations: Option<String> = None;
    for line in source.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        let mut words = line.split_whitespace();
        let Some(first) = words.next() else { continue };
        if let Some(name) = &equations {
            if first != "end" {
                let class: &mut Class = classes.get_mut(name).expect("inserted at its equation");
                for (_, rest) in line
                    .match_indices("der(")
                    .map(|(i, _)| ((), &line[i + 4..]))
                {
                    let state: String = rest
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect();
                    if !state.is_empty() {
                        class.states.insert(state);
                    }
                }
                continue;
            }
        }
        match first {
            "package" | "model" | "connector" => {
                let name = words.next().unwrap_or("").trim_end_matches(';').to_owned();
                scope.push(name);
                if first == "model" {
                    open = Some(Class {
                        name: scope.join("."),
                        ..Class::default()
                    });
                }
            }
            "end" => {
                if equations.take().is_some() {
                    scope.pop();
                    continue;
                }
                if let Some(class) = open.take() {
                    classes.insert(class.name.clone(), class);
                }
                scope.pop();
            }
            "equation" => {
                if let Some(class) = open.take() {
                    equations = Some(class.name.clone());
                    classes.insert(class.name.clone(), class);
                }
            }
            _ => {
                let Some(class) = open.as_mut() else { continue };
                declare(class, line);
            }
        }
    }
    classes
}

/// One declaration line of a model: `parameter Real k = 1 "doc";`,
/// `input Real drive;`, `PF.Interfaces.Fluid a;`.
fn declare(class: &mut Class, line: &str) {
    let mut words = line.split_whitespace();
    let mut prefix = words.next().unwrap_or("");
    let kind = match prefix {
        "parameter" | "input" | "output" => words.next().unwrap_or(""),
        _ => {
            let kind = prefix;
            prefix = "";
            kind
        }
    };
    let Some(name) = words.next() else { return };
    let name: String = name
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() {
        return;
    }
    let connector = match kind {
        "PF.Interfaces.Fluid" => Some(Connector::Fluid),
        "PF.Interfaces.Heat" => Some(Connector::Heat),
        "PF.Interfaces.Pin" => Some(Connector::Pin),
        _ => None,
    };
    if let Some(connector) = connector {
        class.connectors.insert(name, connector);
        return;
    }
    if kind != "Real" {
        return;
    }
    let unit = line
        .rsplit_once('"')
        .and_then(|(before, _)| before.rsplit_once('"'))
        .and_then(|(_, description)| description.trim_end().strip_suffix(']'))
        .and_then(|d| d.rsplit_once('['))
        .map(|(_, unit)| unit.trim().to_owned())
        .filter(|u| !u.is_empty());
    if let Some(unit) = unit {
        class.units.insert(name.clone(), unit);
    }
    let gauge = line
        .rsplit_once('"')
        .and_then(|(before, _)| before.rsplit_once('"'))
        .is_some_and(|(_, description)| description.starts_with("gauge "));
    if gauge {
        class.gauge.insert(name.clone());
    }
    match prefix {
        "parameter" => {
            class.parameters.insert(name);
        }
        "input" => {
            class.inputs.insert(name.clone());
            class.variables.insert(name);
        }
        "output" => {
            class.outputs.insert(name.clone());
            class.variables.insert(name);
        }
        _ => {
            class.variables.insert(name);
        }
    }
}
