//! One run of an experiment: the plant and every loop around it, each a
//! process of its own on one bus.
//!
//! [`run`] reads and prepares the experiment, writes the run directory and
//! creates the bus under `/dev/shm` with a name of its own. It then starts
//! the plant and waits for it to commit the initial frame, and only then
//! starts the rest, so every lockstep participant joins at the same tick and
//! takes its first turn on the first step. In the order of their phases:
//!
//! | phase | participant    | carries                                       |
//! |-------|----------------|-----------------------------------------------|
//! | 0     | `sequence`     | the experiment's steps                        |
//! | 1     | `io-up`        | what the model and the world did, to channels |
//! | 2     | `signals-up`   | channels to the signals an operator reads     |
//! | 3     | `control`      | the loops, signals to commands                |
//! | 4     | `signals-down` | commanded signals to channels                 |
//! | 5     | `io-down`      | channels to the model's inputs                |
//!
//! then the recorder and, for an attended run, the operator gateway, which
//! hold no one up. The plant waits for all of them by name before it steps.
//! The simulated drivers are two maps, up and down, so the loops sit between
//! a tick's readings and its commands: what the model committed at tick `k`
//! is a signal by phase 2 of tick `k`, the loops read it at phase 3, and
//! their command is a model input by phase 5, for the step from `k` to
//! `k + 1`. A command given at phase 0 of a tick reaches the model in the
//! step after that tick, as a loop's does. The frame of tick `k` holds the
//! signals of tick `k - 1`: they become signals after the commit, so a
//! sequence, which reads the frame as the recorder writes it, sees a reading
//! one tick after the model made it.
//!
//! A headless run goes as fast as the model steps, with no gateway. The
//! player is told to set `sim/run` to 0 on its last turn, so the plant stops
//! on the tick the sequence ended, the same tick in every run; the run then
//! ends, and passes when the sequence did. An attended run goes at the
//! experiment's pace, plays its sequence if it has one and runs on for the
//! operator until Ctrl-C.
//!
//! However a run ends it ends in order: the player first, so its `always`
//! steps still have a clock; the plant next; then the maps and the recorder,
//! which end on their own when the clock leaves and the recorder once it
//! has written every frame; the gateway last. A child that ends on its own
//! when it should not is named with the end of its log, and the rest are
//! brought down. Each child's stderr is `logs/<name>.log` in the run
//! directory. The supervisor's own death sends every child SIGTERM, and the
//! plant then removes the bus. What the processes are is up to the caller,
//! which turns each [`Part`] into a command line; this module decides only
//! what runs, in what order, and when it ends.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use pf_bus::Bus;
use pf_ops::supervise::{self, Supervisor, SIGINT, SIGTERM};
use pf_ops::{Sequence, SequenceResult, Step, Stop};
use serde::Serialize;

use crate::experiment::{self, ExperimentRecord, Overrides, Prepared};
use crate::plant::PlantStats;

/// One process of a run, as the caller is to start it.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// The compiled plant in `dir`, as the clock.
    Plant {
        dir: PathBuf,
        bus: PathBuf,
        expect: Vec<String>,
        stats: PathBuf,
        owner: u32,
    },
    /// A map of `rows` at `phase`.
    Map {
        bus: PathBuf,
        name: String,
        phase: u8,
        rows: PathBuf,
    },
    /// The sequence player, at phase 0.
    Play {
        bus: PathBuf,
        sequence: PathBuf,
        result: PathBuf,
        at_end: Vec<(String, f64)>,
    },
    /// The control loops of `table`, at phase 3.
    Control {
        bus: PathBuf,
        table: PathBuf,
        stats: PathBuf,
    },
    /// The recorder, from the first frame.
    Record {
        bus: PathBuf,
        frames: PathBuf,
        commands: PathBuf,
        prefixes: Vec<String>,
        stats: PathBuf,
    },
    /// The operator gateway, serving `root`; it prints its address as the
    /// first line of its stdout.
    Serve {
        bus: PathBuf,
        root: PathBuf,
        address: String,
    },
}

