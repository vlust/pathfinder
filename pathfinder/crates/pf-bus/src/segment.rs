//! The mapped file, and the one place the bus touches memory through a
//! pointer.
//!
//! Every field of the segment is an eight-byte word at an offset that is a
//! multiple of eight, in the host's byte order, and every process reads and
//! writes every word only as an atomic `u64`, the embedded layout text
//! included. No process ever holds a plain reference into the mapping, so
//! there is no data race in the sense of the memory model, only atomics that
//! the seqlocks in `bus.rs` order. A mapping starts on a page boundary, so a
//! word offset that is a multiple of eight is an aligned `u64`.
//!
//! The segment, from offset 0:
//!
//! | offset | words | what |
//! |---|---|---|
//! | 0 | header, 256 bytes | see [`hdr`] |
//! | 256 | layout | the [`Layout`](crate::Layout) as JSON, `layout_len` bytes, zero-padded to 64 |
//! | `slots_off` | `slot_count` × 32 bytes | per slot: `seq`, `value` (f64 bits), `tick`, `source` |
//! | `parts_off` | `parts_cap` × 128 bytes | per participant: see [`part`] |
//! | `ring_off` | `ring_len` × `frame_stride` | per frame: see [`frame`] |
//!
//! Every section starts on a 64-byte boundary. A slot is 32 bytes, so two
//! slots share a cache line; a frame and a participant entry each start on
//! their own.

use std::sync::atomic::AtomicU64;

use memmap2::MmapMut;

/// `PFBUS` and three zero bytes, read as a little-endian word.
pub(crate) const MAGIC: u64 = u64::from_le_bytes(*b"PFBUS\0\0\0");
/// Bumped whenever any offset below changes meaning.
pub(crate) const VERSION: u64 = 1;
pub(crate) const HEADER_LEN: usize = 256;
pub(crate) const SLOT_STRIDE: usize = 32;
pub(crate) const PART_STRIDE: usize = 128;
pub(crate) const PARTS_CAP: usize = 64;
pub(crate) const NAME_MAX: usize = 64;

/// Header words, by byte offset.
pub(crate) mod hdr {
    pub const MAGIC: usize = 0;
    pub const VERSION: usize = 8;
    /// The length the segment must have; a shorter file is refused.
    pub const TOTAL_LEN: usize = 16;
    /// FNV-1a of the layout text.
    pub const LAYOUT_HASH: usize = 24;
    pub const LAYOUT_OFF: usize = 32;
    pub const LAYOUT_LEN: usize = 40;
    pub const SLOT_COUNT: usize = 48;
    pub const SLOTS_OFF: usize = 56;
    pub const PARTS_OFF: usize = 64;
    pub const PARTS_CAP: usize = 72;
    pub const RING_LEN: usize = 80;
    pub const RING_OFF: usize = 88;
    pub const FRAME_STRIDE: usize = 96;
    /// The latest committed tick; 0 before the first commit.
    pub const TICK: usize = 104;
    /// The next participant id to hand out; ids start at 1.
    pub const NEXT_ID: usize = 112;
    /// The id of the participant that is the clock, 0 for none.
    pub const CLOCK_ID: usize = 120;
    /// Non-zero once a newer bus has replaced this file or it was removed.
    pub const SUPERSEDED: usize = 128;
}

/// Slot words, by byte offset within the slot.
pub(crate) mod slot {
    /// Even when the slot is still, odd while a writer is in it; half of it
    /// counts the writes.
    pub const SEQ: usize = 0;
    pub const VALUE: usize = 8;
    pub const TICK: usize = 16;
    pub const SOURCE: usize = 24;
}

/// Participant entry words, by byte offset within the entry.
pub(crate) mod part {
    /// 0 when free; `CLAIM | pid` while a process fills the entry in; the
    /// participant's id once it is live.
    pub const STATE: usize = 0;
    pub const PID: usize = 8;
    /// The process's start time in clock ticks since boot, from
    /// `/proc/<pid>/stat`, so a reused pid is not taken for the same
    /// process; 0 when unknown.
    pub const START: usize = 16;
    pub const ROLE: usize = 24;
    /// The last tick this participant acknowledged.
    pub const ACKED: usize = 32;
    pub const NAME_LEN: usize = 40;
    /// The name, UTF-8, `NAME_MAX` bytes as eight words.
    pub const NAME: usize = 64;
    pub const CLAIM: u64 = 1 << 63;
}

/// Frame words, by byte offset within the frame. The frame's values follow
/// its 64-byte head, then one source word per slot.
pub(crate) mod frame {
    /// Even when the frame is whole, odd while the clock writes it.
    pub const SEQ: usize = 0;
    pub const TICK: usize = 8;
    /// The clock's time at this tick, f64 bits.
    pub const TIME: usize = 16;
    pub const VALUES: usize = 64;
}

