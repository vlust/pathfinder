//! A predefined sequence: the steps an operator would take by hand, written
//! down as data, and the player that takes them on the bus.
//!
//! A [`Sequence`] is a contract between whoever writes it, a person or an
//! experiment compiler emitting `sequence.json`, and the player. Its steps
//! set slots, wait, wait for a condition, and expect conditions to hold now
//! or throughout a while; a mark only puts text in the record. Conditions
//! are values on named slots, never expressions in strings, so every slot a
//! sequence touches is known before it runs: one the bus does not have is
//! refused, by step, before the player joins.
//!
//! The player is a lockstep participant, by default at phase 0, ahead of
//! every map. On each turn it reads the frame of that tick, which is exactly
//! what a recorder writes for the tick, takes every step that needs no
//! further tick, and hands the turn back at the first that does. A `set` on
//! tick `k` is stamped `k` and is in frame `k + 1`; an expectation right
//! after it in the same turn still reads frame `k`. Durations are bus time,
//! the clock's committed time, so a run against a simulation gives the same
//! ticks every time.
//!
//! A failed expectation or a timed-out `until` ends the run unless the step
//! says to go on. The `finally` steps run after the main ones however those
//! ended, short of losing the bus: they are where a sequence puts the plant
//! back in a safe state. When the last step is taken the player leaves the
//! bus; what the rest of the system then does is its caller's business.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pf_bus::{Bus, Error as BusError, Participant, Role};
use serde::{Deserialize, Serialize};

use crate::{io, End, Error, Result, Stop, Watch, POLL};

/// A predefined sequence of steps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sequence {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doc: String,
    pub steps: Vec<Step>,
    /// Steps taken after `steps` however they ended, unless the bus is gone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub finally: Vec<Step>,
}

/// One step. Durations are seconds of bus time.
///
/// Written as `{"set": {"slot": …, "value": …}}`, the step's kind as the one
/// key, as a condition is. A kind beside the fields (`"do": "set"`) cannot be
/// read back once `serde_json`'s `arbitrary_precision` is on, which the
/// evaluator's dependencies turn on for the whole `pf` binary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    /// Writes `value` to `slot`.
    Set { slot: String, value: f64 },
    /// Waits `seconds`.
    Wait { seconds: f64 },
    /// Waits until `condition` holds, for at most `timeout` seconds.
    Until {
        condition: Condition,
        timeout: f64,
        #[serde(default)]
        on_timeout: OnTimeout,
    },
    /// Expects `condition` to hold now.
    Expect {
        name: String,
        condition: Condition,
        #[serde(default)]
        on_fail: OnFail,
    },
    /// Expects `condition` to hold on every tick of the next `seconds`, the
    /// first and the last included.
    Hold {
        name: String,
        condition: Condition,
        seconds: f64,
        #[serde(default)]
        on_fail: OnFail,
    },
    /// Free text for the record.
    Mark { text: String },
}

/// What a timed-out `until` does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnTimeout {
    /// The run fails and ends here.
    #[default]
    Fail,
    /// The timeout is recorded and the run goes on, not failed by it.
    Continue,
}

/// What a failed expectation does. Either way the run has failed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnFail {
    /// The run ends here.
    #[default]
    Stop,
    /// The run goes on to the next step.
    Continue,
}

/// A condition on slots' values. NaN is above, below, within and equal to
/// nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    /// The slot's value is greater than `level`.
    Above {
        slot: String,
        level: f64,
    },
    /// The slot's value is less than `level`.
    Below {
        slot: String,
        level: f64,
    },
    /// `low <= value <= high`.
    Within {
        slot: String,
        low: f64,
        high: f64,
    },
    /// `|value - value| <= tolerance`.
    Equal {
        slot: String,
        value: f64,
        #[serde(default)]
        tolerance: f64,
    },
    /// `low <= slot - minus <= high`, either bound left open when absent:
    /// how far one value is from another, a reading from the truth it reads.
    Difference {
        slot: String,
        minus: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        low: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        high: Option<f64>,
    },
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Not(Box<Condition>),
}

