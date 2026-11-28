//! A whole hydraulic arm compiled from a design sheet, `tests/hydraulic/`:
//! the mechanism, the power unit, the drive and the I/O, wired with plain
//! conductors, at every depth. Stage 1's hand-written plant (`arm.rs`) is
//! the same arm; the compile's output is held against it where the two
//! state the same thing.

mod common;

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use common::{rumoca, scratch, Plant};
use pf_sim::{compile, Compiled, Electrical, Options};

fn sheet() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hydraulic/plant.star")
}

fn built(config: &[(&str, bool)]) -> pf_build::Built {
    let config: BTreeMap<String, serde_json::Value> = config
        .iter()
        .map(|(k, v)| (k.to_string(), serde_json::Value::Bool(*v)))
        .collect();
    pf_build::load(&sheet(), config, &[]).unwrap_or_else(|e| panic!("{e}"))
}

fn compiled_with(
    electrical: Electrical,
    config: &[(&str, bool)],
    start: &[(&str, &str, f64)],
) -> Compiled {
    let mut options = Options {
        electrical,
        ..Options::default()
    };
    for (key, variable, value) in start {
        options
            .start
            .entry(key.to_string())
            .or_default()
            .insert(variable.to_string(), *value);
    }
    compile(&built(config), &options).unwrap_or_else(|e| panic!("{e}"))
}

fn compiled(electrical: Electrical) -> Compiled {
    compiled_with(electrical, &[], &[])
}

const BOOM: f64 = 30.0 * PI / 180.0;
const STICK: f64 = -90.0 * PI / 180.0;

fn finding<'a>(compiled: &'a Compiled, check: &str) -> Vec<&'a pf_aspects::Finding> {
    (compiled.report.findings.iter())
        .filter(|f| f.check == check)
        .collect()
}

