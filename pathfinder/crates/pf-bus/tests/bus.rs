//! The bus as its processes use it: created and opened, written and read
//! from many threads, committed through its ring, stepped in lockstep, and
//! shared with real child processes, some of which die.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use pf_bus::{
    kelvin_to_pt100, pt100_to_kelvin, Bus, Error, FrameError, Kind, Layout, Map, Role, Row, Slot,
    Transform,
};

const LONG: Duration = Duration::from_secs(20);

/// A bus file under `/dev/shm` unique to this test, removed when the test
/// ends.
struct Shm(PathBuf);

impl Shm {
    fn new(tag: &str) -> Shm {
        Shm(PathBuf::from(format!(
            "/dev/shm/pf-bus-test-{}-{tag}",
            std::process::id()
        )))
    }
}

impl Drop for Shm {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn real(name: &str) -> Slot {
    Slot {
        name: name.into(),
        kind: Kind::Real,
        unit: String::new(),
        initial: 0.0,
        doc: String::new(),
    }
}

fn layout(names: &[&str], ring: u32) -> Layout {
    Layout {
        slots: names.iter().map(|n| real(n)).collect(),
        ring,
    }
}

fn numbered(n: usize, ring: u32) -> Layout {
    Layout {
        slots: (0..n).map(|i| real(&format!("s/{i}"))).collect(),
        ring,
    }
}

#[test]
fn layout_round_trips_through_the_segment() {
    let shm = Shm::new("roundtrip");
    let mut l = layout(&["sig/PT101", "ch/AI1.raw"], 16);
    l.slots[0].unit = "bar".into();
    l.slots[0].initial = 1.013;
    l.slots[0].doc = "inlet pressure".into();
    l.slots.push(Slot {
        name: "sig/XV101".into(),
        kind: Kind::Enum {
            labels: vec!["closed".into(), "open".into()],
        },
        unit: String::new(),
        initial: 1.0,
        doc: String::new(),
    });
    let made = Bus::create(&shm.0, &l).unwrap();
    let opened = Bus::open(&shm.0).unwrap();
    assert_eq!(opened.layout(), &l);
    assert_eq!(opened.layout_hash(), made.layout_hash());
    assert_eq!(opened.layout_hash(), pf_bus::layout_hash(&l));
    let names: Vec<_> = opened
        .slots()
        .map(|(id, n)| (id.index(), n.to_owned()))
        .collect();
    assert_eq!(
        names,
        [
            (0, "sig/PT101".into()),
            (1, "ch/AI1.raw".into()),
            (2, "sig/XV101".into())
        ]
    );
    let pt = opened.slot("sig/PT101").unwrap();
    let s = opened.read(pt);
    assert_eq!((s.value, s.tick, s.source, s.version), (1.013, 0, 0, 0));
    assert!(opened.slot("sig/nope").is_none());
    assert_eq!(opened.latest(), None);
    let dump = opened.dump().to_string();
    assert!(
        dump.contains("sig/XV101") && dump.contains("open"),
        "{dump}"
    );
}

#[test]
fn a_layout_that_cannot_be_laid_out_is_refused() {
    let shm = Shm::new("badlayout");
    assert!(matches!(
        Bus::create(&shm.0, &layout(&["a", "a"], 4)),
        Err(Error::Layout(_))
    ));
    assert!(matches!(
        Bus::create(&shm.0, &layout(&["a"], 0)),
        Err(Error::Layout(_))
    ));
}

#[test]
fn a_damaged_segment_is_refused() {
    let shm = Shm::new("damaged");
    Bus::create(&shm.0, &layout(&["a", "b"], 4)).unwrap();
    let whole = std::fs::read(&shm.0).unwrap();

    std::fs::write(&shm.0, &whole[..whole.len() - 8]).unwrap();
    assert!(matches!(Bus::open(&shm.0), Err(Error::Truncated { .. })));

    std::fs::write(&shm.0, &whole[..100]).unwrap();
    assert!(matches!(Bus::open(&shm.0), Err(Error::Truncated { .. })));

    let mut bent = whole.clone();
    let at = bent.windows(3).position(|w| w == b"\"b\"").unwrap();
    bent[at + 1] = b'c';
    std::fs::write(&shm.0, &bent).unwrap();
    assert!(matches!(
        Bus::open(&shm.0),
        Err(Error::LayoutMismatch { .. })
    ));

    let mut alien = whole.clone();
    alien[0] = b'X';
    std::fs::write(&shm.0, &alien).unwrap();
    assert!(matches!(Bus::open(&shm.0), Err(Error::NotABus { .. })));
}

#[test]
fn creating_over_a_bus_supersedes_it_and_leaves_its_mapping_whole() {
    let shm = Shm::new("replace");
    let old = Bus::create(&shm.0, &layout(&["a"], 4)).unwrap();
    let w = old.join("w", Role::Observer).unwrap();
    w.write(old.slot("a").unwrap(), 7.0);
    let new = Bus::create(&shm.0, &layout(&["a", "b"], 4)).unwrap();
    assert!(old.superseded());
    assert!(!new.superseded());
    assert_eq!(old.read(old.slot("a").unwrap()).value, 7.0);
    assert_eq!(Bus::open(&shm.0).unwrap().layout().slots.len(), 2);
    let leftovers: Vec<_> = std::fs::read_dir("/dev/shm")
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with(&format!("pf-bus-test-{}-replace.", std::process::id()))
        })
        .collect();
    assert!(leftovers.is_empty(), "temporary files left behind");
    Bus::remove(&shm.0).unwrap();
    assert!(new.superseded());
}

