//! The gate for kernel v2: every example and every fixture builds under the
//! new kernel and produces the same nodes as under v1.
//!
//! "Same" means: for every node, the same set of (component, pin) pairs,
//! after the port renames in the rule table below. The v1 side is not a
//! second pipeline inside the new evaluator. It is a `pf` built from the
//! pinned commit of main, run over that commit's own sources; the new `pf`
//! is run over this tree's. Boundaries are compared where v1 declared access.
//!
//! The pinned tree is extracted with `git archive` and built once into
//! `target/conformance`, which a CI cache can keep. `PF_V1_BIN` names a v1
//! binary built elsewhere.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
};

use serde_json::Value;

/// The merge of PR #2: kernel v1 as it was reviewed.
const PINNED: &str = "8063e20864839e9eaed39b62c45648a79320a134";

const EXAMPLES: [&str; 9] = [
    "stand-1",
    "stand-1-configurable",
    "cabinet-io",
    "harnessing",
    "branched-harness",
    "bom-review",
    "validation-review",
    "assembly-placements",
    "stand-showcase",
];

/// Fixtures that are designs of their own, relative to tests/fixtures.
const FIXTURES: [&str; 4] = [
    "modules/plant.star",
    "endpoints/plant.star",
    "parts/SolenoidValve.star",
    "parts/Wire.star",
];

// ---------------------------------------------------------------- the rule table

/// A v1 cable was one component with a port per conductor end, `W1:A.3` and
/// `W1:B.3`. A v2 cable is a module of core components, `W1/3:a` and
/// `W1/3:b`, and a single wire is one component with ends `a` and `b`. A
/// screen `S` and its drain `D` follow the same rule. Ports v2 still has
/// under their v1 id are left alone.
fn rename(v1: &str, v2: &BTreeSet<String>, explicit: &[(&str, &str)]) -> String {
    if v2.contains(v1) {
        return v1.to_owned();
    }
    if let Some((_, to)) = explicit.iter().find(|(from, _)| *from == v1) {
        return (*to).to_owned();
    }
    let cable = || {
        let (instance, pin) = v1.rsplit_once(':')?;
        let (end, conductor) = pin.split_once('.')?;
        let side = match end {
            "A" => "a",
            "B" => "b",
            _ => return None,
        };
        let core = format!("{instance}/{conductor}:{side}");
        let wire = format!("{instance}:{side}");
        [core, wire].into_iter().find(|id| v2.contains(id))
    };
    cable().unwrap_or_else(|| v1.to_owned())
}

/// Renames that belong to one hand-written fixture and to no rule. The v1
/// fixture wrote a cable as one component with link() calls; its v2 form
/// writes the two cores as the components they are.
const WIRE_FIXTURE: [(&str, &str); 4] = [
    ("Wire/W1:A.1", "Wire/W1.1:a"),
    ("Wire/W1:B.1", "Wire/W1.1:b"),
    ("Wire/W1:A.2", "Wire/W1.2:a"),
    ("Wire/W1:B.2", "Wire/W1.2:b"),
];

/// The two places the library's model changed on purpose, both found by the
/// paper designs. A component of one of these types has a net of its own
/// that v1 did not have, so the v1 nodes it joins are joined before the
/// comparison. Anything else that differs is a failure.
///
/// - A fuse terminal joins its two points: a component's net is its
///   as-shipped state, and a fuse conducts (docs/v2/paper/02-cabinet-io.md).
/// - A tank's nozzles are one volume (docs/v2/paper/10-gn2-skid.md).
fn joined_on_purpose(ty: &str) -> bool {
    ty == "wago.TopJobS_2002_1611" || ty.starts_with("hardware.Tank")
}

/// What became of each design v1 refused to evaluate.
enum Now {
    /// Still refused: it breaks an invariant, or an authoring rule.
    Rejects,
    /// Builds. The question it raised is an engineering one, so it is a
    /// finding for a check to report, and no check engine is part of this.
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
    ("representation-contact.star", Now::Rejects),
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

// ---------------------------------------------------------------- the two kernels

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

fn cache() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("../conformance")
}

