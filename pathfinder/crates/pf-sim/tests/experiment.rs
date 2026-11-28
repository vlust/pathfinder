//! The experiment evaluator: every kind of step, units, functions and
//! loops, and every refusal at the file and line that wrote it. None of
//! this runs a simulation: the plant is built and compiled, never stepped.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use pf_build::Built;
use pf_ops::{Condition, OnFail, OnTimeout, Step};
use pf_sim::experiment::{evaluate, evaluate_source, ExperimentError, Overrides, Prepared};
use pf_sim::Electrical;

fn sim_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/methalox/sim")
}

/// The methalox plant, built once for every test.
fn built() -> Built {
    static BUILT: OnceLock<Built> = OnceLock::new();
    BUILT
        .get_or_init(|| {
            pf_build::load(&sim_dir().join("../plant.star"), BTreeMap::new(), &[]).unwrap()
        })
        .clone()
}

/// An experiment beside the methalox plant, named `t.star`: its first line
/// is line 1.
fn source(text: &str) -> Result<pf_sim::experiment::Experiment, ExperimentError> {
    evaluate_source(&sim_dir().join("t.star"), text)
}

fn prepare(text: &str) -> Result<Prepared, ExperimentError> {
    source(text)?.prepare_with(built(), &Overrides::default())
}

/// A sequence of `body`, indented into a function, on the default plant.
fn steps(body: &str) -> Result<Prepared, ExperimentError> {
    let body: String = body.lines().map(|l| format!("    {l}\n")).collect();
    prepare(&format!(
        "def run():\n{body}\nexperiment(plant = \"../plant.star\", sequence = run)\n"
    ))
}

/// The line `at` names, after the file's name.
fn line(e: &ExperimentError) -> usize {
    let at = e.at.split(" (from ").next().unwrap();
    assert!(at.contains("t.star:"), "{e}");
    at.rsplit(':').next().unwrap().parse().unwrap()
}

/// The error `body` makes, at the line of the body it is on (from 1).
fn refused(body: &str) -> (usize, String) {
    let e = steps(body).expect_err("refused");
    (line(&e) - 1, e.message)
}

#[test]
fn every_example_reads_and_resolves() {
    for name in ["lox-fill", "both-tanks", "wired"] {
        let e = evaluate(&sim_dir().join(format!("{name}.star"))).unwrap();
        let p = e.prepare_with(built(), &Overrides::default()).unwrap();
        let seq = p.sequence.as_ref().unwrap();
        assert!(!seq.steps.is_empty() && !seq.finally.is_empty(), "{name}");
        assert_eq!(p.record.steps.len(), seq.steps.len());
        // Its player shows the step it is on, on the bus.
        assert!(p
            .layout(1.0)
            .slots
            .iter()
            .any(|s| s.name == pf_ops::STEP_SLOT));
    }
}

#[test]
fn the_plant_to_operate_by_hand_has_no_sequence() {
    let e = evaluate(&sim_dir().join("operate.star")).unwrap();
    let p = e.prepare_with(built(), &Overrides::default()).unwrap();
    assert!(p.sequence.is_none());
    assert!(!p
        .layout(1.0)
        .slots
        .iter()
        .any(|s| s.name == pf_ops::STEP_SLOT));
}

#[test]
fn a_screen_is_told_what_each_reading_is_of() {
    let e = evaluate(&sim_dir().join("operate.star")).unwrap();
    let p = e.prepare_with(built(), &Overrides::default()).unwrap();
    let slots = &p.compiled.view.slots;
    // A transmitter reads gauge over its calibrated range, in its own unit;
    // the model's pressures are absolute.
    let pt = &slots["sig/PT-101.actual"];
    assert_eq!(
        (pt.quantity.as_str(), pt.reference.as_deref()),
        ("pressure", Some("gauge"))
    );
    assert_eq!(pt.range, Some([0.0, 16.0]));
    let tank = &slots["model/plant/VEHICLE/TK-101.p"];
    assert_eq!(tank.reference.as_deref(), Some("absolute"));
    assert_eq!(slots["model/plant/VEHICLE/TK-101.level"].quantity, "level");
    assert_eq!(slots["model/plant/VEHICLE/FV-101.pos"].quantity, "position");
    assert_eq!(
        slots["model/plant/VEHICLE/FV-101:a.m"].quantity,
        "mass flow"
    );
    assert_eq!(slots["sig/FV-101.set"].quantity, "state");
}

