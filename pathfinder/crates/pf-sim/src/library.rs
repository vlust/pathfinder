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
    /// `PF.Interfaces.Frame`: a planar pose, `x`, `y` and `phi`, and the
    /// force and torque on the component, `fx`, `fy` and `tau`.
    Frame,
    /// `PF.Interfaces.Shaft`: a speed and the torque on the component.
    Shaft,
}

impl Connector {
    /// The connector's potential variables with their units, as the bus
    /// names a port's values: a pin's `v`, a frame's `x`, `y`, `phi`.
    pub fn potentials(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Connector::Fluid => &[("p", "Pa")],
            Connector::Heat => &[("T", "K")],
            Connector::Pin => &[("v", "V")],
            Connector::Frame => &[("x", "m"), ("y", "m"), ("phi", "rad")],
            Connector::Shaft => &[("w", "rad/s")],
        }
    }

    /// The connector's flow variables with their units, each the flow into
    /// the component: a pin's `i`, a frame's `fx`, `fy`, `tau`.
    pub fn flows(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Connector::Fluid => &[("m", "kg/s")],
            Connector::Heat => &[("Q", "W")],
            Connector::Pin => &[("i", "A")],
            Connector::Frame => &[("fx", "N"), ("fy", "N"), ("tau", "N.m")],
            Connector::Shaft => &[("tau", "N.m")],
        }
    }

    /// The domain a connector of this kind sits in: a thermowell is a
    /// fluidic port, a shaft end a mechanical one.
    pub fn domain(self) -> &'static str {
        match self {
            Connector::Fluid | Connector::Heat => "fluidic",
            Connector::Pin => "electrical",
            Connector::Frame | Connector::Shaft => "mechanical",
        }
    }

    /// Its class in the PF library.
    pub fn class(self) -> &'static str {
        match self {
            Connector::Fluid => "PF.Interfaces.Fluid",
            Connector::Heat => "PF.Interfaces.Heat",
            Connector::Pin => "PF.Interfaces.Pin",
            Connector::Frame => "PF.Interfaces.Frame",
            Connector::Shaft => "PF.Interfaces.Shaft",
        }
    }

    const ALL: [Connector; 5] = [
        Connector::Fluid,
        Connector::Heat,
        Connector::Pin,
        Connector::Frame,
        Connector::Shaft,
    ];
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
    /// one, in the last brackets in it: `"liquid mass [kg]"` and `"mass
    /// [kg] (assumed)"` are `kg`.
    pub units: BTreeMap<String, String>,
    /// Each parameter whose default is a number written out, `parameter
    /// Real m = 50`: what it is where a binding gives none. A default that
    /// is an expression of other parameters is not read.
    pub defaults: BTreeMap<String, f64>,
    /// The pressures it states relative to ambient: those whose description
    /// begins with `gauge`, as `"gauge pressure [Pa]"` does. Every other
    /// pressure in the library is absolute.
    pub gauge: BTreeSet<String>,
    /// The variables it integrates, `der(x)` in its equations: the only ones
    /// a start value holds for. Any other variable is computed from these,
    /// and a start value on it is at most a guess for the solver.
    pub states: BTreeSet<String>,
    /// Each connector's potentials that the class states from its own
    /// variables and parameters: an equation `a.x = ...` whose right side
    /// names no other connector. A rigid body states its frames' poses, a
    /// motor its shaft's speed; a pivot (`a.x = b.x`), a cylinder (forces
    /// only) and a sensor (no force) state none. This is what "positions"
    /// means: a mechanical junction where no connector is positioned has
    /// no pose but the one the compile anchors it at.
    pub positions: BTreeMap<String, BTreeSet<String>>,
    /// The potentials a class passes from one of its connectors to another,
    /// `a.x = b.x` as (`a`, `b`, `x`): a pivot shares its point, not its
    /// angle.
    pub shares: Vec<(String, String, String)>,
    /// What the class says it leaves out, each a comment line `// Leaves
    /// out: ...` among its declarations: what a report states as not
    /// simulated wherever the class is.
    pub leaves_out: Vec<String>,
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
        if let (Some(class), Some(said)) =
            (open.as_mut(), line.trim().strip_prefix("// Leaves out: "))
        {
            class.leaves_out.push(said.trim().to_owned());
        }
        let line = line.split("//").next().unwrap_or("").trim();
        let mut words = line.split_whitespace();
        let Some(first) = words.next() else { continue };
        if let Some(name) = &equations {
            if first != "end" {
                let class: &mut Class = classes.get_mut(name).expect("inserted at its equation");
                position(class, line);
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
    let connector = Connector::ALL.into_iter().find(|c| c.class() == kind);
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
        .and_then(|(_, description)| description.rsplit_once('['))
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(unit, _)| unit.trim().to_owned())
        .filter(|u| !u.is_empty());
    if prefix == "parameter" {
        let default = line
            .split_once('=')
            .map(|(_, rest)| {
                rest.split('"')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_end_matches(';')
            })
            .and_then(|text| text.trim().parse::<f64>().ok());
        if let Some(default) = default {
            class.defaults.insert(name.clone(), default);
        }
    }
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

/// One equation line: where its left side is a connector's potential, what
/// its right side takes it from.
fn position(class: &mut Class, line: &str) {
    let Some((left, right)) = line.split_once('=') else {
        return;
    };
    let Some((connector, potential)) = left.trim().split_once('.') else {
        return;
    };
    let Some(kind) = class.connectors.get(connector) else {
        return;
    };
    if !kind.potentials().iter().any(|(p, _)| *p == potential) {
        return;
    }
    let named: Vec<&String> = class
        .connectors
        .keys()
        .filter(|other| *other != connector && mentions(right, other))
        .collect();
    if named.is_empty() {
        class
            .positions
            .entry(connector.to_owned())
            .or_default()
            .insert(potential.to_owned());
    } else {
        for other in named {
            class
                .shares
                .push((connector.to_owned(), other.clone(), potential.to_owned()));
        }
    }
}

/// Whether `text` names a member of connector `name`, `b.x`, as a whole word.
fn mentions(text: &str, name: &str) -> bool {
    let pattern = format!("{name}.");
    text.match_indices(&pattern).any(|(i, _)| {
        !text[..i]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_is_the_last_brackets_of_a_description_whatever_follows() {
        let classes = classes();
        let link = &classes["PF.Mechanical.Link"];
        // "mass [kg] (assumed)" lost its unit once.
        assert_eq!(link.units["m"], "kg");
        assert_eq!(link.units["phi"], "rad");
        assert_eq!(
            classes["PF.Fluid.SolenoidValve"]
                .units
                .get("tau")
                .map(String::as_str),
            Some("s")
        );
        assert_eq!(link.defaults["b_x"], 2.0);
        assert!(!link.defaults.contains_key("w"));
    }

    #[test]
    fn a_body_positions_its_frames_and_a_pivot_shares_its_point() {
        let classes = classes();
        let position = |class: &str, connector: &str| {
            classes[class]
                .positions
                .get(connector)
                .map(|p| p.iter().cloned().collect::<Vec<_>>())
                .unwrap_or_default()
        };
        assert_eq!(position("PF.Mechanical.Link", "c"), ["phi", "x", "y"]);
        assert_eq!(position("PF.Mechanical.Fixed", "a"), ["phi", "x", "y"]);
        assert_eq!(
            position("PF.Mechanical.Payload", "frame"),
            ["phi", "x", "y"]
        );
        assert!(position("PF.Mechanical.Pivot", "a").is_empty());
        assert!(position("PF.Mechanical.LinearActuator", "b").is_empty());
        assert!(position("PF.Mechanical.AngleSensor", "a").is_empty());
        assert_eq!(position("PF.Mechanical.InductionMotor", "shaft"), ["w"]);
        assert_eq!(position("PF.Fluid.Reservoir", "suction"), ["p"]);
        assert!(position("PF.Fluid.ProportionalValve43", "P").is_empty());
        let pivot = &classes["PF.Mechanical.Pivot"];
        assert!(pivot.shares.contains(&("a".into(), "b".into(), "x".into())));
        assert!(!pivot.shares.iter().any(|(_, _, p)| p == "phi"));
        assert_eq!(pivot.connectors["a"], Connector::Frame);
        assert_eq!(
            classes["PF.Mechanical.PumpShaft"].connectors["shaft"],
            Connector::Shaft
        );
    }

    #[test]
    fn a_class_says_what_it_leaves_out() {
        let classes = classes();
        assert!(classes["PF.Mechanical.LinearActuator"].leaves_out[0].contains("rod's mass"));
        assert!(classes["PF.Electrical.Wire"].leaves_out.is_empty());
    }
}