impl Condition {
    fn slots<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Condition::Above { slot, .. }
            | Condition::Below { slot, .. }
            | Condition::Within { slot, .. }
            | Condition::Equal { slot, .. } => out.push(slot),
            Condition::Difference { slot, minus, .. } => {
                out.push(slot);
                out.push(minus);
            }
            Condition::All(cs) | Condition::Any(cs) => cs.iter().for_each(|c| c.slots(out)),
            Condition::Not(c) => c.slots(out),
        }
    }

    fn check(&self) -> Result<(), String> {
        let finite = |what: &str, v: f64| {
            if v.is_finite() {
                Ok(())
            } else {
                Err(format!("{what} {v} is not a finite number"))
            }
        };
        match self {
            Condition::Above { level, .. } | Condition::Below { level, .. } => {
                finite("level", *level)
            }
            Condition::Within { slot, low, high } => {
                finite("low", *low)?;
                finite("high", *high)?;
                if low > high {
                    return Err(format!("the band on {slot} is empty: {low} > {high}"));
                }
                Ok(())
            }
            Condition::Equal {
                value, tolerance, ..
            } => {
                finite("value", *value)?;
                finite("tolerance", *tolerance)?;
                if *tolerance < 0.0 {
                    return Err(format!("tolerance {tolerance} is negative"));
                }
                Ok(())
            }
            Condition::Difference {
                slot,
                minus,
                low,
                high,
            } => {
                if low.is_none() && high.is_none() {
                    return Err(format!("the difference {slot} - {minus} has no bound"));
                }
                low.map_or(Ok(()), |v| finite("low", v))?;
                high.map_or(Ok(()), |v| finite("high", v))?;
                if let (Some(low), Some(high)) = (low, high) {
                    if low > high {
                        return Err(format!(
                            "the band on {slot} - {minus} is empty: {low} > {high}"
                        ));
                    }
                }
                Ok(())
            }
            Condition::All(cs) | Condition::Any(cs) => cs.iter().try_for_each(Condition::check),
            Condition::Not(c) => c.check(),
        }
    }

    fn holds(&self, bus: &Bus, v: &[f64]) -> bool {
        let at = |slot: &str| v[bus.slot(slot).expect("checked before the run").index()];
        match self {
            Condition::Above { slot, level } => at(slot) > *level,
            Condition::Below { slot, level } => at(slot) < *level,
            Condition::Within { slot, low, high } => (*low..=*high).contains(&at(slot)),
            Condition::Equal {
                slot,
                value,
                tolerance,
            } => (at(slot) - value).abs() <= *tolerance,
            Condition::Difference {
                slot,
                minus,
                low,
                high,
            } => {
                let d = at(slot) - at(minus);
                !d.is_nan() && low.is_none_or(|l| d >= l) && high.is_none_or(|h| d <= h)
            }
            Condition::All(cs) => cs.iter().all(|c| c.holds(bus, v)),
            Condition::Any(cs) => cs.iter().any(|c| c.holds(bus, v)),
            Condition::Not(c) => !c.holds(bus, v),
        }
    }
}

impl Step {
    pub fn kind(&self) -> &'static str {
        match self {
            Step::Set { .. } => "set",
            Step::Wait { .. } => "wait",
            Step::Until { .. } => "until",
            Step::Expect { .. } => "expect",
            Step::Hold { .. } => "hold",
            Step::Mark { .. } => "mark",
        }
    }

    fn condition(&self) -> Option<&Condition> {
        match self {
            Step::Until { condition, .. }
            | Step::Expect { condition, .. }
            | Step::Hold { condition, .. } => Some(condition),
            _ => None,
        }
    }

    fn label(&self) -> Option<String> {
        match self {
            Step::Expect { name, .. } | Step::Hold { name, .. } => Some(name.clone()),
            Step::Mark { text } => Some(text.clone()),
            _ => None,
        }
    }

    /// Whether the step can run on `bus` as written.
    fn check(&self, bus: &Bus) -> Result<(), String> {
        let seconds = |what: &str, s: f64| {
            if s.is_finite() && s >= 0.0 {
                Ok(())
            } else {
                Err(format!("{what} {s} is not a duration in seconds"))
            }
        };
        let mut slots = Vec::new();
        match self {
            Step::Set { slot, value } => {
                if !value.is_finite() {
                    return Err(format!("value {value} is not a finite number"));
                }
                slots.push(slot.as_str());
            }
            Step::Wait { seconds: s } => seconds("seconds", *s)?,
            Step::Until { timeout, .. } => seconds("timeout", *timeout)?,
            Step::Hold { seconds: s, .. } => seconds("seconds", *s)?,
            Step::Expect { .. } | Step::Mark { .. } => {}
        }
        if let Some(c) = self.condition() {
            c.check()?;
            c.slots(&mut slots);
        }
        match slots.iter().find(|s| bus.slot(s).is_none()) {
            Some(s) => Err(format!("the bus has no slot {s:?}")),
            None => Ok(()),
        }
    }
}

/// A tick and the clock's time at it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct At {
    pub tick: u64,
    pub time: f64,
}

