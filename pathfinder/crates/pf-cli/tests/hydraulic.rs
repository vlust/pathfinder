//! The compile's hydraulic arm (`pf-sim/tests/hydraulic/`) run through the
//! real binary, headless, at every depth: every expectation of its
//! experiment holds, and two runs record the same bytes. Each test needs
//! Rumoca and passes, saying so loudly, without it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../pf-sim/tests/hydraulic/sim")
}

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("pf-hydraulic-{}-{name}", std::process::id()))
}

fn headless(experiment: &Path, out: &Path, extra: &[&str]) -> (bool, String, f64) {
    let started = Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["sim", "run"])
        .arg(experiment)
        .arg("--headless")
        .arg("-o")
        .arg(out)
        .args(extra)
        .output()
        .unwrap();
    let seconds = started.elapsed().as_secs_f64();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    eprintln!("{text}");
    (output.status.success(), text, seconds)
}

#[test]
fn the_arm_operates_headless_at_every_depth_and_two_runs_record_the_same_bytes() {
    if !rumoca() {
        return;
    }
    let operate = experiments().join("operate.star");
    for depth in ["off", "ideal", "resistive"] {
        let out = scratch(depth);
        let (ok, text, seconds) = headless(&operate, &out, &["--electrical", depth]);
        assert!(ok, "operate fails headless at {depth}:\n{text}");
        assert!(text.contains("sequence operate: passed"), "{text}");
        let stats: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(out.join("plant-stats.json")).unwrap())
                .unwrap();
        let per_step = stats["solver"].as_f64().unwrap() * 1e3 / stats["steps"].as_f64().unwrap();
        eprintln!(
            "{depth}: the run took {seconds:.1} s; Rumoca {per_step:.2} ms per 20 ms step; {stats}"
        );
    }
    let (ok, text, _) = headless(&operate, &scratch("again"), &["--electrical", "off"]);
    assert!(ok, "the second run fails:\n{text}");
    for file in ["frames.csv", "commands.csv", "result.json"] {
        let a = std::fs::read(scratch("off").join(file)).unwrap();
        let b = std::fs::read(scratch("again").join(file)).unwrap();
        assert!(a == b, "two runs wrote different {file}");
    }
    for name in ["off", "ideal", "resistive", "again"] {
        let _ = std::fs::remove_dir_all(scratch(name));
    }
}

#[test]
fn a_motor_missing_a_phase_does_not_turn() {
    if !rumoca() {
        return;
    }
    let out = scratch("phase");
    let (ok, text, _) = headless(&experiments().join("phase.star"), &out, &[]);
    assert!(ok, "phase fails headless:\n{text}");
    let report = std::fs::read_to_string(out.join("report.json")).unwrap();
    assert!(
        report.contains("phase w does not arrive from plant/U1"),
        "{report}"
    );
    let _ = std::fs::remove_dir_all(out);
}
