//! The control participant on a bus, against a toy plant thread: a
//! cylinder whose position follows its valve command through a first-order
//! lag, read by a 4–20 mA position transducer. A sequence player commands
//! the loop through its slots as an experiment would.

use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use pf_bus::{Bus, Kind, Layout, Role, Slot};
use pf_ops::control::{Band, Pid, STATES};
use pf_ops::{
    play, run_control, serve, wait_for, Condition, Control, End, Loop, OnFail, PlayOptions,
    Sequence, SequenceResult, ServeOptions, Step, Stop,
};

const LONG: Duration = Duration::from_secs(20);
const DT: f64 = 0.01;
/// The position transducer's span, mm for 4 to 20 mA.
const SPAN: f64 = 500.0;

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        Scratch(PathBuf::from(format!(
            "/dev/shm/pf-ops-control-{}-{tag}",
            std::process::id()
        )))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn boom(enabled: bool) -> Loop {
    Loop {
        name: "boom".into(),
        doc: "boom position from ZT-1 to YV-1".into(),
        measure: "sig/ZT-1.actual".into(),
        unit: "mm".into(),
        drive: "sig/YV-1.set".into(),
        output_unit: "V".into(),
        valid: Some(Band {
            slot: "ch/K1.in1.actual".into(),
            low: 0.0036,
            high: 0.021,
        }),
        pid: Pid {
            kp: 0.05,
            ti: Some(1.0),
            td: 0.05,
            tf: 0.01,
        },
        low: -10.0,
        high: 10.0,
        rate: Some(200.0),
        deadband: 0.2,
        safe: 0.0,
        pulse: None,
        setpoint: 300.0,
        enabled,
    }
}

fn real(name: &str, unit: &str, initial: f64) -> Slot {
    Slot {
        name: name.into(),
        kind: Kind::Real,
        unit: unit.into(),
        initial,
        doc: String::new(),
    }
}

fn layout(l: &Loop) -> Layout {
    let mut slots = vec![
        real("sim/time", "s", 0.0),
        real("sig/ZT-1.actual", "mm", 0.0),
        real("ch/K1.in1.actual", "A", 0.004),
        real("sig/YV-1.set", "V", 0.0),
    ];
    slots.extend(l.slots());
    Layout { slots, ring: 4096 }
}

/// The plant as the clock: position `x` in mm follows `50 mm/V * u`, less
/// the valve's 0.2 V deadband, with a lag of 0.3 s. `wire(t)` gives the raw
/// current to read instead of the transducer's at bus time `t`, a broken
/// wire. Runs until `stop` or `ticks`.
fn plant(bus: &Bus, needs: &[&str], ticks: u64, wire: impl Fn(f64) -> Option<f64>, stop: &Stop) {
    let clock = bus.join("plant", Role::Clock).unwrap();
    let id = |n: &str| bus.slot(n).unwrap();
    let (time, zt, raw, yv) = (
        id("sim/time"),
        id("sig/ZT-1.actual"),
        id("ch/K1.in1.actual"),
        id("sig/YV-1.set"),
    );
    let mut x = 50.0;
    let publish = |k: u64, x: f64| {
        let t = k as f64 * DT;
        let ma = wire(t).unwrap_or(0.004 + 0.016 * x / SPAN);
        clock.write(raw, ma);
        // The signal is the channel scaled, as signals-up has it.
        clock.write(zt, (ma - 0.004) / 0.016 * SPAN);
        clock.write(time, t);
        assert_eq!(clock.commit(t).unwrap(), k);
    };
    publish(1, x);
    wait_for(bus, needs, LONG).unwrap();
    let mut k = 1;
    while k < ticks && !stop.is_stopped() {
        clock.wait_settled(LONG).unwrap();
        let u = bus.read(yv).value;
        let flow = if u.abs() <= 0.2 {
            0.0
        } else {
            u - 0.2 * u.signum()
        };
        x += DT / 0.3 * (x_target(flow) - x);
        k += 1;
        publish(k, x);
    }
}

/// Where a held valve opening takes the cylinder: 50 mm per volt from its
/// rest at 50 mm, within its stroke.
fn x_target(flow: f64) -> f64 {
    (50.0 + 50.0 * flow).clamp(0.0, SPAN)
}

fn set(slot: &str, value: f64) -> Step {
    Step::Set {
        slot: slot.into(),
        value,
    }
}