#[test]
fn each_kind_of_step_is_written_as_the_player_takes_it() {
    let p = steps(
        r#"mark("go")
set("FV-101", True)
set(world("S1").closed, True)
wait(ms(500))
until(above("PT-101", bar(2)), timeout = s(30), optional = True)
expect(below(truth("TK-101").level, 0.9), "not overfull", fatal = False)
expect(equal("FV-101", True))
hold(within("TT-101", K(80), K(300)), s(2))"#,
    )
    .unwrap();
    let seq = p.sequence.unwrap();
    assert_eq!(
        seq.steps,
        vec![
            Step::Mark { text: "go".into() },
            Step::Set {
                slot: "sig/FV-101.set".into(),
                value: 1.0
            },
            Step::Set {
                slot: "world/plant/STATION/CAB-1/S1.closed".into(),
                value: 1.0
            },
            Step::Wait { seconds: 0.5 },
            Step::Until {
                condition: Condition::Above {
                    slot: "sig/PT-101.actual".into(),
                    level: 2.0
                },
                timeout: 30.0,
                on_timeout: OnTimeout::Continue
            },
            Step::Expect {
                name: "not overfull".into(),
                condition: Condition::Below {
                    slot: "model/plant/VEHICLE/TK-101.level".into(),
                    level: 0.9
                },
                on_fail: OnFail::Continue
            },
            // Without a name, an expectation is named by what it says.
            Step::Expect {
                name: "FV-101 = True".into(),
                condition: Condition::Equal {
                    slot: "sig/FV-101.actual".into(),
                    value: 1.0,
                    tolerance: 0.0
                },
                on_fail: OnFail::Stop
            },
            Step::Hold {
                name: "TT-101 within 80 K .. 300 K".into(),
                condition: Condition::Within {
                    slot: "sig/TT-101.actual".into(),
                    low: 80.0,
                    high: 300.0
                },
                seconds: 2.0,
                on_fail: OnFail::Stop
            },
        ]
    );
    // Each step knows its line: the function body starts on line 2.
    assert!(
        p.record.steps[0].ends_with("t.star:2"),
        "{:?}",
        p.record.steps
    );
    assert!(p.record.steps[7].ends_with("t.star:9"));
}

#[test]
fn values_are_converted_to_the_unit_of_the_slot_they_meet() {
    let seq = steps(
        r#"expect(above(truth("TK-101").p, bar(3)))
expect(below("PT-101", Pa(50000)))
expect(within(signal("TT-101") - truth("TT-101").T, K(0.2), K(3)))
expect(above("PT-101", bar(1)) & ~below("PT-201", bar(0.5)) | equal("FV-101", False))"#,
    )
    .unwrap()
    .sequence
    .unwrap();
    let conditions: Vec<&Condition> = seq
        .steps
        .iter()
        .map(|s| match s {
            Step::Expect { condition, .. } => condition,
            _ => unreachable!(),
        })
        .collect();
    // The model's pressures are pascal, the transmitters' bar.
    assert_eq!(
        conditions[0],
        &Condition::Above {
            slot: "model/plant/VEHICLE/TK-101.p".into(),
            level: 3e5
        }
    );
    assert_eq!(
        conditions[1],
        &Condition::Below {
            slot: "sig/PT-101.actual".into(),
            level: 0.5
        }
    );
    assert_eq!(
        conditions[2],
        &Condition::Difference {
            slot: "sig/TT-101.actual".into(),
            minus: "model/plant/VEHICLE/TT-101.T".into(),
            low: Some(0.2),
            high: Some(3.0)
        }
    );
    assert!(matches!(conditions[3], Condition::Any(any)
        if matches!(&any[0], Condition::All(all) if matches!(all[1], Condition::Not(_)))));
}