/// How a run goes.
#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    /// The run directory; `out/sim/<experiment name>` when none.
    pub dir: Option<PathBuf>,
    pub headless: bool,
    pub overrides: Overrides,
    /// Where the gateway listens; none for no gateway. A headless run has
    /// none.
    pub serve: Option<String>,
}

/// `run.json`: where a run's pieces are, while it runs and after.
#[derive(Debug, Clone, Serialize)]
pub struct RunFile {
    pub experiment: String,
    pub dir: String,
    pub bus: String,
    pub headless: bool,
    pub pids: BTreeMap<String, u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gateway: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dirty: Option<bool>,
}

/// What a run came to.
#[derive(Debug, Clone)]
pub struct RunOutcome {
    pub dir: PathBuf,
    /// The sequence's result, when it ran to its end.
    pub result: Option<SequenceResult>,
    pub plant: Option<PlantStats>,
    /// The recorder's stats as it wrote them.
    pub recorded: Option<serde_json::Value>,
    /// A child that ended when it should not have, by name, and how.
    pub crashed: Option<(String, String)>,
    /// Whether the run was stopped from outside.
    pub interrupted: bool,
}

impl RunOutcome {
    /// Whether the run did what it was for: no crash, and a sequence that
    /// passed where there was one to pass.
    pub fn passed(&self, headless: bool) -> bool {
        self.crashed.is_none()
            && (!headless || (!self.interrupted && self.result.as_ref().is_none_or(|r| r.passed)))
    }
}

/// The maps, by name, phase and table.
const LOCKSTEP: [(&str, u8, &str); 4] = [
    ("io-up", 1, "io-up.json"),
    ("signals-up", 2, "signals-up.json"),
    ("signals-down", 4, "signals-down.json"),
    ("io-down", 5, "io-down.json"),
];

/// The control participant's phase: after the readings are signals, before
/// the commands go down.
pub const CONTROL_PHASE: u8 = 3;

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// A place without its directories: `both-tanks.star:19, from :45`.
fn short(place: &str) -> String {
    let mut parts = place.trim_end_matches(')').split(" (from ");
    let file_line = |p: &str| p.rsplit('/').next().unwrap_or(p).to_owned();
    let at = file_line(parts.next().unwrap_or(place));
    let via: Vec<String> = parts
        .next()
        .map(|v| {
            v.split(", from ")
                .map(|p| format!(":{}", p.rsplit(':').next().unwrap_or(p)))
                .collect()
        })
        .unwrap_or_default();
    if via.is_empty() {
        at
    } else {
        format!("{at}, from {}", via.join(", from "))
    }
}

/// A sequence's result as a table, each step with its bus time and where
/// it was written.
pub fn report(result: &SequenceResult, sequence: &Sequence, record: &ExperimentRecord) -> String {
    let mut out = format!(
        "sequence {}: {} ({})\n",
        result.sequence,
        if result.passed { "passed" } else { "FAILED" },
        serde_json::to_value(result.ended)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    );
    let mut table =
        |steps: &[pf_ops::StepResult], written: &[Step], places: &[String], label: &str| {
            if steps.is_empty() {
                return;
            }
            out += &format!("{label}\n");
            for s in steps {
                let time = s
                    .end
                    .or(s.start)
                    .map(|a| format!("{:>8.2} s", a.time))
                    .unwrap_or_else(|| "         -".into());
                let outcome = serde_json::to_value(s.outcome)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default();
                let observed: Vec<String> = s
                    .observed
                    .iter()
                    .map(|(k, v)| match v {
                        Some(v) => format!("{k} = {}", (v * 1e4).round() / 1e4),
                        None => format!("{k} = NaN"),
                    })
                    .collect();
                let place = places.get(s.step).map(|p| short(p)).unwrap_or_default();
                let what = match (written.get(s.step), &s.name) {
                    (_, Some(name)) => name.clone(),
                    (Some(Step::Set { slot, value }), _) => format!("{slot} = {value}"),
                    (Some(Step::Wait { seconds }), _) => format!("{seconds} s"),
                    (Some(Step::Until { timeout, .. }), _) => format!("at most {timeout} s"),
                    _ => String::new(),
                };
                out += &format!(
                    "{time}  {:>3} {:<6} {:<11} {what}{}{}  [{place}]\n",
                    s.step,
                    s.kind,
                    outcome,
                    if observed.is_empty() { "" } else { ": " },
                    observed.join(", ")
                );
            }
        };
    table(&result.steps, &sequence.steps, &record.steps, "steps:");
    table(
        &result.finally,
        &sequence.finally,
        &record.finally,
        "always:",
    );
    if let Some(f) = &result.failure {
        // "step 3: ..." or "finally step 0: ...", by position.
        let (places, rest) = match f.strip_prefix("finally step ") {
            Some(rest) => (&record.finally, rest),
            None => (&record.steps, f.strip_prefix("step ").unwrap_or("")),
        };
        let place = rest
            .split(':')
            .next()
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| places.get(n))
            .map(|p| format!(" [{}]", short(p)))
            .unwrap_or_default();
        out += &format!("failure: {f}{place}\n");
    }
    out
}