fn wait(seconds: f64) -> Step {
    Step::Wait { seconds }
}

fn expect(name: &str, condition: Condition) -> Step {
    Step::Expect {
        name: name.into(),
        condition,
        on_fail: OnFail::Continue,
    }
}

fn equal(slot: &str, value: f64, tolerance: f64) -> Condition {
    Condition::Equal {
        slot: slot.into(),
        value,
        tolerance,
    }
}

fn state(s: &str) -> f64 {
    STATES.iter().position(|x| *x == s).unwrap() as f64
}

/// Runs the loop and `steps` against the plant until the sequence ends;
/// returns its result, the control's end and every frame.
fn run(
    tag: &str,
    enabled: bool,
    steps: Vec<Step>,
    wire: impl Fn(f64) -> Option<f64> + Send + Sync,
) -> (SequenceResult, End, Vec<Vec<f64>>) {
    let scratch = Scratch::new(tag);
    let l = boom(enabled);
    let bus = Bus::create(&scratch.0, &layout(&l)).unwrap();
    let table = Control { loops: vec![l] };
    let seq = Sequence {
        name: tag.into(),
        doc: String::new(),
        steps,
        finally: vec![],
    };
    let stop_plant = Stop::new();
    // As a run starts them: once the plant has committed its initial
    // frame, so every participant's first turn is the first step.
    let first_frame = || {
        while bus.tick() < 1 {
            thread::sleep(Duration::from_millis(1));
        }
    };
    let (result, ended) = thread::scope(|s| {
        let control = s.spawn(|| {
            first_frame();
            run_control(&scratch.0, "control", 3, &table, &Stop::new())
        });
        let player = s.spawn(|| {
            first_frame();
            let r = play(&scratch.0, &seq, &PlayOptions::default(), &Stop::new()).unwrap();
            stop_plant.stop();
            r
        });
        plant(&bus, &["control", "sequence"], 3000, wire, &stop_plant);
        let result = player.join().unwrap();
        // The clock leaves when `plant` returns its participant.
        let stats = control.join().unwrap().unwrap();
        assert_eq!(stats.skipped, 0, "the control loop had every turn");
        assert_eq!(
            result.start.unwrap().tick,
            2,
            "the player's first turn is the first step"
        );
        (result, stats.ended)
    });
    let mut v = vec![0.0; bus.slot_count()];
    let latest = bus.tick();
    let frames = (1..=latest)
        .map(|t| {
            bus.frame(t, &mut v).unwrap();
            v.clone()
        })
        .collect();
    (result, ended, frames)
}

fn closed_loop() -> Vec<Step> {
    vec![
        wait(0.5),
        set("ctl/boom.enable", 1.0),
        Step::Until {
            condition: Condition::Within {
                slot: "sig/ZT-1.actual".into(),
                low: 299.0,
                high: 301.0,
            },
            timeout: 10.0,
            on_timeout: pf_ops::OnTimeout::Fail,
        },
        Step::Hold {
            name: "the boom holds 300 mm".into(),
            condition: Condition::Within {
                slot: "sig/ZT-1.actual".into(),
                low: 299.0,
                high: 301.0,
            },
            seconds: 3.0,
            on_fail: OnFail::Stop,
        },
        expect("it runs", equal("ctl/boom.state", state("on"), 0.0)),
        set("ctl/boom.setpoint", 150.0),
        wait(0.1),
        expect(
            "the working setpoint ramps at 200 mm/s",
            Condition::Within {
                slot: "ctl/boom.working".into(),
                low: 300.0 - 200.0 * 0.1 - 2.5,
                high: 300.0 - 200.0 * 0.1 + 2.5,
            },
        ),
        Step::Until {
            condition: Condition::Within {
                slot: "sig/ZT-1.actual".into(),
                low: 149.0,
                high: 151.0,
            },
            timeout: 10.0,
            on_timeout: pf_ops::OnTimeout::Fail,
        },
    ]
}