#[test]
fn a_function_called_twice_and_a_loop_write_their_steps_in_order() {
    let p = prepare(
        r#"def open_side(fill, vent):
    set(vent, True)
    set(fill, True)

def run():
    for fill, vent in [("FV-101", "VV-102"), ("FV-201", "VV-202")]:
        open_side(fill, vent)
    for i in range(3):
        wait(s(i + 1))

experiment(plant = "../plant.star", sequence = run)
"#,
    )
    .unwrap();
    let seq = p.sequence.unwrap();
    let sets: Vec<&str> = seq
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::Set { slot, .. } => Some(slot.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        sets,
        [
            "sig/VV-102.set",
            "sig/FV-101.set",
            "sig/VV-202.set",
            "sig/FV-201.set"
        ]
    );
    let waits: Vec<f64> = seq
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::Wait { seconds } => Some(*seconds),
            _ => None,
        })
        .collect();
    assert_eq!(waits, [1.0, 2.0, 3.0]);
    // A step in the helper says where in the helper, and the call it came
    // from.
    assert!(
        p.record.steps[0].ends_with("t.star:2 (from")
            || p.record.steps[0].contains("t.star:2 (from "),
        "{:?}",
        p.record.steps[0]
    );
    assert!(
        p.record.steps[0].ends_with("t.star:7)"),
        "{}",
        p.record.steps[0]
    );
}

#[test]
fn the_settings_become_the_compile_options() {
    let p = prepare(
        r#"experiment(
    plant = "../plant.star",
    electrical = IDEAL,
    start = {truth("TK-201").m_liq: kg(3)},
    params = {truth("TK-101").V: m3(0.07)},
    dt = ms(10),
    pace = 2,
    record = ["PT-101", truth("TK-101").level],
)"#,
    )
    .unwrap();
    assert_eq!(p.options.electrical, Electrical::Ideal);
    assert_eq!(p.options.dt, 0.01);
    assert_eq!(p.options.start["plant/VEHICLE/TK-201"]["m_liq"], 3.0);
    assert_eq!(p.options.params["plant/VEHICLE/TK-101"]["V"], 0.07);
    assert_eq!(p.record.pace, 2.0);
    assert_eq!(
        p.record.record,
        ["sim/", "sig/PT-101.", "model/plant/VEHICLE/TK-101.level"]
    );
    assert!(p.sequence.is_none(), "no sequence, no sequence.json");
    assert!(
        p.compiled.model.contains("m_liq(start = 3"),
        "the start value reaches Plant.mo"
    );
    // An override wins over what the experiment says.
    let e = source("experiment(plant = \"../plant.star\", electrical = IDEAL)").unwrap();
    let p = e
        .prepare_with(
            built(),
            &Overrides {
                electrical: Some(Electrical::Off),
                pace: Some(0.0),
            },
        )
        .unwrap();
    assert_eq!(p.options.electrical, Electrical::Off);
    assert_eq!(p.record.pace, 0.0);
}

#[test]
fn every_name_that_does_not_fit_the_plant_is_refused_at_its_line() {
    let cases = [
        ("wait(s(1))\nset(\"FV-110\", True)", 2, "the plant has no signal FV-110; its signals are"),
        ("set(\"PT-101\", True)", 1, "PT-101 is a reading: it has no set to command"),
        ("expect(above(truth(\"TK-101\").levle, 0.5))", 1, "TK-101 has no simulated variable levle: it has"),
        ("expect(above(\"TK-101\", 0.5))", 1, "TK-101 has no signal: nothing on the plant reads it; what the model computes for it is truth(\"TK-101\")."),
        ("set(truth(\"FV-101\").pos, 1)", 1, "is what the model computes and cannot be set"),
        ("set(world(\"TK-101\").open, True)", 1, "nothing is done to TK-101 by hand"),
        ("expect(above(truth(\"XV-9\").p, bar(1)))", 1, "the plant has no instance XV-9"),
        ("expect(above(\"PT-101\", K(3)))", 1, "PT-101 is a pressure in bar; 3 K is a temperature"),
        ("expect(above(\"PT-101\", 3))", 1, "PT-101 is a pressure in bar: write the value with its unit, bar(3)"),
        ("expect(above(truth(\"TK-101\").level, bar(1)))", 1, "has no unit: write the number alone"),
        ("set(\"FV-101\", 2)", 1, "FV-101 is on or off: write True or False"),
        ("set(\"FV-101\", bar(2))", 1, "FV-101 has no unit"),
        ("expect(within(signal(\"PT-101\") - truth(\"TK-101\").p, bar(0), bar(1)))", 1, "a difference is of two values in one unit"),
    ];
    for (body, at, message) in cases {
        let (line, said) = refused(body);
        assert_eq!(line, at, "{body}: {said}");
        assert!(said.contains(message), "{body}: {said}");
    }
}