#[test]
fn concurrent_writers_and_readers_never_see_a_torn_sample() {
    let shm = Shm::new("torn");
    let bus = Bus::create(&shm.0, &layout(&["v"], 4)).unwrap();
    let v = bus.slot("v").unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let reads = Arc::new(AtomicU64::new(0));
    thread::scope(|s| {
        let writers: Vec<_> = (0..4)
            .map(|_| {
                let bus = bus.clone();
                let stop = stop.clone();
                s.spawn(move || {
                    let p = bus.join("writer", Role::Observer).unwrap();
                    let mut n = 0u64;
                    while !stop.load(Relaxed) {
                        // The value says who wrote it, so a reader can check
                        // it against the source word of the same sample.
                        p.write(v, (p.id() * 1_000_000_000 + n) as f64);
                        n += 1;
                    }
                    n
                })
            })
            .collect();
        for _ in 0..3 {
            let bus = bus.clone();
            let stop = stop.clone();
            let reads = reads.clone();
            s.spawn(move || {
                let mut last_version = 0;
                while !stop.load(Relaxed) {
                    let smp = bus.read(v);
                    if smp.source != 0 {
                        assert_eq!(
                            (smp.value as u64) / 1_000_000_000,
                            smp.source,
                            "value and source from different writes"
                        );
                    }
                    assert!(smp.version >= last_version, "a write went backwards");
                    last_version = smp.version;
                    reads.fetch_add(1, Relaxed);
                }
            });
        }
        thread::sleep(Duration::from_millis(300));
        stop.store(true, Relaxed);
        let written: u64 = writers.into_iter().map(|w| w.join().unwrap()).sum();
        assert_eq!(bus.read(v).version, written, "a write was lost");
        println!(
            "torn-read check: {written} writes, {} reads, none torn",
            reads.load(Relaxed)
        );
    });
}