/// Where each section of a segment lies, derived from the sizes alone so
/// `create` and `open` derive the same answer and `open` can check the
/// header against it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Geometry {
    pub layout_off: usize,
    pub layout_len: usize,
    pub slot_count: usize,
    pub slots_off: usize,
    pub parts_off: usize,
    pub parts_cap: usize,
    pub ring_len: usize,
    pub ring_off: usize,
    pub frame_stride: usize,
    pub total_len: usize,
}

fn up64(n: usize) -> usize {
    n.div_ceil(64) * 64
}

impl Geometry {
    pub fn new(layout_len: usize, slot_count: usize, ring_len: usize) -> Geometry {
        let layout_off = HEADER_LEN;
        let slots_off = up64(layout_off + layout_len);
        let parts_off = up64(slots_off + slot_count * SLOT_STRIDE);
        let ring_off = parts_off + PARTS_CAP * PART_STRIDE;
        let frame_stride = up64(frame::VALUES + 16 * slot_count);
        let total_len = ring_off + ring_len * frame_stride;
        Geometry {
            layout_off,
            layout_len,
            slot_count,
            slots_off,
            parts_off,
            parts_cap: PARTS_CAP,
            ring_len,
            ring_off,
            frame_stride,
            total_len,
        }
    }

    pub fn slot(&self, index: usize) -> usize {
        self.slots_off + index * SLOT_STRIDE
    }

    pub fn part(&self, index: usize) -> usize {
        self.parts_off + index * PART_STRIDE
    }

    /// The frame a tick lands in.
    pub fn frame(&self, tick: u64) -> usize {
        self.ring_off + (tick % self.ring_len as u64) as usize * self.frame_stride
    }

    /// Within a frame, the word holding slot `index`'s value.
    pub fn frame_value(&self, index: usize) -> usize {
        frame::VALUES + 8 * index
    }

    /// Within a frame, the word holding the id of whoever last wrote slot
    /// `index` before the frame was taken.
    pub fn frame_source(&self, index: usize) -> usize {
        frame::VALUES + 8 * (self.slot_count + index)
    }
}

/// A mapped segment. It hands out words, never bytes.
pub(crate) struct Segment {
    _map: MmapMut,
    base: *mut u8,
    len: usize,
}

// SAFETY: the segment is only ever accessed through `AtomicU64`s (see
// `word`), which may be shared and sent between threads; the mapping itself
// stays valid for as long as the `Segment` lives, wherever it moves.
unsafe impl Send for Segment {}
// SAFETY: as for `Send`.
unsafe impl Sync for Segment {}

impl Segment {
    /// Takes over a mapping. `None` when it does not start on a 64-byte
    /// boundary, which a mapping from the kernel always does.
    pub fn new(mut map: MmapMut) -> Option<Segment> {
        let base = map.as_mut_ptr();
        let len = map.len();
        if !(base as usize).is_multiple_of(64) {
            return None;
        }
        Some(Segment {
            _map: map,
            base,
            len,
        })
    }

    pub fn len(&self) -> usize {
        self.len
    }

    /// The word at byte offset `off`.
    ///
    /// Panics when `off` is not a multiple of eight or the word is not inside
    /// the mapping; every offset the bus uses comes from a `Geometry` checked
    /// against the mapping's length when the bus was opened, so a panic here
    /// is a bug in this crate.
    #[inline]
    pub fn word(&self, off: usize) -> &AtomicU64 {
        assert!(
            off.is_multiple_of(8) && off + 8 <= self.len,
            "bus word at {off} outside a {}-byte segment",
            self.len
        );
        // SAFETY: `base + off` is inside the mapping (checked above), aligned
        // to 8 (the base is 64-aligned and `off` a multiple of 8), and the
        // mapping outlives the returned reference, which borrows `self`.
        // Every access to the segment, in this and every other process, goes
        // through an `AtomicU64`, so there are no non-atomic accesses to race
        // with. Another process truncating the file would turn an access into
        // SIGBUS; that is outside what a shared mapping can defend against.
        unsafe { AtomicU64::from_ptr(self.base.add(off).cast::<u64>()) }
    }

    /// Copies `len` bytes starting at `off` (a multiple of eight) out of the
    /// segment, word by word.
    pub fn read_bytes(&self, off: usize, len: usize) -> Vec<u8> {
        use std::sync::atomic::Ordering::Relaxed;
        let mut out = Vec::with_capacity(len.div_ceil(8) * 8);
        for i in 0..len.div_ceil(8) {
            out.extend_from_slice(&self.word(off + 8 * i).load(Relaxed).to_ne_bytes());
        }
        out.truncate(len);
        out
    }

    /// Copies `bytes` into the segment at `off` (a multiple of eight), word
    /// by word, the last word zero-padded.
    pub fn write_bytes(&self, off: usize, bytes: &[u8]) {
        use std::sync::atomic::Ordering::Relaxed;
        for (i, chunk) in bytes.chunks(8).enumerate() {
            let mut w = [0u8; 8];
            w[..chunk.len()].copy_from_slice(chunk);
            self.word(off + 8 * i).store(u64::from_ne_bytes(w), Relaxed);
        }
    }
}

/// FNV-1a, 64 bits: the layout's fingerprint in the header.
pub(crate) fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}
