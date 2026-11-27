//! The segment as a process image: current values, the clock's tick and the
//! ring of past frames.
//!
//! Two seqlocks keep reads whole without ever making a reader wait for
//! anyone but a writer in the middle of a handful of stores.
//!
//! A slot's `seq` is even while the slot is still. A writer takes the slot by
//! turning an even `seq` odd with a compare-and-swap, so writers to one slot
//! exclude each other and the last to get in wins; it then stores value,
//! tick and source and releases the slot by storing `seq + 2`. A reader loads
//! `seq`, the three words, then `seq` again, and keeps what it read only when
//! both loads saw the same even number. The writer's release fence before
//! its stores pairs with the reader's acquire fence after its loads: a
//! reader that saw any word of a write also sees the odd `seq` that write
//! started with, so it retries instead of returning half of it.
//!
//! A frame has one writer, the clock, so its `seq` needs no compare-and-swap:
//! the clock makes it odd, writes tick, time and every value, makes it even,
//! and only then publishes the tick in the header. A frame for a tick at or
//! below the published one is therefore whole unless a later commit is
//! already overwriting it, and a reader that sees `seq` move, or odd, or the
//! frame's tick differ from the one it asked for, reports the frame gone.
//! The commit of tick `k + ring` destroys tick `k`'s frame before it
//! publishes, so of the `ring` frames only `ring - 1` are certain to be
//! readable while the clock is mid-commit.

use std::collections::HashMap;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{fence, AtomicU64, Ordering::*};
use std::sync::Arc;
use std::time::{Duration, Instant};

use memmap2::MmapMut;

use crate::error::{Error, FrameError, Result};
use crate::layout::{Kind, Layout};
use crate::participant::{self, ParticipantInfo};
use crate::segment::{self, fnv1a, frame, hdr, slot, Geometry, Segment};

/// A slot by position, resolved once from its name with [`Bus::slot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlotId(pub(crate) u32);

impl SlotId {
    /// The slot's position in the layout.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A slot's current value and who put it there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub value: f64,
    /// The latest committed tick when the value was written: a value written
    /// during tick `k` is stamped `k` and first appears in frame `k + 1`.
    pub tick: u64,
    /// The id of the participant that wrote it; 0 for the layout's initial
    /// value.
    pub source: u64,
    /// How many times the slot has been written since the bus was created.
    /// It changes on every write, even of the same value, so a reader can
    /// tell "written again" from "left alone".
    pub version: u64,
}

/// The tick and the clock's time of one committed frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameMeta {
    pub tick: u64,
    /// Seconds, in the clock's own time base.
    pub time: f64,
}

/// A frame a [`Reader`] yielded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub meta: FrameMeta,
    /// How many frames the reader skipped just before this one because the
    /// ring had already overwritten them.
    pub lost: u64,
}

pub(crate) struct Inner {
    pub seg: Segment,
    pub geo: Geometry,
    pub layout: Layout,
    pub hash: u64,
    pub path: PathBuf,
    names: HashMap<String, SlotId>,
}

/// A handle on a mapped bus. Cloning it is cheap and every clone shares the
/// one mapping; it can be sent to and shared between threads.
#[derive(Clone)]
pub struct Bus {
    pub(crate) inner: Arc<Inner>,
}

impl fmt::Debug for Bus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bus")
            .field("path", &self.inner.path)
            .field("slots", &self.inner.geo.slot_count)
            .field("ring", &self.inner.geo.ring_len)
            .finish()
    }
}

/// The fingerprint a bus carries of the layout it was created from: FNV-1a
/// of the layout as JSON. Two buses from equal layouts have equal hashes.
pub fn layout_hash(layout: &Layout) -> u64 {
    fnv1a(&serde_json::to_vec(layout).expect("a layout always serialises"))
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> Error + '_ {
    move |source| Error::Io {
        path: path.to_owned(),
        source,
    }
}

fn check(layout: &Layout) -> Result<()> {
    if layout.ring == 0 {
        return Err(Error::Layout(
            "the ring must keep at least one frame".into(),
        ));
    }
    if layout.slots.len() >= u32::MAX as usize {
        return Err(Error::Layout("too many slots".into()));
    }
    let mut seen = HashMap::new();
    for (i, s) in layout.slots.iter().enumerate() {
        if s.name.is_empty() {
            return Err(Error::Layout(format!("slot {i} has no name")));
        }
        if let Some(j) = seen.insert(s.name.as_str(), i) {
            return Err(Error::Layout(format!(
                "slot {:?} is both slot {j} and slot {i}",
                s.name
            )));
        }
    }
    Ok(())
}

