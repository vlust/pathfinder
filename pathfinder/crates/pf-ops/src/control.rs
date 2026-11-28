//! Control: a table of loops run as one lockstep participant.
//!
//! A [`Control`] is a table of [`Loop`]s, data as a [`Sequence`](crate::Sequence)
//! is: whoever writes it, a person or the experiment compiler emitting
//! `control.json`, states every slot by name and every gain in the units of
//! the slots it meets. [`run_control`] joins a bus as one lockstep
//! participant and takes every loop once per turn. It knows nothing of what
//! drives the clock: a simulated plant and a fieldbus cycle both commit
//! frames, time is the clock's committed time, and the loops repeat tick for
//! tick on the same frames.
//!
//! # One loop
//!
//! There is one loop type, a chain of fixed blocks, each one switched off by
//! leaving its field out; a block-diagram language is not needed for a
//! position or a pressure loop and is not offered:
//!
//! 1. **Validity guard.** The measurement must be a finite number and, where
//!    the loop names the raw channel it comes from (`valid`), the channel
//!    must be within its band: for a 4–20 mA input NAMUR NE 43's 3.6 to
//!    21 mA, outside which the transmitter or its wiring has failed. A loop
//!    that is enabled when its measurement goes bad trips: it writes its safe
//!    output and its state says why (`measure_low`, `measure_high`,
//!    `measure_lost`), and stays tripped, even once the measurement is good
//!    again, until its enable is written again. A trip that cleared itself
//!    would restart a machine on a flickering wire.
//! 2. **Setpoint rate limit** (`rate`). The working setpoint moves towards the
//!    commanded one by at most `rate` per second of bus time.
//! 3. **PID** (`pid`), in the standard form with gains in engineering units:
//!    `kp` in drive unit per measurement unit, the integral time `ti` and the
//!    derivative time `td` in seconds. The derivative is of the measurement,
//!    not the error, so a setpoint step gives no kick, and is filtered by a
//!    first-order lag of `tf` seconds. The sign of `kp` is the loop's action:
//!    negative for a vent that must open when the pressure is above its
//!    setpoint.
//! 4. **Deadband compensation** (`deadband`). A proportional valve with an
//!    overlapped spool does nothing for commands within `±deadband`; the
//!    loop jumps over it, `u + deadband * sign(u)` for `|u| >= deadband`,
//!    and is linear through zero with twice the slope inside it, so the
//!    output is continuous and a loop at rest does not chatter between the
//!    two edges.
//! 5. **Output limits** (`low`, `high`), with anti-windup by conditional
//!    integration: while the output is at a limit the integral does not grow
//!    further towards it.
//! 6. **Pulse output** (`pulse`), for a drive that is on or off (a solenoid,
//!    a heater): the output, a duty from 0 to 1, is taken at the start of each
//!    cycle of `pulse` seconds and the drive is on for that share of it.
//!
//! # Enable, disable and the safe output
//!
//! A loop runs while its `enable` slot is 1. Disabled, it is in manual: it
//! wrote `safe` to its drive once, on the turn it was disabled or tripped,
//! and then leaves the drive to whoever commands it by hand, and follows it:
//! its `output` shows the drive's value and its working setpoint the
//! measurement. A loop that starts disabled writes nothing, so the drive
//! keeps the value the layout gave it. Enabling is bumpless: the working
//! setpoint starts at the measurement, so the error is zero, and the
//! integral starts at what makes the output the drive's value at that
//! moment; the rate limit then takes the working setpoint to the commanded
//! one. While a loop runs it owns its drive: it writes the drive whenever its
//! output differs from the slot or someone else wrote it, and counts that
//! as `contested`, naming the writer on stderr the first time.
//!
//! # Slots
//!
//! Each loop has the slots [`Loop::slots`] lays out, named `ctl/<name>.<field>`:
//! `setpoint` (commanded, the measurement's unit), `enable` (commanded,
//! 0 or 1), and, written by the loop on every turn, `working` (the rate-limited
//! setpoint), `measure` (the measurement as the loop took it), `error`
//! (`working - measure`), `output` (the drive's unit; a duty for a pulse
//! drive) and `state` (an enum of [`STATES`]). Disabled, `error` is the
//! commanded setpoint less the measurement: what enabling would close.
//!
//! # Its place in the tick
//!
//! The participant reads the bus's current values, not the committed frame:
//! it runs after the readings of this tick are signals and before the
//! commands go down. In a simulated run the phases are the sequence (0), the
//! drivers up (1, model to channels), the scaling up (2, channels to
//! signals), control (3), the scaling down (4, signals to channels) and the
//! drivers down (5, channels to the model's inputs), and the plant steps
//! once all have handed their turn back. So a reading of the state committed
//! at tick `k` gives a command that the model's inputs hold for the step
//! from `k` to `k + 1`: no tick of transport delay, only the sample and hold
//! of one step, as a PLC that reads its inputs, computes and writes its
//! outputs in one cycle. A setpoint a sequence writes at phase 0 of tick `k`
//! is taken by the loop in the same tick. On real hardware the fieldbus
//! cycle is the clock and the order is the same.

