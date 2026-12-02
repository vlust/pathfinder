//! The operating loops against a fake plant: a clock thread that steps a
//! valve and a tank's pressure as fast as it can, with maps, a sequence, a
//! recorder and the gateway around it as threads, the way they run as
//! processes.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use pf_bus::{Bus, Kind, Layout, Role, Row, Slot, Transform};
use pf_ops::{
    play, record, run_map, serve, wait_for, Condition, End, Error, OnFail, OnTimeout, Outcome,
    PlayOptions, RecordOptions, Sequence, SequenceResult, ServeOptions, Step, Stop,
};
use serde_json::Value;

const LONG: Duration = Duration::from_secs(20);
const DT: f64 = 0.01;

/// Files under `/dev/shm` and the temp dir unique to this test, removed when
/// it ends.
struct Scratch {
    bus: PathBuf,
    dir: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let id = format!("pf-ops-test-{}-{tag}", std::process::id());
        let dir = std::env::temp_dir().join(&id);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch {
            bus: PathBuf::from(format!("/dev/shm/{id}")),
            dir,
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.bus);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn slot(name: &str, initial: f64) -> Slot {
    Slot {
        name: name.into(),
        kind: Kind::Real,
        unit: String::new(),
        initial,
        doc: String::new(),
    }
}

/// A valve on a tank, its pressure transmitter, a hand valve and the
/// simulation's controls.
fn methalox(ring: u32) -> Layout {
    let names = [
        ("sim/time", 0.0),
        ("sim/run", 1.0),
        ("sim/pace", 0.0),
        ("sig/FV-101.set", 0.0),
        ("sig/FV-101.actual", 0.0),
        ("sig/PT-101.actual", 0.0),
        ("sig/XV-102.set", 0.0),
        ("ch/DO-1.ch0.set", 0.0),
        ("ch/DO-1.ch0.actual", 0.0),
        ("ch/AI-1.ch0.actual", 0.0),
        ("model/FV-101.cmd", 0.0),
        ("model/FV-101.pos", 0.0),
        ("model/PT-101.p", 1.0),
        ("world/HV-103.pos", 0.0),
    ];
    Layout {
        slots: names.iter().map(|(n, v)| slot(n, *v)).collect(),
        ring,
    }
}

fn row(from: &str, to: &str, via: Transform) -> Row {
    Row {
        from: from.into(),
        to: to.into(),
        via,
    }
}

/// The three tables: signals to channels, the simulated devices, channels to
/// signals.
fn tables() -> [(&'static str, u8, Vec<Row>); 3] {
    let counts_per_bar = 27648.0 / 10.0;
    [
        (
            "scaling-out",
            1,
            vec![row(
                "sig/FV-101.set",
                "ch/DO-1.ch0.set",
                Transform::Above { level: 0.5 },
            )],
        ),
        (
            "drivers",
            2,
            vec![
                row("ch/DO-1.ch0.set", "model/FV-101.cmd", Transform::Copy),
                row(
                    "model/FV-101.pos",
                    "ch/DO-1.ch0.actual",
                    Transform::Above { level: 0.5 },
                ),
                row(
                    "model/PT-101.p",
                    "ch/AI-1.ch0.actual",
                    Transform::Linear {
                        gain: counts_per_bar,
                        offset: 0.0,
                        min: Some(0.0),
                        max: Some(32767.0),
                    },
                ),
            ],
        ),
        (
            "scaling-in",
            3,
            vec![
                row("ch/DO-1.ch0.actual", "sig/FV-101.actual", Transform::Copy),
                row(
                    "ch/AI-1.ch0.actual",
                    "sig/PT-101.actual",
                    Transform::Linear {
                        gain: 1.0 / counts_per_bar,
                        offset: 0.0,
                        min: None,
                        max: None,
                    },
                ),
            ],
        ),
    ]
}

const MAPS: [&str; 3] = ["scaling-out", "drivers", "scaling-in"];

/// The fake plant as the clock: it waits for `needs`, then on each tick
/// moves the valve to its command and fills the tank while it is open
/// (towards 5 bar with a time constant of 2 s, venting to 1 bar when shut),
/// and commits at `k * DT`. It runs `ticks` ticks or until `stop`, then
/// leaves. Returns the ticks run and the wall time they took.
fn plant(bus: &Bus, needs: &[&str], ticks: u64, pace: Duration, stop: &Stop) -> (u64, Duration) {
    let clock = bus.join("plant", Role::Clock).unwrap();
    wait_for(bus, needs, LONG).unwrap();
    let id = |n: &str| bus.slot(n).unwrap();
    let (cmd, pos, p, time) = (
        id("model/FV-101.cmd"),
        id("model/FV-101.pos"),
        id("model/PT-101.p"),
        id("sim/time"),
    );
    let mut pressure = 1.0;
    let started = Instant::now();
    let mut k = 0;
    while k < ticks && !stop.is_stopped() {
        k += 1;
        let open = bus.read(cmd).value;
        pressure += DT * (2.0 * open - 0.5 * (pressure - 1.0));
        clock.write(pos, open);
        clock.write(p, pressure);
        clock.write(time, k as f64 * DT);
        assert_eq!(clock.commit(k as f64 * DT).unwrap(), k);
        clock.wait_settled(LONG).unwrap();
        if !pace.is_zero() {
            thread::sleep(pace);
        }
    }
    (k, started.elapsed())
}

fn spawn_maps<'s>(
    s: &'s thread::Scope<'s, '_>,
    path: &'s Path,
    stop: &'s Stop,
) -> Vec<thread::ScopedJoinHandle<'s, pf_ops::MapStats>> {
    tables()
        .into_iter()
        .map(|(name, phase, rows)| {
            s.spawn(move || run_map(path, name, phase, &rows, stop).unwrap())
        })
        .collect()
}