impl Bus {
    /// Creates a bus for `layout` at `path`, replacing any file there.
    ///
    /// The segment is built in a temporary file beside `path` and renamed
    /// over it, so a process that has the old bus mapped keeps the old
    /// mapping whole, and one opening `path` sees either the old bus or the
    /// new one complete. The old bus, if `path` held one, is marked
    /// superseded first, so its participants' waits fail rather than wait for
    /// a clock that has moved on.
    pub fn create(path: impl AsRef<Path>, layout: &Layout) -> Result<Bus> {
        let path = path.as_ref();
        check(layout)?;
        let text = serde_json::to_vec(layout).expect("a layout always serialises");
        let geo = Geometry::new(text.len(), layout.slots.len(), layout.ring as usize);

        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(format!(
            ".{}.{}.tmp",
            std::process::id(),
            SERIAL.fetch_add(1, Relaxed)
        ));
        let tmp = PathBuf::from(tmp);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(io(&tmp))?;
        let built = (|| {
            file.set_len(geo.total_len as u64).map_err(io(&tmp))?;
            // SAFETY: the file was just created by this process under a
            // unique name and nobody else has it open; it is mapped shared so
            // that processes opening it after the rename see the same pages.
            let map = unsafe { MmapMut::map_mut(&file) }.map_err(io(&tmp))?;
            let seg = Segment::new(map).ok_or_else(|| Error::NotABus { path: tmp.clone() })?;
            let w = |off: usize, v: u64| seg.word(off).store(v, Relaxed);
            w(hdr::VERSION, segment::VERSION);
            w(hdr::TOTAL_LEN, geo.total_len as u64);
            w(hdr::LAYOUT_HASH, fnv1a(&text));
            w(hdr::LAYOUT_OFF, geo.layout_off as u64);
            w(hdr::LAYOUT_LEN, geo.layout_len as u64);
            w(hdr::SLOT_COUNT, geo.slot_count as u64);
            w(hdr::SLOTS_OFF, geo.slots_off as u64);
            w(hdr::PARTS_OFF, geo.parts_off as u64);
            w(hdr::PARTS_CAP, geo.parts_cap as u64);
            w(hdr::RING_LEN, geo.ring_len as u64);
            w(hdr::RING_OFF, geo.ring_off as u64);
            w(hdr::FRAME_STRIDE, geo.frame_stride as u64);
            w(hdr::NEXT_ID, 1);
            seg.write_bytes(geo.layout_off, &text);
            for (i, s) in layout.slots.iter().enumerate() {
                w(geo.slot(i) + slot::VALUE, s.initial.to_bits());
            }
            // The magic goes last, so a segment is only ever recognised
            // complete; the rename publishes it.
            seg.word(hdr::MAGIC).store(segment::MAGIC, Release);
            Ok(seg)
        })();
        let seg = match built {
            Ok(seg) => seg,
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
        };
        if let Ok(old) = Bus::open(path) {
            old.inner.seg.word(hdr::SUPERSEDED).store(1, SeqCst);
        }
        fs::rename(&tmp, path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            io(path)(e)
        })?;
        Ok(Bus::from_parts(
            seg,
            geo,
            layout.clone(),
            fnv1a(&text),
            path.to_owned(),
        ))
    }

    /// Maps the bus at `path`. The segment describes itself; a file that is
    /// not a bus of this format, that is shorter than its header says, or
    /// whose layout does not match its hash, is refused.
    pub fn open(path: impl AsRef<Path>) -> Result<Bus> {
        let path = path.as_ref();
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(io(path))?;
        let len = file.metadata().map_err(io(path))?.len() as usize;
        if len < segment::HEADER_LEN {
            return Err(Error::Truncated {
                path: path.to_owned(),
                len,
                need: segment::HEADER_LEN,
            });
        }
        // SAFETY: a bus file is only ever accessed through atomics (see
        // `segment`); the length was checked to cover the header, and every
        // other offset is checked against the mapping below before use.
        let map = unsafe { MmapMut::map_mut(&file) }.map_err(io(path))?;
        let seg = Segment::new(map).ok_or_else(|| Error::NotABus {
            path: path.to_owned(),
        })?;
        let r = |off: usize| seg.word(off).load(Acquire);
        if r(hdr::MAGIC) != segment::MAGIC {
            return Err(Error::NotABus {
                path: path.to_owned(),
            });
        }
        if r(hdr::VERSION) != segment::VERSION {
            return Err(Error::Version {
                path: path.to_owned(),
                found: r(hdr::VERSION),
                expected: segment::VERSION,
            });
        }
        let total = r(hdr::TOTAL_LEN) as usize;
        if total > seg.len() {
            return Err(Error::Truncated {
                path: path.to_owned(),
                len: seg.len(),
                need: total,
            });
        }
        let (off, tlen) = (r(hdr::LAYOUT_OFF) as usize, r(hdr::LAYOUT_LEN) as usize);
        let mismatch = || Error::LayoutMismatch {
            path: path.to_owned(),
        };
        if off != segment::HEADER_LEN || off.checked_add(tlen).is_none_or(|end| end > total) {
            return Err(mismatch());
        }
        let text = seg.read_bytes(off, tlen);
        let hash = fnv1a(&text);
        if hash != r(hdr::LAYOUT_HASH) {
            return Err(mismatch());
        }
        let layout: Layout = serde_json::from_slice(&text).map_err(|source| Error::LayoutJson {
            path: path.to_owned(),
            source,
        })?;
        check(&layout)?;
        let geo = Geometry::new(tlen, layout.slots.len(), layout.ring as usize);
        let claimed = Geometry {
            layout_off: off,
            layout_len: tlen,
            slot_count: r(hdr::SLOT_COUNT) as usize,
            slots_off: r(hdr::SLOTS_OFF) as usize,
            parts_off: r(hdr::PARTS_OFF) as usize,
            parts_cap: r(hdr::PARTS_CAP) as usize,
            ring_len: r(hdr::RING_LEN) as usize,
            ring_off: r(hdr::RING_OFF) as usize,
            frame_stride: r(hdr::FRAME_STRIDE) as usize,
            total_len: total,
        };
        if claimed != geo {
            return Err(mismatch());
        }
        Ok(Bus::from_parts(seg, geo, layout, hash, path.to_owned()))
    }

    /// Removes the bus file. Processes that have it mapped keep their
    /// mapping, see it marked superseded, and the memory goes when the last
    /// of them unmaps it.
    pub fn remove(path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if let Ok(old) = Bus::open(path) {
            old.inner.seg.word(hdr::SUPERSEDED).store(1, SeqCst);
        }
        fs::remove_file(path).map_err(io(path))
    }

    fn from_parts(seg: Segment, geo: Geometry, layout: Layout, hash: u64, path: PathBuf) -> Bus {
        let names = layout
            .slots
            .iter()
            .enumerate()
            .map(|(i, s)| (s.name.clone(), SlotId(i as u32)))
            .collect();
        Bus {
            inner: Arc::new(Inner {
                seg,
                geo,
                layout,
                hash,
                path,
                names,
            }),
        }
    }

    pub(crate) fn word(&self, off: usize) -> &AtomicU64 {
        self.inner.seg.word(off)
    }

    pub fn path(&self) -> &Path {
        &self.inner.path
    }

    /// The layout the bus was created from, as embedded in the segment.
    pub fn layout(&self) -> &Layout {
        &self.inner.layout
    }

    /// The layout's fingerprint, see [`layout_hash`].
    pub fn layout_hash(&self) -> u64 {
        self.inner.hash
    }

    /// Whether a newer bus has replaced this one at its path, or the file
    /// was removed.
    pub fn superseded(&self) -> bool {
        self.word(hdr::SUPERSEDED).load(SeqCst) != 0
    }

    pub fn slot(&self, name: &str) -> Option<SlotId> {
        self.inner.names.get(name).copied()
    }

    /// Every slot's id and name, in layout order.
    pub fn slots(&self) -> impl Iterator<Item = (SlotId, &str)> + '_ {
        self.inner
            .layout
            .slots
            .iter()
            .enumerate()
            .map(|(i, s)| (SlotId(i as u32), s.name.as_str()))
    }

    pub fn slot_count(&self) -> usize {
        self.inner.geo.slot_count
    }

    /// A slot's current sample. It never returns half of one write and half
    /// of another; it only ever retries while a writer is between its first
    /// and last store.
    pub fn read(&self, id: SlotId) -> Sample {
        let base = self.inner.geo.slot(id.index());
        let seq = self.word(base + slot::SEQ);
        loop {
            let s1 = seq.load(Acquire);
            if s1 & 1 == 1 {
                std::hint::spin_loop();
                continue;
            }
            let value = self.word(base + slot::VALUE).load(Relaxed);
            let tick = self.word(base + slot::TICK).load(Relaxed);
            let source = self.word(base + slot::SOURCE).load(Relaxed);
            fence(Acquire);
            if seq.load(Relaxed) == s1 {
                return Sample {
                    value: f64::from_bits(value),
                    tick,
                    source,
                    version: s1 / 2,
                };
            }
        }
    }

    /// Writes a slot as participant `source`, stamped with the latest tick.
    pub(crate) fn write_as(&self, id: SlotId, value: f64, source: u64) {
        let base = self.inner.geo.slot(id.index());
        let seq = self.word(base + slot::SEQ);
        let tick = self.tick();
        let mut s = seq.load(Relaxed);
        loop {
            if s & 1 == 0 {
                match seq.compare_exchange_weak(s, s + 1, Acquire, Relaxed) {
                    Ok(_) => break,
                    Err(now) => s = now,
                }
            } else {
                std::hint::spin_loop();
                s = seq.load(Relaxed);
            }
        }
        fence(Release);
        self.word(base + slot::VALUE)
            .store(value.to_bits(), Relaxed);
        self.word(base + slot::TICK).store(tick, Relaxed);
        self.word(base + slot::SOURCE).store(source, Relaxed);
        seq.store(s + 2, Release);
    }

    /// The latest committed tick; 0 before the first commit.
    pub fn tick(&self) -> u64 {
        self.word(hdr::TICK).load(SeqCst)
    }

    /// The latest committed tick and the clock's time at it; `None` before
    /// the first commit.
    pub fn latest(&self) -> Option<(u64, f64)> {
        loop {
            let t = self.tick();
            if t == 0 {
                return None;
            }
            if let Ok(m) = self.frame_meta(t) {
                return Some((m.tick, m.time));
            }
        }
    }

    /// Commits the next tick: copies every slot's current value and source
    /// into the next frame, then publishes it. Only the clock calls this,
    /// through [`Participant::commit`](crate::Participant::commit).
    ///
    /// The frame is taken slot by slot, not in one instant: a write that
    /// lands while the commit is under way is in this frame or the next.
    /// Lockstep participants have all finished before the clock commits, so
    /// only observers' writes see this.
    pub(crate) fn commit(&self, time: f64) -> u64 {
        let geo = &self.inner.geo;
        let k = self.tick() + 1;
        let fb = geo.frame(k);
        let seq = self.word(fb + frame::SEQ);
        let s = seq.load(Relaxed);
        seq.store(s + 1, Relaxed);
        fence(Release);
        self.word(fb + frame::TICK).store(k, Relaxed);
        self.word(fb + frame::TIME).store(time.to_bits(), Relaxed);
        for i in 0..geo.slot_count {
            let smp = self.read(SlotId(i as u32));
            self.word(fb + geo.frame_value(i))
                .store(smp.value.to_bits(), Relaxed);
            self.word(fb + geo.frame_source(i))
                .store(smp.source, Relaxed);
        }
        seq.store(s + 2, Release);
        self.word(hdr::TICK).store(k, SeqCst);
        k
    }

    fn frame_window(&self, tick: u64) -> Result<usize, FrameError> {
        let latest = self.tick();
        if tick > latest {
            return Err(FrameError::NotYet);
        }
        if tick == 0 || latest - tick >= self.inner.geo.ring_len as u64 {
            return Err(FrameError::Gone);
        }
        Ok(self.inner.geo.frame(tick))
    }

    /// Reads a frame with a seqlock: `body` is run between the two loads of
    /// `seq` and its result kept only when the frame stayed whole and was
    /// the one asked for.
    fn read_frame(&self, tick: u64, mut body: impl FnMut(usize)) -> Result<FrameMeta, FrameError> {
        let fb = self.frame_window(tick)?;
        let seq = self.word(fb + frame::SEQ);
        let s1 = seq.load(Acquire);
        if s1 & 1 == 1 {
            return Err(FrameError::Gone);
        }
        let t = self.word(fb + frame::TICK).load(Relaxed);
        let time = f64::from_bits(self.word(fb + frame::TIME).load(Relaxed));
        body(fb);
        fence(Acquire);
        if seq.load(Relaxed) != s1 || t != tick {
            return Err(FrameError::Gone);
        }
        Ok(FrameMeta { tick, time })
    }

    /// The tick and time of a committed frame.
    pub fn frame_meta(&self, tick: u64) -> Result<FrameMeta, FrameError> {
        self.read_frame(tick, |_| {})
    }

    /// Every slot's value at `tick`, into `values` (one per slot, in layout
    /// order). On an error `values` holds nothing meaningful.
    ///
    /// Panics when `values` is not one entry per slot.
    pub fn frame(&self, tick: u64, values: &mut [f64]) -> Result<FrameMeta, FrameError> {
        let geo = self.inner.geo;
        assert_eq!(values.len(), geo.slot_count, "one value per slot");
        self.read_frame(tick, |fb| {
            for (i, v) in values.iter_mut().enumerate() {
                *v = f64::from_bits(self.word(fb + geo.frame_value(i)).load(Relaxed));
            }
        })
    }

    /// As [`frame`](Bus::frame), and the id of whoever had last written each
    /// slot when the frame was taken, into `sources`.
    pub fn frame_with_sources(
        &self,
        tick: u64,
        values: &mut [f64],
        sources: &mut [u64],
    ) -> Result<FrameMeta, FrameError> {
        let geo = self.inner.geo;
        assert_eq!(values.len(), geo.slot_count, "one value per slot");
        assert_eq!(sources.len(), geo.slot_count, "one source per slot");
        self.read_frame(tick, |fb| {
            for i in 0..geo.slot_count {
                values[i] = f64::from_bits(self.word(fb + geo.frame_value(i)).load(Relaxed));
                sources[i] = self.word(fb + geo.frame_source(i)).load(Relaxed);
            }
        })
    }

    /// A cursor that starts at the next tick to be committed.
    pub fn reader(&self) -> Reader {
        self.reader_at(self.tick() + 1)
    }

    /// A cursor that starts at `tick` (at 1 for 0).
    pub fn reader_at(&self, tick: u64) -> Reader {
        Reader {
            bus: self.clone(),
            next: tick.max(1),
            lost: 0,
        }
    }

    /// Waits until a tick later than `after` is committed and returns it;
    /// `None` when `timeout` runs out first. For observers, which follow the
    /// clock without holding it up.
    pub fn wait_tick(&self, after: u64, timeout: Duration) -> Option<u64> {
        let w = participant::Poll::new();
        loop {
            let t = self.tick();
            if t > after {
                return Some(t);
            }
            if w.elapsed() >= timeout {
                return None;
            }
            w.pause();
        }
    }

    /// Every slot's name and current sample, in layout order.
    pub fn snapshot(&self) -> Vec<(String, Sample)> {
        self.slots()
            .map(|(id, name)| (name.to_owned(), self.read(id)))
            .collect()
    }

    /// The bus as a table for people: its clock, its participants and every
    /// slot's current sample.
    pub fn dump(&self) -> Dump<'_> {
        Dump { bus: self }
    }
}

