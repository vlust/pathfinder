//! The bus: one shared-memory image of every value a running system has,
//! laid out from a table, that any number of processes read and write.
//!
//! A bus is a file, usually under `/dev/shm/`, that every process maps. It
//! is laid out from a [`Layout`], a table of named slots, and carries that
//! table inside itself, so a process needs only the path to open it. Each
//! slot holds an `f64`, the tick at which it was last written and the id of
//! the participant that wrote it. Reads never tear and never wait on a
//! lock; writes from several processes to one slot are safe and the last
//! one wins.
//!
//! One participant is the clock: the simulated plant, or the fieldbus cycle
//! on real hardware. Each `commit` advances the tick and copies every slot
//! into a ring of frames, so what every value was at any of the last `ring`
//! ticks stays answerable. Lockstep participants take one turn per tick in
//! the order of their phase, and the clock waits for all of them before it
//! steps; observers, such as a recorder or an operator's screen, follow
//! without holding anyone up. A participant whose process died is dropped
//! rather than waited for.
//!
//! The bus decides the memory layout, the order of turns within a tick, and
//! who is alive. It knows nothing of what a slot means, of simulation or of
//! Pathfinder: a name is a name, a value a number, and what is written when
//! is up to the participants. A [`Map`] is the one piece of meaning it
//! offers, rows that carry one slot into another through a transform, which
//! is what a simulated driver or a scaling table is.
//!
//! The bus is Linux-only: it relies on a shared mapping and on `/proc` to
//! tell a dead process from a slow one.

mod bus;
mod error;
pub mod layout;
pub mod map;
mod participant;
mod segment;

pub use bus::{layout_hash, Bus, Dump, Frame, FrameMeta, Reader, Sample, SlotId};
pub use error::{Error, FrameError, Result};
pub use layout::{Kind, Layout, Slot};
pub use map::{kelvin_to_pt100, pt100_to_kelvin, Map, Row, Transform, UnknownSlot};
pub use participant::{Participant, ParticipantInfo, Role, Settled, Turn};