fn above(slot: &str, level: f64) -> Condition {
    Condition::Above {
        slot: slot.into(),
        level,
    }
}

/// Opens the valve, waits for the pressure to pass 3 bar, expects it to stay
/// between 2.5 and 6 bar for a second and the valve to read open, then shuts
/// it.
fn fill(until_level: f64, until_timeout: f64) -> Sequence {
    Sequence {
        name: "fill".into(),
        doc: String::new(),
        steps: vec![
            Step::Mark {
                text: "fill starts".into(),
            },
            Step::Set {
                slot: "sig/FV-101.set".into(),
                value: 1.0,
            },
            Step::Until {
                condition: above("sig/PT-101.actual", until_level),
                timeout: until_timeout,
                on_timeout: OnTimeout::Fail,
            },
            Step::Hold {
                name: "pressure holds".into(),
                condition: Condition::All(vec![
                    above("sig/PT-101.actual", 2.5),
                    Condition::Below {
                        slot: "sig/PT-101.actual".into(),
                        level: 6.0,
                    },
                ]),
                seconds: 1.0,
                on_fail: OnFail::Stop,
            },
            Step::Expect {
                name: "valve reads open".into(),
                condition: Condition::Equal {
                    slot: "sig/FV-101.actual".into(),
                    value: 1.0,
                    tolerance: 0.0,
                },
                on_fail: OnFail::Stop,
            },
            Step::Set {
                slot: "sig/FV-101.set".into(),
                value: 0.0,
            },
        ],
        finally: vec![Step::Set {
            slot: "sig/FV-101.set".into(),
            value: 0.0,
        }],
    }
}

/// Plays `seq` against the plant and the three maps, the plant stopping once
/// the player is done.
fn run_fill(tag: &str, seq: &Sequence) -> SequenceResult {
    let scratch = Scratch::new(tag);
    let bus = Bus::create(&scratch.bus, &methalox(64)).unwrap();
    let (stop_maps, stop_plant) = (Stop::new(), Stop::new());
    thread::scope(|s| {
        let maps = spawn_maps(s, &scratch.bus, &stop_maps);
        let player = s.spawn(|| {
            let r = play(&scratch.bus, seq, &PlayOptions::default(), &Stop::new()).unwrap();
            stop_plant.stop();
            r
        });
        plant(
            &bus,
            &[MAPS[0], MAPS[1], MAPS[2], "sequence"],
            100_000,
            Duration::ZERO,
            &stop_plant,
        );
        for m in maps {
            assert_eq!(m.join().unwrap().ended, End::ClockLeft);
        }
        player.join().unwrap()
    })
}

