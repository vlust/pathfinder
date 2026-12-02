//! The methalox showcase, compiled in each electrical mode and run through
//! a scripted fill of the LOX tank, with the bus rows applied by hand: the
//! same assertions hold in every mode, and one only `Resistive` can satisfy.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::{rumoca, scratch, Plant};
use pf_sim::{compile, Compiled, Electrical, Options};

const TANK: &str = "plant/VEHICLE/TK-101";

fn compiled(mode: Electrical) -> Compiled {
    let built = pf_build::load(&common::methalox(), BTreeMap::new(), &[]).unwrap();
    compile(
        &built,
        &Options {
            electrical: mode,
            ..Options::default()
        },
    )
    .unwrap()
}

/// What a scripted fill saw.
#[derive(Debug, Default, PartialEq)]
struct Fill {
    /// Seconds from opening the fill path to 90 % level.
    to_90: Option<f64>,
    level_open: f64,
    /// The tank's gauge pressure in bar while filling, as the model has it
    /// and as PT-101 reads it.
    true_bar: f64,
    read_bar: f64,
    /// Gauge pressure just before the vent shuts and 10 s after.
    before_shut: f64,
    after_shut: f64,
    /// Level when everything has closed, and 20 s later.
    level_closed: f64,
    level_held: f64,
    /// The tank temperature as the model has it and as TT-101 reads it.
    true_kelvin: f64,
    read_kelvin: f64,
    /// PT-301 on the skid, through the field harness to the cabinet, and
    /// the skid tee's true gauge pressure.
    skid_read: f64,
    skid_true: f64,
    /// The start button as the cabinet reads it, released and pressed; the
    /// lamp, off and commanded on.
    button: (f64, f64),
    lamp: (f64, f64),
    /// What the cabinet's umbilical-present input reads: no circuit is
    /// modelled for it, but in the electrical modes the wiring closes the
    /// loop through the umbilical and the vehicle harness.
    present: f64,
    /// Every slot named here, at every second.
    trajectory: Vec<Vec<f64>>,
    startup_ms: f64,
    ms_per_step: f64,
    variables: usize,
}

fn gauge(pa: f64) -> f64 {
    (pa - 101_325.0) / 1e5
}

fn fill(mode: Electrical) -> Option<Fill> {
    let rumoca = rumoca()?;
    let compiled = compiled(mode);
    let dir = scratch(&format!("methalox-{}", mode.as_str()));
    let mut plant = Plant::start(&rumoca, compiled, &dir);
    let mut seen = Fill {
        startup_ms: plant.startup.as_secs_f64() * 1e3,
        variables: plant.session.variable_names().unwrap().len(),
        ..Fill::default()
    };
    let watched = [
        format!("model/{TANK}.level"),
        format!("model/{TANK}.p"),
        "sig/PT-101.actual".to_owned(),
        "sig/TT-101.actual".to_owned(),
        "sig/PT-301.actual".to_owned(),
    ];
    let second = |plant: &mut Plant, seen: &mut Fill| {
        plant.run(1.0);
        seen.trajectory
            .push(watched.iter().map(|s| plant.get(s)).collect());
    };
    // Settle, then open the fill path and the vent.
    for _ in 0..2 {
        second(&mut plant, &mut seen);
    }
    assert!(
        plant.get(&format!("model/{TANK}.level")) < 1e-6,
        "the tank starts empty"
    );
    plant.set("sig/FV-301.set", 1.0);
    plant.set("sig/FV-101.set", 1.0);
    plant.set("sig/VV-102.set", 1.0);
    for t in 1..=60 {
        second(&mut plant, &mut seen);
        if seen.to_90.is_none() && plant.get(&format!("model/{TANK}.level")) > 0.9 {
            seen.to_90 = Some(t as f64);
        }
    }
    seen.level_open = plant.get(&format!("model/{TANK}.level"));
    seen.skid_read = plant.get("sig/PT-301.actual");
    seen.skid_true = gauge(plant.get("model/plant/STATION/SKID-1/PT-301.process.p"));
    seen.true_bar = gauge(plant.get(&format!("model/{TANK}.p")));
    seen.read_bar = plant.get("sig/PT-101.actual");
    // Shut the vent: boil-off and the fill raise the pressure.
    seen.before_shut = seen.true_bar;
    plant.set("sig/VV-102.set", 0.0);
    for _ in 0..10 {
        second(&mut plant, &mut seen);
    }
    seen.after_shut = gauge(plant.get(&format!("model/{TANK}.p")));
    // Close everything: the level holds.
    plant.set("sig/FV-101.set", 0.0);
    plant.set("sig/FV-301.set", 0.0);
    for _ in 0..5 {
        second(&mut plant, &mut seen);
    }
    seen.level_closed = plant.get(&format!("model/{TANK}.level"));
    for _ in 0..20 {
        second(&mut plant, &mut seen);
    }
    seen.level_held = plant.get(&format!("model/{TANK}.level"));
    seen.button.0 = plant.get("sig/S1.actual");
    seen.lamp.0 = plant.get("model/plant/STATION/CAB-1/H1.on");
    plant.set("world/plant/STATION/CAB-1/S1.closed", 1.0);
    plant.set("sig/H1.set", 1.0);
    second(&mut plant, &mut seen);
    seen.button.1 = plant.get("sig/S1.actual");
    seen.lamp.1 = plant.get("model/plant/STATION/CAB-1/H1.on");
    seen.present = plant.get("ch/plant/STATION/CAB-1/K2.in1.actual");
    seen.true_kelvin = plant.get("model/plant/VEHICLE/TT-101.T");
    seen.read_kelvin = plant.get("sig/TT-101.actual");
    seen.ms_per_step = plant.ms_per_step();
    plant.session.close().ok();
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!(
        "methalox electrical {}: {} variables, start-up {:.0} ms, {:.3} ms per {} s step; \
         90 % after {:?} s; level {:.3}; PT-101 {:.3} bar against {:.3}; vent shut {:.3} -> {:.3} bar; \
         level {:.4} -> {:.4} closed; TT-101 {:.2} K against {:.2}; PT-301 {:.3} bar against {:.3}; \
         S1 {:?}, H1 {:?}; umbilical present {}",
        mode.as_str(),
        seen.variables,
        seen.startup_ms,
        seen.ms_per_step,
        Options::default().dt,
        seen.to_90,
        seen.level_open,
        seen.read_bar,
        seen.true_bar,
        seen.before_shut,
        seen.after_shut,
        seen.level_closed,
        seen.level_held,
        seen.read_kelvin,
        seen.true_kelvin,
        seen.skid_read,
        seen.skid_true,
        seen.button,
        seen.lamp,
        seen.present
    );
    Some(seen)
}

