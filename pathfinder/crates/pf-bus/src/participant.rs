//! Who takes part in a bus, and the lockstep that orders them within a
//! tick.
//!
//! A participant is an entry in a fixed table in the segment: its id, OS
//! pid, role, name and the last tick it acknowledged. The clock commits a
//! tick; every lockstep participant then takes its turn, lower phases first,
//! and acknowledges it; the clock waits until all have before it steps and
//! commits the next. Participants of equal phase run in no order against
//! each other. Observers are in the table so a dump can name them and a
//! recorder can say who wrote what, but nobody ever waits for one.
//!
//! Waiting is polling: a short spin, then yielding, then sleeps of 50 µs.
//! It costs a core while it spins and up to a sleep's latency per hand-over
//! after that; the tests measure it. A futex on the tick word and on each
//! entry's acknowledged tick is the obvious next step, and works across
//! processes on a shared mapping.
//!
//! A participant whose process has died would hold everyone up. Whoever is
//! waiting on it checks, every few milliseconds of waiting, whether its pid
//! is still alive in `/proc` (and still the same process, by its start
//! time); a dead one is dropped from the table and named in what the wait
//! returns. This only works where every participant shares one pid
//! namespace.
//!
//! Joining mid-run is ordered as far as it can be. A lockstep participant
//! goes live with the latest tick as acknowledged, reads the latest tick
//! again and acknowledges that one: it takes its first turn on the first
//! tick committed after it was visibly live, so every participant that
//! waits on it for that tick sees it, and it skips at most the tick during
//! which it joined.

use std::fs;
use std::sync::atomic::Ordering::*;
use std::time::{Duration, Instant};

use crate::bus::{Bus, SlotId};
use crate::error::{Error, Result};
use crate::segment::{hdr, part, NAME_MAX};

/// What a participant does on the bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Advances time and commits frames. At most one per bus.
    Clock,
    /// Takes a turn on every tick, after every lockstep participant of a
    /// lower phase, before the clock steps.
    Lockstep { phase: u8 },
    /// Reads and writes when it likes and never holds the clock up.
    Observer,
}

impl Role {
    fn encode(self) -> u64 {
        match self {
            Role::Clock => 1,
            Role::Lockstep { phase } => 2 | (phase as u64) << 8,
            Role::Observer => 3,
        }
    }

    fn decode(w: u64) -> Option<Role> {
        match w & 0xff {
            1 => Some(Role::Clock),
            2 => Some(Role::Lockstep {
                phase: (w >> 8) as u8,
            }),
            3 => Some(Role::Observer),
            _ => None,
        }
    }
}

/// A participant as the table has it.
#[derive(Debug, Clone, PartialEq)]
pub struct ParticipantInfo {
    pub id: u64,
    pub name: String,
    pub pid: u32,
    pub role: Role,
    /// The last tick it acknowledged.
    pub acked: u64,
}

/// Where a participant's wait got to: the tick it may now work on.
#[derive(Debug, Clone, PartialEq)]
#[must_use = "hand the turn back with `done`"]
pub struct Turn {
    pub tick: u64,
    /// The clock's time at `tick`; NaN in the one case the ring no longer
    /// has the frame, a ring of one frame and a clock that did not wait.
    pub time: f64,
    /// Ticks committed since this participant's last turn that it never
    /// had: 0 while the clock waits for it.
    pub skipped: u64,
    /// Participants found dead while waiting, and dropped.
    pub dropped: Vec<String>,
}

/// Where the clock's wait got to: every lockstep participant has
/// acknowledged `tick`.
#[derive(Debug, Clone, PartialEq)]
pub struct Settled {
    pub tick: u64,
    /// Participants found dead while waiting, and dropped.
    pub dropped: Vec<String>,
}

/// The polling every wait shares.
pub(crate) struct Poll {
    start: Instant,
    next_check: Duration,
}

const SPIN: Duration = Duration::from_micros(20);
const YIELD: Duration = Duration::from_micros(500);
const SLEEP: Duration = Duration::from_micros(50);
const FIRST_CHECK: Duration = Duration::from_millis(1);
const CHECK_EVERY: Duration = Duration::from_millis(10);