#[test]
fn wait_for_names_who_has_not_joined() {
    let scratch = Scratch::new("ready");
    let bus = Bus::create(&scratch.bus, &methalox(8)).unwrap();
    let _a = bus.join("drivers", Role::Lockstep { phase: 2 }).unwrap();
    match wait_for(
        &bus,
        &["drivers", "scaling-in", "drivers"],
        Duration::from_millis(30),
    ) {
        Err(Error::NotJoined { missing, .. }) => assert_eq!(missing, ["scaling-in", "drivers"]),
        other => panic!("{other:?}"),
    }
    let late = thread::spawn({
        let bus = bus.clone();
        move || {
            thread::sleep(Duration::from_millis(20));
            bus.join("scaling-in", Role::Lockstep { phase: 3 }).unwrap()
        }
    });
    wait_for(&bus, &["drivers", "scaling-in"], LONG).unwrap();
    let e = wait_for(&bus, &["recorder"], Duration::ZERO).unwrap_err();
    assert_eq!(
        e.to_string(),
        "waited 0ns for recorder, which had not joined"
    );
    drop(late.join().unwrap());
}

/// Each tick's values of the slots that matter, from the ring.
fn frames(bus: &Bus, ticks: u64) -> Vec<Vec<f64>> {
    let mut v = vec![0.0; bus.slot_count()];
    (1..=ticks)
        .map(|t| {
            bus.frame(t, &mut v).unwrap();
            v.clone()
        })
        .collect()
}

#[test]
fn a_setpoint_goes_through_the_maps_to_the_plant_and_back_in_two_ticks() {
    let mut runs = Vec::new();
    for run in 0..3 {
        let scratch = Scratch::new(&format!("chain{run}"));
        let bus = Bus::create(&scratch.bus, &methalox(64)).unwrap();
        let stop = Stop::new();
        let id = |n: &str| bus.slot(n).unwrap();
        thread::scope(|s| {
            let maps = spawn_maps(s, &scratch.bus, &stop);
            let stim = s.spawn(|| {
                let me = bus.join("stimulus", Role::Lockstep { phase: 0 }).unwrap();
                loop {
                    let turn = me.wait_turn(LONG).unwrap();
                    if turn.tick == 10 {
                        me.write(id("sig/FV-101.set"), 1.0);
                    }
                    let last = turn.tick == 30;
                    me.done(turn).unwrap();
                    if last {
                        break;
                    }
                }
            });
            let (ran, _) = plant(
                &bus,
                &[MAPS[0], MAPS[1], MAPS[2], "stimulus"],
                30,
                Duration::ZERO,
                &stop,
            );
            assert_eq!(ran, 30);
            stim.join().unwrap();
            for m in maps {
                let m = m.join().unwrap();
                assert_eq!((m.turns, m.skipped, m.contested), (30, 0, 0));
                assert_eq!(m.ended, End::ClockLeft);
            }
        });
        let f = frames(&bus, 30);
        let at = |tick: u64, n: &str| f[tick as usize - 1][id(n).index()];
        // Written during tick 10, so first in frame 11, carried to the plant
        // on that same tick, and back as a signal in frame 12.
        assert_eq!(at(10, "sig/FV-101.set"), 0.0);
        for n in [
            "sig/FV-101.set",
            "ch/DO-1.ch0.set",
            "model/FV-101.cmd",
            "model/FV-101.pos",
        ] {
            assert_eq!(at(11, n), 1.0, "{n} in frame 11");
        }
        assert_eq!(at(11, "sig/FV-101.actual"), 0.0);
        assert_eq!(at(12, "sig/FV-101.actual"), 1.0);
        // The setpoint is stamped with the tick it was written during; the
        // return path is restamped on every tick, as the plant rewrites
        // `model/` on every step and a map row fires on a rewrite.
        assert_eq!(bus.read(id("sig/FV-101.set")).tick, 10);
        assert_eq!(bus.read(id("sig/FV-101.actual")).tick, 30);
        // The pressure arrives as a signal one tick after the plant commits it.
        for t in 2..=30 {
            let p = at(t - 1, "model/PT-101.p");
            assert!((at(t, "sig/PT-101.actual") - p).abs() < 1e-9, "tick {t}");
        }
        runs.push(f);
    }
    assert!(runs.windows(2).all(|w| w[0] == w[1]), "runs differ");
}

fn ticks_of(r: &SequenceResult) -> Vec<(u64, u64)> {
    r.steps
        .iter()
        .map(|s| (s.start.unwrap().tick, s.end.unwrap().tick))
        .collect()
}