#[test]
fn the_ring_wraps_and_a_reader_counts_what_it_lost() {
    let shm = Shm::new("ring");
    let bus = Bus::create(&shm.0, &layout(&["x", "y"], 8)).unwrap();
    let (x, y) = (bus.slot("x").unwrap(), bus.slot("y").unwrap());
    let clock = bus.join("clock", Role::Clock).unwrap();
    let mut early = bus.reader();
    let mut buf = [0.0; 2];
    assert_eq!(bus.frame(1, &mut buf), Err(FrameError::NotYet));
    assert!(early.next(&mut buf).is_none());
    for k in 1..=20u64 {
        clock.write(x, k as f64);
        clock.write(y, -(k as f64));
        assert_eq!(clock.commit(k as f64 * 0.1).unwrap(), k);
    }
    assert_eq!(bus.latest(), Some((20, 2.0)));
    assert_eq!(bus.frame(12, &mut buf), Err(FrameError::Gone));
    assert_eq!(bus.frame(21, &mut buf), Err(FrameError::NotYet));
    for k in 13..=20u64 {
        let m = bus.frame(k, &mut buf).unwrap();
        assert_eq!((m.tick, buf), (k, [k as f64, -(k as f64)]));
    }
    let mut sources = [0; 2];
    bus.frame_with_sources(20, &mut buf, &mut sources).unwrap();
    assert_eq!(sources, [clock.id(); 2]);

    let first = early.next(&mut buf).unwrap();
    assert_eq!((first.meta.tick, first.lost), (13, 12));
    let rest: Vec<u64> = std::iter::from_fn(|| early.next(&mut buf).map(|f| f.meta.tick)).collect();
    assert_eq!(rest, (14..=20).collect::<Vec<_>>());
    assert_eq!(early.lost(), 12);
    assert_eq!(early.position(), 21);

    let mut late = bus.reader_at(18);
    let ticks: Vec<_> =
        std::iter::from_fn(|| late.next(&mut buf).map(|f| (f.meta.tick, f.lost))).collect();
    assert_eq!(ticks, [(18, 0), (19, 0), (20, 0)]);
}

#[test]
fn a_frame_overwritten_while_read_is_reported_gone_not_torn() {
    let shm = Shm::new("race");
    let n = 64;
    let bus = Bus::create(&shm.0, &numbered(n, 4)).unwrap();
    let ids: Vec<_> = bus.slots().map(|(id, _)| id).collect();
    let stop = AtomicBool::new(false);
    thread::scope(|s| {
        s.spawn(|| {
            let clock = bus.join("clock", Role::Clock).unwrap();
            for k in 1..=200_000u64 {
                for &id in &ids {
                    clock.write(id, k as f64);
                }
                clock.commit(k as f64).unwrap();
            }
            stop.store(true, SeqCst);
        });
        let (mut whole, mut gone) = (0u64, 0u64);
        let mut buf = vec![0.0; n];
        while !stop.load(SeqCst) {
            // The oldest frame in the window is the one the next commit
            // overwrites.
            let t = bus.tick();
            let oldest = t.saturating_sub(3).max(1);
            match bus.frame(oldest, &mut buf) {
                Ok(m) => {
                    assert!(
                        buf.iter().all(|&v| v == m.tick as f64),
                        "torn frame {}",
                        m.tick
                    );
                    whole += 1;
                }
                Err(FrameError::Gone) => gone += 1,
                Err(FrameError::NotYet) => {}
            }
        }
        println!("frame race: {whole} whole reads, {gone} detected as overwritten");
        assert!(whole > 0);
    });
}

