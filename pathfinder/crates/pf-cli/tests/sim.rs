//! `pf sim run` through the real binary: every participant a process of its
//! own on one bus. Each test needs Rumoca and passes, saying so loudly,
//! without it.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::Value;

fn rumoca() -> bool {
    match pf_sim::rumoca::find() {
        Ok(_) => true,
        Err(e) => {
            eprintln!("\n!!! SKIPPED: this test needs Rumoca. {e}\n");
            false
        }
    }
}

fn experiments() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/methalox/sim")
}

/// A run directory of its own, removed afterwards.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("pf-sim-run-{}-{n}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn join(&self, p: &str) -> PathBuf {
        self.0.join(p)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An experiment written for one test, on the methalox plant.
fn experiment(scratch: &Scratch, name: &str, body: &str) -> PathBuf {
    let plant = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples/methalox/plant.star")
        .canonicalize()
        .unwrap();
    let path = scratch.join(&format!("{name}.star"));
    std::fs::write(
        &path,
        format!("\"\"\"A test.\"\"\"\n{body}")
            .replace("$PLANT", &format!("{:?}", plant.display().to_string())),
    )
    .unwrap();
    path
}

fn pf() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pf"))
}

fn headless(experiment: &Path, out: &Path, extra: &[&str]) -> (bool, String) {
    let output = pf()
        .args(["sim", "run"])
        .arg(experiment)
        .arg("--headless")
        .arg("-o")
        .arg(out)
        .args(extra)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    eprintln!("{text}");
    (output.status.success(), text)
}

#[test]
fn lox_fill_passes_headless_and_two_runs_record_the_same_bytes() {
    if !rumoca() {
        return;
    }
    let scratch = Scratch::new("lox-fill");
    let lox = experiments().join("lox-fill.star");
    let (ok, text) = headless(&lox, &scratch.join("a"), &[]);
    assert!(ok, "lox-fill fails headless:\n{text}");
    assert!(
        text.contains("sequence lox-fill: passed (finished)"),
        "{text}"
    );
    assert!(text.contains("0 lost"), "{text}");
    let (ok, text) = headless(&lox, &scratch.join("b"), &[]);
    assert!(ok, "the second run fails:\n{text}");
    for file in ["frames.csv", "commands.csv", "result.json"] {
        let a = std::fs::read(scratch.join("a").join(file)).unwrap();
        let b = std::fs::read(scratch.join("b").join(file)).unwrap();
        assert!(a == b, "two runs wrote different {file}");
    }
    let frames = std::fs::read_to_string(scratch.join("a/frames.csv")).unwrap();
    assert!(frames.lines().count() > 5000, "a whole run is recorded");
    // Every file a run directory holds.
    for file in [
        "Plant.mo",
        "PF.mo",
        "bus.json",
        "plant.json",
        "io.json",
        "signals.json",
        "signals-down.json",
        "signals-up.json",
        "view.json",
        "report.json",
        "index.html",
        "design.json",
        "sequence.json",
        "experiment.json",
        "run.json",
        "result.json",
        "frames.csv",
        "commands.csv",
        "plant-stats.json",
        "record-stats.json",
        "logs/plant.log",
        "logs/sequence.log",
        "logs/recorder.log",
    ] {
        assert!(
            scratch.join("a").join(file).exists(),
            "the run has no {file}"
        );
    }
    let run: Value =
        serde_json::from_str(&std::fs::read_to_string(scratch.join("a/run.json")).unwrap())
            .unwrap();
    assert!(
        !Path::new(run["bus"].as_str().unwrap()).exists(),
        "the bus is removed"
    );
}

#[test]
fn wired_passes_headless_and_fails_with_the_electrical_domain_off() {
    if !rumoca() {
        return;
    }
    let scratch = Scratch::new("wired");
    let wired = experiments().join("wired.star");
    let (ok, text) = headless(&wired, &scratch.join("resistive"), &[]);
    assert!(ok, "wired fails headless:\n{text}");
    let (ok, text) = headless(&wired, &scratch.join("off"), &["--electrical", "off"]);
    assert!(
        !ok,
        "with the electrical domain off TT-101 reads its element"
    );
    assert!(
        text.contains("failure: step 9: expectation \"TT-101 reads high by its leads\"")
            && text.contains("[wired.star:24]"),
        "{text}"
    );
}

