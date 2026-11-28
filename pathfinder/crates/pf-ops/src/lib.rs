//! Operating a system over the bus: what runs the same against a simulation
//! and against hardware.
//!
//! Every piece here is one loop that a process runs around a bus, and each is
//! a library function so that a thin command line can run it as its own
//! process and a test can run it as a thread. [`wait_for`] holds a process
//! back until the participants it needs have joined. [`run_map`] carries
//! slots into other slots once per tick, which is both a simulated device
//! driver and the scaling between a channel and a signal. [`play`] runs a
//! predefined [`Sequence`] of commands, waits and expectations and returns
//! its [`SequenceResult`]. [`record`] writes every frame and every command to
//! files without holding the clock up. [`serve`] is the HTTP gateway an
//! operator's browser screen talks to. [`supervise`] runs each of them as a
//! process of its own and ends them all in order, however the run ends.
//!
//! Nothing here knows what drives the clock. A plant model and a fieldbus
//! cycle both commit frames, and the only slots read by name are the `sim/`
//! ones a front end may show where a bus has them. Time is always the
//! clock's: a duration in a sequence is measured in the time the clock
//! commits, never on the wall, so a run against a simulation repeats tick for
//! tick.
//!
//! Each loop ends when its [`Stop`] is set, when its bus is superseded by a
//! newer one at the same path, or when the clock has left; it says which in
//! its [`End`]. A process that wants Ctrl-C to end its loop cleanly takes its
//! stop from [`Stop::on_signals`].

pub mod control;
mod map;
mod pattern;
mod ready;
mod record;
mod sequence;
mod serve;
mod stop;
pub mod supervise;

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub use control::{run_control, Control, ControlStats, Loop};
pub use map::{run_map, MapStats};
pub use pattern::Pattern;
pub use ready::wait_for;
pub use record::{record, Gap, RecordOptions, RecordStats};
pub use sequence::{
    check as check_sequence, play, At, Condition, OnFail, OnTimeout, Outcome, PlayOptions,
    Sequence, SequenceResult, Step, StepResult, STEP_SLOT,
};
pub use serve::{serve, ServeOptions, Server};
pub use stop::Stop;

/// How long a loop waits for a turn or a tick before it looks again at its
/// stop and at whether the clock is still there.
const POLL: Duration = Duration::from_millis(100);

/// Why a loop ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// A sequence ran its last step.
    Finished,
    /// A sequence stopped early because a step failed.
    Aborted,
    /// Its [`Stop`] was set.
    Stopped,
    /// A newer bus replaced this one at its path, or the file was removed.
    Superseded,
    /// The clock left the bus after it had committed, or after this loop saw
    /// it.
    ClockLeft,
}

/// An error that ends a loop before it could run, or while it ran.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Bus(#[from] pf_bus::Error),
    #[error(transparent)]
    Map(#[from] pf_bus::UnknownSlot),
    /// A sequence that cannot run on this bus as written; `step` is its
    /// position, from 0, in `steps` or in `finally`.
    #[error("{part} step {step} ({kind}): {message}")]
    Sequence {
        part: &'static str,
        step: usize,
        kind: &'static str,
        message: String,
    },
    /// A control table that cannot run on this bus as written.
    #[error("loop {name}: {message}")]
    Control { name: String, message: String },
    /// The participants that had not joined when the wait ran out.
    #[error("waited {waited:?} for {}, which had not joined", missing.join(", "))]
    NotJoined {
        missing: Vec<String>,
        waited: Duration,
    },
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Error {
    let path = path.into();
    move |source| Error::Io { path, source }
}

/// Tells why a loop should end, if it should: its stop, a superseded bus or
/// a clock that has gone.
///
/// A clock that has never been seen is waited for, so a driver may start
/// before its plant; a bus with committed frames and no clock is one whose
/// clock has left, even if this loop never saw it.
#[derive(Debug, Default)]
pub(crate) struct Watch {
    seen_clock: bool,
}

impl Watch {
    pub fn clock_gone(&mut self, bus: &pf_bus::Bus) -> bool {
        if bus
            .participants()
            .iter()
            .any(|p| p.role == pf_bus::Role::Clock)
        {
            self.seen_clock = true;
            false
        } else {
            self.seen_clock || bus.tick() > 0
        }
    }

    pub fn end(&mut self, bus: &pf_bus::Bus, stop: Option<&Stop>) -> Option<End> {
        if stop.is_some_and(Stop::is_stopped) {
            Some(End::Stopped)
        } else if bus.superseded() {
            Some(End::Superseded)
        } else if self.clock_gone(bus) {
            Some(End::ClockLeft)
        } else {
            None
        }
    }
}

/// A participant's name for a slot's writer: `initial` for the layout's
/// value, the name from `names` when known, else `#<id>`.
pub(crate) fn writer_name(names: &std::collections::HashMap<u64, String>, id: u64) -> String {
    match id {
        0 => "initial".to_owned(),
        id => names.get(&id).cloned().unwrap_or_else(|| format!("#{id}")),
    }
}