/// How a step came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// A `set`, `wait` or `mark` was taken.
    Done,
    /// An `until`'s condition came to hold, or an expectation held.
    Passed,
    /// An expectation did not hold.
    Failed,
    /// An `until` ran out of time.
    TimedOut,
    /// The run ended while the step was under way.
    Interrupted,
    /// The run ended before the step.
    NotRun,
}

/// What became of one step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepResult {
    /// The step's position, from 0, in `steps` or in `finally`.
    pub step: usize,
    pub kind: String,
    /// An expectation's name or a mark's text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<At>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<At>,
    pub outcome: Outcome,
    /// For a step with a condition, each of its slots' values on the tick
    /// that decided it: where an expectation failed, where an `until` came
    /// to hold or ran out, a `hold`'s last tick. `null` for NaN.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub observed: BTreeMap<String, Option<f64>>,
}

/// What became of a sequence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SequenceResult {
    pub sequence: String,
    /// Every step ran to its end, no expectation failed and no `until` that
    /// fails on timeout timed out, in `steps` and in `finally`.
    pub passed: bool,
    /// Why the main steps ended: `finished`, `aborted` by a failed step,
    /// `stopped`, `superseded` or `clock_left`.
    pub ended: End,
    /// What failed first, in a sentence naming the step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<At>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<At>,
    pub steps: Vec<StepResult>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub finally: Vec<StepResult>,
}

/// How the player takes part.
#[derive(Debug, Clone)]
pub struct PlayOptions {
    /// The participant's name, which a recorder writes beside every command
    /// the sequence gives.
    pub name: String,
    pub phase: u8,
    /// Where the result is written as JSON when the run ends, if anywhere.
    pub result: Option<PathBuf>,
    /// Slots written, in order, on the player's last turn, after its last
    /// step: `sim/run` = 0 holds the clock on the tick the sequence ended,
    /// so a run that ends with its sequence ends on the same tick every
    /// time. Checked against the bus with the steps.
    pub at_end: Vec<(String, f64)>,
}

impl Default for PlayOptions {
    fn default() -> PlayOptions {
        PlayOptions {
            name: "sequence".to_owned(),
            phase: 0,
            result: None,
            at_end: Vec::new(),
        }
    }
}

/// Relative slack for comparing bus times, so that a clock summing a step
/// `dt` reaches a duration it was meant to reach exactly.
fn reached(now: f64, target: f64) -> bool {
    now + 1e-9 * (1.0 + now.abs()) >= target
}

/// Which list a step is in.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Main,
    Finally,
}

/// The slot a player shows its progress in, where the bus has one: the
/// step under way, `n` for `steps[n]` and `steps.len() + n` for
/// `finally[n]`, written on the player's turn whenever it moves on. A screen
/// reads it against `sequence.json`; it is no command, so a recorder keeps it
/// with the frames and not with the commands.
pub const STEP_SLOT: &str = "sim/step";

struct Player<'a> {
    bus: &'a Bus,
    me: &'a Participant,
    /// [`STEP_SLOT`], and the value last written to it.
    progress: Option<(pf_bus::SlotId, f64)>,
    seq: &'a Sequence,
    part: Part,
    /// The next step to take, in `part`.
    next: usize,
    /// When the step under way started, if one is.
    started: Option<At>,
    result: SequenceResult,
    values: Vec<f64>,
}