#[test]
fn the_loop_closes_on_the_plant_and_two_runs_make_the_same_frames() {
    let (a, ended, fa) = run("converge-a", false, closed_loop(), |_| None);
    assert!(a.passed, "{a:#?}");
    assert_eq!(ended, End::ClockLeft);
    let (b, _, fb) = run("converge-b", false, closed_loop(), |_| None);
    assert!(b.passed);
    // The plant here stops at some tick after the sequence ended (a run
    // holds it with `sim/run`); up to the sequence's end the runs agree.
    let end = a.end.unwrap().tick;
    assert_eq!(end, b.end.unwrap().tick);
    let (fa, fb) = (&fa[..end as usize], &fb[..end as usize]);
    // By bits: a slot not yet written is NaN, which equals nothing.
    let bits = |f: &[Vec<f64>]| -> Vec<Vec<u64>> {
        f.iter()
            .map(|v| v.iter().map(|x| x.to_bits()).collect())
            .collect()
    };
    assert!(bits(fa) == bits(fb), "two runs made different frames");
}

#[test]
fn enabling_is_bumpless_and_disabling_writes_the_safe_output() {
    let steps = vec![
        // In manual, the operator holds the valve a little open.
        set("sig/YV-1.set", 1.2),
        wait(1.0),
        expect(
            "manual: it follows the drive",
            equal("ctl/boom.output", 1.2, 0.0),
        ),
        expect("and is off", equal("ctl/boom.state", state("off"), 0.0)),
        set("ctl/boom.setpoint", 0.0),
        set("ctl/boom.enable", 1.0),
        // The step after enabling: the output starts where the drive was.
        wait(0.01),
        expect("no bump", equal("sig/YV-1.set", 1.2, 1e-9)),
        wait(3.0),
        set("ctl/boom.enable", 0.0),
        wait(0.02),
        expect("the safe output", equal("sig/YV-1.set", 0.0, 0.0)),
        expect("off again", equal("ctl/boom.state", state("off"), 0.0)),
        // Manual again: the operator's command stays.
        set("sig/YV-1.set", -0.5),
        wait(0.5),
        expect(
            "the drive is the operator's",
            equal("sig/YV-1.set", -0.5, 0.0),
        ),
    ];
    let (r, _, _) = run("bumpless", false, steps, |_| None);
    assert!(r.passed, "{r:#?}");
}

#[test]
fn a_broken_wire_trips_the_loop_to_safe_until_it_is_enabled_again() {
    let steps = vec![
        wait(0.5),
        set("ctl/boom.enable", 1.0),
        wait(3.0),
        expect("running", equal("ctl/boom.state", state("on"), 0.0)),
        // The wire breaks from 4 s to 5 s.
        wait(1.0),
        expect(
            "tripped low",
            equal("ctl/boom.state", state("measure_low"), 0.0),
        ),
        expect("at the safe output", equal("sig/YV-1.set", 0.0, 0.0)),
        wait(1.5),
        expect(
            "it stays tripped once the wire is mended",
            equal("ctl/boom.state", state("measure_low"), 0.0),
        ),
        set("ctl/boom.enable", 1.0),
        wait(0.1),
        expect(
            "enabled again, it runs",
            equal("ctl/boom.state", state("on"), 0.0),
        ),
        Step::Until {
            condition: Condition::Within {
                slot: "sig/ZT-1.actual".into(),
                low: 299.0,
                high: 301.0,
            },
            timeout: 10.0,
            on_timeout: pf_ops::OnTimeout::Fail,
        },
    ];
    let wire = |t: f64| (t > 3.9 && t < 5.0).then_some(0.0);
    let (r, _, _) = run("broken", false, steps, wire);
    assert!(r.passed, "{r:#?}");
}

#[test]
fn a_table_that_does_not_fit_the_bus_is_refused_before_it_joins() {
    let scratch = Scratch::new("refused");
    let mut l = boom(false);
    let _bus = Bus::create(&scratch.0, &layout(&l)).unwrap();
    l.measure = "sig/ZT-9.actual".into();
    let e = run_control(
        &scratch.0,
        "control",
        3,
        &Control { loops: vec![l] },
        &Stop::new(),
    )
    .unwrap_err();
    assert_eq!(
        e.to_string(),
        "loop boom: the bus has no slot \"sig/ZT-9.actual\" (the measurement)"
    );
}

/// One HTTP exchange: the status and the body as JSON.
fn http(addr: std::net::SocketAddr, request: &str) -> (u16, serde_json::Value) {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    s.write_all(request.as_bytes()).unwrap();
    let mut text = String::new();
    s.read_to_string(&mut text).unwrap();
    let status = text.split_whitespace().nth(1).unwrap().parse().unwrap();
    let body = text.split_once("\r\n\r\n").unwrap().1;
    (status, serde_json::from_str(body).unwrap())
}

