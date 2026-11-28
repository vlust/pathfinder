//! The PF library alone: a small hand-written model per class family, run
//! through the session wrapper, behaves as its doc comments say.

mod common;

use common::{rumoca, scratch};
use pf_sim::library::{classes, PF_MO};
use pf_sim::rumoca::{Rumoca, Session};

/// Start `source`, a model named `Test` written against PF, with its inputs
/// at zero.
fn start(rumoca: &Rumoca, name: &str, source: &str, inputs: &[&str]) -> Session {
    let dir = scratch(name);
    std::fs::write(dir.join("PF.mo"), PF_MO).unwrap();
    std::fs::write(dir.join("Test.mo"), source).unwrap();
    let mut args: Vec<String> = ["sim", "Test.mo", "--source-root", "PF.mo", "-m", "Test"]
        .map(String::from)
        .into();
    args.extend(["--serve-stdio".into(), "--t-end".into(), "10".into()]);
    for input in inputs {
        args.push("--input".into());
        args.push(format!("{input}=0"));
    }
    Session::spawn(&rumoca.path, &dir, &args)
        .unwrap_or_else(|e| panic!("{name} does not start: {e}"))
}

fn run(session: &mut Session, seconds: f64) {
    for _ in 0..(seconds / 0.02).round() as usize {
        session.step(0.02).unwrap();
    }
}

fn value(session: &mut Session, name: &str) -> f64 {
    session.values(&[name.to_owned()]).unwrap()[0]
        .unwrap_or_else(|| panic!("{name} is not a variable"))
}

fn set(session: &mut Session, inputs: &[(&str, f64)]) {
    let inputs: Vec<(String, f64)> = inputs.iter().map(|(n, v)| (n.to_string(), *v)).collect();
    session.set_inputs(&inputs).unwrap();
}

const TANK: &str = r#"
model Test
  PF.Fluid.Supply supply(p_set = 7e5);
  PF.Fluid.Tube t1(G = 4e-5, C = 1e-7);
  PF.Fluid.SolenoidValve fill(Kv = 2);
  PF.Fluid.Tube t2(G = 4e-5, C = 1e-7);
  PF.Fluid.Tank tank(V = 0.06);
  PF.Fluid.Tube t3(G = 4e-5, C = 1e-7);
  PF.Fluid.SolenoidValve vent(Kv = 2);
  PF.Fluid.Vent atmosphere;
  PF.Fluid.PressureTransmitter pt;
  PF.Fluid.Pt100Probe tt;
  input Real open_fill(start = 0);
  input Real open_vent(start = 0);
equation
  fill.drive = open_fill;
  vent.drive = open_vent;
  connect(supply.port, t1.a);
  connect(t1.b, fill.a);
  connect(fill.b, t2.a);
  connect(t2.b, tank.n1);
  connect(tank.n4, t3.a);
  connect(t3.b, vent.a);
  connect(vent.b, atmosphere.port);
  connect(tank.n2, pt.process);
  connect(tank.well, tt.well);
end Test;
"#;

#[test]
fn a_tank_fills_only_with_its_vent_open() {
    let Some(rumoca) = rumoca() else { return };
    let mut shut = start(&rumoca, "tank-shut", TANK, &["open_fill", "open_vent"]);
    set(&mut shut, &[("open_fill", 1.0), ("open_vent", 0.0)]);
    run(&mut shut, 30.0);
    let level_shut = value(&mut shut, "tank.level");
    let p_shut = value(&mut shut, "tank.p");
    let mut open = start(&rumoca, "tank-open", TANK, &["open_fill", "open_vent"]);
    set(&mut open, &[("open_fill", 1.0), ("open_vent", 1.0)]);
    run(&mut open, 30.0);
    let level_open = value(&mut open, "tank.level");
    let pv = value(&mut open, "pt.pv");
    let p = value(&mut open, "tank.p");
    let t_well = value(&mut open, "tt.T");
    let t_tank = value(&mut open, "tank.T");
    assert!(
        level_shut < 0.15,
        "vent shut, the ullage stops the fill: level {level_shut}"
    );
    assert!(
        p_shut > 6.5e5,
        "vent shut, the tank comes up to supply pressure: {p_shut}"
    );
    assert!(
        level_open > 0.3,
        "vent open, the tank fills: level {level_open}"
    );
    assert!(
        (pv - (p - 101_325.0)).abs() < 50.0,
        "the transmitter reads gauge pressure"
    );
    assert!(
        (t_well - t_tank).abs() < 0.5 && t_tank < 120.0,
        "the probe follows the saturated liquid: {t_well} K, tank {t_tank} K"
    );
}