#[test]
fn lockstep_holds_the_phase_order_on_every_tick() {
    let shm = Shm::new("lockstep");
    let bus = Bus::create(
        &shm.0,
        &layout(&["stage/0", "stage/1", "stage/2", "plant"], 16),
    )
    .unwrap();
    let stage: Vec<_> = (0..3)
        .map(|p| bus.slot(&format!("stage/{p}")).unwrap())
        .collect();
    let plant = bus.slot("plant").unwrap();
    let ticks = 3000u64;
    let log = Mutex::new(Vec::with_capacity(3 * ticks as usize));
    let clock = bus.join("clock", Role::Clock).unwrap();
    let ready = AtomicU64::new(0);
    let started = thread::scope(|s| {
        for phase in 0..3u8 {
            let (bus, stage, log, ready) = (&bus, &stage, &log, &ready);
            s.spawn(move || {
                let p = bus
                    .join(&format!("phase {phase}"), Role::Lockstep { phase })
                    .unwrap();
                ready.fetch_add(1, SeqCst);
                for _ in 0..ticks {
                    let turn = p.wait_turn(LONG).unwrap();
                    assert_eq!(turn.skipped, 0);
                    // Each phase sees the one before it already done.
                    let before = if phase == 0 {
                        bus.read(plant).value
                    } else {
                        bus.read(stage[phase as usize - 1]).value
                    };
                    assert_eq!(before, turn.tick as f64, "phase {phase} ran out of order");
                    p.write(stage[phase as usize], turn.tick as f64);
                    log.lock().unwrap().push((turn.tick, phase));
                    p.done(turn).unwrap();
                }
            });
        }
        while ready.load(SeqCst) < 3 {
            thread::yield_now();
        }
        let started = Instant::now();
        for k in 1..=ticks {
            clock.write(plant, k as f64);
            assert_eq!(clock.commit(k as f64 * 1e-3).unwrap(), k);
            let settled = clock.wait_settled(LONG).unwrap();
            assert!(settled.dropped.is_empty());
            assert_eq!(bus.read(stage[2]).value, k as f64);
        }
        started.elapsed()
    });
    let log = log.into_inner().unwrap();
    let expected: Vec<_> = (1..=ticks)
        .flat_map(|k| (0..3).map(move |p| (k, p)))
        .collect();
    assert_eq!(log, expected);
    println!(
        "lockstep, three participants as threads: {ticks} ticks in {:.3} s, {:.0} ticks/s",
        started.as_secs_f64(),
        ticks as f64 / started.as_secs_f64()
    );
}

#[test]
fn joining_and_leaving_mid_run_neither_hangs_nor_breaks_the_order() {
    let shm = Shm::new("churn");
    let bus = Bus::create(&shm.0, &layout(&["stage/0", "stage/1"], 16)).unwrap();
    let s0 = bus.slot("stage/0").unwrap();
    let s1 = bus.slot("stage/1").unwrap();
    let clock = bus.join("clock", Role::Clock).unwrap();
    let stop = AtomicBool::new(false);
    let churned = AtomicU64::new(0);
    // Joined before the churn starts, so the churner always has a phase 0
    // ahead of it.
    let steady = bus.join("steady", Role::Lockstep { phase: 0 }).unwrap();
    thread::scope(|s| {
        s.spawn(|| {
            let p = steady;
            while !stop.load(SeqCst) {
                match p.wait_turn(Duration::from_millis(50)) {
                    Ok(t) => {
                        p.write(s0, t.tick as f64);
                        p.done(t).unwrap();
                    }
                    Err(Error::Timeout { .. }) => {}
                    Err(e) => panic!("{e}"),
                }
            }
        });
        s.spawn(|| {
            while !stop.load(SeqCst) {
                let p = bus.join("churner", Role::Lockstep { phase: 1 }).unwrap();
                for _ in 0..3 {
                    match p.wait_turn(Duration::from_millis(50)) {
                        Ok(t) => {
                            assert_eq!(
                                bus.read(s0).value,
                                t.tick as f64,
                                "churner ran before phase 0"
                            );
                            p.write(s1, t.tick as f64);
                            p.done(t).unwrap();
                        }
                        Err(Error::Timeout { .. }) => break,
                        Err(e) => panic!("{e}"),
                    }
                }
                churned.fetch_add(1, SeqCst);
                p.leave();
            }
        });
        for k in 1..=2000u64 {
            clock.commit(k as f64).unwrap();
            clock.wait_settled(LONG).unwrap();
        }
        stop.store(true, SeqCst);
    });
    assert!(churned.load(SeqCst) > 10);
    let left: Vec<_> = bus.participants().into_iter().map(|p| p.name).collect();
    assert_eq!(left, ["clock"]);
}

