//! A whole hydraulic arm written by hand against PF's mechanical, fluid and
//! drive classes, stepped through the stdio protocol at 20 ms as `pf-sim`
//! steps a plant: a pedestal, a boom and a stick on two pivots, a payload,
//! two cylinders on two proportional valves, a gear pump on an induction
//! motor fed by a drive, the reservoir, relief, check valve, return filter,
//! hoses and transmitters. What it shows:
//!
//! - Rigid pivots between free bodies step robustly at 20 ms with stiff oil
//!   (1.4 GPa) and inputs changing between steps, once each link prefers its
//!   angle as the state (see `PF.Mechanical`).
//! - The numbers are the ones hand calculation gives: speed is flow over
//!   area, the load pressure is the static torque balance through the
//!   geometry, a blocked rod side intensifies by the area ratio, the relief
//!   holds its setting, and power falls from the motor's terminals to the
//!   oil.

mod common;

use std::f64::consts::PI;
use std::time::Instant;

use common::{rumoca, start_model};
use pf_sim::rumoca::Session;

const G: f64 = 9.81;
const P_AMB: f64 = 101_325.0;
const RHO: f64 = 870.0;

/// The arm's layout: every coordinate in metres, angles in radians.
struct Arm {
    /// J1 on the pedestal, and the boom cylinder's barrel eye.
    j1: (f64, f64),
    c1_barrel: (f64, f64),
    /// On the boom, in its frame from J1: J2, the boom cylinder's rod eye,
    /// the stick cylinder's barrel eye.
    j2: (f64, f64),
    c1_rod: (f64, f64),
    c2_barrel: (f64, f64),
    /// On the stick, in its frame from J2: the stick cylinder's rod eye
    /// (on the lever behind J2) and the tip.
    c2_rod: (f64, f64),
    tip: (f64, f64),
    boom: Body,
    stick: Body,
    payload: f64,
    c1: Cylinder,
    c2: Cylinder,
}

struct Body {
    m: f64,
    j: f64,
    cm: f64,
}

struct Cylinder {
    bore: f64,
    rod: f64,
    stroke: f64,
    retracted: f64,
}

impl Cylinder {
    fn area_a(&self) -> f64 {
        PI / 4.0 * self.bore * self.bore
    }
    fn area_b(&self) -> f64 {
        PI / 4.0 * (self.bore * self.bore - self.rod * self.rod)
    }
    /// The chamber pressures that hold force `f` (extending) with the other
    /// chamber at ambient.
    fn holding(&self, f: f64) -> (f64, f64) {
        let ring = self.area_a() - self.area_b();
        if f >= 0.0 {
            (
                (f + P_AMB * ring + P_AMB * self.area_b()) / self.area_a(),
                P_AMB,
            )
        } else {
            (
                P_AMB,
                (P_AMB * self.area_a() - P_AMB * ring - f) / self.area_b(),
            )
        }
    }
}

const ARM: Arm = Arm {
    j1: (0.0, 1.2),
    c1_barrel: (0.35, 0.4),
    j2: (2.0, 0.0),
    c1_rod: (0.8, -0.2),
    c2_barrel: (0.5, 0.25),
    c2_rod: (-0.3, 0.05),
    tip: (1.5, 0.0),
    boom: Body {
        m: 60.0,
        j: 20.0,
        cm: 1.0,
    },
    stick: Body {
        m: 35.0,
        j: 6.6,
        cm: 0.6,
    },
    payload: 100.0,
    c1: Cylinder {
        bore: 0.08,
        rod: 0.045,
        stroke: 0.55,
        retracted: 0.8,
    },
    c2: Cylinder {
        bore: 0.063,
        rod: 0.036,
        stroke: 0.55,
        retracted: 1.25,
    },
};

fn rotate(p: (f64, f64), a: f64) -> (f64, f64) {
    (p.0 * a.cos() - p.1 * a.sin(), p.0 * a.sin() + p.1 * a.cos())
}

fn add(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 + b.0, a.1 + b.1)
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