fn modifier(model: &str, instance: &str, name: &str) -> f64 {
    let line = model
        .lines()
        .find(|l| l.contains(&format!(" {instance}(")))
        .unwrap_or_else(|| panic!("no {instance} in the plant"));
    let after = line
        .split(&format!("{name} = "))
        .nth(1)
        .unwrap_or_else(|| panic!("{instance} has no {name}: {line}"));
    after
        .split([',', ')'])
        .next()
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

#[test]
fn the_sheet_compiles_at_every_depth() {
    for depth in [Electrical::Off, Electrical::Ideal, Electrical::Resistive] {
        let compiled = compiled(depth);
        eprint!("{}", compiled.summary());
        assert!(finding(&compiled, "sim.anchored").is_empty());
        assert!(finding(&compiled, "sim.phase-missing").is_empty());
        assert!(finding(&compiled, "sim.line-no-level").is_empty());
        assert!(finding(&compiled, "sim.line-overdetermined").is_empty());
        assert!(compiled.model.contains("  M_1_mech.f = U1_fn.f;"));
    }
}

#[test]
fn every_body_starts_where_its_pivots_put_it() {
    let model = compiled(Electrical::Off).model;
    // The boom's origin is J1, turned 30 degrees; the stick's is J2, turned
    // 90 degrees down from the boom, as `arm.rs` starts them.
    assert!((modifier(&model, "BOOM_mech", "x0") - 0.0).abs() < 1e-9);
    assert!((modifier(&model, "BOOM_mech", "y0") - 1.2).abs() < 1e-9);
    assert!((modifier(&model, "BOOM_mech", "phi0") - BOOM).abs() < 1e-9);
    let j2 = (2.0 * BOOM.cos(), 1.2 + 2.0 * BOOM.sin());
    assert!((modifier(&model, "STICK_mech", "x0") - j2.0).abs() < 1e-9);
    assert!((modifier(&model, "STICK_mech", "y0") - j2.1).abs() < 1e-9);
    assert!((modifier(&model, "STICK_mech", "phi0") - (BOOM + STICK)).abs() < 1e-9);
}

/// What the plant reads at its start, at OFF: the start pose held, the pump
/// still, the sensors reading the geometry.
#[test]
fn the_arm_holds_its_start_pose() {
    let Some(rumoca) = rumoca() else { return };
    let compiled = compiled(Electrical::Off);
    let mut plant = Plant::start(&rumoca, compiled, &scratch("hydraulic-hold"));
    let angle = plant.get("model/plant/ZT-3.angle");
    assert!((angle - BOOM).abs() < 1e-6, "J1 reads {angle}");
    plant.run(2.0);
    let angle = plant.get("model/plant/ZT-3.angle");
    assert!(
        (angle - BOOM).abs() < 0.2_f64.to_radians(),
        "the boom holds: {} deg",
        angle.to_degrees()
    );
    eprintln!("hold: {:.3} ms per step", plant.ms_per_step());
}

/// The boom angle at which the boom cylinder is `l1` eye to eye: the
/// triangle J1, the pedestal's clevis, the boom's rod eye (as `arm.rs`).
fn boom_angle(l1: f64) -> f64 {
    let (j1, barrel, rod): ((f64, f64), (f64, f64), (f64, f64)) =
        ((0.0, 1.2), (0.35, 0.4), (0.8, -0.2));
    let base = (barrel.0 - j1.0, barrel.1 - j1.1);
    let a = (base.0 * base.0 + base.1 * base.1).sqrt();
    let r = (rod.0 * rod.0 + rod.1 * rod.1).sqrt();
    let inside = ((a * a + r * r - l1 * l1) / (2.0 * a * r)).acos();
    base.1.atan2(base.0) + inside - rod.1.atan2(rod.0)
}

/// One run of the arm at a depth: hold, start the pump, move the boom,
/// clog the filter. Returns the milliseconds a 20 ms step took, and every
/// signal at every step.
fn operate(depth: Electrical, name: &str) -> (f64, Vec<Vec<f64>>) {
    let rumoca = rumoca().expect("checked by the caller");
    let compiled = compiled(depth);
    let mut plant = Plant::start(&rumoca, compiled, &scratch(name));
    let signals: Vec<String> = (plant.bus.keys())
        .filter(|k| k.starts_with("sig/"))
        .cloned()
        .collect();
    let mut frames = vec![];
    let run = |plant: &mut Plant, seconds: f64, frames: &mut Vec<Vec<f64>>| {
        for _ in 0..(seconds / 0.02).round() as usize {
            plant.step();
            frames.push(signals.iter().map(|s| plant.get(s)).collect());
        }
    };
    let what = format!("{depth:?}");
    // At rest: the arm holds, and every sensor reads the start pose.
    run(&mut plant, 1.0, &mut frames);
    let zt3 = plant.get("sig/ZT-3.actual");
    assert!((zt3 - 30.0).abs() < 0.3, "{what}: ZT-3 reads {zt3} deg");
    let s1 = plant.get("model/plant/C-1.s");
    let zt1 = plant.get("sig/ZT-1.actual");
    assert!(
        (zt1 - s1 * 1e3).abs() < 0.5,
        "{what}: ZT-1 reads {zt1} mm of {s1} m"
    );
    assert_eq!(
        plant.get("sig/U1.ready.actual"),
        1.0,
        "{what}: the drive is ready"
    );
    assert_eq!(
        plant.get("sig/F-1.actual"),
        0.0,
        "{what}: the filter is clean"
    );
    // The drive run at full reference spins the pump and builds pressure
    // to the relief's setting.
    plant.set("sig/U1.run.set", 1.0);
    plant.set("sig/U1.reference.set", 1.0);
    run(&mut plant, 4.0, &mut frames);
    let n = plant.get("model/plant/M-1.n");
    assert!(n > 1400.0 && n < 1500.0, "{what}: the motor turns {n} rpm");
    let pt1 = plant.get("sig/PT-1.actual");
    assert!(pt1 > 155.0 && pt1 < 180.0, "{what}: PT-1 reads {pt1} bar");
    // Half a spool command extends the boom cylinder; its position signal
    // and the angle sensor follow the geometry.
    plant.set("sig/YV-1.set", 0.5);
    run(&mut plant, 1.5, &mut frames);
    let s2 = plant.get("model/plant/C-1.s");
    assert!(s2 - s1 > 0.02, "{what}: C-1 extends from {s1} to {s2} m");
    let zt1 = plant.get("sig/ZT-1.actual");
    assert!(
        (zt1 - s2 * 1e3).abs() < 0.5,
        "{what}: ZT-1 reads {zt1} mm of {s2} m"
    );
    let zt3 = plant.get("sig/ZT-3.actual");
    let geometry = boom_angle(s2 + 0.95).to_degrees();
    assert!(
        (zt3 - geometry).abs() < 0.2,
        "{what}: ZT-3 reads {zt3} deg, the triangle says {geometry}"
    );
    plant.set("sig/YV-1.set", 0.0);
    // A clogged element: the indicator switches and the input reads it.
    plant.set("world/plant/F-1.fouling", 1.0);
    run(&mut plant, 1.0, &mut frames);
    assert_eq!(
        plant.get("sig/F-1.actual"),
        1.0,
        "{what}: the clogging switch reads"
    );
    (plant.ms_per_step(), frames)
}

#[test]
fn the_arm_operates_at_every_depth() {
    if rumoca().is_none() {
        return;
    }
    for (depth, name) in [
        (Electrical::Off, "hydraulic-off"),
        (Electrical::Ideal, "hydraulic-ideal"),
        (Electrical::Resistive, "hydraulic-resistive"),
    ] {
        let (ms, _) = operate(depth, name);
        eprintln!("{depth:?}: {ms:.3} ms per 20 ms step");
    }
}

#[test]
fn two_runs_record_identical_frames() {
    if rumoca().is_none() {
        return;
    }
    let (_, first) = operate(Electrical::Off, "hydraulic-same-1");
    let (_, second) = operate(Electrical::Off, "hydraulic-same-2");
    assert!(
        first == second,
        "the same commands give the same signals, bit for bit"
    );
}

#[test]
fn a_missing_phase_is_reported_and_the_motor_does_not_turn() {
    let compiled = compiled_with(Electrical::Off, &[("open_phase", true)], &[]);
    let found = finding(&compiled, "sim.phase-missing");
    assert_eq!(found.len(), 1, "{:?}", compiled.report.findings);
    assert!(
        found[0]
            .message
            .contains("phase w does not arrive from plant/U1"),
        "{}",
        found[0].message
    );
    assert!(compiled.model.contains("  M_1_mech.f = 0.0;"));
    let Some(rumoca) = rumoca() else { return };
    let mut plant = Plant::start(&rumoca, compiled, &scratch("hydraulic-phase"));
    plant.set("sig/U1.run.set", 1.0);
    plant.set("sig/U1.reference.set", 1.0);
    plant.run(2.0);
    assert!(plant.get("model/plant/U1.f") > 40.0, "the drive runs");
    assert!(
        plant.get("model/plant/M-1.n").abs() < 1.0,
        "the motor does not"
    );
}

#[test]
fn an_unattached_cylinder_eye_is_anchored_with_a_finding() {
    let compiled = compiled_with(Electrical::Off, &[("loose", true)], &[]);
    let found = finding(&compiled, "sim.anchored");
    assert_eq!(found.len(), 1, "{:?}", compiled.report.findings);
    assert!(
        found[0].message.contains("plant/C-2:rod"),
        "{}",
        found[0].message
    );
    assert!(compiled.model.contains("PF.Mechanical.Anchor anchor_1("));
    let Some(rumoca) = rumoca() else { return };
    let mut plant = Plant::start(&rumoca, compiled, &scratch("hydraulic-loose"));
    plant.run(1.0);
}

#[test]
fn a_run_states_the_pose_by_a_joint_angle_or_a_stroke() {
    // The boom at 40 degrees, the stick where its sheet draws it.
    let at40 = compiled_with(
        Electrical::Off,
        &[],
        &[("plant/J1", "angle", 40f64.to_radians())],
    )
    .model;
    assert!((modifier(&at40, "BOOM_mech", "phi0") - 40f64.to_radians()).abs() < 1e-9);
    // The boom cylinder 200 mm out: the boom goes where the triangle puts it.
    let out = compiled_with(Electrical::Off, &[], &[("ZT-1", "s", 0.2)]).model;
    let phi = modifier(&out, "BOOM_mech", "phi0");
    assert!(
        (phi - boom_angle(1.15)).abs() < 1e-6,
        "{phi} against {}",
        boom_angle(1.15)
    );
    // Both at once cannot hold.
    let both = compile(
        &built(&[]),
        &Options {
            start: [
                ("plant/J1".to_owned(), [("angle".to_owned(), 0.5)].into()),
                ("ZT-1".to_owned(), [("s".to_owned(), 0.2)].into()),
            ]
            .into(),
            ..Options::default()
        },
    )
    .unwrap_err()
    .to_string();
    assert!(both.contains("cannot take the pose"), "{both}");
}

/// An experiment states the pose by a joint angle or a stroke, in degrees
/// and millimetres, and a coordinate it cannot hold is refused at its line.
#[test]
fn an_experiment_starts_the_arm_at_a_joint_angle_or_a_stroke() {
    use pf_sim::experiment::{evaluate_source, Overrides};
    let file = sheet().parent().unwrap().join("sim/t.star");
    let prepare = |start: &str| {
        evaluate_source(
            &file,
            &format!("experiment(plant = \"../plant.star\", start = {{{start}}})"),
        )
        .unwrap()
        .prepare(&Overrides::default())
    };
    let at40 = prepare("truth(\"J1\").angle: deg(40)").unwrap();
    assert!(
        (modifier(&at40.compiled.model, "BOOM_mech", "phi0") - 40f64.to_radians()).abs() < 1e-9
    );
    let out = prepare("truth(\"C-1\").s: mm(200)").unwrap();
    let phi = modifier(&out.compiled.model, "BOOM_mech", "phi0");
    assert!((phi - boom_angle(1.15)).abs() < 1e-6);
    let pose = &out.compiled.report.pose;
    assert!(pose
        .iter()
        .any(|c| c.instance == "plant/C-1" && c.stated == "run"));
    assert!(pose
        .iter()
        .any(|c| c.instance == "plant/J2" && c.stated == "drawn"));
    let far = prepare("truth(\"C-1\").s: mm(2000)").unwrap_err();
    assert!(far.to_string().contains("cannot take the pose"), "{far}");
    let state = prepare("truth(\"J1\").w: 1").unwrap_err();
    assert!(state.to_string().contains("computes w"), "{state}");
}

/// What a screen and a reader of the report get: each body's frames and
/// pose, each actuator's two frames, the power traced, the pose and what is
/// left out.
#[test]
fn the_view_draws_the_mechanism_and_the_report_says_what_is_traced_and_left_out() {
    let compiled = compiled(Electrical::Off);
    let view = &compiled.view;
    let boom = &view.mechanism["plant/BOOM"];
    assert_eq!(boom.kind, "body");
    assert_eq!(boom.frames["b"].port, "plant/BOOM:j2");
    assert_eq!(boom.frames["b"].at, Some([2.0, 0.0]));
    assert_eq!(boom.pose["phi"], "model/plant/BOOM.phi");
    assert!(compiled
        .bus
        .slots
        .iter()
        .any(|s| s.name == "model/plant/BOOM.phi" && s.unit == "rad"));
    let c1 = &view.mechanism["plant/C-1"];
    assert_eq!(c1.kind, "actuator");
    assert_eq!(c1.frames["b"].port, "plant/C-1:rod");
    let rod = &view.ports["plant/C-1:rod"];
    assert_eq!(rod.values["y"], "model/plant/C-1:rod.y");
    assert_eq!(rod.values["fy"], "model/plant/C-1:rod.fy");
    assert_eq!(view.slots["sig/ZT-3.actual"].quantity, "angle");
    assert_eq!(view.slots["sig/YV-1.set"].quantity, "command");
    assert_eq!(view.slots["sig/YV-1.set"].range, Some([-1.0, 1.0]));
    assert_eq!(view.slots["model/plant/C-1.F"].quantity, "force");
    // What a screen needs to draw it before the first frame and to say it
    // as an operator reads it: where each frame starts, how far a stroke
    // goes, the oil's density for l/min, every mount value's quantity.
    let start = boom.frames["b"].start.expect("the boom's tip has a start");
    assert!((start[0] - 2.0 * 30f64.to_radians().cos()).abs() < 1e-6);
    assert!((start[1] - (1.2 + 2.0 * 30f64.to_radians().sin())).abs() < 1e-6);
    assert!((start[2] - 30f64.to_radians()).abs() < 1e-9);
    let cap = c1.frames["a"].start.expect("the cap eye has a start");
    assert!((cap[0] - 0.35).abs() < 1e-12 && (cap[1] - 0.4).abs() < 1e-12 && cap[2] == 0.0);
    assert_eq!(view.slots["model/plant/C-1.s"].range, Some([0.0, 0.4]));
    assert_eq!(view.slots["model/plant/C-1:A.m"].density, Some(870.0));
    assert_eq!(view.slots["model/plant/C-1:rod.phi"].quantity, "angle");
    assert_eq!(view.slots["model/plant/C-1:rod.tau"].quantity, "torque");
    assert_eq!(
        view.instances["plant/U1"].signals["run.set"],
        "sig/U1.run.set"
    );
    let report = &compiled.report;
    assert_eq!(report.power.len(), 1);
    assert!(report.power[0].fed);
    assert!(report
        .leaves_out
        .iter()
        .any(|l| l.what.contains("traced along the wiring, not simulated")));
    assert!(report.leaves_out.iter().any(
        |l| l.of == "PF.Mechanical.LinearActuator" && l.instances == ["plant/C-1", "plant/C-2"]
    ));
    // Four coordinates, and the two chambers whose pressure holds the pose.
    assert_eq!(report.pose.len(), 6);
}

/// The fixture's loops resolve against its bus: a gain into a valve's
/// spool or a drive's reference, which have no unit, is written in per
/// cent of their span.
#[test]
fn the_arms_loops_take_a_gain_in_per_cent_of_a_command() {
    use pf_sim::experiment::{evaluate_source, Overrides};
    let file = sheet().parent().unwrap().join("sim/t.star");
    let prepared = evaluate_source(
        &file,
        "experiment(plant = \"../plant.star\", control = \"../control.star\")",
    )
    .unwrap()
    .prepare(&Overrides::default())
    .unwrap();
    let control = prepared.control.as_ref().unwrap();
    let boom = control.loops.iter().find(|l| l.name == "boom").unwrap();
    assert_eq!(boom.drive, "sig/YV-1.set");
    assert!((boom.pid.kp - 0.025).abs() < 1e-12, "{}", boom.pid.kp);
    let pressure = control.loops.iter().find(|l| l.name == "pressure").unwrap();
    assert_eq!(pressure.drive, "sig/U1.reference.set");
    assert!((pressure.pid.kp - 0.025).abs() < 1e-12);
}