#[test]
fn a_second_clock_is_refused_and_roles_are_kept_to() {
    let shm = Shm::new("roles");
    let bus = Bus::create(&shm.0, &layout(&["a"], 4)).unwrap();
    let clock = bus.join("plant", Role::Clock).unwrap();
    match bus.join("other", Role::Clock) {
        Err(Error::ClockTaken { holder }) => assert_eq!(holder, "plant"),
        r => panic!("{r:?}"),
    }
    let obs = bus.join("gateway", Role::Observer).unwrap();
    assert!(matches!(obs.commit(0.0), Err(Error::WrongRole { .. })));
    assert!(matches!(obs.wait_turn(LONG), Err(Error::WrongRole { .. })));
    assert!(matches!(
        clock.wait_turn(LONG),
        Err(Error::WrongRole { .. })
    ));
    assert!(matches!(
        bus.join("", Role::Observer),
        Err(Error::BadName(_))
    ));
    drop(clock);
    let again = bus.join("plant 2", Role::Clock).unwrap();
    assert_eq!(again.commit(0.5).unwrap(), 1);
}

#[test]
fn a_timeout_names_who_is_being_waited_on() {
    let shm = Shm::new("timeout");
    let bus = Bus::create(&shm.0, &layout(&["a"], 4)).unwrap();
    let clock = bus.join("plant", Role::Clock).unwrap();
    let slow = bus.join("sequence", Role::Lockstep { phase: 0 }).unwrap();
    let after = bus.join("drivers", Role::Lockstep { phase: 1 }).unwrap();
    clock.commit(0.0).unwrap();
    match clock.wait_settled(Duration::from_millis(20)) {
        Err(Error::Timeout { tick, waiting_for }) => {
            assert_eq!(tick, 1);
            assert_eq!(waiting_for, ["sequence", "drivers"]);
        }
        r => panic!("{r:?}"),
    }
    match after.wait_turn(Duration::from_millis(20)) {
        Err(e @ Error::Timeout { .. }) => {
            assert_eq!(e.to_string(), "timed out at tick 1 waiting for sequence")
        }
        r => panic!("{r:?}"),
    }
    let t = slow.wait_turn(LONG).unwrap();
    slow.done(t).unwrap();
    let t = after.wait_turn(LONG).unwrap();
    after.done(t).unwrap();
    assert_eq!(clock.wait_settled(LONG).unwrap().tick, 1);
}

/// Child processes this test binary starts of itself. In an ordinary test
/// run nothing selects a role, and this test passes at once.
#[test]
fn child() {
    let Ok(role) = std::env::var("PF_BUS_CHILD") else {
        return;
    };
    let bus = Bus::open(std::env::var("PF_BUS_PATH").unwrap()).unwrap();
    match role.as_str() {
        "echo" => {
            let ticks: u64 = std::env::var("PF_BUS_TICKS").unwrap().parse().unwrap();
            let (x, echo) = (
                bus.slot("plant/x").unwrap(),
                bus.slot("child/echo").unwrap(),
            );
            let p = bus.join("child echo", Role::Lockstep { phase: 0 }).unwrap();
            println!("joined");
            for _ in 0..ticks {
                let t = p.wait_turn(LONG).unwrap();
                p.write(echo, 2.0 * bus.read(x).value);
                p.done(t).unwrap();
            }
        }
        "doomed" | "doomed clock" => {
            let role = if role == "doomed" {
                Role::Lockstep { phase: 1 }
            } else {
                Role::Clock
            };
            let _p = bus.join(&role_name(&role), role).unwrap();
            println!("joined");
            // Leaves without leaving: `exit` runs no destructors.
            std::process::exit(0);
        }
        r => panic!("unknown child role {r}"),
    }
}

fn role_name(role: &Role) -> String {
    match role {
        Role::Clock => "doomed clock".into(),
        _ => "doomed".into(),
    }
}

fn spawn_child(role: &str, shm: &Shm, ticks: u64) -> std::process::Child {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["child", "--exact", "--nocapture", "--test-threads=1"])
        .env("PF_BUS_CHILD", role)
        .env("PF_BUS_PATH", &shm.0)
        .env("PF_BUS_TICKS", ticks.to_string())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.trim_end().ends_with("joined") {
        line.clear();
        assert!(
            out.read_line(&mut line).unwrap() > 0,
            "child ended before joining"
        );
    }
    // Keep draining the child's output so it never blocks on a full pipe.
    thread::spawn(move || std::io::copy(&mut out, &mut std::io::sink()));
    child
}