impl Arm {
    /// J2's position at boom angle `boom`.
    fn j2_at(&self, boom: f64) -> (f64, f64) {
        add(self.j1, rotate(self.j2, boom))
    }

    /// The two cylinders' eye-to-eye lengths and the potential energy, at
    /// absolute boom and stick angles.
    fn at(&self, boom: f64, stick: f64) -> (f64, f64, f64) {
        let j2 = self.j2_at(boom);
        let l1 = distance(self.c1_barrel, add(self.j1, rotate(self.c1_rod, boom)));
        let l2 = distance(
            add(self.j1, rotate(self.c2_barrel, boom)),
            add(j2, rotate(self.c2_rod, stick)),
        );
        let boom_cm = add(self.j1, rotate((self.boom.cm, 0.0), boom));
        let stick_cm = add(j2, rotate((self.stick.cm, 0.0), stick));
        let tip = add(j2, rotate(self.tip, stick));
        let u = G * (self.boom.m * boom_cm.1 + self.stick.m * stick_cm.1 + self.payload * tip.1);
        (l1, l2, u)
    }

    /// The cylinder forces (extending) that hold the arm still at these
    /// angles: virtual work, F1 dL1 + F2 dL2 = dU, by central differences.
    fn holding(&self, boom: f64, stick: f64) -> (f64, f64) {
        let h = 1e-6;
        let d = |db: f64, ds: f64| self.at(boom + db, stick + ds);
        let (b1, b0) = (d(h, 0.0), d(-h, 0.0));
        let (s1, s0) = (d(0.0, h), d(0.0, -h));
        let du_b = (b1.2 - b0.2) / (2.0 * h);
        let du_s = (s1.2 - s0.2) / (2.0 * h);
        let dl1_b = (b1.0 - b0.0) / (2.0 * h);
        let dl2_b = (b1.1 - b0.1) / (2.0 * h);
        let dl2_s = (s1.1 - s0.1) / (2.0 * h);
        let f2 = du_s / dl2_s;
        let f1 = (du_b - f2 * dl2_b) / dl1_b;
        (f1, f2)
    }

    /// The boom angle at which the boom cylinder is `l1` long: the triangle
    /// J1, barrel eye, rod eye, by the law of cosines.
    fn boom_angle(&self, l1: f64) -> f64 {
        let base = (self.c1_barrel.0 - self.j1.0, self.c1_barrel.1 - self.j1.1);
        let a = (base.0 * base.0 + base.1 * base.1).sqrt();
        let r = (self.c1_rod.0 * self.c1_rod.0 + self.c1_rod.1 * self.c1_rod.1).sqrt();
        let inside = ((a * a + r * r - l1 * l1) / (2.0 * a * r)).acos();
        // The rod eye's direction is the barrel's direction plus the angle
        // at J1, and the boom is that less the rod eye's own angle on it.
        base.1.atan2(base.0) + inside - self.c1_rod.1.atan2(self.c1_rod.0)
    }

