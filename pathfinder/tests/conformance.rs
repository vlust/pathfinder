//! Every example and every fixture produces the nodes it is known to produce.
//!
//! Each case's nodes and boundaries are frozen in a golden under
//! `tests/conformance/`, at the path of its source. The goldens were first
//! written from a tree that produced the same nodes as kernel v1; from then
//! on they move only when a design changes on purpose. After reviewing such a change,
//! regenerate them with PF_UPDATE_GOLDEN=1 and review their diff like any
//! other source change.
//!
//! A node is compared as the set of ports on it, a boundary as the ports a
//! module's io field reaches inside and outside it. Signals and channels
//! are frozen too, each as a line saying which shows which, and what each
//! pin and connection carries as one line each: a design whose nodes stay
//! and whose signals move is a change to review.
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{json, Value};

const EXAMPLES: [&str; 13] = [
    "stand-1",
    "stand-1-configurable",
    "cabinet-io",
    "harnessing",
    "branched-harness",
    "bom-review",
    "validation-review",
    "layout-placements",
    "methalox",
    "pump-station",
    "relay-cabinet",
    "explicit-panel",
    "rack-19",
];

/// Fixtures that are designs of their own, relative to tests/fixtures.
const FIXTURES: [&str; 6] = [
    "modules/plant.star",
    "endpoints/plant.star",
    "parts/SolenoidValve.star",
    "parts/Wire.star",
    // cabinet-io as it was wired by hand, which the rule is held to.
    "cabinet-io-authored/plant.star",
    // A board: generics, a footprint file, a module twice, a pin left open.
    "board/sensor.star",
];