#[test]
fn two_processes_share_one_bus() {
    let shm = Shm::new("twoproc");
    let bus = Bus::create(&shm.0, &layout(&["plant/x", "child/echo"], 32)).unwrap();
    let (x, echo) = (
        bus.slot("plant/x").unwrap(),
        bus.slot("child/echo").unwrap(),
    );
    let clock = bus.join("plant", Role::Clock).unwrap();
    let ticks = 500;
    let mut child = spawn_child("echo", &shm, ticks);
    let them = bus
        .participants()
        .into_iter()
        .find(|p| p.name == "child echo")
        .unwrap();
    assert_ne!(them.pid, std::process::id());
    for k in 1..=ticks {
        clock.write(x, k as f64);
        clock.commit(k as f64).unwrap();
        clock.wait_settled(LONG).unwrap();
        let s = bus.read(echo);
        assert_eq!((s.value, s.source, s.tick), (2.0 * k as f64, them.id, k));
    }
    assert!(child.wait().unwrap().success());
    assert!(bus.participants().iter().all(|p| p.name != "child echo"));
}

#[test]
fn a_dead_participant_is_dropped_and_the_clock_carries_on() {
    let shm = Shm::new("dead");
    let bus = Bus::create(&shm.0, &layout(&["a"], 8)).unwrap();
    let clock = bus.join("plant", Role::Clock).unwrap();

    // Reaped by the test before the clock notices.
    let mut reaped = spawn_child("doomed", &shm, 0);
    reaped.wait().unwrap();
    clock.commit(1.0).unwrap();
    let s = clock.wait_settled(LONG).unwrap();
    assert_eq!(s.dropped, ["doomed"]);

    // Still a zombie, not yet waited for, when the clock notices.
    let mut zombie = spawn_child("doomed", &shm, 0);
    let pid = zombie.id();
    while std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .map(|s| !s.contains(") Z"))
        .unwrap_or(false)
    {
        thread::sleep(Duration::from_millis(1));
    }
    clock.commit(2.0).unwrap();
    let s = clock.wait_settled(LONG).unwrap();
    assert_eq!(s.dropped, ["doomed"]);
    zombie.wait().unwrap();

    for k in 3..10 {
        clock.commit(k as f64).unwrap();
        assert!(clock
            .wait_settled(Duration::from_millis(100))
            .unwrap()
            .dropped
            .is_empty());
    }
    let names: Vec<_> = bus.participants().into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["plant"]);
}

#[test]
fn a_dead_clock_does_not_keep_the_clock_taken() {
    let shm = Shm::new("deadclock");
    let bus = Bus::create(&shm.0, &layout(&["a"], 8)).unwrap();
    // A clock from a process that has exited: this test's child.
    let mut c = spawn_child("doomed clock", &shm, 0);
    c.wait().unwrap();
    assert!(matches!(
        bus.join("plant", Role::Clock),
        Ok(_) | Err(Error::ClockTaken { .. })
    ));
    assert_eq!(
        bus.reap(),
        Vec::<String>::new(),
        "joining reaped the dead clock already"
    );
    let clock = bus.join("plant", Role::Clock).unwrap();
    assert_eq!(clock.commit(0.0).unwrap(), 1);
}