use std::collections::HashMap;
use std::path::Path;

use pf_bus::{Bus, Error as BusError, Kind, Participant, Role, Slot, SlotId};
use serde::{Deserialize, Serialize};

use crate::{writer_name, End, Error, Result, Stop, Watch, POLL};

/// A table of loops, as `control.json` holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub loops: Vec<Loop>,
}

/// One loop: what it measures, what it drives, and the blocks between.
///
/// Every number is in the unit of the slot it meets: `setpoint`, `rate` and
/// the `valid` band of the measurement in the measurement's or the channel's
/// unit, `safe`, `deadband` and the limits in the drive's. Optional blocks
/// are absent fields, never a kind beside the fields: the table is read back
/// by the `pf` binary, whose `serde_json` has `arbitrary_precision` on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loop {
    /// The loop's name, the `<name>` of its slots.
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doc: String,
    /// The slot the measurement is read from: `sig/ZT-1.actual`.
    pub measure: String,
    /// The measurement's unit, which the setpoint, working setpoint and
    /// error are in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// The slot the output is written to: `sig/YV-1.set`.
    pub drive: String,
    /// The drive's unit, which the output, limits, deadband and safe value
    /// are in; empty for a pulse drive's duty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output_unit: String,
    /// The raw channel the measurement comes from and the band it must be
    /// in; no guard but a finite measurement when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid: Option<Band>,
    pub pid: Pid,
    /// The output's least value.
    pub low: f64,
    /// The output's greatest value.
    pub high: f64,
    /// How fast the working setpoint follows the commanded one, per second;
    /// at once when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<f64>,
    /// The drive's deadband the output jumps over; none when 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub deadband: f64,
    /// What the drive is set to when the loop is disabled or trips.
    pub safe: f64,
    /// For a drive that is on or off: the cycle, in seconds, over which the
    /// output is a duty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pulse: Option<f64>,
    /// The setpoint the bus starts with.
    #[serde(default)]
    pub setpoint: f64,
    /// Whether the loop starts enabled.
    #[serde(default)]
    pub enabled: bool,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// A raw slot and the band it must be within.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Band {
    pub slot: String,
    pub low: f64,
    pub high: f64,
}

/// The PID's gains.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pid {
    /// Drive unit per measurement unit; its sign is the loop's action.
    pub kp: f64,
    /// The integral time in seconds; no integral when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ti: Option<f64>,
    /// The derivative time in seconds; no derivative when 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub td: f64,
    /// The derivative's filter time constant in seconds.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tf: f64,
}

/// A loop's states, in the order of its `state` slot's labels.
pub const STATES: [&str; 6] = [
    "off",
    "on",
    "limited",
    "measure_low",
    "measure_high",
    "measure_lost",
];

/// What a loop is doing, as its `state` slot shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Disabled: in manual, following its drive.
    Off,
    /// Running, its output within its limits.
    On,
    /// Running, its output at a limit.
    Limited,
    /// Tripped or held off: the raw channel is below its band.
    MeasureLow,
    /// Tripped or held off: the raw channel is above its band.
    MeasureHigh,
    /// Tripped or held off: the measurement is not a number.
    MeasureLost,
}

impl State {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        STATES[self.index()]
    }

    fn running(self) -> bool {
        matches!(self, State::On | State::Limited)
    }
}

/// The fields of a loop's slots, in layout order.
pub const FIELDS: [&str; 7] = [
    "setpoint", "enable", "working", "measure", "error", "output", "state",
];

impl Loop {
    /// The name of this loop's slot for `field`, one of [`FIELDS`].
    pub fn slot(&self, field: &str) -> String {
        format!("ctl/{}.{field}", self.name)
    }

    /// The slots this loop publishes, in the order of [`FIELDS`], for a
    /// layout: what a recorder records, a gateway serves and a sequence
    /// sets and expects.
    pub fn slots(&self) -> Vec<Slot> {
        let real = |field: &str, unit: &str, initial: f64, doc: String| Slot {
            name: self.slot(field),
            kind: Kind::Real,
            unit: unit.to_owned(),
            initial,
            doc,
        };
        let n = &self.name;
        let duty = self.pulse.is_some();
        vec![
            real(
                "setpoint",
                &self.unit,
                self.setpoint,
                format!("loop {n}: setpoint commanded"),
            ),
            Slot {
                name: self.slot("enable"),
                kind: Kind::Bool,
                unit: String::new(),
                initial: f64::from(u8::from(self.enabled)),
                doc: format!("loop {n}: enable commanded, 1 running, 0 manual"),
            },
            real(
                "working",
                &self.unit,
                f64::NAN,
                format!("loop {n}: working setpoint, rate limited"),
            ),
            real(
                "measure",
                &self.unit,
                f64::NAN,
                format!("loop {n}: measurement from {}", self.measure),
            ),
            real(
                "error",
                &self.unit,
                f64::NAN,
                format!("loop {n}: working setpoint less measurement"),
            ),
            real(
                "output",
                &self.output_unit,
                f64::NAN,
                if duty {
                    format!("loop {n}: duty 0 to 1 pulsed to {}", self.drive)
                } else {
                    format!("loop {n}: output to {}", self.drive)
                },
            ),
            Slot {
                name: self.slot("state"),
                kind: Kind::Enum {
                    labels: STATES.iter().map(|s| s.to_string()).collect(),
                },
                unit: String::new(),
                initial: 0.0,
                doc: format!("loop {n}: what it is doing"),
            },
        ]
    }