#[test]
fn a_sequence_fills_the_tank_and_repeats_tick_for_tick() {
    let seq = fill(3.0, 10.0);
    let a = run_fill("fill-a", &seq);
    assert!(a.passed, "{:#?}", a);
    assert_eq!(a.ended, End::Finished);
    assert!(a
        .steps
        .iter()
        .all(|s| matches!(s.outcome, Outcome::Done | Outcome::Passed)));
    // The pressure passes 3 bar 2 ln 2 s after the valve opens, plus the
    // tick the command takes to reach the plant and the one the signal takes
    // to come back.
    let until = &a.steps[2];
    let opened = until.start.unwrap().time;
    let crossed = until.end.unwrap().time;
    assert!(
        (crossed - opened - 2.0 * 2f64.ln()).abs() < 0.05,
        "{crossed} - {opened}"
    );
    assert!(until.observed["sig/PT-101.actual"].unwrap() > 3.0);
    let hold = &a.steps[3];
    assert!((hold.end.unwrap().time - hold.start.unwrap().time - 1.0).abs() < 1e-9);
    assert_eq!(a.finally[0].outcome, Outcome::Done);

    let b = run_fill("fill-b", &seq);
    assert_eq!(ticks_of(&a), ticks_of(&b));
    assert_eq!(a, b);

    // The contract round-trips through JSON.
    let text = serde_json::to_string_pretty(&seq).unwrap();
    assert_eq!(serde_json::from_str::<Sequence>(&text).unwrap(), seq);
    let text = serde_json::to_string(&a).unwrap();
    assert_eq!(serde_json::from_str::<SequenceResult>(&text).unwrap(), a);
}

#[test]
fn an_until_that_times_out_fails_the_run_and_says_which_step() {
    let r = run_fill("timeout", &fill(100.0, 0.5));
    assert!(!r.passed);
    assert_eq!(r.ended, End::Aborted);
    let until = &r.steps[2];
    assert_eq!(until.outcome, Outcome::TimedOut);
    assert!((until.end.unwrap().time - until.start.unwrap().time - 0.5).abs() < 1e-9);
    assert!(r.steps[3..].iter().all(|s| s.outcome == Outcome::NotRun));
    assert_eq!(r.finally[0].outcome, Outcome::Done);
    let failure = r.failure.unwrap();
    assert!(
        failure.starts_with("step 2: until timed out after 0.5 s"),
        "{failure}"
    );

    // Told to continue, the same timeout is recorded and the run goes on.
    let mut seq = fill(100.0, 3.0);
    let Step::Until { on_timeout, .. } = &mut seq.steps[2] else {
        unreachable!()
    };
    *on_timeout = OnTimeout::Continue;
    let r = run_fill("timeout-continue", &seq);
    assert!(r.passed, "{:?}", r.failure);
    assert_eq!(r.steps[2].outcome, Outcome::TimedOut);
    assert_eq!(r.steps[5].outcome, Outcome::Done);
}

#[test]
fn a_sequence_naming_an_unknown_slot_is_refused_by_step_before_it_joins() {
    let scratch = Scratch::new("unknown");
    let bus = Bus::create(&scratch.bus, &methalox(8)).unwrap();
    let mut seq = fill(3.0, 10.0);
    let Step::Hold { condition, .. } = &mut seq.steps[3] else {
        unreachable!()
    };
    *condition = Condition::Not(Box::new(above("sig/PT-109.actual", 1.0)));
    let e = play(&scratch.bus, &seq, &PlayOptions::default(), &Stop::new()).unwrap_err();
    assert_eq!(
        e.to_string(),
        "steps step 3 (hold): the bus has no slot \"sig/PT-109.actual\""
    );
    assert!(bus.participants().is_empty());

    let mut seq = fill(3.0, 10.0);
    seq.finally[0] = Step::Set {
        slot: "sig/FV-109.set".into(),
        value: 0.0,
    };
    match play(&scratch.bus, &seq, &PlayOptions::default(), &Stop::new()) {
        Err(Error::Sequence { part, step, .. }) => assert_eq!((part, step), ("finally", 0)),
        other => panic!("{other:?}"),
    }
}