/// A cursor over committed frames. It yields every frame in order from
/// where it stands; when it has fallen more than a ring behind, it jumps to
/// the oldest frame still kept and counts the ones it missed.
#[derive(Debug, Clone)]
pub struct Reader {
    bus: Bus,
    next: u64,
    lost: u64,
}

impl Reader {
    /// The next frame, into `values`; `None` when the reader has caught up
    /// with the clock. Never waits.
    pub fn next(&mut self, values: &mut [f64]) -> Option<Frame> {
        let mut lost = 0;
        loop {
            match self.bus.frame(self.next, values) {
                Ok(meta) => {
                    self.next += 1;
                    self.lost += lost;
                    return Some(Frame { meta, lost });
                }
                Err(FrameError::NotYet) => {
                    self.lost += lost;
                    return None;
                }
                Err(FrameError::Gone) => {
                    let ring = self.bus.inner.geo.ring_len as u64;
                    let oldest = (self.bus.tick() + 1).saturating_sub(ring).max(1);
                    let to = oldest.max(self.next + 1);
                    lost += to - self.next;
                    self.next = to;
                }
            }
        }
    }

    /// As [`next`](Reader::next), waiting up to `timeout` for the frame to
    /// be committed.
    pub fn next_wait(&mut self, values: &mut [f64], timeout: Duration) -> Option<Frame> {
        let start = Instant::now();
        loop {
            if let Some(f) = self.next(values) {
                return Some(f);
            }
            let left = timeout.checked_sub(start.elapsed())?;
            self.bus.wait_tick(self.next - 1, left)?;
        }
    }