    /// The model: `boom` and `stick` are the absolute angles it starts at,
    /// its chambers at the pressures that hold that pose.
    fn model(&self, boom: f64, stick: f64) -> String {
        let (f1, f2) = self.holding(boom, stick);
        let (c1_a, c1_b) = self.c1.holding(f1);
        let (c2_a, c2_b) = self.c2.holding(f2);
        let j2 = self.j2_at(boom);
        let Arm {
            j1,
            c1_barrel,
            c1_rod,
            c2_barrel,
            c2_rod,
            tip,
            ..
        } = self;
        let (b, s, c1, c2) = (&self.boom, &self.stick, &self.c1, &self.c2);
        format!(
            r#"
model Test
  PF.Mechanical.Fixed base(a_x = {}, a_y = {}, b_x = {}, b_y = {});
  PF.Mechanical.Link boom(m = {}, J = {}, cm_x = {}, b_x = {}, b_y = {}, c_x = {}, c_y = {}, d_x = {}, d_y = {}, x0 = {}, y0 = {}, phi0 = {boom});
  PF.Mechanical.Link stick(m = {}, J = {}, cm_x = {}, b_x = {}, b_y = {}, c_x = {}, c_y = {}, x0 = {}, y0 = {}, phi0 = {stick});
  PF.Mechanical.Pivot j1;
  PF.Mechanical.Pivot j2;
  PF.Mechanical.Payload load(m = {});
  PF.Mechanical.LinearActuator c1m(L_retracted = {}, stroke = {});
  PF.Mechanical.LinearActuator c2m(L_retracted = {}, stroke = {});
  PF.Fluid.Cylinder c1(bore = {}, rod = {}, stroke = {}, pA0 = {c1_a}, pB0 = {c1_b});
  PF.Fluid.Cylinder c2(bore = {}, rod = {}, stroke = {}, pA0 = {c2_a}, pB0 = {c2_b});
  PF.Mechanical.LinearSensor zt1(L0 = {});
  PF.Mechanical.LinearSensor zt2(L0 = {});
  PF.Mechanical.AngleSensor zt3;
  PF.Mechanical.AngleSensor zt4;
  PF.Drives.Vfd vfd(f_max = 50, t_acc = 2, t_dec = 2);
  PF.Mechanical.InductionMotor motor;
  PF.Mechanical.PumpShaft pump_shaft;
  PF.Fluid.Pump pump(displacement = 16e-6);
  PF.Fluid.Reservoir tank;
  PF.Fluid.ReliefValve relief(p_crack = 180e5);
  PF.Fluid.CheckValve check;
  PF.Fluid.Filter filter;
  PF.Fluid.ProportionalValve43 yv1;
  PF.Fluid.ProportionalValve43 yv2;
  PF.Fluid.PressureTransmitter pt1;
  PF.Fluid.PressureTransmitter pt11;
  PF.Fluid.PressureTransmitter pt21;
  PF.Fluid.Tube suction(G = 2e-5, C = 1e-10);
  PF.Fluid.Tube pump_line(G = 5e-6, C = 1e-10);
  PF.Fluid.Tube pressure_line(G = 5e-6, C = 1e-10);
  PF.Fluid.Tube return_line(G = 5e-6, C = 1e-10);
  PF.Fluid.Tube h1a(G = 5e-6, C = 1e-10, p0 = {c1_a});
  PF.Fluid.Tube h1b(G = 5e-6, C = 1e-10, p0 = {c1_b});
  PF.Fluid.Tube h2a(G = 5e-6, C = 1e-10, p0 = {c2_a});
  PF.Fluid.Tube h2b(G = 5e-6, C = 1e-10, p0 = {c2_b});
  input Real ref(start = 0);
  input Real run(start = 0);
  input Real cmd1(start = 0);
  input Real cmd2(start = 0);
equation
  connect(base.a, j1.a);
  connect(j1.b, boom.a);
  connect(boom.b, j2.a);
  connect(j2.b, stick.a);
  connect(stick.b, load.frame);
  connect(base.b, c1m.a);
  connect(boom.c, c1m.b);
  connect(base.b, zt1.a);
  connect(boom.c, zt1.b);
  connect(boom.d, c2m.a);
  connect(stick.c, c2m.b);
  connect(boom.d, zt2.a);
  connect(stick.c, zt2.b);
  connect(base.a, zt3.a);
  connect(boom.a, zt3.b);
  connect(boom.b, zt4.a);
  connect(stick.a, zt4.b);
  c1.s = c1m.s;
  c1.v = c1m.v;
  c1m.F = c1.F;
  c2.s = c2m.s;
  c2.v = c2m.v;
  c2m.F = c2.F;
  vfd.ref = ref;
  vfd.run = run;
  vfd.fault = 0;
  motor.f = vfd.f;
  connect(motor.shaft, pump_shaft.shaft);
  pump.w = pump_shaft.w;
  pump_shaft.tau = pump.tau;
  yv1.command = cmd1;
  yv2.command = cmd2;
  filter.fouling = 0;
  connect(tank.suction, suction.a);
  connect(suction.b, pump.inlet);
  connect(pump.outlet, pump_line.a);
  connect(pump_line.b, check.a);
  connect(pump_line.b, relief.P);
  connect(relief.T, return_line.a);
  connect(check.b, pressure_line.a);
  connect(pressure_line.b, yv1.P);
  connect(pressure_line.b, yv2.P);
  connect(pressure_line.b, pt1.process);
  connect(yv1.T, return_line.a);
  connect(yv2.T, return_line.a);
  connect(return_line.b, filter.a);
  connect(filter.b, tank.ret);
  connect(yv1.A, h1a.a);
  connect(h1a.b, c1.A);
  connect(yv1.B, h1b.a);
  connect(h1b.b, c1.B);
  connect(yv2.A, h2a.a);
  connect(h2a.b, c2.A);
  connect(yv2.B, h2b.a);
  connect(h2b.b, c2.B);
  connect(c1.A, pt11.process);
  connect(c2.A, pt21.process);
end Test;
"#,
            j1.0,
            j1.1,
            c1_barrel.0,
            c1_barrel.1,
            b.m,
            b.j,
            b.cm,
            self.j2.0,
            self.j2.1,
            c1_rod.0,
            c1_rod.1,
            c2_barrel.0,
            c2_barrel.1,
            j1.0,
            j1.1,
            s.m,
            s.j,
            s.cm,
            tip.0,
            tip.1,
            c2_rod.0,
            c2_rod.1,
            j2.0,
            j2.1,
            self.payload,
            c1.retracted,
            c1.stroke,
            c2.retracted,
            c2.stroke,
            c1.bore,
            c1.rod,
            c1.stroke,
            c2.bore,
            c2.rod,
            c2.stroke,
            c1.retracted,
            c2.retracted,
        )
    }
}

