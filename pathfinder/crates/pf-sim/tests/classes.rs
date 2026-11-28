//! Every class the hydraulic arm brings into PF, alone and with each of its
//! connectors left open in turn, then each family doing what its doc
//! comment says: the header rule of `PF.mo`, held class by class.
//!
//! What "the rest connected" means per kind: a fluid port goes to a
//! pressure boundary of its own, every pin to one ground, and a frame of a
//! part with no mass to an Anchor of its own, as the compiler anchors a
//! mechanical cluster nothing else positions. A massless part's open frame
//! is put on a free Link instead: a part with no mass cannot position a
//! frame, so the case that is open in the plant is the one the compiler
//! anchors, and the case left is a body moved by the part.

mod common;

use common::{rumoca, start_model};
use pf_sim::library::classes;
use pf_sim::rumoca::{Rumoca, Session};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Fluid,
    Pin,
    Frame,
    Shaft,
}

struct Case {
    class: &'static str,
    modifiers: &'static str,
    connectors: &'static [(&'static str, Kind)],
    inputs: &'static [(&'static str, f64)],
    /// A body, a boundary or a part of one connector: it positions or
    /// pressurises its own connectors, so only the case with all of them
    /// open is run.
    alone: bool,
}

use Kind::*;

const CASES: &[Case] = &[
    Case {
        class: "PF.Mechanical.Fixed",
        modifiers: "",
        connectors: &[
            ("a", Frame),
            ("b", Frame),
            ("c", Frame),
            ("d", Frame),
            ("e", Frame),
        ],
        inputs: &[],
        alone: true,
    },
    Case {
        class: "PF.Mechanical.Anchor",
        modifiers: "",
        connectors: &[("frame", Frame)],
        inputs: &[],
        alone: true,
    },
    Case {
        class: "PF.Mechanical.Link",
        modifiers: "",
        connectors: &[
            ("a", Frame),
            ("b", Frame),
            ("c", Frame),
            ("d", Frame),
            ("e", Frame),
        ],
        inputs: &[],
        alone: true,
    },
    Case {
        class: "PF.Mechanical.Payload",
        modifiers: "",
        connectors: &[("frame", Frame)],
        inputs: &[],
        alone: true,
    },
    Case {
        class: "PF.Mechanical.Pivot",
        modifiers: "",
        connectors: &[("a", Frame), ("b", Frame)],
        inputs: &[],
        alone: false,
    },
    Case {
        class: "PF.Mechanical.LinearActuator",
        modifiers: "(L_retracted = 0.5, stroke = 1)",
        connectors: &[("a", Frame), ("b", Frame)],
        inputs: &[("F", 100.0)],
        alone: false,
    },
    Case {
        class: "PF.Mechanical.LinearSensor",
        modifiers: "",
        connectors: &[("a", Frame), ("b", Frame)],
        inputs: &[],
        alone: false,
    },
    Case {
        class: "PF.Mechanical.AngleSensor",
        modifiers: "",
        connectors: &[("a", Frame), ("b", Frame)],
        inputs: &[],
        alone: false,
    },
    Case {
        class: "PF.Mechanical.InductionMotor",
        modifiers: "",
        connectors: &[("shaft", Shaft)],
        inputs: &[("f", 50.0)],
        alone: true,
    },
    Case {
        class: "PF.Mechanical.PumpShaft",
        modifiers: "",
        connectors: &[("shaft", Shaft)],
        inputs: &[("tau", 1.0)],
        alone: true,
    },
    Case {
        class: "PF.Fluid.Reservoir",
        modifiers: "",
        connectors: &[("suction", Fluid), ("ret", Fluid), ("drain", Fluid)],
        inputs: &[],
        alone: true,
    },
    Case {
        class: "PF.Fluid.Pump",
        modifiers: "",
        connectors: &[("inlet", Fluid), ("outlet", Fluid)],
        inputs: &[("w", 150.0)],
        alone: false,
    },
    Case {
        class: "PF.Fluid.ReliefValve",
        modifiers: "",
        connectors: &[("P", Fluid), ("T", Fluid)],
        inputs: &[],
        alone: false,
    },
    Case {
        class: "PF.Fluid.CheckValve",
        modifiers: "",
        connectors: &[("a", Fluid), ("b", Fluid)],
        inputs: &[],
        alone: false,
    },
    Case {
        class: "PF.Fluid.Filter",
        modifiers: "",
        connectors: &[("a", Fluid), ("b", Fluid)],
        inputs: &[("fouling", 0.5)],
        alone: false,
    },
    Case {
        class: "PF.Fluid.ProportionalValve43",
        modifiers: "",
        connectors: &[("P", Fluid), ("T", Fluid), ("A", Fluid), ("B", Fluid)],
        inputs: &[("command", 0.5)],
        alone: false,
    },
    Case {
        class: "PF.Fluid.Cylinder",
        modifiers: "",
        connectors: &[("A", Fluid), ("B", Fluid)],
        inputs: &[("s", 0.2), ("v", 0.0)],
        alone: false,
    },
];