#[test]
fn shutting_the_vent_of_a_wet_tank_raises_its_pressure() {
    let Some(rumoca) = rumoca() else { return };
    let mut session = start(&rumoca, "tank-boil", TANK, &["open_fill", "open_vent"]);
    set(&mut session, &[("open_fill", 1.0), ("open_vent", 1.0)]);
    run(&mut session, 20.0);
    set(&mut session, &[("open_fill", 0.0), ("open_vent", 0.0)]);
    run(&mut session, 1.0);
    let before = value(&mut session, "tank.p");
    run(&mut session, 20.0);
    let after = value(&mut session, "tank.p");
    assert!(
        after > before + 5e3,
        "boil-off raises the pressure: {before} -> {after} Pa"
    );
}

#[test]
fn an_overfilled_tank_spills_through_its_vent() {
    let Some(rumoca) = rumoca() else { return };
    let mut session = start(&rumoca, "tank-overfill", TANK, &["open_fill", "open_vent"]);
    set(&mut session, &[("open_fill", 1.0), ("open_vent", 1.0)]);
    // At about 0.8 kg/s the 68 kg tank is full after some 90 s.
    run(&mut session, 150.0);
    let full = value(&mut session, "tank.level");
    run(&mut session, 50.0);
    let later = value(&mut session, "tank.level");
    let fill = value(&mut session, "tank.fill");
    let spill = value(&mut session, "tank.spill");
    let p = value(&mut session, "tank.p");
    assert!(
        full > 0.95 && full <= 1.0,
        "the tank fills to its vent and no further: level {full}"
    );
    assert!(
        (later - full).abs() < 1e-3,
        "the level holds at the vent: {full} -> {later}"
    );
    assert!(
        spill > 0.5 * fill && fill > 0.1,
        "the vent carries the liquid away: {spill} of {fill} kg/s"
    );
    // Liquid through two equal valves in series: the tank sits about midway
    // between supply and ambient.
    assert!(
        p > 2.5e5 && p < 5.5e5,
        "the fill and the vent path share the supply pressure: {p} Pa"
    );
    // Shut the vent of a full tank: the fill stops on the ullage left.
    set(&mut session, &[("open_vent", 0.0)]);
    run(&mut session, 20.0);
    let shut = value(&mut session, "tank.level");
    assert!(
        shut <= 1.0,
        "vent shut, the full tank takes no more: level {shut}"
    );
}

#[test]
fn a_tube_between_two_closed_valves_holds_its_pressure() {
    let Some(rumoca) = rumoca() else { return };
    let source = r#"
model Test
  PF.Fluid.Supply supply(p_set = 6e5);
  PF.Fluid.SolenoidValve upstream(Kv = 2);
  PF.Fluid.Tube trapped(G = 4e-5, C = 1e-7);
  PF.Fluid.Tube branch(G = 4e-5, C = 1e-8);
  PF.Fluid.Tube other(G = 4e-5, C = 1e-8);
  PF.Fluid.SolenoidValve downstream(Kv = 2);
  PF.Fluid.Vent atmosphere;
  input Real open_up(start = 0);
equation
  upstream.drive = open_up;
  downstream.drive = 0;
  connect(supply.port, upstream.a);
  connect(upstream.b, trapped.a);
  connect(trapped.b, branch.a);
  connect(trapped.b, other.a);
  connect(other.b, downstream.a);
  connect(downstream.b, atmosphere.port);
end Test;
"#;
    // Three tubes meet at one junction: no index problem.
    let mut session = start(&rumoca, "trapped", source, &["open_up"]);
    set(&mut session, &[("open_up", 1.0)]);
    run(&mut session, 2.0);
    set(&mut session, &[("open_up", 0.0)]);
    run(&mut session, 1.0);
    let held = value(&mut session, "trapped.p");
    run(&mut session, 30.0);
    let later = value(&mut session, "trapped.p");
    assert!(held > 5.9e5, "the tube came up to supply pressure: {held}");
    assert!(
        (later - held).abs() < 1.0,
        "and holds it: {held} -> {later}"
    );
}

const COIL: &str = r#"
model Source "an ideal voltage source set by an input"
  PF.Interfaces.Pin p;
  PF.Interfaces.Pin n;
  input Real u;
equation
  p.v - n.v = u;
  p.i + n.i = 0;
end Source;
model Test
  PF.Electrical.Coil coil(R = 60, pull_in = 0.4, drop_out = 0.04);
  Source source;
  PF.Electrical.Ground ground;
  input Real u(start = 0);
equation
  source.u = u;
  connect(source.p, coil.p);
  connect(coil.n, source.n);
  connect(source.n, ground.p);
end Test;
"#;