    /// The tick the reader yields next.
    pub fn position(&self) -> u64 {
        self.next
    }

    /// How many frames the reader has missed in all.
    pub fn lost(&self) -> u64 {
        self.lost
    }
}

/// A bus written out as a table; see [`Bus::dump`].
pub struct Dump<'a> {
    bus: &'a Bus,
}

fn show(kind: &Kind, v: f64) -> String {
    match kind {
        Kind::Real => format!("{v}"),
        Kind::Bool => (if v != 0.0 { "true" } else { "false" }).to_owned(),
        Kind::Enum { labels } => {
            let i = v as usize;
            if v >= 0.0 && v.fract() == 0.0 && i < labels.len() {
                labels[i].clone()
            } else {
                format!("?{v}")
            }
        }
    }
}

impl fmt::Display for Dump<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bus = self.bus;
        let parts = bus.participants();
        write!(f, "bus {}", bus.path().display())?;
        match bus.latest() {
            Some((t, time)) => writeln!(f, ": tick {t}, time {time} s")?,
            None => writeln!(f, ": nothing committed yet")?,
        }
        if bus.superseded() {
            writeln!(f, "(superseded: a newer bus replaced this one)")?;
        }
        let who: HashMap<u64, &ParticipantInfo> = parts.iter().map(|p| (p.id, p)).collect();
        if !parts.is_empty() {
            writeln!(f)?;
            let w = parts
                .iter()
                .map(|p| p.name.len())
                .max()
                .unwrap_or(0)
                .max(11);
            writeln!(
                f,
                "{:<w$}  {:>4}  {:>8}  {:<12}  acked",
                "participant", "id", "pid", "role"
            )?;
            for p in &parts {
                let role = match p.role {
                    crate::Role::Clock => "clock".to_owned(),
                    crate::Role::Lockstep { phase } => format!("lockstep {phase}"),
                    crate::Role::Observer => "observer".to_owned(),
                };
                writeln!(
                    f,
                    "{:<w$}  {:>4}  {:>8}  {:<12}  {}",
                    p.name, p.id, p.pid, role, p.acked
                )?;
            }
        }
        writeln!(f)?;
        let rows: Vec<[String; 5]> = bus
            .layout()
            .slots
            .iter()
            .zip(bus.snapshot())
            .map(|(s, (name, smp))| {
                let source = match smp.source {
                    0 => "initial".to_owned(),
                    id => who
                        .get(&id)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| format!("#{id}")),
                };
                [
                    name,
                    show(&s.kind, smp.value),
                    s.unit.clone(),
                    smp.tick.to_string(),
                    source,
                ]
            })
            .collect();
        let head = ["slot", "value", "unit", "tick", "written by"];
        let mut w = head.map(str::len);
        for r in &rows {
            for (i, c) in r.iter().enumerate() {
                w[i] = w[i].max(c.len());
            }
        }
        let line = |f: &mut fmt::Formatter<'_>, r: [&str; 5]| {
            writeln!(
                f,
                "{:<a$}  {:>b$}  {:<c$}  {:>d$}  {}",
                r[0],
                r[1],
                r[2],
                r[3],
                r[4],
                a = w[0],
                b = w[1],
                c = w[2],
                d = w[3]
            )
        };
        line(f, head)?;
        for r in &rows {
            line(f, [&r[0], &r[1], &r[2], &r[3], &r[4]])?;
        }
        Ok(())
    }
}
