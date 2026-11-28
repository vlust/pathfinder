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
    Case {
        class: "PF.Electrical.Load",
        modifiers: "",
        connectors: &[("p", Pin), ("n", Pin)],
        inputs: &[],
        alone: false,
    },
    Case {
        class: "PF.Electrical.CommandInput",
        modifiers: "",
        connectors: &[("p", Pin), ("n", Pin)],
        inputs: &[],
        alone: false,
    },
    Case {
        class: "PF.Electrical.CurrentOutputSensor",
        modifiers: "",
        connectors: &[("sup", Pin), ("zero", Pin), ("sig", Pin)],
        inputs: &[("pv", 0.5)],
        alone: false,
    },
    Case {
        class: "PF.Electrical.Parts.AnalogOutput",
        modifiers: "",
        connectors: &[("out", Pin), ("ret", Pin), ("ref", Pin)],
        inputs: &[("set", 5.0)],
        alone: false,
    },
    Case {
        class: "PF.Devices.EL4034",
        modifiers: "",
        connectors: &[
            ("out1", Pin),
            ("out2", Pin),
            ("out3", Pin),
            ("out4", Pin),
            ("gnd", Pin),
            ("sup", Pin),
            ("zero", Pin),
        ],
        inputs: &[
            ("out1_set", 5.0),
            ("out2_set", -5.0),
            ("out3_set", 0.0),
            ("out4_set", 10.0),
        ],
        alone: false,
    },
    Case {
        class: "PF.Drives.Vfd",
        modifiers: "",
        connectors: &[],
        inputs: &[("ref", 0.5), ("run", 1.0), ("fault", 0.0)],
        alone: true,
    },
    Case {
        class: "PF.Drives.VfdTerminals",
        modifiers: "",
        connectors: &[
            ("ai", Pin),
            ("agnd", Pin),
            ("di", Pin),
            ("dcom", Pin),
            ("ro_com", Pin),
            ("ro_no", Pin),
        ],
        inputs: &[("ready", 1.0)],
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

#[test]
fn a_drive_ramps_its_motor_up_and_the_motor_meets_its_rating_plate() {
    let Some(rumoca) = rumoca() else { return };
    let source = r#"
model Test
  PF.Drives.Vfd vfd(f_max = 50, t_acc = 1, t_dec = 1);
  PF.Mechanical.InductionMotor motor;
  PF.Mechanical.PumpShaft load;
  input Real ref(start = 0);
  input Real run(start = 0);
  input Real torque(start = 0);
equation
  vfd.ref = ref;
  vfd.run = run;
  vfd.fault = 0;
  motor.f = vfd.f;
  connect(motor.shaft, load.shaft);
  load.tau = torque;
end Test;
"#;
    let inputs = [("ref", 0.0), ("run", 0.0), ("torque", 0.0)];
    let mut s = session(&rumoca, "motor", source, &inputs);
    set(&mut s, &[("ref", 1.0), ("run", 1.0)]);
    step(&mut s, 0.5, "ramping");
    let f = get(&mut s, "vfd.f");
    assert!((f - 25.0).abs() < 0.5, "half way up the 1 s ramp: {f} Hz");
    step(&mut s, 1.5, "running");
    let n = get(&mut s, "motor.n");
    assert!(
        n > 1495.0 && n < 1500.01,
        "unloaded, nearly synchronous: {n} rpm"
    );
    // At its rated torque the motor turns at its rated speed and draws
    // about its rated current and its rated power over its efficiency.
    let rated = 7500.0 / (1460.0 * 2.0 * std::f64::consts::PI / 60.0);
    set(&mut s, &[("torque", rated)]);
    step(&mut s, 1.0, "loaded");
    let (n, i, p) = (
        get(&mut s, "motor.n"),
        get(&mut s, "motor.I"),
        get(&mut s, "motor.P_el"),
    );
    assert!((n - 1460.0).abs() < 1.0, "rated speed: {n}");
    assert!((i - 14.5).abs() < 0.05 * 14.5, "rated current: {i}");
    assert!(
        (p - 7500.0 / 0.9).abs() < 0.02 * 7500.0 / 0.9,
        "rated input: {p}"
    );
    // At half reference the drive runs at 25 Hz.
    set(&mut s, &[("ref", 0.5), ("torque", 0.0)]);
    step(&mut s, 2.0, "half");
    let n = get(&mut s, "motor.n");
    assert!((n - 750.0).abs() < 5.0, "half speed: {n}");
    set(&mut s, &[("run", 0.0)]);
    step(&mut s, 2.0, "stopping");
    let n = get(&mut s, "motor.n");
    assert!(n.abs() < 5.0, "stopped down the ramp: {n}");
}

#[test]
fn an_el4034_commands_a_valve_and_survives_a_short() {
    let Some(rumoca) = rumoca() else { return };
    let source = r#"
model Test
  PF.Devices.EL4034 ao;
  PF.Electrical.Supply24 psu;
  PF.Electrical.Wire lead(R = 2);
  PF.Electrical.Wire ret(R = 2);
  PF.Electrical.CommandInput valve(R_in = 10e3);
  PF.Electrical.Wire short(R = 0.01);
  PF.Electrical.Ground ground;
  input Real u1(start = 0);
  input Real u2(start = 0);
equation
  ao.out1_set = u1;
  ao.out2_set = u2;
  ao.out3_set = 0;
  ao.out4_set = 0;
  connect(psu.p, ao.sup);
  connect(psu.n, ao.zero);
  connect(psu.n, ground.p);
  connect(ao.out1, lead.a);
  connect(lead.b, valve.p);
  connect(valve.n, ret.a);
  connect(ret.b, ao.gnd);
  connect(ao.out2, short.a);
  connect(short.b, ao.gnd);
end Test;
"#;
    let mut s = session(&rumoca, "el4034", source, &[("u1", 0.0), ("u2", 0.0)]);
    set(&mut s, &[("u1", 5.0), ("u2", 10.0)]);
    step(&mut s, 0.1, "set");
    let command = get(&mut s, "valve.command");
    let actual = get(&mut s, "ao.out1_actual");
    // 5 V into 10 kOhm through 4 Ohm of leads: 2 mV lost.
    assert!(
        (command - 0.5).abs() < 1e-3,
        "5 V commands half open: {command}"
    );
    assert!((actual - 5.0).abs() < 1e-3, "and reads back 5 V: {actual}");
    let shorted = get(&mut s, "ao.out2_actual");
    let current = get(&mut s, "ao.ao2.i");
    assert!(
        shorted.abs() < 0.01 && (current - 0.005).abs() < 1e-4,
        "a shorted output limits its current: {shorted} V, {current} A"
    );
    let negative = {
        set(&mut s, &[("u1", -10.0)]);
        step(&mut s, 0.1, "negative");
        get(&mut s, "valve.command")
    };
    assert!(
        (negative + 1.0).abs() < 2e-3,
        "-10 V is full reverse: {negative}"
    );
}

#[test]
fn an_el3054_reads_a_three_wire_sensor_on_the_cabinet_supply() {
    let Some(rumoca) = rumoca() else { return };
    // The sensor's 0 V is the cabinet's, which the terminal's shunt
    // returns to through its 0 V power contact: the EL3054 needs no other
    // point for a 3-wire sensor.
    let source = r#"
model Test
  PF.Devices.EL3054 ai;
  PF.Electrical.Supply24 psu;
  PF.Electrical.CurrentOutputSensor zt(lo = 0, hi = 0.5);
  PF.Electrical.Wire sup(R = 1);
  PF.Electrical.Wire sig(R = 1);
  PF.Electrical.Wire zero(R = 1);
  PF.Electrical.Ground ground;
  input Real pv(start = 0);
equation
  zt.pv = pv;
  connect(psu.n, ground.p);
  connect(psu.n, ai.zero);
  connect(psu.p, sup.a);
  connect(sup.b, zt.sup);
  connect(zt.zero, zero.a);
  connect(zero.b, psu.n);
  connect(zt.sig, sig.a);
  connect(sig.b, ai.in1);
end Test;
"#;
    let mut s = session(&rumoca, "el3054-3wire", source, &[("pv", 0.0)]);
    set(&mut s, &[("pv", 0.25)]);
    step(&mut s, 0.1, "half");
    let current = get(&mut s, "ai.in1_actual");
    assert!(
        (current - 0.012).abs() < 1e-6,
        "half range, 12 mA: {current}"
    );
    set(&mut s, &[("pv", 0.0)]);
    step(&mut s, 0.1, "zero");
    let current = get(&mut s, "ai.in1_actual");
    assert!((current - 0.004).abs() < 1e-6, "live zero, 4 mA: {current}");
}

#[test]
fn a_drives_terminals_run_it_and_its_ready_relay_reports_a_fault() {
    let Some(rumoca) = rumoca() else { return };
    // The ready relay is a status contact: the drive closes it, the
    // cabinet reads it. The filter's clogging switch is the existing
    // Contact, closed by the filter's `clogged`.
    let source = r#"
model Test
  PF.Drives.Vfd vfd;
  PF.Drives.VfdTerminals terminals;
  PF.Electrical.Supply24 psu;
  PF.Electrical.Parts.AnalogOutput ao(v_lo = 0, v_hi = 10);
  PF.Electrical.Contact run_contact;
  PF.Electrical.Parts.DigitalInput ready_in;
  PF.Electrical.Parts.DigitalInput clog_in;
  PF.Electrical.Contact clog_switch;
  PF.Fluid.Supply p(p_set = 101325);
  PF.Fluid.Pump pump;
  PF.Fluid.Filter filter;
  PF.Fluid.Vent t;
  PF.Electrical.Ground ground;
  input Real ref(start = 0);
  input Real run(start = 0);
  input Real fault(start = 0);
  input Real fouling(start = 0);
equation
  ao.set = 10 * ref;
  run_contact.closed = run;
  vfd.fault = fault;
  vfd.ref = terminals.ref;
  vfd.run = terminals.run;
  terminals.ready = vfd.ready;
  connect(psu.n, ground.p);
  connect(ao.ref, psu.n);
  connect(ao.ret, psu.n);
  connect(ao.out, terminals.ai);
  connect(terminals.agnd, psu.n);
  connect(psu.p, run_contact.a);
  connect(run_contact.b, terminals.di);
  connect(terminals.dcom, psu.n);
  connect(psu.p, terminals.ro_com);
  connect(terminals.ro_no, ready_in.inp);
  connect(ready_in.ref, psu.n);
  filter.fouling = fouling;
  clog_switch.closed = filter.clogged;
  pump.w = 262;
  connect(p.port, pump.inlet);
  connect(pump.outlet, filter.a);
  connect(filter.b, t.port);
  connect(psu.p, clog_switch.a);
  connect(clog_switch.b, clog_in.inp);
  connect(clog_in.ref, psu.n);
end Test;
"#;
    let inputs = [("ref", 0.0), ("run", 0.0), ("fault", 0.0), ("fouling", 0.0)];
    let mut s = session(&rumoca, "vfd-terminals", source, &inputs);
    step(&mut s, 0.1, "idle");
    assert_eq!(get(&mut s, "ready_in.actual"), 1.0, "ready before it runs");
    set(&mut s, &[("ref", 0.8), ("run", 1.0)]);
    step(&mut s, 3.0, "running");
    let f = get(&mut s, "vfd.f");
    assert!((f - 40.0).abs() < 0.1, "8 V of 10 is 40 Hz: {f}");
    set(&mut s, &[("fault", 1.0)]);
    step(&mut s, 0.1, "fault");
    assert_eq!(
        get(&mut s, "ready_in.actual"),
        0.0,
        "a fault opens the relay"
    );
    // A pump puts its rated 40 l/min through the filter: a clean element
    // drops 0.3 bar, a blocked one passes nearly nothing, so the oil goes
    // over the bypass, past the switch.
    assert_eq!(get(&mut s, "clog_in.actual"), 0.0);
    set(&mut s, &[("fouling", 1.0)]);
    step(&mut s, 0.1, "fouled");
    assert_eq!(
        get(&mut s, "clog_in.actual"),
        1.0,
        "a fouled filter reports"
    );
}

/// Two behaviours of one part couple by variables of one name: an output
/// of one is an input of the other, which is all the compiler needs to
/// write `a.x = b.x`.
#[test]
fn coupled_behaviours_name_the_same_variables() {
    let library = classes();
    let couples = [
        (
            "PF.Mechanical.LinearActuator",
            "PF.Fluid.Cylinder",
            &["s", "v"][..],
        ),
        (
            "PF.Fluid.Cylinder",
            "PF.Mechanical.LinearActuator",
            &["F"][..],
        ),
        ("PF.Mechanical.PumpShaft", "PF.Fluid.Pump", &["w"][..]),
        ("PF.Fluid.Pump", "PF.Mechanical.PumpShaft", &["tau"][..]),
        ("PF.Drives.Vfd", "PF.Mechanical.InductionMotor", &["f"][..]),
        (
            "PF.Drives.VfdTerminals",
            "PF.Drives.Vfd",
            &["ref", "run"][..],
        ),
        ("PF.Drives.Vfd", "PF.Drives.VfdTerminals", &["ready"][..]),
        (
            "PF.Electrical.CommandInput",
            "PF.Fluid.ProportionalValve43",
            &["command"][..],
        ),
    ];
    for (from, to, variables) in couples {
        for variable in variables {
            assert!(
                library[from].outputs.contains(*variable),
                "{from} outputs {variable}"
            );
            assert!(
                library[to].inputs.contains(*variable),
                "{to} takes {variable}"
            );
        }
    }
    let cylinder = &library["PF.Fluid.Cylinder"];
    let states: Vec<&str> = cylinder.states.iter().map(String::as_str).collect();
    assert_eq!(states, ["pA", "pB"], "a cylinder integrates its chambers");
    assert_eq!(cylinder.units["bore"], "m");
    let motor = &library["PF.Mechanical.InductionMotor"];
    assert_eq!(motor.units["n"], "rpm");
    assert_eq!(motor.units["f"], "Hz");
}
