//! The compiled plant as a process: the clock of a simulated system.
//!
//! [`run_plant`] joins a bus as its clock, starts Rumoca on the plant a
//! compile wrote, and then, tick by tick, waits for every lockstep
//! participant to finish its turn, hands the model the inputs that changed,
//! steps it by `dt`, writes what it computed to the `model/` slots and
//! `sim/time`, and commits.
//!
//! The first frame is the plant as initialised, at time 0, committed before
//! the plant waits for anyone: a participant that joins afterwards sees the
//! initial conditions and takes its first turn on the first step. The plant
//! then waits for the participants it was told to expect, by name, so phase
//! order holds from the first step on. A supervisor that starts the others
//! only once that first frame is committed has every one of them join at
//! the same tick, and two runs repeat tick for tick.
//!
//! `sim/run` at 0 pauses the plant: no step and no commit, so time stands
//! still for everyone. Lockstep participants wait for a turn that does not
//! come, a sequence's durations stand still with the clock, a recorder
//! writes nothing, and a gateway keeps its streams open with nothing new to
//! send; writes still land, and take effect on the first step after the
//! plant resumes. The plant looks at `sim/run` every few milliseconds while
//! paused, so a resume is prompt.
//!
//! `sim/pace` is the real-time factor: bus time advances `pace` seconds per
//! second of wall time, and 0 runs as fast as the model steps. A plant that
//! falls more than a step behind its pace counts an overrun and takes the
//! time it has as the new reference, rather than catching up in a burst; a
//! change of pace and a pause do the same.
//!
//! A solver failure ends the run with Rumoca's message and the bus time it
//! failed at. A participant whose process dies is named on stderr and
//! dropped, and the plant carries on without it. The plant ends when its
//! stop is set or its bus is superseded; it leaves the bus as it ends, which
//! every other loop reads as the clock leaving.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pf_bus::{Bus, Error as BusError, Role, SlotId};
use pf_ops::Stop;
use serde::{Deserialize, Serialize};

use crate::rumoca::{self, Session, SessionError};
use crate::tables::PlantFile;

/// How a plant takes part.
#[derive(Debug, Clone)]
pub struct PlantOptions {
    /// The clock's name on the bus.
    pub name: String,
    /// The participants to wait for, by name, before the first step.
    pub expect: Vec<String>,
    /// How long to wait for them.
    pub wait: Duration,
    /// The pid of the supervisor that owns the bus. When the plant ends and
    /// that process is gone, the plant removes the bus file, since nobody
    /// else will.
    pub bus_owner: Option<u32>,
}

impl Default for PlantOptions {
    fn default() -> PlantOptions {
        PlantOptions {
            name: "plant".to_owned(),
            expect: Vec::new(),
            wait: Duration::from_secs(60),
            bus_owner: None,
        }
    }
}

/// Why a plant ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlantEnd {
    Stopped,
    Superseded,
}

/// What a plant did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlantStats {
    /// Steps taken, the initial frame not counted.
    pub steps: u64,
    /// The last tick committed.
    pub tick: u64,
    /// Bus time at the end, in seconds.
    pub time: f64,
    /// Wall seconds from the first step to the end, pauses left out.
    pub wall: f64,
    /// Wall seconds spent in Rumoca: inputs, step and outputs.
    pub solver: f64,
    /// Wall seconds spent waiting for the lockstep participants' turns.
    pub turns: f64,
    /// Wall seconds from start to the initial frame: Rumoca compiling and
    /// initialising the model.
    pub startup: f64,
    /// Ticks on which the plant fell more than a step behind its pace.
    pub overruns: u64,
    /// Participants found dead and dropped, by name.
    pub dropped: Vec<String>,
    pub ended: PlantEnd,
}