#[test]
fn a_failing_expectation_exits_non_zero_and_names_its_step_and_line() {
    if !rumoca() {
        return;
    }
    let scratch = Scratch::new("failing");
    let path = experiment(
        &scratch,
        "failing",
        r#"
def steps():
    wait(s(1))
    expect(above(truth("TK-101").level, 0.5), "the tank is full")
    mark("never reached")

def safe():
    set("VV-102", True)

experiment(plant = $PLANT, sequence = steps, always = safe)
"#,
    );
    let (ok, text) = headless(&path, &scratch.join("run"), &[]);
    assert!(!ok, "a failed expectation fails the run");
    assert!(
        text.contains("failure: step 1: expectation \"the tank is full\" failed")
            && text.contains("[failing.star:5]"),
        "{text}"
    );
    assert!(
        text.contains("never reached"),
        "the rest are listed as not run"
    );
    assert!(text.contains("sig/VV-102.set = 1"), "the always steps ran");
}

#[test]
fn an_experiment_that_does_not_fit_its_plant_is_refused_at_its_line() {
    let scratch = Scratch::new("refused");
    let path = experiment(
        &scratch,
        "refused",
        r#"
def steps():
    set("PT-101", True)

experiment(plant = $PLANT, sequence = steps)
"#,
    );
    let output = pf()
        .args(["sim", "run"])
        .arg(&path)
        .arg("--headless")
        .arg("-o")
        .arg(scratch.join("run"))
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        err.contains("refused.star:4: PT-101 is a reading: it has no set to command"),
        "{err}"
    );
}

fn alive(pid: u32) -> bool {
    match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Err(_) => false,
        Ok(s) => !matches!(
            s.rsplit_once(')')
                .and_then(|(_, r)| r.split_whitespace().next()),
            Some("Z" | "X")
        ),
    }
}

/// Every process whose parent is `pid`.
fn children(pid: u32) -> Vec<u32> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/proc").unwrap().flatten() {
        let Ok(p) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        if let Ok(s) = std::fs::read_to_string(format!("/proc/{p}/stat")) {
            let ppid = s
                .rsplit_once(')')
                .and_then(|(_, r)| r.split_whitespace().nth(1))
                .and_then(|w| w.parse::<u32>().ok());
            if ppid == Some(pid) {
                found.push(p);
            }
        }
    }
    found
}

