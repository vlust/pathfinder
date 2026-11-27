//! A map as a lockstep participant: one table of rows applied once per tick.
//!
//! The same loop is a simulated device driver (`ch/…` to `model/…` and back)
//! and the scaling between a device's channels and the signals an operator
//! reads (`sig/…` to `ch/…` and back); only the table differs. Its phase
//! places it in the tick: with scaling out at 1, drivers at 2 and scaling in
//! at 3, a setpoint written at phase 0 of tick `k` reaches the plant's step
//! after `k`, and what the plant committed at `k + 1` is a signal again by
//! the end of tick `k + 1`.
//!
//! A row writes only when its source was written again, as [`pf_bus::Map`]
//! does, and is never re-asserted on a period. A slot keeps its value
//! between writes, so re-asserting carries nothing new; what it would do is
//! overwrite anyone else who wrote the destination, every period, so that
//! two writers to one slot fight in a pattern nobody configured and the
//! record shows one of them winning by turns. A second writer to a map's
//! destination is a mistake in the tables or a deliberate override by hand,
//! and either way it should be seen: the loop counts every such write as
//! `contested` and names the writer on stderr the first time per row. The
//! first turn writes every row, so a map that starts or restarts mid-run
//! brings its destinations up to date at once.

use std::collections::HashMap;
use std::path::Path;

use pf_bus::{Bus, Error as BusError, Map, Role, Row, SlotId};

use crate::{writer_name, End, Result, Stop, Watch, POLL};

/// What a map's loop did, and why it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapStats {
    /// Turns taken.
    pub turns: u64,
    /// Rows written, over all turns.
    pub writes: u64,
    /// Ticks committed that this map had no turn on, because it joined
    /// mid-tick or was not waited for.
    pub skipped: u64,
    /// Writes by someone else to one of this map's destinations, seen at the
    /// start of a turn.
    pub contested: u64,
    pub ended: End,
}

/// Joins the bus at `bus_path` as `name`, a lockstep participant of `phase`,
/// and applies `rows` once per turn until `stop` is set, the bus is
/// superseded or the clock has left. A row naming a slot the bus does not
/// have is refused before the map joins.
pub fn run_map(
    bus_path: &Path,
    name: &str,
    phase: u8,
    rows: &[Row],
    stop: &Stop,
) -> Result<MapStats> {
    let bus = Bus::open(bus_path)?;
    let map = Map::resolve(&bus, rows)?;
    let dests: Vec<SlotId> = rows
        .iter()
        .map(|r| bus.slot(&r.to).expect("resolved above"))
        .collect();
    let me = bus.join(name, Role::Lockstep { phase })?;
    let mut stats = MapStats {
        turns: 0,
        writes: 0,
        skipped: 0,
        contested: 0,
        ended: End::Stopped,
    };
    // The version each destination had after this map's last turn.
    let mut after: Vec<Option<u64>> = vec![None; dests.len()];
    let mut reported = vec![false; dests.len()];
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
        for (i, &d) in dests.iter().enumerate() {
            let s = bus.read(d);
            if after[i].is_some_and(|v| v != s.version) && s.source != me.id() {
                stats.contested += 1;
                if !reported[i] {
                    reported[i] = true;
                    let names: HashMap<u64, String> = bus
                        .participants()
                        .into_iter()
                        .map(|p| (p.id, p.name))
                        .collect();
                    eprintln!(
                        "map {name}: row {i} ({} -> {}): {} wrote the destination at tick {}; \
                         this map writes it again only when its source changes",
                        rows[i].from,
                        rows[i].to,
                        writer_name(&names, s.source),
                        s.tick
                    );
                }
            }
        }
        stats.writes += map.run(&me) as u64;
        for (i, &d) in dests.iter().enumerate() {
            after[i] = Some(bus.read(d).version);
        }
        me.done(turn)?;
    }
    Ok(stats)
}