    /// Whether the loop's numbers make sense, as a sentence when they do not.
    pub fn check(&self) -> Result<(), String> {
        let finite = |what: &str, v: f64| {
            if v.is_finite() {
                Ok(())
            } else {
                Err(format!("{what} {v} is not a finite number"))
            }
        };
        let positive = |what: &str, v: f64| {
            if v.is_finite() && v > 0.0 {
                Ok(())
            } else {
                Err(format!("{what} {v} is not a positive number"))
            }
        };
        if self.name.is_empty()
            || self
                .name
                .contains(|c: char| c == '/' || c == '.' || c.is_whitespace())
        {
            return Err(format!(
                "a loop's name is one word of its slots, without /, . or spaces; got {:?}",
                self.name
            ));
        }
        finite("kp", self.pid.kp)?;
        if self.pid.kp == 0.0 {
            return Err("kp is 0: the loop would do nothing".into());
        }
        if let Some(ti) = self.pid.ti {
            positive("ti", ti)?;
        }
        if self.pid.td < 0.0 || !self.pid.td.is_finite() {
            return Err(format!("td {} is not a time 0 or more", self.pid.td));
        }
        if self.pid.tf < 0.0 || !self.pid.tf.is_finite() {
            return Err(format!("tf {} is not a time 0 or more", self.pid.tf));
        }
        finite("low", self.low)?;
        finite("high", self.high)?;
        if self.low >= self.high {
            return Err(format!(
                "the output limits are empty: low {} is not below high {}",
                self.low, self.high
            ));
        }
        finite("safe", self.safe)?;
        if self.safe < self.low || self.safe > self.high {
            return Err(format!(
                "the safe output {} is outside the limits {} to {}",
                self.safe, self.low, self.high
            ));
        }
        if let Some(rate) = self.rate {
            positive("rate", rate)?;
        }
        if self.deadband < 0.0 || !self.deadband.is_finite() {
            return Err(format!("deadband {} is not 0 or more", self.deadband));
        }
        if let Some(p) = self.pulse {
            positive("pulse", p)?;
            if self.low < 0.0 || self.high > 1.0 {
                return Err(format!(
                    "a pulse output is a duty: its limits {} to {} must be within 0 to 1",
                    self.low, self.high
                ));
            }
            if self.safe != 0.0 && self.safe != 1.0 {
                return Err(format!(
                    "a pulse drive is on or off: its safe output is 0 or 1, not {}",
                    self.safe
                ));
            }
            if self.deadband != 0.0 {
                return Err("a pulse drive has no deadband to compensate".into());
            }
        }
        finite("setpoint", self.setpoint)?;
        if let Some(b) = &self.valid {
            finite("the valid band's low", b.low)?;
            finite("the valid band's high", b.high)?;
            if b.low >= b.high {
                return Err(format!(
                    "the valid band on {} is empty: {} is not below {}",
                    b.slot, b.low, b.high
                ));
            }
        }
        Ok(())
    }
}

/// Deadband compensation: jumps over `±db`, linear with twice the slope
/// inside it, so continuous and odd.
pub fn compensate(u: f64, db: f64) -> f64 {
    if db <= 0.0 {
        u
    } else if u.abs() >= db {
        u + db * u.signum()
    } else {
        2.0 * u
    }
}

/// The inverse of [`compensate`]: the command that gives output `y`.
pub fn uncompensate(y: f64, db: f64) -> f64 {
    if db <= 0.0 {
        y
    } else if y.abs() >= 2.0 * db {
        y - db * y.signum()
    } else {
        y / 2.0
    }
}

/// What one loop reads on a turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inputs {
    /// Bus time, seconds.
    pub time: f64,
    pub setpoint: f64,
    pub enable: bool,
    /// The enable slot's write count, so a write of the same value re-arms
    /// a trip.
    pub enable_version: u64,
    pub measure: f64,
    /// The raw channel, where the loop guards one.
    pub raw: Option<f64>,
    /// The drive's current value.
    pub drive: f64,
}