/// A minimal HTTP/1.1 client: one request, the whole answer.
fn http(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (u16, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(LONG)).unwrap();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
    s.write_all(req.as_bytes()).unwrap();
    let mut text = String::new();
    s.read_to_string(&mut text).unwrap();
    let status = text[9..12].parse().unwrap();
    let body = text.split_once("\r\n\r\n").unwrap().1.to_owned();
    (status, body)
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

fn post_write(addr: SocketAddr, body: &str) -> (u16, Value) {
    let (status, text) = http(
        addr,
        "POST",
        "/live/write",
        &[("Content-Type", "application/json")],
        body,
    );
    (status, json(&text))
}

/// Reads Server-Sent Events from `path` until `frames` frame events have
/// come, returning every event as its name and data.
fn sse(addr: SocketAddr, path: &str, frames: usize) -> Vec<(String, Value)> {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(LONG)).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: {addr}\r\n\r\n").unwrap();
    let mut r = BufReader::new(s);
    let mut line = String::new();
    r.read_line(&mut line).unwrap();
    assert!(line.starts_with("HTTP/1.1 200"), "{line}");
    let mut events = Vec::new();
    let mut name = String::new();
    while events
        .iter()
        .filter(|(n, _): &&(String, Value)| n == "frame")
        .count()
        < frames
    {
        line.clear();
        assert!(r.read_line(&mut line).unwrap() > 0, "the stream ended");
        let l = line.trim_end();
        if let Some(n) = l.strip_prefix("event: ") {
            name = n.to_owned();
        } else if let Some(d) = l.strip_prefix("data: ") {
            events.push((name.clone(), json(d)));
        }
    }
    events
}