#[test]
fn maps_transform_resolve_and_only_restamp_on_change() {
    let shm = Shm::new("map");
    let bus = Bus::create(
        &shm.0,
        &layout(
            &[
                "ch/AI1",
                "sig/PT101",
                "sig/LSH",
                "sig/TT1",
                "ch/RTD1",
                "sig/TT1.back",
            ],
            8,
        ),
    )
    .unwrap();
    let rows = vec![
        Row {
            from: "ch/AI1".into(),
            to: "sig/PT101".into(),
            via: Transform::Linear {
                gain: 10.0 / 27648.0,
                offset: 0.0,
                min: Some(0.0),
                max: Some(10.0),
            },
        },
        Row {
            from: "sig/PT101".into(),
            to: "sig/LSH".into(),
            via: Transform::Above { level: 5.0 },
        },
        Row {
            from: "sig/TT1".into(),
            to: "ch/RTD1".into(),
            via: Transform::KelvinToPt100,
        },
        Row {
            from: "ch/RTD1".into(),
            to: "sig/TT1.back".into(),
            via: Transform::Pt100ToKelvin,
        },
    ];
    let map = Map::resolve(&bus, &rows).unwrap();
    let id = |n: &str| bus.slot(n).unwrap();
    let plant = bus.join("plant", Role::Observer).unwrap();
    let drivers = bus.join("drivers", Role::Observer).unwrap();
    let operator = bus.join("operator", Role::Observer).unwrap();

    plant.write(id("ch/AI1"), 27648.0 * 0.75);
    plant.write(id("sig/TT1"), 293.15);
    assert_eq!(map.run(&drivers), 4);
    assert_eq!(bus.read(id("sig/PT101")).value, 7.5);
    assert_eq!(bus.read(id("sig/LSH")).value, 1.0);
    assert!((bus.read(id("ch/RTD1")).value - 107.7935).abs() < 1e-3);
    assert!((bus.read(id("sig/TT1.back")).value - 293.15).abs() < 1e-9);

    // Nothing changed: nothing is written, and an operator's override holds.
    operator.write(id("sig/LSH"), 0.0);
    assert_eq!(map.run(&drivers), 0);
    let lsh = bus.read(id("sig/LSH"));
    assert_eq!((lsh.value, lsh.source), (0.0, operator.id()));

    // A rewrite of the source, even with the same value, is a change.
    plant.write(id("ch/AI1"), 27648.0 * 0.75);
    assert_eq!(map.run(&drivers), 2);
    assert_eq!(bus.read(id("sig/LSH")).source, drivers.id());

    // Clamped.
    plant.write(id("ch/AI1"), 32767.0);
    map.run(&drivers);
    assert_eq!(bus.read(id("sig/PT101")).value, 10.0);

    let bad = vec![
        rows[0].clone(),
        Row {
            from: "sig/PT101".into(),
            to: "sig/PT102".into(),
            via: Transform::Copy,
        },
    ];
    let e = Map::resolve(&bus, &bad).unwrap_err();
    assert_eq!((e.row, e.missing.as_str()), (1, "sig/PT102"));
    assert_eq!(
        e.to_string(),
        "map row 1 (sig/PT101 -> sig/PT102): the bus has no slot \"sig/PT102\""
    );
}

#[test]
fn pt100_matches_iec_60751_and_inverts_within_a_millikelvin() {
    // Values from the IEC 60751 table.
    for (celsius, ohm) in [
        (-200.0, 18.52),
        (-100.0, 60.26),
        (0.0, 100.0),
        (100.0, 138.51),
        (850.0, 390.48),
    ] {
        let r = kelvin_to_pt100(celsius + 273.15);
        assert!(
            (r - ohm).abs() < 0.01,
            "{celsius} °C: {r} Ω, the table says {ohm}"
        );
    }
    let mut worst: f64 = 0.0;
    let mut k = 20.0;
    while k <= 400.0 {
        let back = pt100_to_kelvin(kelvin_to_pt100(k));
        worst = worst.max((back - k).abs());
        k += 0.01;
    }
    assert!(worst < 1e-3, "worst round trip {worst} K");
    // Below about 31 K the extrapolated polynomial reads a negative
    // resistance; it is still monotonic, so it still inverts.
    assert!(kelvin_to_pt100(20.0) < 0.0);
    assert!(kelvin_to_pt100(40.0) > 0.0);
    println!("Pt100 round trip 20 K..400 K: worst {worst:e} K");
}