impl Poll {
    pub fn new() -> Poll {
        Poll {
            start: Instant::now(),
            next_check: FIRST_CHECK,
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    pub fn pause(&self) {
        let e = self.start.elapsed();
        if e < SPIN {
            for _ in 0..64 {
                std::hint::spin_loop();
            }
        } else if e < YIELD {
            std::thread::yield_now();
        } else {
            std::thread::sleep(SLEEP);
        }
    }

    /// Whether it is time to look for dead processes again.
    fn check_due(&mut self) -> bool {
        if self.start.elapsed() >= self.next_check {
            self.next_check = self.start.elapsed() + CHECK_EVERY;
            true
        } else {
            false
        }
    }
}

/// The start time of a process, field 22 of `/proc/<pid>/stat`, and whether
/// it is a zombie. `None` when the process does not exist; `Some((0, _))`
/// when its stat cannot be read for another reason.
fn proc_stat(pid: &str) -> Option<(u64, bool)> {
    match fs::read_to_string(format!("/proc/{pid}/stat")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => Some((0, false)),
        Ok(s) => {
            // The command name is in parentheses and may hold anything, so
            // the fields are counted from the last `)`.
            let rest = s.rfind(')').map(|i| &s[i + 1..]).unwrap_or("");
            let mut f = rest.split_whitespace();
            let state = f.next().unwrap_or("");
            let start = f.nth(18).and_then(|w| w.parse().ok()).unwrap_or(0);
            Some((start, matches!(state, "Z" | "X")))
        }
    }
}

fn own_start() -> u64 {
    proc_stat("self").map(|(s, _)| s).unwrap_or(0)
}

/// Whether the process `pid`, started at `start` (0 for unknown), is still
/// running.
pub(crate) fn alive(pid: u64, start: u64) -> bool {
    match proc_stat(&pid.to_string()) {
        None => false,
        Some((_, true)) => false,
        Some((s, false)) => start == 0 || s == 0 || s == start,
    }
}

/// One entry as read at one moment.
#[derive(Debug, Clone)]
struct Entry {
    index: usize,
    id: u64,
    pid: u64,
    start: u64,
    role: Role,
    acked: u64,
    name: String,
}

impl Bus {
    fn entry_word(&self, index: usize, off: usize) -> &std::sync::atomic::AtomicU64 {
        self.word(self.inner.geo.part(index) + off)
    }

    /// Reads entry `index` if it is live and stays the same participant
    /// while it is read.
    fn entry(&self, index: usize) -> Option<Entry> {
        let w = |off| self.entry_word(index, off).load(SeqCst);
        let id = w(part::STATE);
        if id == 0 || id & part::CLAIM != 0 {
            return None;
        }
        let len = (w(part::NAME_LEN) as usize).min(NAME_MAX);
        let bytes = self
            .inner
            .seg
            .read_bytes(self.inner.geo.part(index) + part::NAME, len);
        let e = Entry {
            index,
            id,
            pid: w(part::PID),
            start: w(part::START),
            role: Role::decode(w(part::ROLE))?,
            acked: w(part::ACKED),
            name: String::from_utf8_lossy(&bytes).into_owned(),
        };
        (w(part::STATE) == id).then_some(e)
    }

    fn entries(&self) -> impl Iterator<Item = Entry> + '_ {
        (0..self.inner.geo.parts_cap).filter_map(|i| self.entry(i))
    }

    /// Every live participant.
    pub fn participants(&self) -> Vec<ParticipantInfo> {
        self.entries()
            .map(|e| ParticipantInfo {
                id: e.id,
                name: e.name,
                pid: e.pid as u32,
                role: e.role,
                acked: e.acked,
            })
            .collect()
    }

    /// Drops entry `index` if it is still participant `id`; returns whether
    /// this call dropped it.
    fn drop_entry(&self, index: usize, id: u64) -> bool {
        let gone = self
            .entry_word(index, part::STATE)
            .compare_exchange(id, 0, SeqCst, SeqCst)
            .is_ok();
        if gone {
            let _ = self
                .word(hdr::CLOCK_ID)
                .compare_exchange(id, 0, SeqCst, SeqCst);
        }
        gone
    }

    fn drop_if_dead(&self, e: &Entry, dropped: &mut Vec<String>) {
        if !alive(e.pid, e.start) && self.drop_entry(e.index, e.id) {
            dropped.push(e.name.clone());
        }
    }

    /// Drops every participant whose process has died, and every entry left
    /// half-filled by a process that died while joining; returns the names
    /// of the participants dropped.
    pub fn reap(&self) -> Vec<String> {
        let mut dropped = Vec::new();
        for i in 0..self.inner.geo.parts_cap {
            let state = self.entry_word(i, part::STATE).load(SeqCst);
            if state & part::CLAIM != 0 && !alive(state & !part::CLAIM, 0) {
                let _ = self
                    .entry_word(i, part::STATE)
                    .compare_exchange(state, 0, SeqCst, SeqCst);
            } else if let Some(e) = self.entry(i) {
                self.drop_if_dead(&e, &mut dropped);
            }
        }
        dropped
    }

    /// Registers in the participant table.
    ///
    /// The participant leaves when it is dropped. Its name is at most 64
    /// bytes and need not be unique, but a dump and a recorder are clearer
    /// when it is. A second clock is refused while the first one's process
    /// is alive.
    pub fn join(&self, name: &str, role: Role) -> Result<Participant> {
        if name.is_empty() || name.len() > NAME_MAX {
            return Err(Error::BadName(name.to_owned()));
        }
        let id = self.word(hdr::NEXT_ID).fetch_add(1, SeqCst);
        if role == Role::Clock {
            let clock = self.word(hdr::CLOCK_ID);
            if let Err(holder) = clock.compare_exchange(0, id, SeqCst, SeqCst) {
                self.reap();
                if clock.compare_exchange(0, id, SeqCst, SeqCst).is_err() {
                    let holder = self
                        .entries()
                        .find(|e| e.id == holder)
                        .map(|e| e.name)
                        .unwrap_or_else(|| format!("#{holder}"));
                    return Err(Error::ClockTaken { holder });
                }
            }
        }
        let index = match self.claim() {
            Some(i) => i,
            None => {
                self.reap();
                match self.claim() {
                    Some(i) => i,
                    None => {
                        let _ = self
                            .word(hdr::CLOCK_ID)
                            .compare_exchange(id, 0, SeqCst, SeqCst);
                        return Err(Error::TableFull(self.inner.geo.parts_cap));
                    }
                }
            }
        };
        let w = |off, v| self.entry_word(index, off).store(v, SeqCst);
        w(part::PID, std::process::id() as u64);
        w(part::START, own_start());
        w(part::ROLE, role.encode());
        w(part::NAME_LEN, name.len() as u64);
        for k in 0..NAME_MAX / 8 {
            w(part::NAME + 8 * k, 0);
        }
        self.inner
            .seg
            .write_bytes(self.inner.geo.part(index) + part::NAME, name.as_bytes());
        w(part::ACKED, self.tick());
        w(part::STATE, id);
        // Acknowledge the tick that was current once this entry was visibly
        // live: every later tick is this participant's, and everyone who
        // waits on it for such a tick sees it in the table.
        w(part::ACKED, self.tick());
        Ok(Participant {
            bus: self.clone(),
            index,
            id,
            name: name.to_owned(),
            role,
            left: false,
        })
    }

    fn claim(&self) -> Option<usize> {
        let claim = part::CLAIM | std::process::id() as u64;
        (0..self.inner.geo.parts_cap).find(|&i| {
            self.entry_word(i, part::STATE)
                .compare_exchange(0, claim, SeqCst, SeqCst)
                .is_ok()
        })
    }
}

/// One process's (or thread's) place on a bus: what it writes with, and
/// for the clock and lockstep participants, what they wait with.
#[derive(Debug)]
pub struct Participant {
    bus: Bus,
    index: usize,
    id: u64,
    name: String,
    role: Role,
    left: bool,
}

impl Participant {
    pub fn bus(&self) -> &Bus {
        &self.bus
    }