/// What became of each design v1 refused to evaluate, as the gate to kernel
/// v2 found it. v1 is gone; the table stays as the record, and the v2 side
/// of it is still checked.
enum Now {
    /// Still refused: it breaks an invariant, or an authoring rule.
    Rejects,
    /// Builds. The question it raised is an engineering one, so it is a
    /// finding for a check to report.
    Finding,
    /// No longer something a sheet can say.
    Gone(&'static str),
}

const REJECTED_BY_V1: [(&str, Now); 12] = [
    ("interface-mismatch.star", Now::Rejects),
    ("connector-interface.star", Now::Rejects),
    ("unknown-argument.star", Now::Rejects),
    ("missing-config.star", Now::Rejects),
    // Invariant 2: a net never mixes domains.
    ("cross-domain.star", Now::Rejects),
    // std's drawing helpers refuse geometry an author got wrong.
    ("representation-port.star", Now::Rejects),
    ("representation-geometry.star", Now::Rejects),
    ("representation-units.star", Now::Rejects),
    // Two male halves on one face: a pair as wired; whether it fits is the
    // manufacturing check's question.
    ("connector-gender.star", Now::Finding),
    // An io nobody connected outside its module: the boundary shows it, and
    // reporting it is the interface check's job.
    ("unresolved-conductor.star", Now::Finding),
    (
        "layout-point.star",
        Now::Gone("a layout is a file the harness crate reads, not a Layout() call"),
    ),
    (
        "layout-scope.star",
        Now::Gone("a layout is a file the harness crate reads, not a Layout() call"),
    ),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn pf() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pf"))
}

fn build(case: &str, source: &Path) -> Value {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("conformance")
        .join(case.replace(['/', '.'], "-"));
    let _ = fs::remove_dir_all(&out);
    let output = Command::new(pf())
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap_or_else(|error| panic!("cannot run pf: {error}"));
    assert!(
        output.status.success(),
        "{case}: pf build failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&fs::read(out.join("design.json")).unwrap()).unwrap()
}

fn strings(value: &Value) -> Vec<String> {
    let mut items: Vec<String> = value
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_owned())
        .collect();
    items.sort();
    items
}

/// The part of a build the golden freezes, sorted so that it does not
/// depend on the order a build writes things in.
fn frozen(design: &Value) -> Value {
    let derived = &design["derived"];
    let nodes: BTreeSet<Vec<String>> = derived["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| strings(&node["ports"]))
        .collect();
    let boundaries: BTreeSet<(String, String, Vec<String>, Vec<String>)> = derived["boundaries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|boundary| {
            (
                boundary["module"].as_str().unwrap().to_owned(),
                boundary["field"].as_str().unwrap().to_owned(),
                strings(&boundary["inside"]),
                strings(&boundary["outside"]),
            )
        })
        .collect();
    let mut frozen = json!({
        "nodes": nodes,
        "boundaries": boundaries
            .into_iter()
            .map(|(module, field, inside, outside)| json!({
                "module": module,
                "field": field,
                "inside": inside,
                "outside": outside,
            }))
            .collect::<Vec<_>>(),
    });
    let text = |value: &Value| value.as_str().unwrap_or("nothing").to_owned();
    let lines = |key: &str, line: &dyn Fn(&Value) -> String| -> BTreeSet<String> {
        (derived[key].as_array().into_iter().flatten())
            .map(line)
            .collect()
    };
    let signals = lines("signals", &|s| {
        format!(
            "{} {} {}, shown by {}",
            s["id"].as_str().unwrap(),
            s["name"].as_str().unwrap(),
            s["interface"].as_str().unwrap(),
            text(&s["channel"])
        )
    });
    let channels = lines("channels", &|c| {
        format!(
            "{} {}, shows {}",
            c["id"].as_str().unwrap(),
            c["interface"].as_str().unwrap(),
            text(&c["signal"])
        )
    });
    let carried: BTreeSet<String> = (derived["carried"].as_object().into_iter().flatten())
        .map(|(at, c)| {
            format!(
                "{at} carries {} {}",
                c["signal"].as_str().unwrap(),
                c["field"].as_str().unwrap()
            )
        })
        .collect();
    for (key, items) in [
        ("signals", signals),
        ("channels", channels),
        ("carried", carried),
    ] {
        if !items.is_empty() {
            frozen[key] = json!(items);
        }
    }
    frozen
}

fn listed(ports: &Value) -> String {
    let ports = strings(ports);
    if ports.is_empty() {
        "nothing".to_owned()
    } else {
        ports.join(", ")
    }
}

/// Every node, boundary, signal, channel and carried line that is in one of
/// the two and not in the other.
fn differences(golden: &Value, built: &Value) -> Vec<String> {
    let mut differences = vec![];
    let nodes = |value: &Value| -> BTreeSet<Vec<String>> {
        value["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(strings)
            .collect()
    };
    let (was, now) = (nodes(golden), nodes(built));
    for node in was.difference(&now) {
        differences.push(format!("node gone: {}", node.join(", ")));
    }
    for node in now.difference(&was) {
        differences.push(format!("node new: {}", node.join(", ")));
    }
    let boundaries = |value: &Value| -> BTreeSet<String> {
        let items = value["boundaries"].as_array().unwrap().iter();
        items
            .map(|boundary| {
                format!(
                    "{} io {}, inside {}, outside {}",
                    boundary["module"].as_str().unwrap(),
                    boundary["field"].as_str().unwrap(),
                    listed(&boundary["inside"]),
                    listed(&boundary["outside"]),
                )
            })
            .collect()
    };
    let (was, now) = (boundaries(golden), boundaries(built));
    for boundary in was.difference(&now) {
        differences.push(format!("boundary gone: {boundary}"));
    }
    for boundary in now.difference(&was) {
        differences.push(format!("boundary new: {boundary}"));
    }
    for key in ["signals", "channels", "carried"] {
        let lines = |value: &Value| -> BTreeSet<String> {
            (value[key].as_array().into_iter().flatten())
                .map(|line| line.as_str().unwrap().to_owned())
                .collect()
        };
        let (was, now) = (lines(golden), lines(built));
        for line in was.difference(&now) {
            differences.push(format!("{key} gone: {line}"));
        }
        for line in now.difference(&was) {
            differences.push(format!("{key} new: {line}"));
        }
    }
    differences
}

/// Build one case and compare it with its golden, or write the golden under
/// PF_UPDATE_GOLDEN. Returns the failure, if any, so that every case runs.
fn check(case: &str, source: &Path, golden: &Path) -> Option<String> {
    let built = frozen(&build(case, source));
    if std::env::var_os("PF_UPDATE_GOLDEN").is_some() {
        fs::create_dir_all(golden.parent().unwrap()).unwrap();
        fs::write(golden, serde_json::to_string_pretty(&built).unwrap() + "\n").unwrap();
    }
    let Ok(text) = fs::read_to_string(golden) else {
        return Some(format!("{case}: no golden at {}", golden.display()));
    };
    let found = differences(&serde_json::from_str(&text).unwrap(), &built);
    (!found.is_empty()).then(|| {
        format!(
            "{case}: {} differences from {}\n  {}",
            found.len(),
            golden.display(),
            found.join("\n  ")
        )
    })
}

fn report(failures: Vec<String>) {
    assert!(
        failures.is_empty(),
        "{}\nreview the delta, then regenerate the goldens with PF_UPDATE_GOLDEN=1",
        failures.join("\n")
    );
}

#[test]
fn every_example_produces_its_frozen_nodes() {
    let failures = EXAMPLES
        .into_iter()
        .filter_map(|example| {
            check(
                example,
                &root().join("../examples").join(example).join("plant.star"),
                &root()
                    .join("tests/conformance/examples")
                    .join(example)
                    .with_extension("json"),
            )
        })
        .collect();
    report(failures);
}

#[test]
fn every_fixture_produces_its_frozen_nodes() {
    let failures = FIXTURES
        .into_iter()
        .filter_map(|fixture| {
            check(
                fixture,
                &root().join("tests/fixtures").join(fixture),
                &root()
                    .join("tests/conformance/fixtures")
                    .join(fixture)
                    .with_extension("json"),
            )
        })
        .collect();
    report(failures);
}

#[test]
fn a_difference_names_the_node_the_boundary_and_what_a_pin_carries() {
    let golden = json!({
        "nodes": [["p/K1:a", "p/W1/1:a"], ["p/K2:a"]],
        "boundaries": [{"module": "p/M", "field": "x", "inside": ["p/M/X1:1"], "outside": []}],
    });
    let built = json!({
        "nodes": [["p/K1:a", "p/W1/1:a"], ["p/K2:a", "p/W1/1:b"]],
        "boundaries": [],
        "carried": ["p/K1:a carries p/PT1#loop p"],
    });
    assert_eq!(
        differences(&golden, &built),
        [
            "node gone: p/K2:a",
            "node new: p/K2:a, p/W1/1:b",
            "boundary gone: p/M io x, inside p/M/X1:1, outside nothing",
            "carried new: p/K1:a carries p/PT1#loop p",
        ]
    );
    assert!(differences(&golden, &golden).is_empty());
}

#[test]
fn what_v1_rejected_still_rejects_or_became_a_finding_and_the_table_says_which() {
    let fixtures = root().join("tests/fixtures");
    let evaluates = |source: &Path| {
        let output = Command::new(pf())
            .arg("check")
            .arg(source)
            .output()
            .unwrap();
        output.status.success()
    };
    for (file, now) in &REJECTED_BY_V1 {
        match now {
            Now::Rejects => {
                let source = fixtures.join("reject").join(file);
                assert!(source.is_file(), "{file}: the case is kept");
                assert!(!evaluates(&source), "{file}: v2 still refuses it");
            }
            Now::Finding => assert!(
                evaluates(&fixtures.join("finding").join(file)),
                "{file}: v2 builds it and leaves the question to a check"
            ),
            Now::Gone(why) => {
                assert!(!why.is_empty());
                assert!(
                    !fixtures.join("reject").join(file).exists()
                        && !fixtures.join("finding").join(file).exists()
                );
            }
        }
    }
}