/// The pose every test starts at: boom up 30 degrees, stick 90 degrees
/// down from it.
const BOOM: f64 = 30.0 * PI / 180.0;
const STICK: f64 = BOOM - 90.0 * PI / 180.0;

struct Run {
    session: Session,
    steps: usize,
    stepping: std::time::Duration,
}

impl Run {
    fn start(name: &str) -> Run {
        let rumoca = rumoca().expect("checked by the caller");
        let inputs = [("ref", 0.0), ("run", 0.0), ("cmd1", 0.0), ("cmd2", 0.0)];
        Run {
            session: start_model(&rumoca, name, &ARM.model(BOOM, STICK), &inputs),
            steps: 0,
            stepping: std::time::Duration::ZERO,
        }
    }

    fn set(&mut self, inputs: &[(&str, f64)]) {
        let inputs: Vec<(String, f64)> = inputs.iter().map(|(n, v)| (n.to_string(), *v)).collect();
        self.session.set_inputs(&inputs).unwrap();
    }

    fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.02).round() as usize {
            let started = Instant::now();
            let time = self.session.time;
            self.session
                .step(0.02)
                .unwrap_or_else(|e| panic!("step at {time} s: {e}"));
            self.stepping += started.elapsed();
            self.steps += 1;
        }
    }

    fn get(&mut self, name: &str) -> f64 {
        self.session.values(&[name.to_owned()]).unwrap()[0]
            .unwrap_or_else(|| panic!("{name} is not a variable"))
    }

    /// The pump started: the drive run at full reference.
    fn pump_on(&mut self) {
        self.set(&[("ref", 1.0), ("run", 1.0)]);
        self.run(4.0);
    }
}

fn close(a: f64, b: f64, relative: f64) -> bool {
    (a - b).abs() <= relative * b.abs()
}