#[test]
fn a_coil_pulls_in_above_its_pull_in_and_drops_below_its_drop_out() {
    let Some(rumoca) = rumoca() else { return };
    let mut session = start(&rumoca, "coil", COIL, &["u"]);
    let drive = |session: &mut Session, volts: f64| {
        set(session, &[("u", volts)]);
        run(session, 0.2);
        value(session, "coil.drive")
    };
    // 60 ohm: 0.38 A is below pull-in, 0.42 A above; then down again, it
    // holds until below 0.04 A, 2.4 V.
    assert!(drive(&mut session, 22.8) < 0.01, "0.38 A does not pull in");
    assert!(drive(&mut session, 25.2) > 0.99, "0.42 A pulls in");
    assert!(drive(&mut session, 6.0) > 0.99, "0.1 A holds");
    assert!(drive(&mut session, 3.0) > 0.99, "0.05 A still holds");
    assert!(drive(&mut session, 2.1) < 0.01, "0.035 A drops out");
}

#[test]
fn a_two_wire_pt100_reads_its_leads() {
    let Some(rumoca) = rumoca() else { return };
    let source = r#"
model Test
  PF.Electrical.Parts.RtdInput input_;
  PF.Electrical.Wire lead_p(R = 0.5);
  PF.Electrical.Wire lead_n(R = 0.5);
  PF.Electrical.Pt100 element;
  PF.Electrical.Ground ground;
equation
  element.T = 273.15;
  connect(input_.p, lead_p.a);
  connect(lead_p.b, element.p);
  connect(element.n, lead_n.a);
  connect(lead_n.b, input_.n);
  connect(input_.ref, ground.p);
end Test;
"#;
    let mut session = start(&rumoca, "rtd", source, &[]);
    run(&mut session, 0.1);
    let ohm = value(&mut session, "input_.actual");
    let kelvin = common::pt100_inverse(ohm);
    assert!(
        (ohm - 101.0).abs() < 1e-3,
        "100 ohm at 0 degC and 1 ohm of lead: {ohm}"
    );
    assert!(
        (kelvin - 273.15 - 2.56).abs() < 0.05,
        "1 ohm of lead reads 2.6 K high: {:.3} K",
        kelvin - 273.15
    );
}

#[test]
fn a_loop_transmitter_needs_its_lift_off_voltage() {
    let Some(rumoca) = rumoca() else { return };
    let fed = r#"
model Test
  PF.Electrical.Parts.LoopInput card(U = 24);
  PF.Electrical.LoopTransmitter pt(lo = 0, hi = 16e5, v_min = 8);
  PF.Electrical.Ground ground;
  input Real pv(start = 0);
equation
  pt.pv = pv;
  connect(card.supply, pt.p);
  connect(pt.n, card.inp);
  connect(card.ref, ground.p);
end Test;
"#;
    let starved = fed.replace("card(U = 24)", "card(U = 6)");
    let mut session = start(&rumoca, "loop-fed", fed, &["pv"]);
    set(&mut session, &[("pv", 8e5)]);
    run(&mut session, 0.1);
    let fed_current = value(&mut session, "card.actual");
    let mut session = start(&rumoca, "loop-starved", &starved, &["pv"]);
    set(&mut session, &[("pv", 8e5)]);
    run(&mut session, 0.1);
    let starved_current = value(&mut session, "card.actual");
    assert!(
        (fed_current - 0.012).abs() < 1e-5,
        "half range is 12 mA: {fed_current}"
    );
    assert!(
        starved_current < 0.011,
        "below 8 V it cannot regulate: {starved_current}"
    );
}

#[test]
fn every_class_is_read() {
    let classes = classes();
    let valve = &classes["PF.Fluid.SolenoidValve"];
    assert!(valve.connectors.contains_key("a") && valve.inputs.contains("drive"));
    assert!(valve.parameters.contains("Kv") && valve.variables.contains("pos"));
    let fc = &classes["PF.Devices.FlightComputer"];
    assert!(fc.inputs.contains("lox_fill_set") && fc.outputs.contains("lox_t_actual"));
    assert_eq!(fc.connectors.len(), 16);
    assert!(classes.contains_key("PF.Electrical.Parts.RtdInput"));
}

#[test]
fn a_description_states_its_unit_in_brackets() {
    let classes = classes();
    let tank = &classes["PF.Fluid.Tank"];
    assert_eq!(tank.units["m_liq"], "kg");
    assert_eq!(tank.units["V"], "m3");
    assert_eq!(tank.units["p_amb"], "Pa");
    // "liquid level, 0 to 1" states none.
    assert!(!tank.units.contains_key("level"));
    let states: Vec<&str> = tank.states.iter().map(String::as_str).collect();
    assert_eq!(states, ["m_gas", "m_liq"], "the tank integrates its masses");
}