#[test]
fn a_dump_names_who_wrote_what() {
    let shm = Shm::new("dump");
    let mut l = layout(&["sig/PT101", "sig/XV101"], 4);
    l.slots[0].unit = "bar".into();
    l.slots[1].kind = Kind::Bool;
    let bus = Bus::create(&shm.0, &l).unwrap();
    let clock = bus.join("plant", Role::Clock).unwrap();
    let op = bus.join("operator", Role::Observer).unwrap();
    clock.write(bus.slot("sig/PT101").unwrap(), 2.5);
    clock.commit(0.25).unwrap();
    op.write(bus.slot("sig/XV101").unwrap(), 1.0);
    let snap = bus.snapshot();
    assert_eq!(snap[1].0, "sig/XV101");
    assert_eq!((snap[1].1.source, snap[1].1.tick), (op.id(), 1));
    let text = bus.dump().to_string();
    println!("{text}");
    assert!(text.contains(": tick 1, time 0.25 s"));
    let row = text.lines().find(|l| l.starts_with("sig/XV101")).unwrap();
    assert!(row.contains("true") && row.ends_with("operator"), "{row}");
    let row = text.lines().find(|l| l.starts_with("sig/PT101")).unwrap();
    assert!(
        row.contains("2.5") && row.contains("bar") && row.ends_with("plant"),
        "{row}"
    );
}

#[test]
fn measure_commit_with_a_thousand_slots() {
    let shm = Shm::new("bench");
    let bus = Bus::create(&shm.0, &numbered(1000, 256)).unwrap();
    let clock = bus.join("clock", Role::Clock).unwrap();
    for k in 0..100 {
        clock.commit(k as f64).unwrap();
    }
    let n = 10_000;
    let started = Instant::now();
    for k in 0..n {
        clock.commit(k as f64).unwrap();
    }
    let per = started.elapsed() / n;
    let mut buf = vec![0.0; 1000];
    let started = Instant::now();
    for _ in 0..n {
        bus.frame(bus.tick(), &mut buf).unwrap();
    }
    let read = started.elapsed() / n;
    println!(
        "commit, 1000 slots: {per:?} per commit; reading one frame back: {read:?} (segment {} kB)",
        std::fs::metadata(&shm.0).unwrap().len() / 1024
    );
}

/// A lockstep participant that the clock sees join takes its turn on the
/// next tick the clock commits: the clock waits for it there, so it must
/// not have acknowledged that tick already. The clock here commits the
/// moment the joiner shows in the table, the race a plant waiting for its
/// participants by name runs every start.
#[test]
fn a_participant_the_clock_saw_join_takes_the_next_tick() {
    let path = format!("/dev/shm/pf-bus-test-{}-join-race", std::process::id());
    let layout = Layout {
        slots: vec![Slot {
            name: "done".into(),
            kind: Kind::Real,
            unit: String::new(),
            initial: 0.0,
            doc: String::new(),
        }],
        ring: 8,
    };
    for _ in 0..300 {
        let bus = Bus::create(&path, &layout).unwrap();
        let clock = bus.join("clock", Role::Clock).unwrap();
        clock.commit(0.0).unwrap();
        let joiner = std::thread::spawn({
            let bus = bus.clone();
            move || {
                let me = bus.join("late", Role::Lockstep { phase: 0 }).unwrap();
                let turn = me.wait_turn(Duration::from_secs(5)).unwrap();
                me.write(bus.slot("done").unwrap(), turn.tick as f64);
                let tick = turn.tick;
                me.done(turn).unwrap();
                tick
            }
        });
        while !bus.participants().iter().any(|p| p.name == "late") {
            std::hint::spin_loop();
        }
        let k = clock.commit(0.1).unwrap();
        clock.wait_settled(Duration::from_secs(5)).unwrap();
        let done = bus.read(bus.slot("done").unwrap()).value;
        assert_eq!(
            done, k as f64,
            "the clock went on without the turn it waited for"
        );
        clock.commit(0.2).unwrap();
        assert_eq!(joiner.join().unwrap(), k);
    }
    let _ = std::fs::remove_file(&path);
}