/// `case`'s class with `open` left unconnected (`None`: all of them), the
/// rest connected as the module doc says.
fn model(case: &Case, open: Option<&str>) -> String {
    let mut declarations = vec![format!("  {} part{};", case.class, case.modifiers)];
    let mut equations = vec![];
    let mut ground = false;
    for (n, (connector, kind)) in case.connectors.iter().enumerate() {
        let is_open = open.is_none_or(|o| o == *connector);
        match (kind, is_open) {
            (Frame, true) if open.is_some() => {
                declarations.push(format!("  PF.Mechanical.Link body{n}(x0 = {n}, y0 = 1);"));
                equations.push(format!("  connect(part.{connector}, body{n}.a);"));
            }
            (_, true) => {}
            (Fluid, false) => {
                declarations.push(format!(
                    "  PF.Fluid.Supply boundary{n}(p_set = {});",
                    (n + 1) as f64 * 1e5
                ));
                equations.push(format!("  connect(part.{connector}, boundary{n}.port);"));
            }
            (Pin, false) => {
                ground = true;
                equations.push(format!("  connect(part.{connector}, ground.p);"));
            }
            (Frame, false) => {
                declarations.push(format!("  PF.Mechanical.Anchor anchor{n}(x0 = {n});"));
                equations.push(format!("  connect(part.{connector}, anchor{n}.frame);"));
            }
            (Shaft, false) => unreachable!("no case connects a shaft"),
        }
    }
    // An electrical part with every pin open still sits on an island the
    // compiler grounds: on its first pin.
    if !ground && case.connectors.iter().any(|(_, k)| *k == Pin) {
        let first = case.connectors[0].0;
        let other = case.connectors.iter().find(|(c, _)| Some(*c) != open);
        let pin = other.map_or(first, |(c, _)| *c);
        ground = true;
        equations.push(format!("  connect(part.{pin}, ground.p);"));
    }
    if ground {
        declarations.push("  PF.Electrical.Ground ground;".into());
    }
    for (input, value) in case.inputs {
        equations.push(format!("  part.{input} = {value};"));
    }
    format!(
        "model Test\n{}\nequation\n{}\nend Test;\n",
        declarations.join("\n"),
        equations.join("\n")
    )
}

fn step(session: &mut Session, seconds: f64, what: &str) {
    for _ in 0..(seconds / 0.02).round() as usize {
        let time = session.time;
        session
            .step(0.02)
            .unwrap_or_else(|e| panic!("{what}: step at {time} s: {e}"));
    }
}

fn get(session: &mut Session, name: &str) -> f64 {
    session.values(&[name.to_owned()]).unwrap()[0]
        .unwrap_or_else(|| panic!("{name} is not a variable"))
}

#[test]
fn every_new_class_steps_alone_and_with_each_connector_open() {
    let Some(rumoca) = rumoca() else { return };
    let library = classes();
    let mut runs = vec![];
    for case in CASES {
        assert!(library.contains_key(case.class), "{} is read", case.class);
        // A two-port with no boundary has no pressure level, as an island
        // has no potential: only a part that positions or pressurises
        // itself is run with everything open.
        if case.alone {
            runs.push((case, None));
        } else {
            runs.extend(case.connectors.iter().map(|(c, _)| (case, Some(*c))));
        }
    }
    // Four at a time: each is a Rumoca compile of its own.
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((case, open)) = runs.get(n) else {
                    break;
                };
                let source = model(case, *open);
                let what = format!("{} with {} open", case.class, open.unwrap_or("everything"));
                let name = format!("open-{}-{}", case.class, open.unwrap_or("all"));
                let mut session = start_model(&rumoca, &name.replace('.', "_"), &source, &[]);
                step(&mut session, 1.0, &what);
            });
        }
    });
}

