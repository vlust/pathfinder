//! The recorder: every frame to a file, and every command with who gave it,
//! without ever holding the clock up.
//!
//! The recorder is an observer. It follows the ring frame by frame, so it
//! writes every tick exactly once for as long as it keeps up, and when it
//! falls more than a ring behind it says how many frames it lost and before
//! which tick, in its stats and on stderr. The frames file is CSV, a header
//! `tick,time,<slot…>` and one row per frame. The commands file is CSV too,
//! `tick,time,slot,value,writer`: one line for each command slot whenever its
//! value or its writer differs from the frame before, the first frame giving
//! one line per command slot as the state the record starts from. The tick
//! of a command is the frame it first appears in, one after the tick it was
//! written during. A slot written twice between frames, or rewritten with
//! the same value by the same writer, is one line or none: a frame holds the
//! last value and writer, not the writes.
//!
//! Writers are named, not numbered. The participant table forgets a writer
//! when it leaves, so the recorder keeps every id it has seen with its name,
//! reading the table whenever a frame shows an id it does not know and
//! whenever it has caught up. A writer that joins, writes and leaves between
//! two such reads is written `#<id>`.
//!
//! A recorder that starts mid-run starts at the next frame, or with
//! `backfill` at the oldest the ring still holds. When the bus is superseded
//! or the clock leaves, it writes what the ring still holds of the old bus
//! and ends; a new bus is a new run and a new record, which its caller
//! starts.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pf_bus::{Bus, FrameError, Role};
use serde::Serialize;

use crate::{io, writer_name, End, Pattern, Result, Stop, Watch, POLL};

/// What to record and where.
#[derive(Debug, Clone)]
pub struct RecordOptions {
    pub name: String,
    /// The frames file.
    pub frames: PathBuf,
    /// The commands file, if one is wanted.
    pub commands: Option<PathBuf>,
    /// Record only slots whose names start with one of these; every slot when
    /// empty.
    pub prefixes: Vec<String>,
    /// The slots whose changes are commands.
    pub commanded: Vec<Pattern>,
    /// Start at the oldest frame the ring holds rather than the next one.
    pub backfill: bool,
}

impl RecordOptions {
    /// Every slot into `frames`, commands as [`Pattern::commands`] into
    /// `commands`, from the next frame on.
    pub fn new(frames: impl Into<PathBuf>, commands: Option<PathBuf>) -> RecordOptions {
        RecordOptions {
            name: "recorder".to_owned(),
            frames: frames.into(),
            commands,
            prefixes: Vec::new(),
            commanded: Pattern::commands(),
            backfill: false,
        }
    }
}

/// Frames the recorder never saw, because the ring had overwritten them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Gap {
    /// How many frames were lost.
    pub lost: u64,
    /// The first tick recorded after them.
    pub before: u64,
}

/// What a recorder wrote, and why it ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecordStats {
    pub frames: u64,
    pub first_tick: Option<u64>,
    pub last_tick: Option<u64>,
    pub commands: u64,
    /// Frames lost in all, the sum over `gaps`.
    pub lost: u64,
    pub gaps: Vec<Gap>,
    pub ended: End,
}

/// A CSV field: as it is, or quoted when it holds a comma, a quote or a line
/// break.
fn field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

