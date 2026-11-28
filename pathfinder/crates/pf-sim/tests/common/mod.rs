//! What the tests share: Rumoca, found or loudly skipped; a bus as a map of
//! slots; the rows of `io.json` and `signals.json` applied by hand, as the
//! later run-time processes will apply them; and a plant stepped through
//! [`pf_sim::rumoca::Session`].
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use pf_bus::{Row, Transform};
use pf_sim::library::PF_MO;
use pf_sim::rumoca::{self, Rumoca, Session};
use pf_sim::Compiled;

/// Rumoca, or `None` with a loud line on stderr: a test that needs it
/// passes without it, and says so.
pub fn rumoca() -> Option<Rumoca> {
    match rumoca::find() {
        Ok(found) => {
            if !found.pinned() {
                eprintln!(
                    "WARNING: Rumoca {} found at {}; pf-sim is written against {}",
                    found.version,
                    found.path.display(),
                    rumoca::VERSION
                );
            }
            Some(found)
        }
        Err(error) => {
            eprintln!("\n!!! SKIPPED: this test needs Rumoca. {error}\n");
            None
        }
    }
}

/// A directory of its own for one test, even where two tests run one
/// scenario at once.
pub fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("pf-sim-{}-{n}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The methalox example's root sheet.
pub fn methalox() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/methalox/plant.star")
}

/// The resistance of a Pt100 at `kelvin`, IEC 60751.
pub fn pt100(kelvin: f64) -> f64 {
    let t = kelvin - 273.15;
    let c = if t < 0.0 {
        -4.183e-12 * (t - 100.0) * t * t * t
    } else {
        0.0
    };
    100.0 * (1.0 + 3.9083e-3 * t - 5.775e-7 * t * t + c)
}

/// The temperature of a Pt100 reading `ohm`, by bisection.
pub fn pt100_inverse(ohm: f64) -> f64 {
    let (mut lo, mut hi) = (20.0, 1200.0);
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if pt100(mid) < ohm {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

pub fn transform(via: &Transform, value: f64) -> f64 {
    match via {
        Transform::Copy => value,
        Transform::Linear {
            gain,
            offset,
            min,
            max,
        } => {
            let v = gain * value + offset;
            let v = min.map_or(v, |m| v.max(m));
            max.map_or(v, |m| v.min(m))
        }
        Transform::Above { level } => f64::from(value > *level),
        Transform::KelvinToPt100 => pt100(value),
        Transform::Pt100ToKelvin => pt100_inverse(value),
    }
}

/// A bus: every slot by name.
pub type Bus = BTreeMap<String, f64>;

pub fn apply(rows: &[Row], bus: &mut Bus) {
    for row in rows {
        let value = bus.get(&row.from).copied().unwrap_or(0.0);
        bus.insert(row.to.clone(), transform(&row.via, value));
    }
}

/// A compiled plant, running.
pub struct Plant {
    pub compiled: Compiled,
    pub session: Session,
    pub bus: Bus,
    names: Vec<String>,
    pub startup: std::time::Duration,
    pub stepping: std::time::Duration,
    pub steps: usize,
}

impl Plant {
    pub fn start(rumoca: &Rumoca, compiled: Compiled, dir: &Path) -> Plant {
        compiled.write(dir).unwrap();
        let bus: Bus = (compiled.bus.slots.iter())
            .map(|s| (s.name.clone(), s.initial))
            .collect();
        let started = Instant::now();
        let session = Session::start(rumoca, dir, &compiled.plant)
            .unwrap_or_else(|e| panic!("the plant in {} does not start: {e}", dir.display()));
        let startup = started.elapsed();
        let names = (compiled.plant.outputs.iter())
            .map(|o| o.variable.clone())
            .collect();
        let mut plant = Plant {
            compiled,
            session,
            bus,
            names,
            startup,
            stepping: std::time::Duration::ZERO,
            steps: 0,
        };
        plant.read();
        plant
    }

    fn read(&mut self) {
        let values = self.session.values(&self.names).unwrap();
        for (output, value) in self.compiled.plant.outputs.iter().zip(values) {
            let value = value
                .unwrap_or_else(|| panic!("{} is not a variable of the plant", output.variable));
            self.bus.insert(output.slot.clone(), value * output.gain);
        }
        self.bus.insert("sim/time".into(), self.session.time);
        apply(&self.compiled.io, &mut self.bus);
        apply(&self.compiled.signals, &mut self.bus);
    }

    /// One step: signals to channels, channels to the model, the model on
    /// by `dt`, and back.
    pub fn step(&mut self) {
        let started = Instant::now();
        apply(&self.compiled.signals, &mut self.bus);
        apply(&self.compiled.io, &mut self.bus);
        let inputs: Vec<(String, f64)> = (self.compiled.plant.inputs.iter())
            .map(|i| (i.input.clone(), self.bus[&i.slot]))
            .collect();
        self.session.set_inputs(&inputs).unwrap();
        self.session
            .step(self.compiled.plant.dt)
            .unwrap_or_else(|e| panic!("step at {} s: {e}", self.session.time));
        self.read();
        self.stepping += started.elapsed();
        self.steps += 1;
    }

    /// Run for `seconds`.
    pub fn run(&mut self, seconds: f64) {
        let n = (seconds / self.compiled.plant.dt).round() as usize;
        for _ in 0..n {
            self.step();
        }
    }

    pub fn set(&mut self, slot: &str, value: f64) {
        assert!(self.bus.contains_key(slot), "the bus has no slot {slot}");
        self.bus.insert(slot.into(), value);
    }

    pub fn get(&self, slot: &str) -> f64 {
        *self
            .bus
            .get(slot)
            .unwrap_or_else(|| panic!("the bus has no slot {slot}"))
    }

    pub fn ms_per_step(&self) -> f64 {
        self.stepping.as_secs_f64() * 1e3 / self.steps.max(1) as f64
    }
}

/// Start `source`, a model named `Test` written against PF, each of
/// `inputs` at its value, as `pf sim run` starts a plant: the automatic
/// solver.
pub fn start_model(rumoca: &Rumoca, name: &str, source: &str, inputs: &[(&str, f64)]) -> Session {
    let dir = scratch(name);
    std::fs::write(dir.join("PF.mo"), PF_MO).unwrap();
    std::fs::write(dir.join("Test.mo"), source).unwrap();
    let mut args: Vec<String> = ["sim", "Test.mo", "--source-root", "PF.mo", "-m", "Test"]
        .map(String::from)
        .into();
    args.extend(["--serve-stdio", "--solver", "auto", "--t-end", "10"].map(String::from));
    for (input, value) in inputs {
        args.push("--input".into());
        args.push(format!("{input}={value}"));
    }
    Session::spawn(&rumoca.path, &dir, &args)
        .unwrap_or_else(|e| panic!("{name} does not start: {e}"))
}