#[test]
fn the_arm_starts_at_its_pose_and_sinks_only_by_its_valves_leakage() {
    if rumoca().is_none() {
        return;
    }
    let mut arm = Run::start("arm-hold");
    // Initialisation puts every frame where its constraints say.
    assert!((arm.get("zt3.angle") - BOOM).abs() < 1e-9);
    assert!((arm.get("zt4.angle") - (STICK - BOOM)).abs() < 1e-9);
    let (l1, _, _) = ARM.at(BOOM, STICK);
    assert!((arm.get("zt1.position") - (l1 - ARM.c1.retracted)).abs() < 1e-9);
    assert!((arm.get("stick.a.x") - arm.get("boom.b.x")).abs() < 1e-9);
    arm.run(1.0);
    let boom_1s = arm.get("zt3.angle");
    let stick_1s = arm.get("zt4.angle");
    assert!(
        (boom_1s - BOOM).abs() < 0.05_f64.to_radians(),
        "started in balance, the boom stays: {} deg",
        boom_1s.to_degrees()
    );
    assert!(
        (stick_1s - (STICK - BOOM)).abs() < 0.05_f64.to_radians(),
        "and the stick: {} deg",
        stick_1s.to_degrees()
    );
    // Pump off, valves centred: the cap side of the boom cylinder empties
    // through its valve's lands, and the boom sinks at that flow over the
    // piston's area.
    arm.run(4.0);
    let v = arm.get("c1m.v");
    let inflow = arm.get("yv1.Q_pa") - arm.get("yv1.Q_at");
    let predicted = inflow / ARM.c1.area_a();
    assert!(
        v < 0.0 && v.abs() < 2e-4,
        "it sinks, by under 0.2 mm/s: {v}"
    );
    assert!(
        close(v, predicted, 0.05),
        "at the leakage over the area: {v} m/s, the valve leaks {predicted}"
    );
    let s0 = arm.get("c1m.s");
    arm.run(10.0);
    let s1 = arm.get("c1m.s");
    assert!(
        (s1 - s0) < 0.0 && (s1 - s0).abs() < 2e-3,
        "10 s sink {} mm",
        (s1 - s0) * 1e3
    );
}

#[test]
fn the_pump_builds_pressure_until_the_relief_valve_opens() {
    if rumoca().is_none() {
        return;
    }
    let mut arm = Run::start("arm-relief");
    arm.set(&[("ref", 1.0), ("run", 1.0)]);
    arm.run(0.5);
    let early = arm.get("pt1.pv");
    arm.run(3.5);
    let pv = arm.get("pt1.pv");
    let q_pump = arm.get("pump.Q");
    let q_relief = arm.get("relief.Q");
    let speed = arm.get("motor.n");
    assert!(
        early > 1e5 && early < pv,
        "the pressure rises with the motor: {early} Pa at 0.5 s"
    );
    assert!(
        pv > 180e5 && pv < 195e5,
        "it stops at the cracking pressure plus some override: {} bar",
        pv / 1e5
    );
    // Less what the two closed valves leak, P to T: 0.1 l/min each at
    // 100 bar, nearly 0.2 at this pressure.
    let leak = 2.0 * (0.1 / 60_000.0) * (pv / 100e5);
    assert!(
        close(q_relief + leak, q_pump, 0.005),
        "the pump's flow goes over the relief: {q_relief} of {q_pump}, the valves leak {leak}"
    );
    // A 4-pole 50 Hz motor slips a little under the pump's torque.
    assert!(
        speed > 1440.0 && speed < 1500.0,
        "the motor turns {speed} rpm"
    );
    let flow = 16e-6 * speed / 60.0;
    assert!(
        q_pump < flow && q_pump > 0.9 * flow,
        "the pump delivers its displacement less its leakage: {q_pump} of {flow}"
    );
}