/// What every mode must show.
fn behaves(seen: &Fill) {
    assert!(
        seen.level_open > 0.5,
        "the tank fills with the vent open: {seen:?}"
    );
    assert!(
        (seen.read_bar - seen.true_bar).abs() < 0.05,
        "PT-101 reads the tank: {:.3} bar against {:.3}",
        seen.read_bar,
        seen.true_bar
    );
    assert!(
        seen.after_shut > seen.before_shut + 0.2,
        "shutting the vent raises the pressure: {:.3} -> {:.3} bar",
        seen.before_shut,
        seen.after_shut
    );
    assert!(
        (seen.skid_read - seen.skid_true).abs() < 0.05 && seen.skid_true > 3.0,
        "PT-301 reads the skid through the field harness: {:.3} bar against {:.3}",
        seen.skid_read,
        seen.skid_true
    );
    assert_eq!(
        seen.button,
        (0.0, 1.0),
        "the cabinet reads the start button"
    );
    assert_eq!(seen.lamp, (0.0, 1.0), "the cabinet lights its lamp");
    assert!(
        (seen.level_held - seen.level_closed).abs() < 0.005,
        "with everything closed the level holds: {:.4} -> {:.4}",
        seen.level_closed,
        seen.level_held
    );
}

#[test]
fn off_fills_the_lox_tank() {
    let Some(seen) = fill(Electrical::Off) else {
        return;
    };
    behaves(&seen);
    assert!(
        (seen.read_kelvin - seen.true_kelvin).abs() < 0.01,
        "with the electrical domain off, TT-101 reads the element exactly"
    );
}

#[test]
fn ideal_fills_the_lox_tank() {
    let Some(seen) = fill(Electrical::Ideal) else {
        return;
    };
    behaves(&seen);
    assert!(
        (seen.read_kelvin - seen.true_kelvin).abs() < 0.05,
        "ideal leads add nothing to TT-101: {:.3} K against {:.3}",
        seen.read_kelvin,
        seen.true_kelvin
    );
}

#[test]
fn resistive_fills_the_lox_tank_and_its_rtd_reads_its_leads() {
    let Some(seen) = fill(Electrical::Resistive) else {
        return;
    };
    behaves(&seen);
    // Two-wire: the harness's two leads are measured with the element.
    let offset = seen.read_kelvin - seen.true_kelvin;
    assert!(
        offset > 0.2 && offset < 3.0,
        "TT-101 reads high by its lead resistance: {offset:.3} K"
    );
}

#[test]
fn two_runs_are_one_trajectory() {
    let Some(first) = fill(Electrical::Off) else {
        return;
    };
    let second = fill(Electrical::Off).unwrap();
    assert_eq!(first.trajectory, second.trajectory);
}

#[test]
fn the_off_bus_is_the_golden_one() {
    let compiled = compiled(Electrical::Off);
    let names: String = compiled
        .bus
        .slots
        .iter()
        .map(|s| format!("{} [{}]\n", s.name, s.unit))
        .collect();
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/methalox-off-bus.txt");
    if std::env::var_os("PF_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(golden.parent().unwrap()).unwrap();
        std::fs::write(&golden, &names).unwrap();
    }
    let expected = std::fs::read_to_string(&golden).unwrap_or_default();
    assert!(
        expected == names,
        "the Off bus differs from {}; rerun with PF_UPDATE_GOLDEN=1 for an intended change",
        golden.display()
    );
}
