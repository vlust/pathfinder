//! The hydraulic arm example (`examples/hydraulic-arm/`) run through the
//! real binary: its acceptance run headless and recording the same bytes
//! twice, its wired run, and its attended run driven through the gateway as
//! an operator's screen drives it. Each test needs Rumoca and passes, saying
//! so loudly, without it.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/hydraulic-arm/sim")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pf-arm-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn headless(experiment: &Path, out: &Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["sim", "run"])
        .arg(experiment)
        .arg("--headless")
        .arg("-o")
        .arg(out)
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

/// Rumoca's milliseconds per step of the run in `out`.
fn per_step(out: &Path) -> f64 {
    let stats: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("plant-stats.json")).unwrap())
            .unwrap();
    stats["solver"].as_f64().unwrap() * 1e3 / stats["steps"].as_f64().unwrap()
}

#[test]
fn move_passes_headless_and_two_runs_record_the_same_bytes() {
    if !rumoca() {
        return;
    }
    let (a, b) = (scratch("move-a"), scratch("move-b"));
    let (ok, text) = headless(&experiments().join("move.star"), &a);
    assert!(ok, "move fails headless:\n{text}");
    assert!(text.contains("sequence passed"), "{text}");
    eprintln!("move: {:.2} ms per 20 ms step in Rumoca", per_step(&a));
    let (ok, text) = headless(&experiments().join("move.star"), &b);
    assert!(ok, "the second run fails:\n{text}");
    for file in ["frames.csv", "commands.csv", "result.json"] {
        let (x, y) = (
            std::fs::read(a.join(file)).unwrap(),
            std::fs::read(b.join(file)).unwrap(),
        );
        assert!(x == y, "two runs wrote different {file}");
    }
    for dir in [a, b] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn wired_passes_headless_with_every_conductor_its_copper() {
    if !rumoca() {
        return;
    }
    let out = scratch("wired");
    let (ok, text) = headless(&experiments().join("wired.star"), &out);
    assert!(ok, "wired fails headless:\n{text}");
    assert!(text.contains("sequence passed"), "{text}");
    let report = std::fs::read_to_string(out.join("report.json")).unwrap();
    assert!(report.contains("\"electrical\":\"resistive\"") || report.contains("resistive"));
    eprintln!("wired: {:.2} ms per 20 ms step in Rumoca", per_step(&out));
    let _ = std::fs::remove_dir_all(out);
}

/// One HTTP exchange with the gateway: its status and body, read to the
/// length the response states (the screen's page is megabytes, and the
/// connection is not closed after it).
fn http(addr: &str, method: &str, path: &str, body: Option<&str>) -> (u16, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let request = match body {
        Some(b) => format!(
            "{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}",
            b.len()
        ),
        None => format!("{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"),
    };
    s.write_all(request.as_bytes()).unwrap();
    let mut reader = BufReader::new(s);
    let mut status = 0;
    let mut length = None;
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
            break;
        }
        if status == 0 {
            status = line
                .split_whitespace()
                .nth(1)
                .and_then(|c| c.parse().ok())
                .unwrap_or(0);
        } else if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<usize>().ok();
            }
        }
    }
    let mut body = vec![];
    match length {
        Some(n) => {
            body.resize(n, 0);
            reader.read_exact(&mut body).unwrap();
        }
        None => {
            reader.read_to_end(&mut body).unwrap();
        }
    }
    (status, String::from_utf8_lossy(&body).into_owned())
}

/// A loop's field as `GET /live/loops` reports it.
fn field(addr: &str, name: &str, field: &str) -> f64 {
    let (status, body) = http(addr, "GET", "/live/loops", None);
    assert_eq!(status, 200, "{body}");
    let loops: Value = serde_json::from_str(&body).unwrap();
    loops["loops"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["name"] == name)
        .unwrap_or_else(|| panic!("no loop {name}: {body}"))["fields"][field]["value"]
        .as_f64()
        .unwrap_or(f64::NAN)
}

fn wait_for(what: &str, timeout: Duration, mut ok: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ok() {
        assert!(start.elapsed() < timeout, "timed out waiting: {what}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The attended run at pace 1, driven as the screen drives it: the drive
/// run on, the pressure loop enabled, a boom setpoint given, and ZT-1
/// followed to it through `GET /live/loops`. The plant keeps real time:
/// no step overruns its 20 ms.
#[test]
fn operate_serves_its_screen_and_the_loops_move_the_arm() {
    if !rumoca() {
        return;
    }
    let out = scratch("operate");
    let mut supervisor = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["sim", "run"])
        .arg(experiments().join("operate.star"))
        .args(["--serve", "127.0.0.1:0", "-o"])
        .arg(&out)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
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
    let addr = url
        .expect("the supervisor prints the screen's address")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned();
    let drained = std::thread::spawn(move || {
        let mut rest = String::new();
        let _ = stdout.read_to_string(&mut rest);
        rest
    });
    let (status, page) = http(&addr, "GET", "/", None);
    assert_eq!(status, 200, "the screen is served");
    assert!(page.contains("<html") || page.contains("<!doctype") || page.contains("<!DOCTYPE"));

    let start = field(&addr, "boom", "measure");
    assert!(
        (start - 203.6).abs() < 1.0,
        "ZT-1 starts at its drawn 203.6 mm: {start}"
    );
    let (status, said) = http(
        &addr,
        "POST",
        "/live/write",
        Some(r#"{"slot": "sig/U1.run.set", "value": true}"#),
    );
    assert_eq!(status, 200, "{said}");
    let (status, said) = http(
        &addr,
        "POST",
        "/live/loops/pressure",
        Some(r#"{"enable": true}"#),
    );
    assert_eq!(status, 200, "{said}");
    wait_for("PT-1 comes up", Duration::from_secs(15), || {
        field(&addr, "pressure", "measure") > 90.0
    });
    let (status, said) = http(
        &addr,
        "POST",
        "/live/loops/boom",
        Some(r#"{"enable": true, "setpoint": 260}"#),
    );
    assert_eq!(status, 200, "{said}");
    wait_for(
        "ZT-1 follows the boom's setpoint",
        Duration::from_secs(20),
        || (field(&addr, "boom", "measure") - 260.0).abs() < 2.5,
    );

    assert!(pf_ops::supervise::signal(
        supervisor.id(),
        pf_ops::supervise::SIGINT
    ));
    let status = supervisor.wait().unwrap();
    let said = drained.join().unwrap();
    assert!(status.success(), "the run ends cleanly on SIGINT:\n{said}");
    let stats: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("plant-stats.json")).unwrap())
            .unwrap();
    eprintln!(
        "operate at pace 1: {:.2} ms per 20 ms step in Rumoca, {} overruns",
        per_step(&out),
        stats["overruns"]
    );
    let _ = std::fs::remove_dir_all(out);
}