/// Runs the experiment at `path` as `options` say, starting each part with
/// the command `command` makes of it, and prints its progress to stdout.
pub fn run(
    path: &Path,
    options: &RunOptions,
    command: &dyn Fn(&Part) -> Command,
) -> Result<RunOutcome, Box<dyn std::error::Error>> {
    let experiment = experiment::evaluate(path)?;
    let prepared: Prepared = experiment.prepare(&options.overrides)?;
    let dir = options
        .dir
        .clone()
        .unwrap_or_else(|| Path::new("out/sim").join(&experiment.name));
    let _ = std::fs::remove_dir_all(dir.join("logs"));
    std::fs::create_dir_all(dir.join("logs"))?;
    prepared.write(&dir)?;
    let dir = dir.canonicalize()?;
    let record = &prepared.record;
    let pace = if options.headless { 0.0 } else { record.pace };
    let bus_path = PathBuf::from(format!(
        "/dev/shm/pf-{}-{}.bus",
        experiment.name,
        std::process::id()
    ));
    Bus::create(&bus_path, &prepared.layout(pace))?;
    let serve = if options.headless {
        None
    } else {
        options.serve.clone()
    };
    println!(
        "{}: {} electrical, dt {} s, {}",
        experiment.name,
        record.electrical.as_str(),
        record.dt,
        if options.headless {
            "headless, as fast as it steps".to_owned()
        } else {
            format!("pace {pace}")
        }
    );
    println!("run directory {}", dir.display());
    println!("bus {}", bus_path.display());
    let stop = Stop::on_signals()?;
    let mut sup = Supervisor::new();
    let outcome = supervise_run(
        &mut sup,
        &prepared,
        &dir,
        &bus_path,
        options.headless,
        serve,
        command,
        &stop,
    );
    drop(sup);
    let _ = Bus::remove(&bus_path);
    let mut outcome = outcome?;
    outcome.plant = read_json(&dir.join("plant-stats.json"));
    outcome.recorded = read_json(&dir.join("record-stats.json"));
    summary(&outcome, &dir);
    Ok(outcome)
}

fn seq_of(prepared: &Prepared) -> &Sequence {
    prepared
        .sequence
        .as_ref()
        .expect("a player runs only with a sequence")
}

fn status(name: &str, pid: u32, role: &str, log: &str) {
    println!("  {name:<13} pid {pid:<8} {role:<12} {log}");
}