    /// The id that stamps this participant's writes; never reused on this
    /// bus.
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn role(&self) -> Role {
        self.role
    }

    /// Writes a slot, stamped with this participant's id and the latest
    /// tick. Writers to one slot exclude each other for the few stores a
    /// write takes, and the last one in wins.
    pub fn write(&self, slot: SlotId, value: f64) {
        self.bus.write_as(slot, value, self.id);
    }

    fn live(&self) -> Result<()> {
        if self.bus.entry_word(self.index, part::STATE).load(SeqCst) == self.id {
            Ok(())
        } else {
            Err(Error::Evicted(self.name.clone()))
        }
    }

    fn need(&self, ok: bool, what: &'static str) -> Result<()> {
        if ok {
            Ok(())
        } else {
            Err(Error::WrongRole {
                name: self.name.clone(),
                role: self.role,
                what,
            })
        }
    }

    fn acked(&self) -> &std::sync::atomic::AtomicU64 {
        self.bus.entry_word(self.index, part::ACKED)
    }

    /// Commits the next tick at the clock's `time` (seconds) and returns
    /// it. Only the clock commits.
    pub fn commit(&self, time: f64) -> Result<u64> {
        self.need(self.role == Role::Clock, "commit")?;
        self.live()?;
        let k = self.bus.commit(time);
        self.acked().store(k, SeqCst);
        Ok(k)
    }

