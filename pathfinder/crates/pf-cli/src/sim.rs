//! `pf sim run`, `pf sim plant` and `pf bus`: each reads its arguments and
//! runs one loop of `pf-sim` or `pf-ops`; `pf sim run` starts the others as
//! processes of this same binary.

use std::error::Error;
use std::io::Write;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Duration;

use pf_bus::{Bus, Role, Row};
use pf_ops::{Control, PlayOptions, RecordOptions, Sequence, ServeOptions, Stop};
use pf_sim::plant::{run_plant, PlantOptions};
use pf_sim::run::{Part, RunOptions};

use crate::{BusCommand, ElectricalArg, SimPlant, SimRun};

fn electrical(arg: ElectricalArg) -> pf_sim::Electrical {
    match arg {
        ElectricalArg::Off => pf_sim::Electrical::Off,
        ElectricalArg::Ideal => pf_sim::Electrical::Ideal,
        ElectricalArg::Resistive => pf_sim::Electrical::Resistive,
    }
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, Box<dyn Error>> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?)
}

fn write_json(path: &Path, value: &impl serde::Serialize) -> Result<(), Box<dyn Error>> {
    std::fs::write(path, serde_json::to_string_pretty(value)? + "\n")
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(())
}

/// The command line of this binary that runs `part`.
fn command(part: &Part) -> Command {
    let exe = std::env::current_exe().unwrap_or_else(|_| "pf".into());
    let mut c = Command::new(exe);
    match part {
        Part::Plant {
            dir,
            bus,
            expect,
            stats,
            owner,
        } => {
            c.args(["sim", "plant"]).arg(dir).arg("--bus").arg(bus);
            for name in expect {
                c.arg("--expect").arg(name);
            }
            c.arg("--stats").arg(stats);
            c.arg("--owner").arg(owner.to_string());
        }
        Part::Map {
            bus,
            name,
            phase,
            rows,
        } => {
            c.args(["bus", "map"]).arg(bus);
            c.args(["--name", name, "--phase", &phase.to_string()])
                .arg(rows);
        }
        Part::Play {
            bus,
            sequence,
            result,
            at_end,
        } => {
            c.args(["bus", "play"]).arg(bus).arg(sequence);
            c.arg("--result").arg(result);
            for (slot, value) in at_end {
                c.arg("--at-end").arg(format!("{slot}={value}"));
            }
        }
        Part::Control { bus, table, stats } => {
            c.args(["bus", "control"]).arg(bus).arg(table);
            c.arg("--phase")
                .arg(pf_sim::run::CONTROL_PHASE.to_string())
                .arg("--stats")
                .arg(stats);
        }
        Part::Record {
            bus,
            frames,
            commands,
            prefixes,
            stats,
        } => {
            c.args(["bus", "record"]).arg(bus);
            c.arg("--frames")
                .arg(frames)
                .arg("--commands")
                .arg(commands);
            for p in prefixes {
                c.arg("--prefix").arg(p);
            }
            // The recorder joins after the initial frame: it starts there.
            c.arg("--backfill").arg("--stats").arg(stats);
        }
        Part::Serve { bus, root, address } => {
            c.args(["bus", "serve"]).arg(bus);
            c.arg("--root").arg(root).arg("--address").arg(address);
        }
    }
    c
}