impl Player<'_> {
    fn steps(&self) -> &[Step] {
        match self.part {
            Part::Main => &self.seq.steps,
            Part::Finally => &self.seq.finally,
        }
    }

    fn results(&mut self) -> &mut Vec<StepResult> {
        match self.part {
            Part::Main => &mut self.result.steps,
            Part::Finally => &mut self.result.finally,
        }
    }

    fn observe(&self, c: &Condition) -> BTreeMap<String, Option<f64>> {
        let mut slots = Vec::new();
        c.slots(&mut slots);
        slots
            .into_iter()
            .map(|s| {
                let v = self.values[self.bus.slot(s).expect("checked").index()];
                (s.to_owned(), v.is_finite().then_some(v))
            })
            .collect()
    }

    fn fail(&mut self, what: String) {
        self.result.passed = false;
        let part = match self.part {
            Part::Main => "step",
            Part::Finally => "finally step",
        };
        let n = self.next;
        self.result
            .failure
            .get_or_insert_with(|| format!("{part} {n}: {what}"));
    }

    /// Ends the step under way with `outcome` and moves on.
    fn finish(&mut self, now: At, outcome: Outcome, observed: BTreeMap<String, Option<f64>>) {
        let i = self.next;
        let r = &mut self.results()[i];
        r.end = Some(now);
        r.outcome = outcome;
        r.observed = observed;
        self.started = None;
        self.next += 1;
    }

    /// Takes every step it can on this turn. Returns whether the current
    /// list is done, either run through or ended by a failure.
    fn turn(&mut self, now: At) -> bool {
        if self.bus.frame(now.tick, &mut self.values).is_err() {
            // The clock waits for this participant, so the frame is only gone
            // from a ring of one; the current values are the same frame.
            for (i, (_, s)) in self.bus.snapshot().into_iter().enumerate() {
                self.values[i] = s.value;
            }
        }
        if self.result.start.is_none() {
            self.result.start = Some(now);
        }
        while self.next < self.steps().len() {
            let start = *self.started.get_or_insert(now);
            let i = self.next;
            self.results()[i].start = Some(start);
            let step = self.steps()[i].clone();
            match &step {
                Step::Set { slot, value } => {
                    self.me.write(self.bus.slot(slot).expect("checked"), *value);
                    self.finish(now, Outcome::Done, BTreeMap::new());
                }
                Step::Mark { .. } => self.finish(now, Outcome::Done, BTreeMap::new()),
                Step::Wait { seconds } => {
                    if !reached(now.time, start.time + seconds) {
                        return false;
                    }
                    self.finish(now, Outcome::Done, BTreeMap::new());
                }
                Step::Until {
                    condition,
                    timeout,
                    on_timeout,
                } => {
                    if condition.holds(self.bus, &self.values) {
                        self.finish(now, Outcome::Passed, self.observe(condition));
                    } else if reached(now.time, start.time + timeout) {
                        let observed = self.observe(condition);
                        if *on_timeout == OnTimeout::Fail {
                            self.fail(format!(
                                "until timed out after {timeout} s at tick {} with {}",
                                now.tick,
                                show(&observed)
                            ));
                            self.finish(now, Outcome::TimedOut, observed);
                            return true;
                        }
                        self.finish(now, Outcome::TimedOut, observed);
                    } else {
                        return false;
                    }
                }
                Step::Expect {
                    name,
                    condition,
                    on_fail,
                } => {
                    let observed = self.observe(condition);
                    if condition.holds(self.bus, &self.values) {
                        self.finish(now, Outcome::Passed, observed);
                    } else {
                        self.fail(format!(
                            "expectation {name:?} failed at tick {} with {}",
                            now.tick,
                            show(&observed)
                        ));
                        self.finish(now, Outcome::Failed, observed);
                        if *on_fail == OnFail::Stop {
                            return true;
                        }
                    }
                }
                Step::Hold {
                    name,
                    condition,
                    seconds,
                    on_fail,
                } => {
                    if !condition.holds(self.bus, &self.values) {
                        let observed = self.observe(condition);
                        self.fail(format!(
                            "expectation {name:?} stopped holding at tick {} with {}",
                            now.tick,
                            show(&observed)
                        ));
                        self.finish(now, Outcome::Failed, observed);
                        if *on_fail == OnFail::Stop {
                            return true;
                        }
                    } else if reached(now.time, start.time + seconds) {
                        self.finish(now, Outcome::Passed, self.observe(condition));
                    } else {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Writes the step under way to [`STEP_SLOT`] if it moved on.
    fn show_progress(&mut self) {
        let at = match self.part {
            Part::Main => self.next,
            Part::Finally => self.seq.steps.len() + self.next,
        } as f64;
        if let Some((id, last)) = &mut self.progress {
            if *last != at {
                self.me.write(*id, at);
                *last = at;
            }
        }
    }

    /// Marks the step under way interrupted; the rest stay not run.
    fn interrupt(&mut self) {
        if self.started.is_some() {
            let i = self.next;
            self.results()[i].outcome = Outcome::Interrupted;
            self.started = None;
        }
        if self.next < self.steps().len() {
            self.result.passed = false;
        }
    }
}

fn show(observed: &BTreeMap<String, Option<f64>>) -> String {
    observed
        .iter()
        .map(|(k, v)| match v {
            Some(v) => format!("{k} = {v}"),
            None => format!("{k} = NaN"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn blank(steps: &[Step]) -> Vec<StepResult> {
    steps
        .iter()
        .enumerate()
        .map(|(i, s)| StepResult {
            step: i,
            kind: s.kind().to_owned(),
            name: s.label(),
            start: None,
            end: None,
            outcome: Outcome::NotRun,
            observed: BTreeMap::new(),
        })
        .collect()
}

/// Refuses a sequence that cannot run on `bus` as written, naming the first
/// step that cannot: an unknown slot, a negative or non-finite duration, an
/// empty band.
pub fn check(bus: &Bus, sequence: &Sequence) -> Result<()> {
    for (part, steps) in [("steps", &sequence.steps), ("finally", &sequence.finally)] {
        for (i, s) in steps.iter().enumerate() {
            s.check(bus).map_err(|message| Error::Sequence {
                part,
                step: i,
                kind: s.kind(),
                message,
            })?;
        }
    }
    Ok(())
}

/// Plays `sequence` on the bus at `bus_path` as a lockstep participant and
/// returns its result, which is also written to `options.result` if given.
///
/// The sequence is checked against the bus before the player joins. The run
/// ends when the steps do, when one fails, when `stop` is set, when the bus
/// is superseded or when the clock leaves; `finally` then runs unless the
/// bus or the clock is gone. A clock that has not joined yet is waited for,
/// and a paused one too: no tick, no step.
pub fn play(
    bus_path: &Path,
    sequence: &Sequence,
    options: &PlayOptions,
    stop: &Stop,
) -> Result<SequenceResult> {
    let bus = Bus::open(bus_path)?;
    check(&bus, sequence)?;
    let mut at_end = Vec::new();
    for (i, (slot, value)) in options.at_end.iter().enumerate() {
        let id = bus.slot(slot).ok_or_else(|| Error::Sequence {
            part: "at_end",
            step: i,
            kind: "set",
            message: format!("the bus has no slot {slot:?}"),
        })?;
        at_end.push((id, *value));
    }
    let write_at_end = |me: &Participant| {
        for (id, value) in &at_end {
            me.write(*id, *value);
        }
    };
    let me = bus.join(
        &options.name,
        Role::Lockstep {
            phase: options.phase,
        },
    )?;
    let mut p = Player {
        bus: &bus,
        me: &me,
        progress: bus.slot(STEP_SLOT).map(|id| (id, f64::NAN)),
        seq: sequence,
        part: Part::Main,
        next: 0,
        started: None,
        result: SequenceResult {
            sequence: sequence.name.clone(),
            passed: true,
            ended: End::Finished,
            failure: None,
            start: None,
            end: None,
            steps: blank(&sequence.steps),
            finally: blank(&sequence.finally),
        },
        values: vec![0.0; bus.slot_count()],
    };
    let mut watch = Watch::default();
    let mut ended: Option<End> = None;
    loop {
        if p.part == Part::Main && stop.is_stopped() {
            ended = Some(End::Stopped);
        }
        if let Some(why) = ended.take() {
            let what = match why {
                End::Stopped => "the run was stopped",
                End::Superseded => "the bus was replaced",
                _ => "the clock left the bus",
            };
            if p.part == Part::Main {
                p.result.ended = why;
            }
            if p.part == Part::Main || why != End::Stopped {
                let (part, n) = match p.part {
                    Part::Main => ("step", p.next),
                    Part::Finally => ("finally step", p.next),
                };
                if n < p.steps().len() {
                    p.result
                        .failure
                        .get_or_insert_with(|| format!("{part} {n}: {what} before it ended"));
                }
                p.interrupt();
            }
            if why == End::Superseded || why == End::ClockLeft {
                break;
            }
            if p.part == Part::Main && !sequence.finally.is_empty() {
                p.part = Part::Finally;
                p.next = 0;
                continue;
            }
            write_at_end(&me);
            break;
        }
        let turn = match me.wait_turn(POLL) {
            Ok(t) => t,
            Err(BusError::Timeout { .. }) => {
                let stop = (p.part == Part::Main).then_some(stop);
                ended = watch.end(&bus, stop);
                continue;
            }
            Err(BusError::Superseded { .. }) => {
                ended = Some(End::Superseded);
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        let now = At {
            tick: turn.tick,
            time: turn.time,
        };
        let mut done = p.turn(now);
        p.result.end = Some(now);
        p.show_progress();
        while done && p.part == Part::Main {
            let aborted = p.next < sequence.steps.len();
            p.result.ended = if aborted { End::Aborted } else { End::Finished };
            if aborted {
                p.interrupt();
            }
            if sequence.finally.is_empty() {
                break;
            }
            p.part = Part::Finally;
            p.next = 0;
            done = p.turn(now);
            p.show_progress();
        }
        if done {
            write_at_end(&me);
        }
        me.done(turn)?;
        if done {
            if p.part == Part::Finally && p.next < sequence.finally.len() {
                p.interrupt();
            }
            break;
        }
    }
    let result = p.result;
    // Leaving is what lets the clock go on without the player.
    drop(me);
    if let Some(path) = &options.result {
        let text = serde_json::to_vec_pretty(&result).expect("a result always serialises");
        std::fs::write(path, text).map_err(io(path))?;
    }
    Ok(result)
}