/// Records the bus at `bus_path` until `stop` is set, the bus is superseded
/// or the clock has left, and returns what it wrote.
pub fn record(bus_path: &Path, options: &RecordOptions, stop: &Stop) -> Result<RecordStats> {
    let bus = Bus::open(bus_path)?;
    let columns: Vec<usize> = bus
        .slots()
        .filter(|(_, n)| {
            options.prefixes.is_empty() || options.prefixes.iter().any(|p| n.starts_with(p))
        })
        .map(|(id, _)| id.index())
        .collect();
    let commanded: Vec<usize> = bus
        .slots()
        .filter(|(_, n)| Pattern::any(&options.commanded, n))
        .map(|(id, _)| id.index())
        .collect();
    let names: Vec<String> = bus.slots().map(|(_, n)| field(n)).collect();

    let create = |path: &Path| -> Result<BufWriter<File>> {
        Ok(BufWriter::with_capacity(
            1 << 20,
            File::create(path).map_err(io(path))?,
        ))
    };
    let mut frames = create(&options.frames)?;
    let mut commands = options.commands.as_deref().map(create).transpose()?;
    let frames_path = options.frames.clone();
    let commands_path = options.commands.clone().unwrap_or_default();

    let mut header = String::from("tick,time");
    for &c in &columns {
        header.push(',');
        header.push_str(&names[c]);
    }
    header.push('\n');
    frames
        .write_all(header.as_bytes())
        .map_err(io(&frames_path))?;
    if let Some(w) = &mut commands {
        w.write_all(b"tick,time,slot,value,writer\n")
            .map_err(io(&commands_path))?;
    }

    // Where to start is read before joining: a clock that waits for the
    // recorder to join before its first commit then has every frame
    // recorded, where a position read after joining could already be past
    // the first one.
    let ring = bus.layout().ring as u64;
    let mut next = if options.backfill {
        // The oldest frame may be the one the next commit is overwriting.
        (bus.tick() + 2).saturating_sub(ring).max(1)
    } else {
        bus.tick() + 1
    };
    let _me = bus.join(&options.name, Role::Observer)?;

    let n = bus.slot_count();
    let (mut values, mut sources) = (vec![0.0; n], vec![0u64; n]);
    let mut prev: Option<(Vec<f64>, Vec<u64>)> = None;
    let mut who: HashMap<u64, String> = HashMap::new();
    let learn = |who: &mut HashMap<u64, String>| {
        for p in bus.participants() {
            who.entry(p.id).or_insert(p.name);
        }
    };
    learn(&mut who);
    let mut stats = RecordStats {
        frames: 0,
        first_tick: None,
        last_tick: None,
        commands: 0,
        lost: 0,
        gaps: Vec::new(),
        ended: End::Stopped,
    };
    let mut watch = Watch::default();
    // The last tick to record once the loop has been told to end.
    let mut until: Option<(u64, End)> = None;
    let mut flushed = Instant::now();
    let mut row = String::with_capacity(32 * (columns.len() + 2));
    loop {
        if until.is_none() && stats.frames.is_multiple_of(256) {
            if stop.is_stopped() {
                until = Some((bus.tick(), End::Stopped));
            } else if bus.superseded() {
                until = Some((bus.tick(), End::Superseded));
            }
        }
        if let Some((last, why)) = until {
            if next > last {
                stats.ended = why;
                break;
            }
        }
        match bus.frame_with_sources(next, &mut values, &mut sources) {
            Ok(meta) => {
                if sources.iter().any(|s| *s != 0 && !who.contains_key(s)) {
                    learn(&mut who);
                }
                row.clear();
                row.push_str(&meta.tick.to_string());
                row.push(',');
                row.push_str(&meta.time.to_string());
                for &c in &columns {
                    row.push(',');
                    row.push_str(&values[c].to_string());
                }
                row.push('\n');
                frames.write_all(row.as_bytes()).map_err(io(&frames_path))?;
                if let Some(w) = &mut commands {
                    for &c in &commanded {
                        let changed = match &prev {
                            None => true,
                            Some((pv, ps)) => {
                                pv[c].to_bits() != values[c].to_bits() || ps[c] != sources[c]
                            }
                        };
                        if changed {
                            writeln!(
                                w,
                                "{},{},{},{},{}",
                                meta.tick,
                                meta.time,
                                names[c],
                                values[c],
                                field(&writer_name(&who, sources[c]))
                            )
                            .map_err(io(&commands_path))?;
                            stats.commands += 1;
                        }
                    }
                    match &mut prev {
                        Some((pv, ps)) => {
                            pv.copy_from_slice(&values);
                            ps.copy_from_slice(&sources);
                        }
                        None => prev = Some((values.clone(), sources.clone())),
                    }
                }
                stats.frames += 1;
                stats.first_tick.get_or_insert(meta.tick);
                stats.last_tick = Some(meta.tick);
                next += 1;
            }
            Err(FrameError::Gone) => {
                let oldest = (bus.tick() + 2).saturating_sub(ring).max(1);
                let to = oldest.max(next + 1);
                let lost = to - next;
                eprintln!(
                    "record: lost {lost} frames before tick {to}: the ring keeps {ring} \
                     and the recorder fell behind"
                );
                stats.lost += lost;
                stats.gaps.push(Gap { lost, before: to });
                next = to;
            }
            Err(FrameError::NotYet) => {
                learn(&mut who);
                if flushed.elapsed() >= Duration::from_millis(200) {
                    frames.flush().map_err(io(&frames_path))?;
                    if let Some(w) = &mut commands {
                        w.flush().map_err(io(&commands_path))?;
                    }
                    flushed = Instant::now();
                }
                if until.is_none() {
                    if let Some(why) = watch.end(&bus, Some(stop)) {
                        // Whatever was committed meanwhile is still recorded.
                        until = Some((bus.tick(), why));
                        continue;
                    }
                }
                bus.wait_tick(next - 1, POLL);
            }
        }
    }
    frames.flush().map_err(io(&frames_path))?;
    if let Some(w) = &mut commands {
        w.flush().map_err(io(&commands_path))?;
    }
    if stats.lost > 0 {
        eprintln!(
            "record: {} frames lost in {} gaps",
            stats.lost,
            stats.gaps.len()
        );
    }
    Ok(stats)
}
