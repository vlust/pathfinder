//! What can go wrong with a bus, by what the caller can do about it.

use std::path::PathBuf;

/// An error from creating, opening or taking part in a bus.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{}: not a bus (no magic)", path.display())]
    NotABus { path: PathBuf },
    #[error("{}: bus format {found}, this build reads {expected}", path.display())]
    Version {
        path: PathBuf,
        found: u64,
        expected: u64,
    },
    #[error("{}: the file is {len} bytes, its header needs {need}", path.display())]
    Truncated {
        path: PathBuf,
        len: usize,
        need: usize,
    },
    #[error("{}: the embedded layout does not match its hash or its header", path.display())]
    LayoutMismatch { path: PathBuf },
    #[error("{}: the embedded layout is not readable: {source}", path.display())]
    LayoutJson {
        path: PathBuf,
        source: serde_json::Error,
    },
    /// The layout cannot be laid out: a duplicate or empty slot name, or a
    /// ring of no frames.
    #[error("bad layout: {0}")]
    Layout(String),
    #[error("participant name {0:?} is empty or longer than 64 bytes")]
    BadName(String),
    #[error("the bus already has a clock, {holder:?}")]
    ClockTaken { holder: String },
    #[error("the participant table is full ({0} entries)")]
    TableFull(usize),
    #[error("{name:?} is a {role:?}, which cannot {what}")]
    WrongRole {
        name: String,
        role: crate::Role,
        what: &'static str,
    },
    /// The wait ran out; `waiting_for` names whoever had not got as far as
    /// `tick`.
    #[error("timed out at tick {tick} waiting for {}", waiting_for.join(", "))]
    Timeout { tick: u64, waiting_for: Vec<String> },
    /// This participant is no longer in the table: something took it for
    /// dead and dropped it.
    #[error("{0:?} was dropped from the bus")]
    Evicted(String),
    /// A newer bus replaced this file, or it was removed; this mapping is an
    /// orphan nobody else will look at.
    #[error("{}: this bus was replaced or removed", path.display())]
    Superseded { path: PathBuf },
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why a frame cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    /// The tick is older than the ring keeps, or its frame was being
    /// overwritten while it was read.
    #[error("the frame is gone")]
    Gone,
    /// The tick has not been committed yet.
    #[error("the frame is not committed yet")]
    NotYet,
}