struct V1 {
    /// The pinned commit's tree: its examples, libraries, std and fixtures.
    tree: PathBuf,
    pf: PathBuf,
}

fn run(command: &mut Command, what: &str) {
    let output = command
        .output()
        .unwrap_or_else(|error| panic!("cannot run {what}: {error}"));
    assert!(
        output.status.success(),
        "{what} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The pinned v1 tree and a `pf` built from it, made once and kept.
fn v1() -> &'static V1 {
    static V1_ONCE: OnceLock<V1> = OnceLock::new();
    V1_ONCE.get_or_init(|| {
        let cache = cache();
        let tree = cache.join("v1");
        let marker = cache.join("v1.commit");
        if fs::read_to_string(&marker).ok().as_deref() != Some(PINNED) {
            let _ = fs::remove_dir_all(&tree);
            fs::create_dir_all(&tree).unwrap();
            let mut archive = Command::new("git")
                .args(["archive", PINNED])
                .current_dir(repo())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("git is needed to read the pinned kernel v1 commit");
            let unpack = Command::new("tar")
                .args(["-x", "-C"])
                .arg(&tree)
                .stdin(archive.stdout.take().unwrap())
                .status()
                .expect("tar is needed to unpack the pinned kernel v1 commit");
            let archived = archive.wait_with_output().unwrap();
            assert!(
                archived.status.success() && unpack.success(),
                "cannot read the pinned kernel v1 commit {PINNED}; in a shallow clone, fetch it first \
                 (git fetch origin {PINNED}):\n{}",
                String::from_utf8_lossy(&archived.stderr)
            );
            fs::write(&marker, PINNED).unwrap();
        }
        let pf = match std::env::var_os("PF_V1_BIN") {
            Some(path) => PathBuf::from(path),
            None => {
                let target = cache.join("v1-target");
                let pf = target.join("debug/pf");
                // The marker is rewritten only with the tree, so a binary
                // beside a current marker was built from this commit.
                if !pf.is_file() {
                    run(
                        Command::new(option_env!("CARGO").unwrap_or("cargo"))
                            .args(["build", "--locked", "--quiet", "-p", "pf-cli", "--manifest-path"])
                            .arg(tree.join("pathfinder/Cargo.toml"))
                            .env("CARGO_TARGET_DIR", &target),
                        "the build of the pinned kernel v1",
                    );
                }
                pf
            }
        };
        assert!(pf.is_file(), "no kernel v1 binary at {}", pf.display());
        V1 { tree, pf }
    })
}

fn build(pf: &Path, source: &Path, out: &Path) -> Value {
    let _ = fs::remove_dir_all(out);
    run(
        Command::new(pf).arg("build").arg(source).arg("-o").arg(out),
        &format!("{} build {}", pf.display(), source.display()),
    );
    serde_json::from_slice(&fs::read(out.join("design.json")).unwrap()).unwrap()
}

fn strings(value: &Value) -> Vec<String> {
    let items = value.as_array().into_iter().flatten();
    items
        .map(|item| item.as_str().unwrap().to_owned())
        .collect()
}

// ---------------------------------------------------------------- the comparison

/// Build one design under both kernels and compare ports, nodes and
/// boundaries. Returns every difference found, so a failure shows them all.
fn compare(
    case: &str,
    old_source: &Path,
    new_source: &Path,
    explicit: &[(&str, &str)],
) -> Vec<String> {
    let scratch = cache().join("out").join(case.replace(['/', '.'], "-"));
    let old = build(&v1().pf, old_source, &scratch.join("v1"));
    let new = build(
        Path::new(env!("CARGO_BIN_EXE_pf")),
        new_source,
        &scratch.join("v2"),
    );
    assert_eq!(old["version"], 1, "{case}: the pinned binary writes IR v1");
    assert_eq!(new["version"], 2, "{case}: the new binary writes IR v2");
    let mut differences = vec![];

    let ports: BTreeSet<String> = new["ports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|port| port["id"].as_str().unwrap().to_owned())
        .collect();
    let map = |id: &str| rename(id, &ports, explicit);

    // The same contacts exist, under the rule table's names.
    let was: BTreeSet<String> = old["ports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|port| map(port["id"].as_str().unwrap()))
        .collect();
    for gone in was.difference(&ports) {
        differences.push(format!("port {gone} exists under v1 and not under v2"));
    }
    for added in ports.difference(&was) {
        differences.push(format!("port {added} exists under v2 and not under v1"));
    }

    // The same nodes. v1's are joined first where v2's library joins on
    // purpose; a node with no port on it has no pair to compare.
    let mut before: Vec<BTreeSet<String>> = old["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| strings(&node["ports"]).iter().map(|id| map(id)).collect())
        .filter(|node: &BTreeSet<String>| !node.is_empty())
        .collect();
    let purposeful: BTreeSet<&str> = new["instances"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|instance| instance["type"].as_str().is_some_and(joined_on_purpose))
        .map(|instance| instance["path"].as_str().unwrap())
        .collect();
    for net in new["nets"].as_array().unwrap() {
        if !purposeful.contains(net["owner"].as_str().unwrap()) {
            continue;
        }
        let joins: BTreeSet<String> = strings(&net["ports"]).into_iter().collect();
        let (touched, mut rest): (Vec<_>, Vec<_>) = before
            .into_iter()
            .partition(|node| !node.is_disjoint(&joins));
        if !touched.is_empty() {
            rest.push(touched.into_iter().flatten().collect());
        }
        before = rest;
    }
    let before: BTreeSet<Vec<String>> = before
        .into_iter()
        .map(|node| node.into_iter().collect())
        .collect();
    let after: BTreeSet<Vec<String>> = new["derived"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| strings(&node["ports"]))
        .filter(|node| !node.is_empty())
        .collect();
    for node in before.difference(&after) {
        differences.push(format!("v1 has a node v2 does not: {}", node.join(", ")));
    }
    for node in after.difference(&before) {
        differences.push(format!("v2 has a node v1 does not: {}", node.join(", ")));
    }

    // Where v1 declared access, v2 derives it: the contact v1 named for an
    // io field is among the ports v2 finds on that field's net inside the
    // module. v2's set may hold more; it never holds less.
    let mut inside: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for boundary in new["derived"]["boundaries"].as_array().unwrap() {
        let key = (
            boundary["module"].as_str().unwrap().to_owned(),
            boundary["field"].as_str().unwrap().to_owned(),
        );
        inside.insert(key, strings(&boundary["inside"]).into_iter().collect());
    }
    for access in old["boundaries"]["access"].as_array().into_iter().flatten() {
        let (scope, io) = (
            access["scope"].as_str().unwrap(),
            access["io"].as_str().unwrap(),
        );
        for contact in access["contacts"].as_array().unwrap() {
            let (Some(field), Some(port)) = (contact["field"].as_str(), contact["port"].as_str())
            else {
                continue;
            };
            let field = match field {
                "" => io.to_owned(),
                indexed if indexed.starts_with('[') => format!("{io}{indexed}"),
                named => format!("{io}.{named}"),
            };
            let reached = inside.get(&(scope.to_owned(), field.clone()));
            if !reached.is_some_and(|ports| ports.contains(&map(port))) {
                differences.push(format!(
                    "v1 reaches {scope} io {field} at {port}; v2 derives {:?}",
                    reached.map(|ports| ports.iter().cloned().collect::<Vec<_>>())
                ));
            }
        }
    }
    differences
}

fn report(case: &str, differences: Vec<String>) {
    assert!(
        differences.is_empty(),
        "{case}: kernel v2 does not conform to v1 ({} differences)\n  {}",
        differences.len(),
        differences.join("\n  ")
    );
}

#[test]
fn every_example_produces_the_same_nodes_under_both_kernels() {
    for example in EXAMPLES {
        let source = Path::new("examples").join(example).join("plant.star");
        report(
            example,
            compare(
                example,
                &v1().tree.join(&source),
                &repo().join(&source),
                &[],
            ),
        );
    }
}

#[test]
fn every_fixture_produces_the_same_nodes_under_both_kernels() {
    for fixture in FIXTURES {
        let source = Path::new("pathfinder/tests/fixtures").join(fixture);
        let explicit: &[(&str, &str)] = if fixture == "parts/Wire.star" {
            &WIRE_FIXTURE
        } else {
            &[]
        };
        report(
            fixture,
            compare(
                fixture,
                &v1().tree.join(&source),
                &repo().join(&source),
                explicit,
            ),
        );
    }
}

#[test]
fn the_rule_table_changes_only_what_it_says() {
    let v2: BTreeSet<String> = ["p/W1/3:a", "p/W1/S:b", "p/W5:a", "p/X1:A.1", "Wire/W1.1:a"]
        .map(str::to_owned)
        .into();
    for (v1, expected) in [
        ("p/W1:A.3", "p/W1/3:a"),
        ("p/W1:B.S", "p/W1/S:b"),
        ("p/W5:A.1", "p/W5:a"),
        // A port v2 still has is never renamed, whatever it looks like.
        ("p/X1:A.1", "p/X1:A.1"),
        // A port the rules do not cover stays as it is, and so shows up as a
        // difference in the comparison.
        ("p/W9:A.1", "p/W9:A.1"),
        ("p/K3:in", "p/K3:in"),
        ("Wire/W1:A.1", "Wire/W1.1:a"),
    ] {
        assert_eq!(rename(v1, &v2, &WIRE_FIXTURE), expected, "{v1}");
    }
    assert!(joined_on_purpose("hardware.Tank2") && joined_on_purpose("wago.TopJobS_2002_1611"));
    assert!(!joined_on_purpose("wago.TopJobS_2002_1201") && !joined_on_purpose("hardware.Tube"));
}

#[test]
fn what_v1_rejected_still_rejects_or_became_a_finding_and_the_table_says_which() {
    let old = v1().tree.join("pathfinder/tests/fixtures/reject");
    let new = repo().join("pathfinder/tests/fixtures");
    let evaluates = |pf: &Path, source: &Path| {
        let output = Command::new(pf).arg("check").arg(source).output().unwrap();
        output.status.success()
    };
    let pf = Path::new(env!("CARGO_BIN_EXE_pf"));
    for (file, now) in &REJECTED_BY_V1 {
        assert!(
            !evaluates(&v1().pf, &old.join(file)),
            "{file}: v1 refused this"
        );
        match now {
            Now::Rejects => {
                assert!(
                    !evaluates(pf, &new.join("reject").join(file)),
                    "{file}: v2 still refuses it"
                )
            }
            Now::Finding => assert!(
                evaluates(pf, &new.join("finding").join(file)),
                "{file}: v2 builds it and leaves the question to a check"
            ),
            Now::Gone(why) => {
                assert!(!why.is_empty());
                assert!(
                    !new.join("reject").join(file).exists()
                        && !new.join("finding").join(file).exists()
                );
            }
        }
    }
    // The table covers every case v1 had; the two helper files are loaded by
    // the cases and are not cases themselves.
    let mut cases: Vec<String> = fs::read_dir(&old)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| !["interfaces.star", "rtd.star"].contains(&name.as_str()))
        .collect();
    cases.sort();
    let mut listed: Vec<&str> = REJECTED_BY_V1.iter().map(|(file, _)| *file).collect();
    listed.sort();
    assert_eq!(cases, listed);
}