#[test]
fn a_spool_command_moves_the_boom_at_flow_over_area_and_the_geometry_holds() {
    if rumoca().is_none() {
        return;
    }
    let mut arm = Run::start("arm-extend");
    arm.pump_on();
    arm.set(&[("cmd1", 0.6)]);
    arm.run(1.0);
    let s0 = arm.get("c1m.s");
    let mut inflow = 0.0;
    for _ in 0..50 {
        arm.run(0.02);
        inflow += 0.02 * arm.get("h1a.b.m") / RHO;
    }
    let s1 = arm.get("c1m.s");
    let swept = (s1 - s0) * ARM.c1.area_a();
    assert!(
        s1 - s0 > 0.03,
        "the boom cylinder extends: {} mm",
        (s1 - s0) * 1e3
    );
    // Into the cap side; the stroke that flow allows, less what compression
    // of the oil takes as the load changes.
    assert!(
        close(-inflow, swept, 0.03),
        "flow over area: {} l in, {} l swept",
        -inflow * 1e3,
        swept * 1e3
    );
    // The angle sensor agrees with the triangle the cylinder's length makes.
    let l1 = arm.get("zt1.position") + ARM.c1.retracted;
    let angle = arm.get("zt3.angle");
    assert!(
        (angle - ARM.boom_angle(l1)).abs() < 1e-6,
        "J1 reads {angle}, the triangle says {}",
        ARM.boom_angle(l1)
    );
    // Stopped, the cap side carries the arm: the static balance through the
    // geometry, within a few percent (the hoses still settle).
    arm.set(&[("cmd1", 0.0)]);
    arm.run(2.0);
    let boom = arm.get("zt3.angle");
    let stick = boom + arm.get("zt4.angle");
    let (f1, f2) = ARM.holding(boom, stick);
    let force1 = arm.get("c1.F");
    let force2 = arm.get("c2.F");
    assert!(
        close(force1, f1, 0.03),
        "the boom cylinder holds {force1} N, statics say {f1} N"
    );
    assert!(
        close(force2, f2, 0.03),
        "the stick cylinder holds {force2} N, statics say {f2} N"
    );
    let pa = arm.get("c1.pA");
    let pt11 = arm.get("pt11.pv");
    // The closed centre's leakage still raises both chambers by a few bar a
    // second, and the transmitter lags 5 ms behind.
    assert!(
        (pt11 - (pa - P_AMB)).abs() < 1e4,
        "PT-11 reads the cap side, gauge: {pt11} of {pa}"
    );
}

#[test]
fn the_end_stops_hold_against_the_relief_pressure() {
    if rumoca().is_none() {
        return;
    }
    let mut arm = Run::start("arm-stop");
    arm.pump_on();
    arm.set(&[("cmd1", 1.0)]);
    arm.run(6.0);
    let s = arm.get("c1m.s");
    let v = arm.get("c1m.v");
    let pa = arm.get("c1.pA");
    assert!(
        s > ARM.c1.stroke - 1e-3 && s < ARM.c1.stroke + 1e-3,
        "fully out, the stop holds within a millimetre: {s}"
    );
    assert!(v.abs() < 1e-4, "and still: {v}");
    assert!(pa > 170e5, "the cap side comes up to the relief: {pa}");
    arm.set(&[("cmd1", -1.0)]);
    arm.run(10.0);
    let s = arm.get("c1m.s");
    assert!(s > -1e-3 && s < 1e-3, "fully in, held at zero: {s}");
}

#[test]
fn power_falls_from_the_motor_terminals_to_the_oil() {
    if rumoca().is_none() {
        return;
    }
    let mut arm = Run::start("arm-power");
    arm.pump_on();
    let check = |arm: &mut Run, what: &str| {
        let hydraulic = arm.get("pump.P_hyd");
        let shaft = arm.get("motor.P_mech");
        let electrical = arm.get("motor.P_el");
        assert!(
            0.0 < hydraulic && hydraulic < shaft && shaft < electrical,
            "{what}: {hydraulic} W in the oil, {shaft} W on the shaft, {electrical} W drawn"
        );
        // The pump's efficiencies, and a motor near its rated point.
        assert!(hydraulic / shaft > 0.75 && shaft / electrical > 0.8);
    };
    check(&mut arm, "over the relief");
    arm.set(&[("cmd1", 0.8), ("cmd2", 0.5)]);
    arm.run(1.0);
    check(&mut arm, "moving");
}