pub(crate) fn run(args: &SimRun) -> Result<ExitCode, Box<dyn Error>> {
    let options = RunOptions {
        dir: args.output.clone(),
        headless: args.headless,
        overrides: pf_sim::experiment::Overrides {
            electrical: args.electrical.map(electrical),
            pace: args.pace,
        },
        serve: (!args.no_serve).then(|| args.serve.clone()),
    };
    let outcome = pf_sim::run::run(&args.experiment, &options, &command)?;
    Ok(if outcome.passed(args.headless) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

pub(crate) fn plant(args: &SimPlant) -> Result<(), Box<dyn Error>> {
    let stop = Stop::on_signals()?;
    let options = PlantOptions {
        expect: args.expect.clone(),
        wait: Duration::from_secs_f64(args.wait),
        bus_owner: args.owner,
        ..PlantOptions::default()
    };
    let stats = run_plant(&args.dir, &args.bus, &options, &stop)?;
    eprintln!(
        "plant: {} steps to {} s, {} overruns, ended {:?}",
        stats.steps, stats.time, stats.overruns, stats.ended
    );
    if let Some(path) = &args.stats {
        write_json(path, &stats)?;
    }
    Ok(())
}

pub(crate) fn bus(command: BusCommand) -> Result<ExitCode, Box<dyn Error>> {
    match command {
        BusCommand::Dump { bus, watch } => {
            let stop = Stop::on_signals()?;
            loop {
                let b = Bus::open(&bus)?;
                let mut out = std::io::stdout().lock();
                let clear = if watch { "\x1b[2J\x1b[H" } else { "" };
                // A reader that went away, `| head`, ends the dump.
                if write!(out, "{clear}{}", b.dump())
                    .and_then(|()| out.flush())
                    .is_err()
                {
                    break;
                }
                if !watch || stop.is_stopped() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
        BusCommand::Set { bus, slot, value } => {
            let b = Bus::open(&bus)?;
            let id = b
                .slot(&slot)
                .ok_or_else(|| format!("the bus has no slot {slot:?}"))?;
            let value = crate::parse_value(&value)?;
            let me = b.join("pf bus set", Role::Observer)?;
            me.write(id, value);
            println!("{slot} = {value} at tick {}", b.read(id).tick);
        }
        BusCommand::Map {
            bus,
            name,
            phase,
            rows,
        } => {
            let rows: Vec<Row> = read(&rows)?;
            let stop = Stop::on_signals()?;
            let stats = pf_ops::run_map(&bus, &name, phase, &rows, &stop)?;
            eprintln!(
                "map {name}: {} turns, {} writes, {} skipped, {} contested, ended {:?}",
                stats.turns, stats.writes, stats.skipped, stats.contested, stats.ended
            );
        }
        BusCommand::Control {
            bus,
            table,
            name,
            phase,
            stats,
        } => {
            let table: Control = read(&table)?;
            let stop = Stop::on_signals()?;
            let s = pf_ops::run_control(&bus, &name, phase, &table, &stop)?;
            eprintln!(
                "control {name}: {} loops, {} turns, {} skipped, {} contested, {} trips, ended {:?}",
                table.loops.len(),
                s.turns,
                s.skipped,
                s.contested,
                s.trips,
                s.ended
            );
            if let Some(path) = stats {
                write_json(&path, &s)?;
            }
        }
        BusCommand::Play {
            bus,
            sequence,
            name,
            phase,
            result,
            at_end,
        } => {
            let sequence: Sequence = read(&sequence)?;
            let stop = Stop::on_signals()?;
            let options = PlayOptions {
                name,
                phase,
                result,
                at_end,
            };
            let r = pf_ops::play(&bus, &sequence, &options, &stop)?;
            eprintln!(
                "sequence {}: {} ({:?}){}",
                r.sequence,
                if r.passed { "passed" } else { "failed" },
                r.ended,
                r.failure.map(|f| format!(": {f}")).unwrap_or_default()
            );
            if !r.passed {
                return Ok(ExitCode::FAILURE);
            }
        }
        BusCommand::Record {
            bus,
            frames,
            commands,
            prefix,
            backfill,
            stats,
        } => {
            let stop = Stop::on_signals()?;
            let mut options = RecordOptions::new(frames, commands);
            options.prefixes = prefix;
            options.backfill = backfill;
            let s = pf_ops::record(&bus, &options, &stop)?;
            eprintln!(
                "recorder: {} frames, {} commands, {} lost, ended {:?}",
                s.frames, s.commands, s.lost, s.ended
            );
            if let Some(path) = stats {
                write_json(&path, &s)?;
            }
        }
        BusCommand::Serve { bus, root, address } => {
            let stop = Stop::on_signals()?;
            let options = ServeOptions {
                address,
                root,
                ..ServeOptions::default()
            };
            let server = pf_ops::serve(&bus, &options, &stop)?;
            println!("serving http://{}/", server.addr());
            std::io::stdout().flush()?;
            server.join();
        }
    }
    Ok(ExitCode::SUCCESS)
}