fn wait_until(what: &str, timeout: Duration, mut ok: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ok() {
        assert!(start.elapsed() < timeout, "timed out waiting until {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn start(experiment: &Path, out: &Path, extra: &[&str]) -> Child {
    pf().args(["sim", "run"])
        .arg(experiment)
        .arg("-o")
        .arg(out)
        .args(extra)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap()
}

fn run_file(out: &Path) -> Value {
    let path = out.join("run.json");
    wait_until("run.json is written", Duration::from_secs(120), || {
        path.exists()
    });
    std::thread::sleep(Duration::from_millis(100));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

#[test]
fn killing_the_supervisor_leaves_no_process_and_no_bus_behind() {
    if !rumoca() {
        return;
    }
    let scratch = Scratch::new("killed");
    let out = scratch.join("run");
    let mut supervisor = start(&experiments().join("lox-fill.star"), &out, &["--no-serve"]);
    let run = run_file(&out);
    let bus = PathBuf::from(run["bus"].as_str().unwrap());
    let mut pids: Vec<u32> = run["pids"]
        .as_object()
        .unwrap()
        .values()
        .map(|v| v.as_u64().unwrap() as u32)
        .collect();
    let plant = run["pids"]["plant"].as_u64().unwrap() as u32;
    let solver = children(plant);
    assert!(!solver.is_empty(), "the plant runs Rumoca");
    pids.extend(solver);
    assert!(bus.exists());
    supervisor.kill().unwrap();
    supervisor.wait().unwrap();
    wait_until("every child has ended", Duration::from_secs(20), || {
        pids.iter().all(|p| !alive(*p))
    });
    wait_until("the bus is removed", Duration::from_secs(5), || {
        !bus.exists()
    });
}

/// One HTTP exchange with the gateway.
fn http(addr: &str, request: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(request.as_bytes()).unwrap();
    let mut text = String::new();
    s.read_to_string(&mut text).unwrap();
    let status = text
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let body = text
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_owned())
        .unwrap_or_default();
    (status, body)
}

#[test]
fn an_attended_run_takes_an_operator_command_to_the_model_and_ends_on_sigint() {
    if !rumoca() {
        return;
    }
    let scratch = Scratch::new("attended");
    let path = experiment(&scratch, "attended", "experiment(plant = $PLANT, pace = 2)");
    let out = scratch.join("run");
    let mut supervisor = start(&path, &out, &["--serve", "127.0.0.1:0"]);
    let mut stdout = BufReader::new(supervisor.stdout.take().unwrap());
    let mut url = None;
    let mut line = String::new();
    while stdout.read_line(&mut line).unwrap() > 0 {
        if let Some(u) = line.trim().strip_prefix("operator screen: ") {
            url = Some(u.to_owned());
            break;
        }
        line.clear();
    }
    let url = url.expect("the supervisor prints the gateway's address");
    let addr = url
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned();
    // Drain the rest of what the supervisor says.
    let drained = std::thread::spawn(move || {
        let mut rest = String::new();
        let _ = stdout.read_to_string(&mut rest);
        rest
    });

    let (status, body) = http(&addr, "GET /live/layout HTTP/1.1\r\nHost: x\r\n\r\n");
    assert_eq!(status, 200);
    let layout: Value = serde_json::from_str(&body).unwrap();
    let index = |name: &str| {
        layout["slots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["name"] == name)
            .unwrap_or_else(|| panic!("no slot {name}"))["index"]
            .as_u64()
            .unwrap() as usize
    };
    let drive = index("model/plant/STATION/SKID-1/FV-301.drive");

    let mut stream = TcpStream::connect(&addr).unwrap();
    stream
        .write_all(b"GET /live/stream?hz=50 HTTP/1.1\r\nHost: x\r\n\r\n")
        .unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut events = BufReader::new(stream);

    let body = r#"{"slot": "sig/FV-301.set", "value": true}"#;
    let (status, answer) = http(
        &addr,
        &format!(
            "POST /live/write HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    );
    assert_eq!(status, 200, "{answer}");
    let written: u64 = serde_json::from_str::<Value>(&answer).unwrap()["tick"]
        .as_u64()
        .unwrap();

    let start = Instant::now();
    let mut arrived = None;
    let mut line = String::new();
    while start.elapsed() < Duration::from_secs(20) {
        line.clear();
        if events.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let Some(data) = line.strip_prefix("data: ") else {
            continue;
        };
        let Ok(frame) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        if let (Some(tick), Some(v)) = (frame["tick"].as_u64(), frame["v"].as_array()) {
            if v[drive].as_f64() == Some(1.0) {
                arrived = Some(tick);
                break;
            }
        }
    }
    let arrived = arrived.expect("the command reaches the model's FV-301 drive on the stream");
    assert!(
        arrived > written && arrived <= written + 10,
        "written at tick {written}, in the model's frame at {arrived}"
    );

    let run = run_file(&out);
    let bus = PathBuf::from(run["bus"].as_str().unwrap());
    let pids: Vec<u32> = run["pids"]
        .as_object()
        .unwrap()
        .values()
        .map(|v| v.as_u64().unwrap() as u32)
        .collect();
    assert!(pf_ops::supervise::signal(
        supervisor.id(),
        pf_ops::supervise::SIGINT
    ));
    let status = supervisor.wait().unwrap();
    let said = drained.join().unwrap();
    assert!(status.success(), "the run ends cleanly on SIGINT:\n{said}");
    assert!(said.contains("summary"), "{said}");
    assert!(!bus.exists(), "the bus is removed");
    assert!(pids.iter().all(|p| !alive(*p)), "every child is reaped");
    let commands = std::fs::read_to_string(out.join("commands.csv")).unwrap();
    assert!(
        commands
            .lines()
            .any(|l| l.contains("sig/FV-301.set,1,operator")),
        "the recorder names the operator's command:\n{commands}"
    );
}

/// The methalox plant has digital outputs and 4-20 mA inputs only, so the
/// one loop it can close is a pressure held by pulsing an on/off valve:
/// TK-101's boil-off against its vent VV-102. The loop table goes through
/// the real binary: written by the run, read back by `pf bus control`.
const VENT_LOOP: &str = r#""""LOX tank pressure held by pulsing its vent."""

loop(
    "lox_vent",
    measure = "PT-101",
    drive = "VV-102",
    # The vent opens as the pressure rises above its setpoint.
    kp = -percent(10) / bar(0.1),
    ti = s(5),
    pulse = s(1),
    # A setpoint step would open the vent for a whole cycle.
    rate = bar(0.05) / s(1),
    safe = True,
    setpoint = bar(1),
    doc = "LOX tank pressure, by pulsing VV-102",
)
"#;

#[test]
fn a_loop_holds_the_lox_tank_by_pulsing_its_vent_and_two_runs_record_the_same_bytes() {
    if !rumoca() {
        return;
    }
    let scratch = Scratch::new("vent-loop");
    std::fs::write(scratch.join("control.star"), VENT_LOOP).unwrap();
    let path = experiment(
        &scratch,
        "hold",
        r#"
def steps():
    wait(s(2))
    expect(equal(loop("lox_vent").state, "off"), "the loop starts off")
    set("VV-102", True)
    set("FV-301", True)
    set("FV-101", True)
    until(above(truth("TK-101").level, 0.6), timeout = s(90))
    set("FV-101", False)
    set("FV-301", False)
    set("VV-102", False)
    wait(s(1))
    # Enabled with the vent shut, the loop starts from it shut.
    set(loop("lox_vent").enable, True)
    until(above("PT-101", bar(0.9)), timeout = s(120))
    hold(within("PT-101", bar(0.85), bar(1.15)), s(30), "the loop holds the tank at 1 bar")
    vent = loop("lox_vent")
    expect(equal(vent.state, "on") | equal(vent.state, "limited"), "and runs")
    set(loop("lox_vent").setpoint, bar(0.5))
    until(below("PT-101", bar(0.6)), timeout = s(20))
    hold(within("PT-101", bar(0.35), bar(0.65)), s(20), "and at a new setpoint")
    set(loop("lox_vent").enable, False)
    wait(s(0.1))
    expect(equal("VV-102", True), "disabled, the vent is open")

def safe():
    set(loop("lox_vent").enable, False)
    set("FV-101", False)
    set("FV-301", False)
    set("VV-102", True)

experiment(plant = $PLANT, control = "control.star", start = {truth("TK-101").m_liq: kg(2)}, record = SIGNALS, sequence = steps, always = safe)
"#,
    );
    let (ok, text) = headless(&path, &scratch.join("a"), &[]);
    assert!(ok, "the loop does not hold:\n{text}");
    assert!(text.contains("control       pid"), "{text}");
    let (ok, text) = headless(&path, &scratch.join("b"), &[]);
    assert!(ok, "the second run fails:\n{text}");
    for file in ["frames.csv", "commands.csv", "result.json", "control.json"] {
        let a = std::fs::read(scratch.join("a").join(file)).unwrap();
        let b = std::fs::read(scratch.join("b").join(file)).unwrap();
        assert!(a == b, "two runs wrote different {file}");
    }
    let log = std::fs::read_to_string(scratch.join("a/logs/control.log")).unwrap();
    assert!(
        log.contains("1 loops") && log.contains("0 skipped") && log.contains("0 contested"),
        "{log}"
    );
    let commands = std::fs::read_to_string(scratch.join("a/commands.csv")).unwrap();
    assert!(
        commands
            .lines()
            .any(|l| l.ends_with("ctl/lox_vent.setpoint,0.5,sequence")),
        "the recorder logs a loop's setpoint as a command:\n{commands}"
    );
    let frames = std::fs::read_to_string(scratch.join("a/frames.csv")).unwrap();
    let header = frames.lines().next().unwrap();
    for field in pf_ops::control::FIELDS {
        assert!(
            header.contains(&format!("ctl/lox_vent.{field}")),
            "{header}"
        );
    }
}