fn session(rumoca: &Rumoca, name: &str, source: &str, inputs: &[(&str, f64)]) -> Session {
    start_model(rumoca, name, source, inputs)
}

fn set(session: &mut Session, inputs: &[(&str, f64)]) {
    let inputs: Vec<(String, f64)> = inputs.iter().map(|(n, v)| (n.to_string(), *v)).collect();
    session.set_inputs(&inputs).unwrap();
}

#[test]
fn a_free_link_falls_and_a_pinned_one_swings_without_gaining_energy() {
    let Some(rumoca) = rumoca() else { return };
    let source = r#"
model Test
  PF.Mechanical.Link free(y0 = 10);
  PF.Mechanical.Fixed ground(a_y = 3);
  PF.Mechanical.Pivot pin(d = 0);
  PF.Mechanical.Link swing(m = 10, J = 1, cm_x = 1, x0 = 0, y0 = 3, phi0 = 0);
equation
  connect(ground.a, pin.a);
  connect(pin.b, swing.a);
end Test;
"#;
    let mut s = session(&rumoca, "fall-swing", source, &[]);
    let energy = |s: &mut Session| {
        let (vx, vy, w, yc) = (
            get(s, "swing.vx"),
            get(s, "swing.vy"),
            get(s, "swing.w"),
            get(s, "swing.yc"),
        );
        0.5 * 10.0 * (vx * vx + vy * vy) + 0.5 * w * w + 10.0 * 9.81 * yc
    };
    let e0 = energy(&mut s);
    step(&mut s, 1.0, "falling");
    let y = get(&mut s, "free.y");
    assert!((y - (10.0 - 9.81 / 2.0)).abs() < 1e-4, "free fall: {y}");
    let mut lowest: f64 = 0.0;
    for _ in 0..50 {
        step(&mut s, 0.1, "swinging");
        lowest = lowest.min(get(&mut s, "swing.phi"));
        let e = energy(&mut s);
        assert!((e - e0).abs() < 1e-3 * e0.abs(), "energy {e0} -> {e}");
    }
    // Through straight down, -90 degrees: where Rumoca's own state choice
    // failed (see PF.Mechanical).
    assert!(lowest < -2.5, "it swings through the bottom: {lowest}");
}

#[test]
fn an_actuator_pushes_a_mass_onto_its_end_stop() {
    let Some(rumoca) = rumoca() else { return };
    let source = r#"
model Test
  PF.Mechanical.Anchor barrel;
  PF.Mechanical.LinearActuator ram(L_retracted = 0.5, stroke = 0.3, F_c = 0, d = 0);
  PF.Mechanical.Payload mass(m = 10, g = 0, x0 = 0.6);
  PF.Mechanical.LinearSensor zt(L0 = 0.5);
  input Real F(start = 0);
equation
  connect(barrel.frame, ram.a);
  connect(ram.b, mass.frame);
  connect(barrel.frame, zt.a);
  connect(mass.frame, zt.b);
  ram.F = F;
end Test;
"#;
    let mut s = session(&rumoca, "stop", source, &[("F", 0.0)]);
    set(&mut s, &[("F", 100.0)]);
    step(&mut s, 0.1, "pushing");
    // 100 N on 10 kg from rest: 10 m/s2, 50 mm in 0.1 s.
    let position = get(&mut s, "zt.position");
    assert!((position - 0.15).abs() < 1e-4, "accelerating: {position}");
    step(&mut s, 1.0, "held");
    let position = get(&mut s, "zt.position");
    let stroke = get(&mut s, "ram.s");
    assert!(
        (stroke - position).abs() < 1e-9,
        "the sensor reads the stroke"
    );
    assert!(
        position > 0.3 && position < 0.3 + 1e-5,
        "held at the stop by 100 N: {position}"
    );
    set(&mut s, &[("F", -100.0)]);
    step(&mut s, 2.0, "pulled");
    let position = get(&mut s, "zt.position");
    assert!(
        position < 0.0 && position > -1e-5,
        "and at the other: {position}"
    );
}