#[test]
fn a_start_value_or_parameter_that_does_not_fit_is_refused() {
    let at = |text: &str| {
        let e = prepare(text).expect_err("refused");
        (line(&e), e.message)
    };
    let (l, m) =
        at("\n\nexperiment(plant = \"../plant.star\", start = {truth(\"TK-101\").m_liqud: kg(1)})");
    assert_eq!(l, 3);
    assert!(
        m.contains("start TK-101.m_liqud: TK-101 has no variable m_liqud: it has"),
        "{m}"
    );
    let (_, m) =
        at("experiment(plant = \"../plant.star\", start = {truth(\"TK-101\").m_liq: bar(1)})");
    assert!(
        m.contains("TK-101.m_liq is a mass in kg; 1 bar is a pressure"),
        "{m}"
    );
    let (_, m) = at("experiment(plant = \"../plant.star\", start = {truth(\"TK-101\").m_liq: 1})");
    assert!(m.contains("write the value with its unit, kg(1)"), "{m}");
    let (_, m) =
        at("experiment(plant = \"../plant.star\", params = {truth(\"TK-101\").m_liq: kg(1)})");
    assert!(m.contains("TK-101 has no parameter m_liq"), "{m}");
    let (_, m) = at("experiment(plant = \"../plant.star\", start = {truth(\"H1\").on: 1})");
    assert!(m.contains("H1 is not simulated in the fluid model"), "{m}");
    // The tank computes its level from the liquid it holds.
    let (_, m) =
        at("experiment(plant = \"../plant.star\", start = {truth(\"TK-101\").level: 0.3})");
    assert!(
        m.contains("TK-101 computes level from what it integrates, so a start value would not hold; start one of m_gas, m_liq"),
        "{m}"
    );
    let (_, m) =
        at("experiment(plant = \"../plant.star\", start = {\"TK-101\": {\"m_liq\": kg(1)}})");
    assert!(
        m.contains("a key is what the model has, such as truth(\"TK-101\").m_liq"),
        "{m}"
    );
}

#[test]
fn what_an_experiment_cannot_say_is_refused_while_it_is_read() {
    let at = |text: &str| {
        let e = source(text).expect_err("refused");
        (line(&e), e.message)
    };
    let seq = |body: &str| {
        format!("def run():\n    {body}\n\nexperiment(plant = \"p.star\", sequence = run)\n")
    };
    let (l, m) = at(&seq("wait(20)"));
    assert_eq!(l, 2);
    assert!(
        m.contains("the wait is a time with its unit, such as s(20)"),
        "{m}"
    );
    let (l, m) = at(&seq("until(above(\"PT-101\", bar(1)), timeout = bar(2))"));
    assert_eq!(l, 2);
    assert!(
        m.contains("the timeout is a time, such as s(20); bar(2) is not"),
        "{m}"
    );
    let (l, m) = at(&seq("expect(\"PT-101\")"));
    assert_eq!(l, 2);
    assert!(
        m.contains("a condition is made by above, below, within or equal"),
        "{m}"
    );
    let (l, m) = at(&seq("set(truth(\"TK-101\"), 1)"));
    assert_eq!(l, 2);
    assert!(m.contains("is an instance, not one of its values"), "{m}");
    let (l, m) = at("\nset(\"FV-101\", True)\n");
    assert_eq!(l, 2);
    assert!(m.contains("set is a step of a sequence"), "{m}");
    let (l, m) = at("experiment(plant = \"p.star\", electrical = \"off\")");
    assert_eq!(l, 1);
    assert!(
        m.contains("electrical is OFF, IDEAL or RESISTIVE, the constants"),
        "{m}"
    );
    let (l, m) = at("experiment(plant = \"p.star\", electrcal = OFF)");
    assert_eq!(l, 1);
    assert!(m.contains("electrcal"), "{m}");
    let (l, m) = at("experiment(plant = \"p.star\")\nexperiment(plant = \"p.star\")");
    assert_eq!(l, 2);
    assert!(m.contains("experiment was already called at"), "{m}");
    let e = source("x = 1").expect_err("refused");
    assert!(e.message.contains("an experiment calls experiment("), "{e}");
    let (l, _) = at("def run(:\n    pass\n");
    assert_eq!(l, 1, "a syntax error is at its line");
}