/// What one loop computed on a turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outputs {
    pub working: f64,
    pub error: f64,
    pub output: f64,
    pub state: State,
    /// What to write to the drive this turn, if anything.
    pub drive: Option<f64>,
}

/// A loop's memory between turns.
#[derive(Debug, Clone, PartialEq)]
pub struct Kernel {
    last_time: Option<f64>,
    last_measure: Option<f64>,
    working: f64,
    integral: f64,
    derivative: f64,
    state: State,
    /// The trip's state and the enable version it tripped at.
    trip: Option<(State, u64)>,
    /// Start and on-time of the pulse cycle under way.
    cycle: Option<(f64, f64)>,
}

impl Default for Kernel {
    fn default() -> Kernel {
        Kernel::new()
    }
}

impl Kernel {
    pub fn new() -> Kernel {
        Kernel {
            last_time: None,
            last_measure: None,
            working: f64::NAN,
            integral: 0.0,
            derivative: 0.0,
            state: State::Off,
            trip: None,
            cycle: None,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// Why the measurement cannot be used, if it cannot.
    fn bad(l: &Loop, i: &Inputs) -> Option<State> {
        if !i.measure.is_finite() {
            return Some(State::MeasureLost);
        }
        match (&l.valid, i.raw) {
            (Some(_), None) => Some(State::MeasureLost),
            (Some(_), Some(r)) if !r.is_finite() => Some(State::MeasureLost),
            (Some(b), Some(r)) if r < b.low => Some(State::MeasureLow),
            (Some(b), Some(r)) if r > b.high => Some(State::MeasureHigh),
            _ => None,
        }
    }

    /// One turn of loop `l` on `i`.
    pub fn turn(&mut self, l: &Loop, i: &Inputs) -> Outputs {
        let dt = match self.last_time {
            Some(t) if i.time.is_finite() && i.time > t => i.time - t,
            _ => 0.0,
        };
        if i.time.is_finite() {
            self.last_time = Some(i.time);
        }
        let was_running = self.state.running();
        let bad = Kernel::bad(l, i);
        // A trip clears only when the enable is written again.
        if let Some((_, version)) = self.trip {
            if i.enable_version != version {
                self.trip = None;
            }
        }
        if let (Some(why), true, None) = (bad, i.enable, self.trip) {
            self.trip = Some((why, i.enable_version));
        }
        let held = self.trip.map(|(s, _)| s).or(bad);
        let run = i.enable && held.is_none();
        let out = if run {
            let mut dt = dt;
            if !was_running {
                // The turn it is enabled on computes from where things are,
                // with no time passed: the output is the drive's exactly.
                dt = 0.0;
                // Bumpless: from the measurement and the drive as they are.
                self.working = i.measure;
                self.derivative = 0.0;
                let from = if l.pulse.is_some() {
                    i.drive
                } else {
                    uncompensate(i.drive, l.deadband)
                };
                self.integral = if from.is_finite() { from } else { l.safe };
                self.integral = self.integral.clamp(l.low, l.high);
                self.cycle = None;
            }
            self.working = match l.rate {
                Some(rate) => {
                    let step = rate * dt;
                    self.working + (i.setpoint - self.working).clamp(-step, step)
                }
                None => i.setpoint,
            };
            let error = self.working - i.measure;
            let kp = l.pid.kp;
            let p = kp * error;
            if l.pid.td > 0.0 && dt > 0.0 {
                if let Some(m0) = self.last_measure {
                    let tf = l.pid.tf;
                    self.derivative = tf / (tf + dt) * self.derivative
                        - kp * l.pid.td / (tf + dt) * (i.measure - m0);
                }
            }
            let di = match l.pid.ti {
                Some(ti) => kp * dt / ti * error,
                None => 0.0,
            };
            let shape = |integral: f64| {
                let u = p + integral + self.derivative;
                let y = if l.pulse.is_some() {
                    u
                } else {
                    compensate(u, l.deadband)
                };
                y.clamp(l.low, l.high)
            };
            let mut output = shape(self.integral + di);
            // Conditional integration: no growth further into a limit.
            let into_high = output >= l.high && di > 0.0;
            let into_low = output <= l.low && di < 0.0;
            if !(into_high || into_low) {
                self.integral += di;
            } else {
                output = shape(self.integral);
            }
            self.state = if output >= l.high || output <= l.low {
                State::Limited
            } else {
                State::On
            };
            let drive = match l.pulse {
                Some(period) => {
                    // A cycle ends a hair early, so a tick at its end in
                    // bus time starts the next one rather than running on.
                    let eps = 1e-9 * period;
                    let due = match self.cycle {
                        None => Some(i.time),
                        Some((start, _)) if i.time - start + eps >= period => {
                            Some(start + period * ((i.time - start + eps) / period).floor())
                        }
                        Some(_) => None,
                    };
                    if let Some(start) = due {
                        self.cycle = Some((start, output * period));
                    }
                    let (start, on) = self.cycle.expect("set above");
                    if i.time - start + eps < on {
                        1.0
                    } else {
                        0.0
                    }
                }
                None => output,
            };
            Outputs {
                working: self.working,
                error,
                output,
                state: self.state,
                drive: Some(drive),
            }
        } else {
            self.state = held.unwrap_or(State::Off);
            self.working = i.measure;
            self.cycle = None;
            Outputs {
                working: i.measure,
                error: i.setpoint - i.measure,
                output: if was_running { l.safe } else { i.drive },
                state: self.state,
                drive: was_running.then_some(l.safe),
            }
        };
        self.last_measure = i.measure.is_finite().then_some(i.measure);
        out
    }
}

/// What the control loop did, and why it ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ControlStats {
    pub turns: u64,
    /// Ticks committed that it had no turn on.
    pub skipped: u64,
    /// Writes by someone else to a drive a running loop owns.
    pub contested: u64,
    /// Trips, over all loops.
    pub trips: u64,
    pub ended: End,
}

/// One loop's slots on the bus.
struct Wired {
    setpoint: SlotId,
    enable: SlotId,
    working: SlotId,
    measure_out: SlotId,
    error: SlotId,
    output: SlotId,
    state: SlotId,
    measure: SlotId,
    raw: Option<SlotId>,
    drive: SlotId,
}

fn wire(bus: &Bus, l: &Loop) -> Result<Wired, String> {
    let need = |name: &str, what: &str| {
        bus.slot(name)
            .ok_or_else(|| format!("the bus has no slot {name:?} ({what})"))
    };
    Ok(Wired {
        setpoint: need(&l.slot("setpoint"), "its setpoint")?,
        enable: need(&l.slot("enable"), "its enable")?,
        working: need(&l.slot("working"), "its working setpoint")?,
        measure_out: need(&l.slot("measure"), "its measurement as taken")?,
        error: need(&l.slot("error"), "its error")?,
        output: need(&l.slot("output"), "its output")?,
        state: need(&l.slot("state"), "its state")?,
        measure: need(&l.measure, "the measurement")?,
        raw: match &l.valid {
            Some(b) => Some(need(&b.slot, "the raw channel it guards")?),
            None => None,
        },
        drive: need(&l.drive, "the drive")?,
    })
}

/// Refuses a table that cannot run on `bus` as written, naming the loop:
/// numbers that make no sense, a slot the bus does not have, two loops of
/// one name or on one drive.
pub fn check(bus: &Bus, control: &Control) -> Result<()> {
    let fail = |l: &Loop, message: String| Error::Control {
        name: l.name.clone(),
        message,
    };
    let mut names = HashMap::new();
    let mut drives = HashMap::new();
    for l in &control.loops {
        l.check().map_err(|m| fail(l, m))?;
        if let Some(other) = names.insert(l.name.as_str(), l) {
            return Err(fail(
                l,
                format!("there are two loops named {:?}", other.name),
            ));
        }
        if let Some(other) = drives.insert(l.drive.as_str(), l) {
            return Err(fail(
                l,
                format!("loop {} drives {} as well", other.name, l.drive),
            ));
        }
        wire(bus, l).map_err(|m| fail(l, m))?;
    }
    Ok(())
}

/// Joins the bus at `bus_path` as `name`, a lockstep participant of `phase`,
/// and takes every loop of `control` once per turn until `stop` is set, the
/// bus is superseded or the clock has left. The table is checked against
/// the bus before it joins.
pub fn run_control(
    bus_path: &Path,
    name: &str,
    phase: u8,
    control: &Control,
    stop: &Stop,
) -> Result<ControlStats> {
    let bus = Bus::open(bus_path)?;
    check(&bus, control)?;
    let wired: Vec<Wired> = control
        .loops
        .iter()
        .map(|l| wire(&bus, l).expect("checked"))
        .collect();
    let me = bus.join(name, Role::Lockstep { phase })?;
    let mut kernels = vec![Kernel::new(); control.loops.len()];
    let mut reported = vec![false; control.loops.len()];
    // The drive's version after this participant's last write, per loop.
    let mut mine: Vec<Option<u64>> = vec![None; control.loops.len()];
    let mut stats = ControlStats {
        turns: 0,
        skipped: 0,
        contested: 0,
        trips: 0,
        ended: End::Stopped,
    };
    let mut watch = Watch::default();
    loop {
        if stop.is_stopped() {
            stats.ended = End::Stopped;
            break;
        }
        let turn = match me.wait_turn(POLL) {
            Ok(turn) => turn,
            Err(BusError::Timeout { .. }) => match watch.end(&bus, Some(stop)) {
                Some(end) => {
                    stats.ended = end;
                    break;
                }
                None => continue,
            },
            Err(BusError::Superseded { .. }) => {
                stats.ended = End::Superseded;
                break;
            }
            Err(e) => return Err(e.into()),
        };
        stats.turns += 1;
        stats.skipped += turn.skipped;
        let time = if turn.time.is_finite() {
            turn.time
        } else {
            bus.latest().map_or(f64::NAN, |(_, t)| t)
        };
        for (k, (l, w)) in control.loops.iter().zip(&wired).enumerate() {
            take(
                &bus,
                &me,
                l,
                w,
                &mut kernels[k],
                time,
                &mut mine[k],
                &mut reported[k],
                &mut stats,
            );
        }
        me.done(turn)?;
    }
    Ok(stats)
}

#[allow(clippy::too_many_arguments)]
fn take(
    bus: &Bus,
    me: &Participant,
    l: &Loop,
    w: &Wired,
    kernel: &mut Kernel,
    time: f64,
    mine: &mut Option<u64>,
    reported: &mut bool,
    stats: &mut ControlStats,
) {
    let enable = bus.read(w.enable);
    let drive = bus.read(w.drive);
    let inputs = Inputs {
        time,
        setpoint: bus.read(w.setpoint).value,
        enable: enable.value >= 0.5,
        enable_version: enable.version,
        measure: bus.read(w.measure).value,
        raw: w.raw.map(|r| bus.read(r).value),
        drive: drive.value,
    };
    let was = kernel.state();
    let out = kernel.turn(l, &inputs);
    if out.state != was
        && matches!(
            out.state,
            State::MeasureLow | State::MeasureHigh | State::MeasureLost
        )
        && was.running()
    {
        stats.trips += 1;
        eprintln!(
            "control: loop {} tripped at {time} s: {} ({} = {}{})",
            l.name,
            out.state.label(),
            l.measure,
            inputs.measure,
            inputs.raw.map(|r| format!(", raw {r}")).unwrap_or_default()
        );
    }
    if let Some(v) = out.drive {
        let contested = mine.is_some_and(|m| m != drive.version) && drive.source != me.id();
        if contested && was.running() {
            stats.contested += 1;
            if !*reported {
                *reported = true;
                let names: HashMap<u64, String> = bus
                    .participants()
                    .into_iter()
                    .map(|p| (p.id, p.name))
                    .collect();
                eprintln!(
                    "control: loop {}: {} wrote its drive {} at tick {} while it ran; the loop writes it again",
                    l.name,
                    writer_name(&names, drive.source),
                    l.drive,
                    drive.tick
                );
            }
        }
        if contested || drive.value != v || mine.is_none() {
            me.write(w.drive, v);
        }
        *mine = Some(bus.read(w.drive).version);
    } else {
        *mine = None;
    }
    me.write(w.working, out.working);
    me.write(w.measure_out, inputs.measure);
    me.write(w.error, out.error);
    me.write(w.output, out.output);
    me.write(w.state, out.state.index() as f64);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arm() -> Loop {
        Loop {
            name: "boom".into(),
            doc: String::new(),
            measure: "sig/ZT-1.actual".into(),
            unit: "mm".into(),
            drive: "sig/YV-1.set".into(),
            output_unit: "V".into(),
            valid: None,
            pid: Pid {
                kp: 0.1,
                ti: None,
                td: 0.0,
                tf: 0.0,
            },
            low: -10.0,
            high: 10.0,
            rate: None,
            deadband: 0.0,
            safe: 0.0,
            pulse: None,
            setpoint: 0.0,
            enabled: false,
        }
    }

    fn at(time: f64, setpoint: f64, measure: f64) -> Inputs {
        Inputs {
            time,
            setpoint,
            enable: true,
            enable_version: 1,
            measure,
            raw: None,
            drive: 0.0,
        }
    }

    #[test]
    fn proportional_alone_is_kp_times_the_error_in_engineering_units() {
        let l = arm();
        let mut k = Kernel::new();
        let o = k.turn(&l, &at(0.0, 300.0, 250.0));
        // 0.1 V/mm on 50 mm.
        assert_eq!(o.output, 5.0);
        assert_eq!(o.error, 50.0);
        assert_eq!(o.state, State::On);
        assert_eq!(o.drive, Some(5.0));
    }

    #[test]
    fn the_output_is_held_within_its_limits_and_says_so() {
        let l = arm();
        let mut k = Kernel::new();
        let o = k.turn(&l, &at(0.0, 300.0, 0.0));
        assert_eq!(o.output, 10.0);
        assert_eq!(o.state, State::Limited);
        let o = k.turn(&l, &at(0.1, -300.0, 0.0));
        assert_eq!(o.output, -10.0);
        assert_eq!(o.state, State::Limited);
    }

    #[test]
    fn the_integral_takes_ti_to_repeat_the_proportional_action() {
        let mut l = arm();
        l.pid.ti = Some(2.0);
        let mut k = Kernel::new();
        k.turn(&l, &at(0.0, 10.0, 0.0));
        let mut o = None;
        for n in 1..=200 {
            o = Some(k.turn(&l, &at(n as f64 * 0.01, 10.0, 0.0)));
        }
        // After ti the integral has added kp * e once more.
        let o = o.unwrap();
        assert!((o.output - 2.0).abs() < 1e-9, "{}", o.output);
    }

    #[test]
    fn anti_windup_stops_the_integral_at_a_limit_so_it_recovers_at_once() {
        let mut l = arm();
        l.pid.ti = Some(0.5);
        let mut k = Kernel::new();
        // Saturated for a long while.
        for n in 0..1000 {
            k.turn(&l, &at(n as f64 * 0.01, 1000.0, 0.0));
        }
        assert!(
            k.integral <= l.high,
            "the integral stayed bounded: {}",
            k.integral
        );
        // The error reverses: the output leaves the limit on the next turn.
        let o = k.turn(&l, &at(10.01, -1.0, 0.0));
        assert!(o.output < l.high, "{}", o.output);
    }

    #[test]
    fn the_derivative_is_of_the_measurement_and_filtered() {
        let mut l = arm();
        l.pid.td = 0.5;
        l.pid.tf = 0.05;
        let mut k = Kernel::new();
        k.turn(&l, &at(0.0, 0.0, 0.0));
        // A setpoint step: no kick.
        let o = k.turn(&l, &at(0.01, 20.0, 0.0));
        assert!((o.output - 2.0).abs() < 1e-12, "only kp * e: {}", o.output);
        // A measurement step of 1 mm: a kick against it, through the lag.
        let o = k.turn(&l, &at(0.02, 20.0, 1.0));
        let p = 0.1 * 19.0;
        let d = -0.1 * 0.5 / (0.05 + 0.01) * 1.0;
        assert!((o.output - (p + d)).abs() < 1e-12, "{}", o.output);
        // And decays with tf.
        let o = k.turn(&l, &at(0.03, 20.0, 1.0));
        let d2 = 0.05 / 0.06 * d;
        assert!((o.output - (p + d2)).abs() < 1e-12, "{}", o.output);
    }

    #[test]
    fn the_setpoint_is_rate_limited_from_the_measurement_at_enable() {
        let mut l = arm();
        l.rate = Some(100.0);
        let mut k = Kernel::new();
        let o = k.turn(&l, &at(0.0, 300.0, 50.0));
        assert_eq!(o.working, 50.0, "no time has passed");
        let o = k.turn(&l, &at(0.5, 300.0, 50.0));
        assert!((o.working - 100.0).abs() < 1e-9);
        let o = k.turn(&l, &at(3.5, 300.0, 50.0));
        assert_eq!(o.working, 300.0, "it stops at the setpoint");
    }

    #[test]
    fn deadband_compensation_is_continuous_and_inverts() {
        for u in [-3.0, -0.4, -0.2, 0.0, 0.1, 0.4, 0.5, 7.0] {
            let y = compensate(u, 0.4);
            assert!((uncompensate(y, 0.4) - u).abs() < 1e-12, "{u}");
        }
        assert_eq!(compensate(0.5, 0.4), 0.9);
        assert_eq!(compensate(-0.5, 0.4), -0.9);
        assert_eq!(compensate(0.2, 0.4), 0.4);
        assert_eq!(compensate(0.0, 0.4), 0.0);
        let mut l = arm();
        l.deadband = 0.4;
        let mut k = Kernel::new();
        let o = k.turn(&l, &at(0.0, 10.0, 0.0));
        assert!((o.output - 1.4).abs() < 1e-12, "{}", o.output);
    }

    #[test]
    fn disabling_writes_the_safe_output_once_and_then_follows_the_drive() {
        let mut l = arm();
        l.safe = -1.0;
        let mut k = Kernel::new();
        k.turn(&l, &at(0.0, 10.0, 0.0));
        let mut off = at(0.1, 10.0, 0.0);
        off.enable = false;
        let o = k.turn(&l, &off);
        assert_eq!(o.state, State::Off);
        assert_eq!(o.drive, Some(-1.0));
        assert_eq!(o.output, -1.0);
        off.drive = 3.0;
        off.time = 0.2;
        let o = k.turn(&l, &off);
        assert_eq!(o.drive, None, "manual: the drive is the operator's");
        assert_eq!(o.output, 3.0, "and the loop shows it");
        assert_eq!(
            o.working, 0.0,
            "the working setpoint follows the measurement"
        );
    }

    #[test]
    fn a_loop_that_starts_disabled_writes_nothing() {
        let l = arm();
        let mut k = Kernel::new();
        let mut i = at(0.0, 10.0, 0.0);
        i.enable = false;
        assert_eq!(k.turn(&l, &i).drive, None);
    }

    #[test]
    fn enabling_is_bumpless_from_the_drive_as_it_is() {
        let mut l = arm();
        l.pid.ti = Some(1.0);
        l.deadband = 0.4;
        l.rate = Some(10.0);
        let mut k = Kernel::new();
        let mut i = at(0.0, 100.0, 40.0);
        i.enable = false;
        i.drive = 2.5;
        k.turn(&l, &i);
        i.enable = true;
        i.time = 0.02;
        let o = k.turn(&l, &i);
        assert!((o.output - 2.5).abs() < 1e-12, "no bump: {}", o.output);
        assert_eq!(o.working, 40.0);
        // The ramp then moves 0.2 mm a turn and the PID acts on that.
        i.time = 0.04;
        let o = k.turn(&l, &i);
        let expected = compensate(uncompensate(2.5, 0.4) + 0.1 * 0.2 + 0.1 * 0.02 * 0.2, 0.4);
        assert!(
            (o.output - expected).abs() < 1e-9,
            "{} vs {expected}",
            o.output
        );
    }

    #[test]
    fn a_bad_measurement_trips_the_loop_until_enable_is_written_again() {
        let mut l = arm();
        l.safe = 0.0;
        l.valid = Some(Band {
            slot: "ch/K1.in1.actual".into(),
            low: 0.0036,
            high: 0.021,
        });
        let mut k = Kernel::new();
        let mut i = at(0.0, 10.0, 0.0);
        i.raw = Some(0.012);
        assert_eq!(k.turn(&l, &i).state, State::On);
        // A broken wire: 0 mA.
        i.raw = Some(0.0);
        i.time = 0.1;
        let o = k.turn(&l, &i);
        assert_eq!(o.state, State::MeasureLow);
        assert_eq!(o.drive, Some(0.0), "the safe output, once");
        // The wire is mended; the loop stays tripped.
        i.raw = Some(0.012);
        i.time = 0.2;
        let o = k.turn(&l, &i);
        assert_eq!(o.state, State::MeasureLow, "a trip holds");
        assert_eq!(o.drive, None);
        // The operator enables it again.
        i.enable_version = 2;
        i.time = 0.3;
        assert_eq!(k.turn(&l, &i).state, State::On);
        // Over range and not a number.
        i.raw = Some(0.022);
        i.time = 0.4;
        assert_eq!(k.turn(&l, &i).state, State::MeasureHigh);
        i.enable_version = 3;
        i.raw = Some(0.012);
        i.measure = f64::NAN;
        i.time = 0.5;
        assert_eq!(k.turn(&l, &i).state, State::MeasureLost);
    }

    #[test]
    fn a_disabled_loop_shows_why_it_could_not_run() {
        let mut l = arm();
        l.valid = Some(Band {
            slot: "ch/K1.in1.actual".into(),
            low: 0.0036,
            high: 0.021,
        });
        let mut k = Kernel::new();
        let mut i = at(0.0, 10.0, 0.0);
        i.enable = false;
        i.raw = Some(0.001);
        let o = k.turn(&l, &i);
        assert_eq!(o.state, State::MeasureLow);
        assert_eq!(o.drive, None, "it never ran, so it writes nothing");
        i.raw = Some(0.01);
        assert_eq!(k.turn(&l, &i).state, State::Off, "nothing latched");
    }

    #[test]
    fn a_pulse_drive_is_on_for_the_duty_of_each_cycle() {
        let mut l = arm();
        l.pulse = Some(1.0);
        l.low = 0.0;
        l.high = 1.0;
        l.pid.kp = 0.01;
        let mut k = Kernel::new();
        // Duty 0.3 throughout: 30 of every 100 ticks on.
        let mut on = 0;
        for n in 0..300 {
            let o = k.turn(&l, &at(n as f64 * 0.01, 30.0, 0.0));
            assert!((o.output - 0.3).abs() < 1e-12);
            on += o.drive.unwrap() as i32;
        }
        assert_eq!(on, 90);
    }

    #[test]
    fn nonsense_is_refused_in_words() {
        let mut l = arm();
        l.low = 5.0;
        l.high = 5.0;
        assert!(l.check().unwrap_err().contains("limits are empty"));
        let mut l = arm();
        l.safe = 20.0;
        assert!(l.check().unwrap_err().contains("outside the limits"));
        let mut l = arm();
        l.name = "a.b".into();
        assert!(l.check().is_err());
        let mut l = arm();
        l.pulse = Some(1.0);
        assert!(l.check().unwrap_err().contains("duty"));
    }

    #[test]
    fn the_table_reads_back_what_it_wrote() {
        let mut l = arm();
        l.pid.ti = Some(1.5);
        l.valid = Some(Band {
            slot: "ch/x".into(),
            low: 0.0036,
            high: 0.021,
        });
        let c = Control { loops: vec![l] };
        let text = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<Control>(&text).unwrap(), c);
    }
}