    /// For the clock: waits until every lockstep participant has
    /// acknowledged the latest tick. Participants found dead on the way are
    /// dropped and named; when `timeout` runs out the error names whoever is
    /// still being waited on.
    pub fn wait_settled(&self, timeout: Duration) -> Result<Settled> {
        self.need(self.role == Role::Clock, "wait for the tick to settle")?;
        let tick = self.bus.tick();
        let mut poll = Poll::new();
        let mut dropped = Vec::new();
        loop {
            let pending: Vec<Entry> = self
                .bus
                .entries()
                .filter(|e| matches!(e.role, Role::Lockstep { .. }) && e.acked < tick)
                .collect();
            if pending.is_empty() {
                return Ok(Settled { tick, dropped });
            }
            self.give_up_if(&poll, timeout, tick, &pending)?;
            if poll.check_due() {
                pending
                    .iter()
                    .for_each(|e| self.bus.drop_if_dead(e, &mut dropped));
            }
            poll.pause();
        }
    }

    fn give_up_if(&self, poll: &Poll, timeout: Duration, tick: u64, on: &[Entry]) -> Result<()> {
        if self.bus.superseded() {
            return Err(Error::Superseded {
                path: self.bus.path().to_owned(),
            });
        }
        self.live()?;
        if poll.elapsed() >= timeout {
            let mut waiting_for: Vec<String> = on.iter().map(|e| e.name.clone()).collect();
            if waiting_for.is_empty() {
                waiting_for.push("a clock to commit (none has joined)".to_owned());
            }
            return Err(Error::Timeout { tick, waiting_for });
        }
        Ok(())
    }

    /// For a lockstep participant: waits until a tick it has not handled is
    /// committed and every lockstep participant of a lower phase has
    /// acknowledged it. Hand the turn back with [`done`](Participant::done)
    /// once this participant's work for the tick is written.
    pub fn wait_turn(&self, timeout: Duration) -> Result<Turn> {
        let Role::Lockstep { phase } = self.role else {
            return Err(Error::WrongRole {
                name: self.name.clone(),
                role: self.role,
                what: "wait for a turn",
            });
        };
        let mine = self.acked().load(SeqCst);
        let mut poll = Poll::new();
        let mut dropped = Vec::new();
        loop {
            let tick = self.bus.tick();
            let pending: Vec<Entry> = if tick > mine {
                self.bus
                    .entries()
                    .filter(|e| {
                        matches!(e.role, Role::Lockstep { phase: q } if q < phase) && e.acked < tick
                    })
                    .collect()
            } else {
                self.bus
                    .entries()
                    .filter(|e| e.role == Role::Clock)
                    .collect()
            };
            if tick > mine && pending.is_empty() {
                let time = self.bus.frame_meta(tick).map_or(f64::NAN, |m| m.time);
                return Ok(Turn {
                    tick,
                    time,
                    skipped: tick - mine - 1,
                    dropped,
                });
            }
            self.give_up_if(&poll, timeout, mine + 1, &pending)?;
            if poll.check_due() {
                pending
                    .iter()
                    .for_each(|e| self.bus.drop_if_dead(e, &mut dropped));
            }
            poll.pause();
        }
    }

    /// Acknowledges a turn: this participant's work for `turn.tick` is on
    /// the bus.
    pub fn done(&self, turn: Turn) -> Result<()> {
        self.live()?;
        self.acked().fetch_max(turn.tick, SeqCst);
        Ok(())
    }

    /// Leaves the bus now; dropping the participant does the same.
    pub fn leave(mut self) {
        self.leave_now();
    }

    fn leave_now(&mut self) {
        if !self.left {
            self.left = true;
            self.bus.drop_entry(self.index, self.id);
        }
    }
}

impl Drop for Participant {
    fn drop(&mut self) {
        self.leave_now();
    }
}