#[allow(clippy::too_many_arguments)]
fn supervise_run(
    sup: &mut Supervisor,
    prepared: &Prepared,
    dir: &Path,
    bus_path: &Path,
    headless: bool,
    serve: Option<String>,
    command: &dyn Fn(&Part) -> Command,
    stop: &Stop,
) -> Result<RunOutcome, Box<dyn std::error::Error>> {
    let log = |name: &str| dir.join("logs").join(format!("{name}.log"));
    let mut outcome = RunOutcome {
        dir: dir.to_owned(),
        result: None,
        plant: None,
        recorded: None,
        crashed: None,
        interrupted: false,
    };
    let has_sequence = prepared.sequence.is_some();
    let has_control = prepared.control.is_some();
    let mut expect: Vec<String> = LOCKSTEP.iter().map(|(n, _, _)| n.to_string()).collect();
    if has_sequence {
        expect.insert(0, "sequence".into());
    }
    if has_control {
        expect.push("control".into());
    }
    expect.push("recorder".into());
    let plant = Part::Plant {
        dir: dir.to_owned(),
        bus: bus_path.to_owned(),
        expect,
        stats: dir.join("plant-stats.json"),
        owner: std::process::id(),
    };
    let (pid, _) = sup.spawn("plant", command(&plant), &log("plant"), false)?;
    status("plant", pid, "clock", "logs/plant.log");

    // The others join once the initial frame is committed, all at one tick.
    let bus = Bus::open(bus_path)?;
    let started = Instant::now();
    while bus.tick() < 1 {
        if let Some(e) = sup.poll().into_iter().next() {
            outcome.crashed = Some((e.name.clone(), e.describe()));
            println!(
                "the plant ended before its first frame ({}):\n{}",
                e.describe(),
                sup.log_tail("plant", 20)
            );
            return Ok(outcome);
        }
        if stop.is_stopped() {
            outcome.interrupted = true;
            return Ok(outcome);
        }
        if started.elapsed() > Duration::from_secs(300) {
            return Err("the plant committed no frame in 300 s".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    println!(
        "  plant ready in {:.2} s: Rumoca compiled and initialised the model",
        started.elapsed().as_secs_f64()
    );

    if has_sequence {
        let part = Part::Play {
            bus: bus_path.to_owned(),
            sequence: dir.join("sequence.json"),
            result: dir.join("result.json"),
            at_end: if headless {
                vec![("sim/run".into(), 0.0)]
            } else {
                vec![]
            },
        };
        let (pid, _) = sup.spawn("sequence", command(&part), &log("sequence"), false)?;
        status("sequence", pid, "lockstep 0", "logs/sequence.log");
    }
    for (name, phase, rows) in LOCKSTEP {
        let part = Part::Map {
            bus: bus_path.to_owned(),
            name: name.into(),
            phase,
            rows: dir.join(rows),
        };
        let (pid, _) = sup.spawn(name, command(&part), &log(name), false)?;
        status(
            name,
            pid,
            &format!("lockstep {phase}"),
            &format!("logs/{name}.log"),
        );
    }
    if has_control {
        let part = Part::Control {
            bus: bus_path.to_owned(),
            table: dir.join("control.json"),
            stats: dir.join("control-stats.json"),
        };
        let (pid, _) = sup.spawn("control", command(&part), &log("control"), false)?;
        status(
            "control",
            pid,
            &format!("lockstep {CONTROL_PHASE}"),
            "logs/control.log",
        );
    }
    let part = Part::Record {
        bus: bus_path.to_owned(),
        frames: dir.join("frames.csv"),
        commands: dir.join("commands.csv"),
        prefixes: prepared.record.record.clone(),
        stats: dir.join("record-stats.json"),
    };
    let (pid, _) = sup.spawn("recorder", command(&part), &log("recorder"), false)?;
    status("recorder", pid, "observer", "logs/recorder.log");
    let mut gateway = None;
    if let Some(address) = serve {
        let part = Part::Serve {
            bus: bus_path.to_owned(),
            root: dir.to_owned(),
            address,
        };
        let (pid, stdout) = sup.spawn("gateway", command(&part), &log("gateway"), true)?;
        status("gateway", pid, "observer", "logs/gateway.log");
        let line =
            stdout.and_then(|s| supervise::first_line(s, &log("gateway"), Duration::from_secs(20)));
        match line.as_deref().and_then(|l| l.strip_prefix("serving ")) {
            Some(url) => {
                println!("operator screen: {url}");
                gateway = Some(url.to_owned());
            }
            None => println!("the gateway said nothing of where it serves"),
        }
    }

    // The repository the experiment is in, if it is in one.
    let file = Path::new(&prepared.record.file);
    let repo = match file.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let run_file = RunFile {
        experiment: prepared.record.file.clone(),
        dir: dir.display().to_string(),
        bus: bus_path.display().to_string(),
        headless,
        pids: sup.pids().into_iter().collect(),
        gateway,
        commit: git(repo, &["rev-parse", "HEAD"]),
        dirty: git(repo, &["status", "--porcelain"]).map(|s| !s.is_empty()),
    };
    std::fs::write(
        dir.join("run.json"),
        serde_json::to_string_pretty(&run_file)? + "\n",
    )?;
    if headless {
        println!("running");
    } else {
        println!("running; Ctrl-C ends the run");
    }
    let _ = std::io::stdout().flush();

    // Watch until the run is over.
    let mut sequence_over = !has_sequence;
    loop {
        for e in sup.poll() {
            if e.name == "sequence" && !sequence_over {
                sequence_over = true;
                outcome.result = read_json(&dir.join("result.json"));
                match &outcome.result {
                    Some(r) => print!("{}", report(r, seq_of(prepared), &prepared.record)),
                    None => {
                        outcome.crashed = Some((e.name.clone(), e.describe()));
                        println!(
                            "the sequence player ended ({}) with no result:\n{}",
                            e.describe(),
                            sup.log_tail("sequence", 20)
                        );
                    }
                }
                if !headless && outcome.crashed.is_none() {
                    println!("the sequence is over; the plant runs on until Ctrl-C");
                }
            } else if outcome.crashed.is_none() {
                outcome.crashed = Some((e.name.clone(), e.describe()));
                println!(
                    "{} ended ({}) while the run went on; the rest are brought down. Its log ends:\n{}",
                    e.name,
                    e.describe(),
                    sup.log_tail(&e.name, 20)
                );
            }
        }
        if outcome.crashed.is_some() || (headless && sequence_over) {
            break;
        }
        if stop.is_stopped() {
            outcome.interrupted = true;
            println!("stopping");
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    // End in order: the sequence's always steps need the clock.
    if sup.running("sequence") {
        sup.signal("sequence", SIGINT);
        if sup.wait("sequence", Duration::from_secs(60)).is_none() {
            sup.kill("sequence");
        }
        if outcome.result.is_none() {
            outcome.result = read_json(&dir.join("result.json"));
            if let Some(r) = &outcome.result {
                print!("{}", report(r, seq_of(prepared), &prepared.record));
            }
        }
    }
    sup.stop(&["plant"], SIGTERM, Duration::from_secs(10));
    // The maps, the loops and the recorder end on the clock leaving; the
    // recorder only once it has written every frame.
    let rest = [
        "io-up",
        "signals-up",
        "control",
        "signals-down",
        "io-down",
        "recorder",
    ];
    for name in rest {
        if sup.wait(name, Duration::from_secs(30)).is_none() {
            sup.signal(name, SIGTERM);
        }
    }
    // The gateway last: `stop` ends whoever is not named after the rest.
    sup.stop(&rest, SIGTERM, Duration::from_secs(10));
    Ok(outcome)
}

fn summary(outcome: &RunOutcome, dir: &Path) {
    println!("summary");
    if let Some(p) = &outcome.plant {
        let rate = p.steps as f64 / p.wall.max(1e-9);
        println!(
            "  plant: {} steps to {:.2} s of bus time in {:.2} s of wall time: {:.0} ticks/s, {:.1}x real time; {:.2} ms per step in Rumoca, {:.2} ms waiting for turns; start-up {:.2} s; {} overruns",
            p.steps,
            p.time,
            p.wall,
            rate,
            p.time / p.wall.max(1e-9),
            1e3 * p.solver / (p.steps.max(1) as f64),
            1e3 * p.turns / (p.steps.max(1) as f64),
            p.startup,
            p.overruns
        );
        if !p.dropped.is_empty() {
            println!("  dropped as dead: {}", p.dropped.join(", "));
        }
    }
    if let Some(r) = &outcome.recorded {
        println!(
            "  recorder: {} frames, {} commands, {} lost: {}",
            r["frames"],
            r["commands"],
            r["lost"],
            dir.join("frames.csv").display()
        );
    }
    if let Some((name, how)) = &outcome.crashed {
        println!("  {name} crashed: {how}");
    }
    if let Some(r) = &outcome.result {
        println!("  sequence {}", if r.passed { "passed" } else { "failed" });
    }
}