fn post(
    addr: std::net::SocketAddr,
    path: &str,
    body: &str,
    extra: &str,
) -> (u16, serde_json::Value) {
    http(
        addr,
        &format!(
            "POST {path} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    )
}

#[test]
fn the_gateway_lists_the_loops_and_commands_their_setpoint_and_enable() {
    let scratch = Scratch::new("gateway");
    let bus = Bus::create(&scratch.0, &layout(&boom(false))).unwrap();
    let stop = Stop::new();
    let options = ServeOptions {
        address: "127.0.0.1:0".into(),
        ..ServeOptions::default()
    };
    let server = serve(&scratch.0, &options, &stop).unwrap();
    let addr = server.addr();

    let (status, list) = http(addr, "GET /live/loops HTTP/1.1\r\nHost: x\r\n\r\n");
    assert_eq!(status, 200);
    let loops = list["loops"].as_array().unwrap();
    assert_eq!(loops.len(), 1);
    let boom = &loops[0];
    assert_eq!(boom["name"], "boom");
    assert_eq!(boom["state"], "off");
    assert_eq!(boom["fields"]["setpoint"]["value"], 300.0);
    assert_eq!(boom["fields"]["setpoint"]["unit"], "mm");
    assert_eq!(boom["fields"]["output"]["unit"], "V");
    assert_eq!(
        boom["fields"]["output"]["value"],
        serde_json::Value::Null,
        "nothing yet"
    );
    for field in pf_ops::control::FIELDS {
        let f = &boom["fields"][field];
        assert_eq!(f["slot"], format!("ctl/boom.{field}"));
        let index = f["index"].as_u64().unwrap() as usize;
        assert_eq!(bus.layout().slots[index].name, format!("ctl/boom.{field}"));
    }

    let (status, answer) = post(
        addr,
        "/live/loops/boom",
        r#"{"setpoint": 120.5, "enable": true}"#,
        "",
    );
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["wrote"]["ctl/boom.setpoint"], 120.5);
    assert_eq!(answer["wrote"]["ctl/boom.enable"], 1.0);
    let read = |n: &str| bus.read(bus.slot(n).unwrap());
    assert_eq!(read("ctl/boom.setpoint").value, 120.5);
    assert_eq!(read("ctl/boom.enable").value, 1.0);
    let operator = bus
        .participants()
        .into_iter()
        .find(|p| p.name == "operator")
        .unwrap();
    assert_eq!(
        read("ctl/boom.enable").source,
        operator.id,
        "written as the operator"
    );

    let (status, answer) = post(addr, "/live/loops/boom", r#"{"enable": false}"#, "");
    assert_eq!(status, 200, "{answer}");
    assert_eq!(read("ctl/boom.enable").value, 0.0);
    // The generic write takes a loop's commands too.
    let (status, _) = post(
        addr,
        "/live/write",
        r#"{"slot": "ctl/boom.setpoint", "value": 10}"#,
        "",
    );
    assert_eq!(status, 200);
    assert_eq!(read("ctl/boom.setpoint").value, 10.0);

    let refused = [
        (
            "/live/loops/stick",
            r#"{"setpoint": 1}"#,
            "",
            404,
            "no loop \"stick\"; it has boom",
        ),
        (
            "/live/loops/boom",
            r#"{}"#,
            "",
            400,
            "its setpoint, its enable or both",
        ),
        (
            "/live/loops/boom",
            r#"{"setpoint": "high"}"#,
            "",
            400,
            "is a finite number",
        ),
        (
            "/live/loops/boom",
            r#"{"enable": 1}"#,
            "",
            400,
            "is true or false",
        ),
        (
            "/live/loops/boom",
            r#"{"setpoint": 1}"#,
            "Origin: http://evil.example\r\n",
            403,
            "is refused",
        ),
        (
            "/live/write",
            r#"{"slot": "ctl/boom.output", "value": 1}"#,
            "",
            403,
            "not writable",
        ),
    ];
    for (path, body, extra, want, says) in refused {
        let (status, answer) = post(addr, path, body, extra);
        assert_eq!(status, want, "{path} {body}: {answer}");
        assert!(answer["error"].as_str().unwrap().contains(says), "{answer}");
    }
    assert_eq!(
        read("ctl/boom.setpoint").value,
        10.0,
        "no refused command was written"
    );
    stop.stop();
    server.join();
}