/// A control file of `text` in a directory of its own, and an experiment
/// naming it with `body` as its sequence.
fn with_control(text: &str, body: &str) -> Result<Prepared, ExperimentError> {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("pf-sim-control-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("control.star");
    std::fs::write(&path, text).unwrap();
    let body: String = body.lines().map(|l| format!("    {l}\n")).collect();
    let r = prepare(&format!(
        "def run():\n{body}    pass\n\nexperiment(plant = \"../plant.star\", control = {:?}, record = SIGNALS, sequence = run)\n",
        path.display().to_string()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    r
}

const VENT: &str = r#""""The LOX vent loop."""
loop(
    "vent",
    measure = "PT-101",
    drive = "VV-102",
    kp = -percent(10) / bar(0.1),
    ti = s(5),
    rate = bar(0.05) / s(1),
    pulse = s(1),
    safe = True,
    setpoint = bar(1),
)
"#;

#[test]
fn a_control_file_becomes_the_loop_table_and_the_loops_slots() {
    let p = with_control(
        VENT,
        "set(loop(\"vent\").setpoint, bar(0.5))\nset(loop(\"vent\").enable, True)\nexpect(equal(loop(\"vent\").state, \"limited\"))\nexpect(below(loop(\"vent\").error, bar(0.1)))",
    )
    .unwrap();
    let c = p.control.as_ref().unwrap();
    let l = &c.loops[0];
    assert_eq!(l.measure, "sig/PT-101.actual");
    assert_eq!(l.drive, "sig/VV-102.set");
    assert_eq!(l.unit, "bar");
    // 10 % per 0.1 bar is a duty of 1 per bar, against the action.
    assert!((l.pid.kp + 1.0).abs() < 1e-12, "{}", l.pid.kp);
    assert_eq!(l.pid.ti, Some(5.0));
    assert!((l.rate.unwrap() - 0.05).abs() < 1e-12);
    assert_eq!((l.low, l.high, l.safe, l.pulse), (0.0, 1.0, 1.0, Some(1.0)));
    // The transmitter is a 4-20 mA loop: guarded as NAMUR NE 43 has it.
    let band = l.valid.as_ref().unwrap();
    assert!(band.slot.starts_with("ch/") && band.slot.ends_with(".actual"));
    assert_eq!((band.low, band.high), (3.6e-3, 21e-3));
    assert!(
        p.record.loops[0].ends_with("control.star:2"),
        "{:?}",
        p.record.loops
    );
    // The loop's slots lie between the simulation's and the signals.
    let layout = p.layout(1.0);
    let names: Vec<&str> = layout.slots.iter().map(|s| s.name.as_str()).collect();
    let at = names
        .iter()
        .position(|n| *n == "ctl/vent.setpoint")
        .unwrap();
    assert!(
        names[at - 1].starts_with("sim/") && names[at + 7].starts_with("sig/"),
        "{names:?}"
    );
    assert!(
        p.record.record.contains(&"ctl/".to_owned()),
        "SIGNALS records the loops"
    );
    let steps = &p.sequence.as_ref().unwrap().steps;
    assert_eq!(
        steps[0],
        Step::Set {
            slot: "ctl/vent.setpoint".into(),
            value: 0.5
        }
    );
    assert_eq!(
        steps[2],
        Step::Expect {
            name: "loop vent's state = \"limited\"".into(),
            condition: Condition::Equal {
                slot: "ctl/vent.state".into(),
                value: 2.0,
                tolerance: 0.0
            },
            on_fail: OnFail::Stop,
        }
    );
}

#[test]
fn a_loop_that_does_not_fit_its_plant_is_refused_at_its_line() {
    let base = |over: &str| {
        let mut args = vec![
            ("measure", "\"PT-101\""),
            ("drive", "\"VV-102\""),
            ("kp", "-percent(10) / bar(0.1)"),
            ("pulse", "s(1)"),
            ("safe", "True"),
            ("setpoint", "bar(1)"),
        ];
        let (k, v) = over.split_once(" = ").unwrap();
        match args.iter_mut().find(|(a, _)| *a == k) {
            Some(a) => a.1 = v,
            None => args.push((k, v)),
        }
        let args: String = args
            .iter()
            .map(|(k, v)| format!("    {k} = {v},\n"))
            .collect();
        format!("# a loop\n\nloop(\n    \"vent\",\n{args})\n")
    };
    let cases = [
        (
            "measure = \"PT-109\"",
            "loop vent: measure: the plant has no signal PT-109",
        ),
        (
            "measure = \"VV-102\"",
            "loop vent: measure: VV-102 is on or off, not a measurement",
        ),
        (
            "drive = \"PT-101\"",
            "loop vent: drive: PT-101 is a reading: it has no set to command",
        ),
        (
            "kp = V(1) / bar(1)",
            "kp's numerator, the drive, is a fraction in %; V is a voltage",
        ),
        (
            "kp = percent(1) / K(1)",
            "kp's denominator, the measurement, is a pressure in bar; K is a temperature",
        ),
        (
            "pulse = None",
            "VV-102 is on or off: give the cycle to pulse it over",
        ),
        ("safe = percent(0)", "its safe state is True or False"),
        (
            "setpoint = K(90)",
            "setpoint is a pressure in bar; K is a temperature",
        ),
        ("rate = bar(1) / K(1)", "rate is the measurement per time"),
        (
            "valid = (V(1), V(5))",
            "valid's low is a current in A; V is a voltage",
        ),
        ("deadband = percent(2)", "a pulse drive has no deadband"),
    ];
    for (over, message) in cases {
        let e = with_control(&base(over), "").expect_err(over);
        assert!(e.at.ends_with("control.star:3"), "{over}: {e}");
        assert!(e.message.contains(message), "{over}: {}", e.message);
    }
    let e = with_control(
        &format!(
            "{}{}",
            base("ti = s(1)"),
            base("ti = s(2)").replace("\"vent\"", "\"vent2\"")
        ),
        "",
    )
    .expect_err("two loops on one drive");
    assert!(
        e.message
            .contains("loop vent drives sig/VV-102.set already"),
        "{e}"
    );
    // A controller knows only its signals: the model's truth is not there.
    let e = with_control(&base("measure = truth(\"TK-101\").p"), "").expect_err("truth");
    assert!(e.message.contains("Variable `truth` not found"), "{e}");
    let e = with_control("x = 1\n", "").expect_err("no loops");
    assert!(e.message.contains("this one has none"), "{e}");
}

#[test]
fn an_experiment_names_a_loop_by_value_and_its_slots_by_attribute() {
    let cases = [
        (
            "set(loop(\"pump\").setpoint, bar(1))",
            "there is no loop pump; the control file has vent",
        ),
        (
            "set(loop(\"vent\").output, 1)",
            "loop vent's output is what the loop computes",
        ),
        (
            "expect(above(loop(\"vent\").speed, 1))",
            "loop vent has no speed: it has setpoint, enable",
        ),
        (
            "set(loop(\"vent\"), bar(1))",
            "loop(\"vent\") is a loop, not one of its values",
        ),
        (
            "set(loop(\"vent\").setpoint, K(1))",
            "is a pressure in bar; 1 K is a temperature",
        ),
        (
            "expect(equal(loop(\"vent\").state, \"tripped\"))",
            "is one of off, on, limited",
        ),
        (
            "expect(equal(\"PT-101\", \"on\"))",
            "PT-101 is a value in bar, not a label",
        ),
    ];
    for (body, message) in cases {
        let e = with_control(VENT, body).expect_err(body);
        assert!(e.message.contains(message), "{body}: {e}");
    }
    let (line, said) = refused("set(loop(\"vent\").enable, True)");
    assert_eq!(line, 1);
    assert!(
        said.contains("the experiment names no control file"),
        "{said}"
    );
}