#[test]
fn the_gateway_serves_layout_stream_history_and_writes_over_real_sockets() {
    let scratch = Scratch::new("serve");
    let bus = Bus::create(&scratch.bus, &methalox(1024)).unwrap();
    let www = scratch.file("www");
    std::fs::create_dir_all(&www).unwrap();
    std::fs::write(www.join("index.html"), "<h1>operator</h1>").unwrap();
    std::fs::write(scratch.file("secret.txt"), "not for browsers").unwrap();
    let stop = Stop::new();
    let options = ServeOptions {
        address: "127.0.0.1:0".into(),
        root: Some(www.clone()),
        ..ServeOptions::default()
    };
    let server = serve(&scratch.bus, &options, &stop).unwrap();
    let addr = server.addr();
    thread::scope(|s| {
        let maps = spawn_maps(s, &scratch.bus, &stop);
        let plant = s.spawn(|| plant(&bus, &MAPS, u64::MAX, Duration::from_millis(1), &stop));
        while bus.tick() < 50 {
            thread::sleep(Duration::from_millis(5));
        }

        let (status, page) = http(addr, "GET", "/", &[], "");
        assert_eq!((status, page.as_str()), (200, "<h1>operator</h1>"));
        for bad in [
            "/../secret.txt",
            "/%2e%2e/secret.txt",
            "/a/../../secret.txt",
            "/.hidden",
        ] {
            let (status, body) = http(addr, "GET", bad, &[], "");
            assert_eq!(status, 403, "{bad}");
            assert!(!body.contains("not for browsers"));
        }
        assert_eq!(http(addr, "GET", "/nothing.js", &[], "").0, 404);

        let (status, text) = http(addr, "GET", "/live/layout", &[], "");
        assert_eq!(status, 200);
        let layout = json(&text);
        let slots = layout["slots"].as_array().unwrap();
        assert_eq!(slots.len(), bus.slot_count());
        assert_eq!(slots[5]["name"], "sig/PT-101.actual");
        assert_eq!(slots[5]["index"], 5);
        assert_eq!(layout["hash"], bus.layout_hash().to_string());

        let events = sse(addr, "/live/stream?hz=50", 3);
        assert_eq!(events[0].0, "hello");
        assert!(events.iter().any(|(n, p)| n == "participants"
            && p.as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "operator")));
        let frames: Vec<&Value> = events
            .iter()
            .filter(|(n, _)| n == "frame")
            .map(|(_, v)| v)
            .collect();
        let ticks: Vec<u64> = frames.iter().map(|f| f["tick"].as_u64().unwrap()).collect();
        assert!(ticks.windows(2).all(|w| w[0] < w[1]), "{ticks:?}");
        for f in &frames {
            let v = f["v"].as_array().unwrap();
            assert_eq!(v.len(), bus.slot_count());
            // sim/time is the frame's time.
            assert!((v[0].as_f64().unwrap() - f["time"].as_f64().unwrap()).abs() < 1e-9);
        }

        let (status, text) = http(
            addr,
            "GET",
            "/live/history?slots=sim/time,model%2FPT-101.p&seconds=0.2",
            &[],
            "",
        );
        assert_eq!(status, 200, "{text}");
        let h = json(&text);
        let ticks = h["tick"].as_array().unwrap();
        let time = h["time"].as_array().unwrap();
        assert!((20..=22).contains(&ticks.len()), "{}", ticks.len());
        assert_eq!(h["series"]["sim/time"], h["time"]);
        assert_eq!(
            h["series"]["model/PT-101.p"].as_array().unwrap().len(),
            ticks.len()
        );
        assert!(time.last().unwrap().as_f64().unwrap() - time[0].as_f64().unwrap() <= 0.2 + 1e-9);
        let (_, text) = http(
            addr,
            "GET",
            "/live/history?slots=sim/time&seconds=1000&points=10",
            &[],
            "",
        );
        assert!(json(&text)["tick"].as_array().unwrap().len() <= 10);
        assert_eq!(
            http(addr, "GET", "/live/history?slots=sig/nope", &[], "").0,
            404
        );

        let (status, ok) = post_write(addr, r#"{"slot": "sig/XV-102.set", "value": true}"#);
        assert_eq!(status, 200, "{ok}");
        let xv = bus.read(bus.slot("sig/XV-102.set").unwrap());
        let operator = bus
            .participants()
            .into_iter()
            .find(|p| p.name == "operator")
            .unwrap();
        assert_eq!((xv.value, xv.source), (1.0, operator.id));
        assert_eq!(ok["tick"], xv.tick);

        let (status, refused) = post_write(addr, r#"{"slot": "ch/DO-1.ch0.set", "value": 1}"#);
        assert_eq!(status, 403);
        assert!(
            refused["error"]
                .as_str()
                .unwrap()
                .contains("\"ch/DO-1.ch0.set\""),
            "{refused}"
        );
        assert_eq!(
            post_write(addr, r#"{"slot": "sig/FV-109.set", "value": 1}"#).0,
            404
        );
        assert_eq!(post_write(addr, r#"{"slot": "sig/FV-101.set""#).0, 400);
        assert_eq!(
            post_write(addr, r#"{"slot": "sig/FV-101.set", "value": "open"}"#).0,
            400
        );
        let plain = http(
            addr,
            "POST",
            "/live/write",
            &[("Content-Type", "text/plain")],
            r#"{"slot":"sim/run","value":0}"#,
        );
        assert_eq!(plain.0, 415);
        let foreign = http(
            addr,
            "POST",
            "/live/write",
            &[
                ("Content-Type", "application/json"),
                ("Origin", "http://evil.example"),
            ],
            r#"{"slot":"sim/run","value":0}"#,
        );
        assert_eq!(foreign.0, 403);
        assert_eq!(bus.read(bus.slot("sim/run").unwrap()).value, 1.0);

        let (status, text) = http(addr, "GET", "/live/participants", &[], "");
        assert_eq!(status, 200);
        let parts = json(&text);
        let drivers = parts
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "drivers")
            .unwrap();
        assert_eq!(
            (drivers["role"].as_str(), drivers["phase"].as_u64()),
            (Some("lockstep"), Some(2))
        );

        stop.stop();
        plant.join().unwrap();
        for m in maps {
            assert_eq!(m.join().unwrap().ended, End::Stopped);
        }
    });
    server.join();
}

fn read_csv(path: &Path) -> (Vec<String>, Vec<Vec<String>>) {
    let text = std::fs::read_to_string(path).unwrap();
    let mut lines = text
        .lines()
        .map(|l| l.split(',').map(str::to_owned).collect::<Vec<_>>());
    (lines.next().unwrap(), lines.collect())
}

#[test]
fn the_recorder_writes_every_tick_once_and_names_who_commanded_what() {
    let scratch = Scratch::new("record");
    let bus = Bus::create(&scratch.bus, &methalox(4096)).unwrap();
    let stop_maps = Stop::new();
    let stop_plant = Stop::new();
    let options = RecordOptions::new(
        scratch.file("frames.csv"),
        Some(scratch.file("commands.csv")),
    );
    let server = serve(
        &scratch.bus,
        &ServeOptions {
            address: "127.0.0.1:0".into(),
            ..ServeOptions::default()
        },
        &stop_plant,
    )
    .unwrap();
    let stats = thread::scope(|s| {
        let maps = spawn_maps(s, &scratch.bus, &stop_maps);
        let recorder = s.spawn(|| record(&scratch.bus, &options, &Stop::new()).unwrap());
        let player = s.spawn(|| {
            play(
                &scratch.bus,
                &fill(3.0, 10.0),
                &PlayOptions::default(),
                &Stop::new(),
            )
            .unwrap()
        });
        let plant = s.spawn(|| {
            plant(
                &bus,
                &[MAPS[0], MAPS[1], MAPS[2], "sequence", "recorder"],
                u64::MAX,
                Duration::ZERO,
                &stop_plant,
            )
        });
        assert!(player.join().unwrap().passed);
        let (status, _) = post_write(server.addr(), r#"{"slot": "world/HV-103.pos", "value": 1}"#);
        assert_eq!(status, 200);
        let written = bus.tick();
        while bus.tick() < written + 5 {
            thread::yield_now();
        }
        stop_plant.stop();
        let (ran, _) = plant.join().unwrap();
        for m in maps {
            m.join().unwrap();
        }
        let stats = recorder.join().unwrap();
        assert_eq!(stats.last_tick, Some(ran));
        stats
    });
    server.join();
    assert_eq!(
        (stats.lost, stats.ended, stats.first_tick),
        (0, End::ClockLeft, Some(1))
    );

    let (header, rows) = read_csv(&scratch.file("frames.csv"));
    assert_eq!(header[..3], ["tick", "time", "sim/time"]);
    assert_eq!(header.len(), 2 + bus.slot_count());
    let ticks: Vec<u64> = rows.iter().map(|r| r[0].parse().unwrap()).collect();
    assert_eq!(ticks, (1..=stats.last_tick.unwrap()).collect::<Vec<_>>());
    assert_eq!(rows.len() as u64, stats.frames);

    let (header, commands) = read_csv(&scratch.file("commands.csv"));
    assert_eq!(header, ["tick", "time", "slot", "value", "writer"]);
    assert_eq!(commands.len() as u64, stats.commands);
    let by = |slot: &str| -> Vec<(String, String)> {
        commands
            .iter()
            .filter(|c| c[2] == slot)
            .map(|c| (c[3].clone(), c[4].clone()))
            .collect()
    };
    let pair = |v: &str, w: &str| (v.to_owned(), w.to_owned());
    // The state the record starts from, then the sequence's two commands; the
    // `finally` close rewrites the same value as the same writer, which no
    // frame can show.
    assert_eq!(
        by("sig/FV-101.set"),
        [
            pair("0", "initial"),
            pair("1", "sequence"),
            pair("0", "sequence")
        ]
    );
    assert_eq!(
        by("world/HV-103.pos"),
        [pair("0", "initial"), pair("1", "operator")]
    );
    assert_eq!(by("sim/run"), [pair("1", "initial")]);
    // The open command is in the frame after the tick the sequence wrote it.
    let open = commands
        .iter()
        .find(|c| c[2] == "sig/FV-101.set" && c[3] == "1")
        .unwrap();
    assert_eq!(open[0], "2");
}

#[test]
fn measure_a_tick_with_sequence_maps_recorder_and_a_browser_attached() {
    let scratch = Scratch::new("measure");
    let bus = Bus::create(&scratch.bus, &methalox(4096)).unwrap();
    let stop = Stop::new();
    let server = serve(
        &scratch.bus,
        &ServeOptions {
            address: "127.0.0.1:0".into(),
            ..ServeOptions::default()
        },
        &stop,
    )
    .unwrap();
    let addr = server.addr();
    let seq = Sequence {
        name: "idle".into(),
        doc: String::new(),
        steps: vec![
            Step::Set {
                slot: "sig/FV-101.set".into(),
                value: 1.0,
            },
            Step::Wait { seconds: 1e9 },
        ],
        finally: vec![],
    };
    let options = RecordOptions::new(
        scratch.file("frames.csv"),
        Some(scratch.file("commands.csv")),
    );
    let ticks = 50_000;
    let (ran, took, stats, samples) = thread::scope(|s| {
        let maps = spawn_maps(s, &scratch.bus, &stop);
        let recorder = s.spawn(|| record(&scratch.bus, &options, &Stop::new()).unwrap());
        let player = s.spawn(|| play(&scratch.bus, &seq, &PlayOptions::default(), &stop).unwrap());
        let browser = s.spawn(move || {
            let mut s = TcpStream::connect(addr).unwrap();
            write!(s, "GET /live/stream?hz=20 HTTP/1.1\r\n\r\n").unwrap();
            let mut frames = 0;
            for line in BufReader::new(s).lines() {
                match line {
                    Ok(l) if l == "event: frame" => frames += 1,
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            frames
        });
        let (ran, took) = plant(
            &bus,
            &[MAPS[0], MAPS[1], MAPS[2], "sequence", "recorder"],
            ticks,
            Duration::ZERO,
            &Stop::new(),
        );
        stop.stop();
        let r = player.join().unwrap();
        assert!(
            matches!(r.ended, End::ClockLeft | End::Stopped),
            "{:?}",
            r.ended
        );
        for m in maps {
            m.join().unwrap();
        }
        (ran, took, recorder.join().unwrap(), browser.join().unwrap())
    });
    server.join();
    assert_eq!(ran, ticks);
    println!(
        "plant + sequence + 3 maps + recorder + 1 SSE client, as threads: {ticks} ticks in {:.3} s, \
         {:.0} ticks/s; recorder lost {} frames; the browser got {samples} frames",
        took.as_secs_f64(),
        ticks as f64 / took.as_secs_f64(),
        stats.lost
    );
}

#[test]
fn a_write_while_the_clock_holds_still_reaches_the_stream() {
    let scratch = Scratch::new("serve-writes");
    let bus = Bus::create(&scratch.bus, &methalox(64)).unwrap();
    let stop = Stop::new();
    // A clock that commits a few ticks and then holds still, as a paused
    // one does: no frame comes after them.
    let (ticks, _) = plant(&bus, &[], 5, Duration::ZERO, &stop);
    let options = ServeOptions {
        address: "127.0.0.1:0".into(),
        ..ServeOptions::default()
    };
    let server = serve(&scratch.bus, &options, &stop).unwrap();
    let addr = server.addr();
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(LONG)).unwrap();
    write!(s, "GET /live/stream?hz=50 HTTP/1.1\r\nHost: {addr}\r\n\r\n").unwrap();
    let mut r = BufReader::new(s);
    let mut next = || {
        let mut name = String::new();
        let mut line = String::new();
        loop {
            line.clear();
            assert!(r.read_line(&mut line).unwrap() > 0, "the stream ended");
            let l = line.trim_end();
            if let Some(n) = l.strip_prefix("event: ") {
                name = n.to_owned();
            } else if let Some(d) = l.strip_prefix("data: ") {
                return (name, json(d));
            }
        }
    };
    while next().0 != "frame" {}
    let (status, _) = post_write(addr, r#"{"slot": "sim/run", "value": 0}"#);
    assert_eq!(status, 200);
    let writes = loop {
        let (name, data) = next();
        assert_ne!(name, "frame", "no tick was committed");
        if name == "writes" {
            break data;
        }
    };
    assert_eq!(writes["tick"].as_u64(), Some(ticks));
    let run = bus.slot("sim/run").unwrap().index();
    assert_eq!(writes["v"][run].as_f64(), Some(0.0));
    stop.stop();
    server.join();
}

#[test]
fn a_player_shows_the_step_it_is_on_where_the_bus_has_a_place_for_it() {
    let scratch = Scratch::new("progress");
    let mut layout = methalox(4096);
    layout.slots.push(slot(pf_ops::STEP_SLOT, -1.0));
    let bus = Bus::create(&scratch.bus, &layout).unwrap();
    let seq = Sequence {
        name: "steps".into(),
        doc: String::new(),
        steps: vec![
            Step::Set {
                slot: "sig/FV-101.set".into(),
                value: 1.0,
            },
            Step::Wait { seconds: 0.5 },
            Step::Wait { seconds: 0.5 },
        ],
        finally: vec![Step::Wait { seconds: 0.2 }],
    };
    let stop = Stop::new();
    let ticks = thread::scope(|s| {
        let player = s.spawn(|| {
            let r = play(&scratch.bus, &seq, &PlayOptions::default(), &Stop::new()).unwrap();
            stop.stop();
            r
        });
        let (ticks, _) = plant(&bus, &["sequence"], 100_000, Duration::ZERO, &stop);
        assert!(player.join().unwrap().passed);
        ticks
    });
    // What each frame held: nothing under way before the player's first
    // turn, the waits in turn, then finally's wait, numbered after the steps.
    let at = bus.slot(pf_ops::STEP_SLOT).unwrap().index();
    let mut values = vec![0.0; bus.slot_count()];
    let mut seen: Vec<f64> = Vec::new();
    for t in 1..=ticks {
        bus.frame(t, &mut values).unwrap();
        if seen.last() != Some(&values[at]) {
            seen.push(values[at]);
        }
    }
    assert_eq!(seen[..4], [-1.0, 1.0, 2.0, 3.0], "{seen:?}");
}