/// Why a plant could not run, or stopped running.
#[derive(Debug, thiserror::Error)]
pub enum PlantError {
    #[error("{}: {source}", path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{}: not a plant table: {source}", path.display())]
    Table {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error(transparent)]
    Bus(#[from] BusError),
    #[error(transparent)]
    Ops(#[from] pf_ops::Error),
    /// A slot `plant.json` names that the bus does not have.
    #[error("plant.json names {0:?}, which the bus does not have: the bus is not this plant's")]
    Slot(String),
    #[error("{0}")]
    Start(SessionError),
    /// The solver failed at bus time `time`.
    #[error("the solver failed at bus time {time} s (tick {tick}): {source}")]
    Solver {
        time: f64,
        tick: u64,
        source: SessionError,
    },
}

/// The plant's slots, resolved once.
struct Wiring {
    inputs: Vec<(SlotId, String)>,
    outputs: Vec<(SlotId, f64)>,
    variables: Vec<String>,
    time: SlotId,
    run: Option<SlotId>,
    pace: Option<SlotId>,
}

fn wire(bus: &Bus, plant: &PlantFile) -> Result<Wiring, PlantError> {
    let slot = |name: &str| {
        bus.slot(name)
            .ok_or_else(|| PlantError::Slot(name.to_owned()))
    };
    Ok(Wiring {
        inputs: plant
            .inputs
            .iter()
            .map(|i| Ok((slot(&i.slot)?, i.input.clone())))
            .collect::<Result<_, PlantError>>()?,
        outputs: plant
            .outputs
            .iter()
            .map(|o| Ok((slot(&o.slot)?, o.gain)))
            .collect::<Result<_, PlantError>>()?,
        variables: plant.outputs.iter().map(|o| o.variable.clone()).collect(),
        time: slot("sim/time")?,
        run: bus.slot("sim/run"),
        pace: bus.slot("sim/pace"),
    })
}

/// Reads `plant.json` from a compiled plant's directory.
pub fn read_plant(dir: &Path) -> Result<PlantFile, PlantError> {
    let path = dir.join("plant.json");
    let text = std::fs::read_to_string(&path).map_err(|source| PlantError::Read {
        path: path.clone(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| PlantError::Table { path, source })
}

/// Where the plant is against its pace.
struct Pacer {
    /// Wall time and bus time of the reference point.
    wall: Instant,
    time: f64,
    pace: f64,
}

impl Pacer {
    fn reset(&mut self, time: f64, pace: f64) {
        self.wall = Instant::now();
        self.time = time;
        self.pace = pace;
    }

    /// Sleeps until bus time `time` is due; returns whether the plant was
    /// more than `dt` of bus time late, in which case it starts again from
    /// here.
    fn wait(&mut self, time: f64, dt: f64, pace: f64) -> bool {
        if pace != self.pace || !(pace.is_finite() && pace >= 0.0) {
            self.reset(time, pace);
            return false;
        }
        if pace == 0.0 {
            return false;
        }
        let due = self.wall + Duration::from_secs_f64(((time - self.time) / pace).max(0.0));
        let now = Instant::now();
        if now < due {
            std::thread::sleep(due - now);
            false
        } else if (now - due).as_secs_f64() > dt / pace {
            self.reset(time, pace);
            true
        } else {
            false
        }
    }
}

/// Runs the compiled plant in `dir` as the clock of the bus at `bus_path`
/// until `stop` is set or the bus is superseded.
pub fn run_plant(
    dir: &Path,
    bus_path: &Path,
    options: &PlantOptions,
    stop: &Stop,
) -> Result<PlantStats, PlantError> {
    let result = run(dir, bus_path, options, stop);
    if let Some(owner) = options.bus_owner {
        if !pid_alive(owner) {
            let _ = Bus::remove(bus_path);
        }
    }
    result
}

fn pid_alive(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .map(|s| {
            let state = s
                .rfind(')')
                .and_then(|i| s[i + 1..].split_whitespace().next());
            !matches!(state, Some("Z" | "X"))
        })
        .unwrap_or(false)
}

fn run(
    dir: &Path,
    bus_path: &Path,
    options: &PlantOptions,
    stop: &Stop,
) -> Result<PlantStats, PlantError> {
    let started = Instant::now();
    let plant = read_plant(dir)?;
    let bus = Bus::open(bus_path)?;
    let wiring = wire(&bus, &plant)?;
    let me = bus.join(&options.name, Role::Clock)?;
    let found = rumoca::find().map_err(PlantError::Start)?;
    let mut session = Session::start(&found, dir, &plant).map_err(PlantError::Start)?;
    let mut stats = PlantStats {
        steps: 0,
        tick: 0,
        time: 0.0,
        wall: 0.0,
        solver: 0.0,
        turns: 0.0,
        startup: 0.0,
        overruns: 0,
        dropped: Vec::new(),
        ended: PlantEnd::Stopped,
    };

    // What each input was last told, starting from what Rumoca was started
    // with.
    let mut sent: Vec<f64> = plant.inputs.iter().map(|i| i.initial).collect();
    let publish = |session: &mut Session, tick: u64| -> Result<f64, PlantError> {
        let values = session
            .values(&wiring.variables)
            .map_err(|source| PlantError::Solver {
                time: session.time,
                tick,
                source,
            })?;
        for ((slot, gain), value) in wiring.outputs.iter().zip(values) {
            me.write(*slot, value.map_or(f64::NAN, |v| v * gain));
        }
        me.write(wiring.time, session.time);
        Ok(session.time)
    };
    let t0 = publish(&mut session, 0)?;
    stats.tick = me.commit(t0)?;
    stats.time = t0;
    stats.startup = started.elapsed().as_secs_f64();

    let names: Vec<&str> = options.expect.iter().map(String::as_str).collect();
    pf_ops::wait_for(&bus, &names, options.wait)?;

    let read = |slot: Option<SlotId>, default: f64| slot.map_or(default, |s| bus.read(s).value);
    let mut pacer = Pacer {
        wall: Instant::now(),
        time: stats.time,
        pace: read(wiring.pace, 0.0),
    };
    let mut running = Instant::now();
    let mut paused = false;
    loop {
        if stop.is_stopped() {
            stats.ended = PlantEnd::Stopped;
            break;
        }
        let turns = Instant::now();
        match me.wait_settled(Duration::from_millis(100)) {
            Ok(settled) => {
                for name in settled.dropped {
                    eprintln!(
                        "plant: {name} ended without leaving the bus; it was dropped and the plant goes on without it"
                    );
                    stats.dropped.push(name);
                }
            }
            Err(BusError::Timeout { .. }) => {
                stats.turns += turns.elapsed().as_secs_f64();
                if bus.superseded() {
                    stats.ended = PlantEnd::Superseded;
                    break;
                }
                continue;
            }
            Err(BusError::Superseded { .. }) => {
                stats.ended = PlantEnd::Superseded;
                break;
            }
            Err(e) => return Err(e.into()),
        }
        if read(wiring.run, 1.0) == 0.0 {
            if !paused {
                paused = true;
                stats.wall += running.elapsed().as_secs_f64();
            }
            if bus.superseded() {
                stats.ended = PlantEnd::Superseded;
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        if paused {
            paused = false;
            running = Instant::now();
            pacer.reset(stats.time, read(wiring.pace, 0.0));
        }
        stats.turns += turns.elapsed().as_secs_f64();

        let solving = Instant::now();
        let changed: Vec<(String, f64)> = wiring
            .inputs
            .iter()
            .zip(sent.iter_mut())
            .filter_map(|((slot, input), last)| {
                let v = bus.read(*slot).value;
                (v.to_bits() != last.to_bits()).then(|| {
                    *last = v;
                    (input.clone(), v)
                })
            })
            .collect();
        let tick = stats.tick;
        let failed = |session: &Session, source| PlantError::Solver {
            time: session.time,
            tick,
            source,
        };
        if !changed.is_empty() {
            session
                .set_inputs(&changed)
                .map_err(|e| failed(&session, e))?;
        }
        session.step(plant.dt).map_err(|e| failed(&session, e))?;
        let time = publish(&mut session, stats.tick)?;
        stats.solver += solving.elapsed().as_secs_f64();
        stats.tick = me.commit(time)?;
        stats.time = time;
        stats.steps += 1;
        if pacer.wait(time, plant.dt, read(wiring.pace, 0.0)) {
            stats.overruns += 1;
        }
    }
    if !paused {
        stats.wall += running.elapsed().as_secs_f64();
    }
    drop(me);
    let _ = session.close();
    Ok(stats)
}