#[test]
fn two_runs_are_bit_identical_and_a_step_takes_about_a_millisecond() {
    if rumoca().is_none() {
        return;
    }
    let names: Vec<String> = [
        "zt3.angle",
        "zt4.angle",
        "c1.pA",
        "c1.pB",
        "c2.pA",
        "c2.pB",
        "pt1.pv",
        "motor.n",
    ]
    .map(String::from)
    .into();
    let script = |name: &str| {
        let mut arm = Run::start(name);
        let mut seen = vec![];
        for (t, inputs) in [
            (2.0, vec![("ref", 1.0), ("run", 1.0)]),
            (3.0, vec![("cmd1", 0.7), ("cmd2", -0.5)]),
            (2.0, vec![("cmd1", -0.4), ("cmd2", 0.6)]),
            (2.0, vec![("cmd1", 0.0), ("cmd2", 0.0), ("ref", 0.5)]),
        ] {
            arm.set(&inputs);
            for _ in 0..(t / 0.1) as usize {
                arm.run(0.1);
                seen.push(arm.session.values(&names).unwrap());
            }
        }
        let names = arm.session.variable_names().unwrap();
        (
            seen,
            arm.stepping.as_secs_f64() * 1e3 / arm.steps as f64,
            names.len(),
        )
    };
    let (first, ms, variables) = script("arm-same-1");
    let (second, _, _) = script("arm-same-2");
    assert!(
        first == second,
        "the same inputs give the same values, bit for bit"
    );
    eprintln!("the arm: {variables} variables, {ms:.3} ms per 20 ms step");
    assert!(ms < 20.0, "faster than real time: {ms} ms per step");
}

/// One cylinder, its cap side on a 100 bar supply and its rod side shut
/// in, pushing a free mass: the rod side comes up to the cap side's
/// pressure times the area ratio, less ambient on the rod's end.
#[test]
fn a_shut_in_rod_side_intensifies_by_the_area_ratio() {
    let Some(rumoca) = rumoca() else { return };
    let source = r#"
model Test
  PF.Mechanical.Fixed ground;
  PF.Mechanical.LinearActuator ram(L_retracted = 0.8, stroke = 0.5);
  PF.Mechanical.Payload mass(m = 10, g = 0, x0 = 1.0);
  PF.Fluid.Cylinder cyl(bore = 0.08, rod = 0.045, stroke = 0.5);
  PF.Fluid.Supply supply(p_set = 100e5);
  PF.Fluid.Tube hose(G = 5e-6, C = 1e-10);
  PF.Fluid.Tube shut(G = 5e-6, C = 1e-10);
equation
  connect(ground.a, ram.a);
  connect(ram.b, mass.frame);
  cyl.s = ram.s;
  cyl.v = ram.v;
  ram.F = cyl.F;
  connect(supply.port, hose.a);
  connect(hose.b, cyl.A);
  connect(cyl.B, shut.a);
end Test;
"#;
    let mut session = start_model(&rumoca, "intensify", source, &[]);
    for _ in 0..100 {
        session.step(0.02).unwrap();
    }
    let v = |s: &mut Session, n: &str| s.values(&[n.to_owned()]).unwrap()[0].unwrap();
    let (pa, pb, speed) = (
        v(&mut session, "cyl.pA"),
        v(&mut session, "cyl.pB"),
        v(&mut session, "ram.v"),
    );
    let (a, b) = (
        PI / 4.0 * 0.08 * 0.08,
        PI / 4.0 * (0.08 * 0.08 - 0.045 * 0.045),
    );
    let expected = (pa * a - P_AMB * (a - b)) / b;
    assert!(speed.abs() < 1e-4, "the mass comes to rest: {speed}");
    assert!(
        close(pb, expected, 0.01),
        "rod side {} bar, the area ratio says {} bar",
        pb / 1e5,
        expected / 1e5
    );
    assert!(pb > 1.4 * pa, "an 80/45 cylinder intensifies 1.46 times");
}
