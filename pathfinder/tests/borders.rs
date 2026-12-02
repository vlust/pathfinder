//! The borders between the workspace's crates: which crate may use which.
//!
//! The kernel uses nothing. The aspects use the kernel. Every crate that
//! derives something, an assembly crate or a check crate or the evaluator,
//! uses those two and none of its neighbours. The build uses all of them. The
//! bus uses nothing; the simulation uses the build, the bus, operations and
//! the lower two, as it runs operations against a simulated plant, and reads
//! a sheet through the evaluator in its tests only. Operations use the bus
//! and nothing else: what runs there runs the same against hardware, so it
//! may not know the simulation. The command uses the build,
//! the evaluator, the simulation, operations and the bus. A crate's `Cargo.toml` that
//! names a workspace crate outside its row, in any dependency section, fails
//! here, and so does a crate with no row.
use std::path::{Path, PathBuf};

const LOWER: &[&str] = &["pf-ir", "pf-aspects"];
const DERIVING: &[&str] = &[
    "pf-eval",
    "pf-harness",
    "pf-cabinet",
    "pf-system",
    "pf-wiring",
    "pf-checks",
];

/// What each crate may use.
fn allowed(name: &str) -> Option<Vec<&'static str>> {
    match name {
        "pf-ir" => Some(vec![]),
        "pf-aspects" => Some(vec!["pf-ir"]),
        name if DERIVING.contains(&name) => Some(LOWER.to_vec()),
        "pf-build" => Some(LOWER.iter().chain(DERIVING).copied().collect()),
        "pf-bus" => Some(vec![]),
        "pf-sim" => Some(vec![
            "pf-ir",
            "pf-aspects",
            "pf-build",
            "pf-bus",
            "pf-ops",
            "pf-eval",
        ]),
        "pf-ops" => Some(vec!["pf-bus"]),
        "pf-cli" => Some(vec!["pf-build", "pf-eval", "pf-sim", "pf-ops", "pf-bus"]),
        _ => None,
    }
}

/// The workspace crates a manifest names in any dependency section.
fn named(manifest: &str) -> Vec<String> {
    let mut section = String::new();
    let mut found = vec![];
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.trim_matches(['[', ']']).to_owned();
            continue;
        }
        if !section.ends_with("dependencies") {
            continue;
        }
        let key = line.split(['=', '.', ' ']).next().unwrap_or_default();
        if key.starts_with("pf-") {
            found.push(key.to_owned());
        }
    }
    found
}

/// Every workspace crate a manifest names outside the row of `crate_name`.
fn outside(crate_name: &str, manifest: &str) -> Result<Vec<String>, String> {
    let allowed = allowed(crate_name).ok_or(format!("{crate_name} has no row"))?;
    Ok(named(manifest)
        .into_iter()
        .filter(|used| !allowed.contains(&used.as_str()))
        .collect())
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_crate_uses_only_the_crates_its_row_allows() {
    let crates = workspace().join("crates");
    let mut found = vec![];
    for entry in std::fs::read_dir(&crates).unwrap() {
        let dir = entry.unwrap().path();
        let manifest = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        match outside(&name, &manifest) {
            Ok(used) if used.is_empty() => {}
            Ok(used) => found.push(format!("{name} uses {}", used.join(", "))),
            Err(error) => found.push(error),
        }
    }
    assert!(found.is_empty(), "outside the borders: {found:?}");
}

#[test]
fn a_manifest_that_names_a_crate_outside_its_row_is_caught() {
    let manifest = "[package]\nname = \"pf-cabinet\"\n\n[dependencies]\npf-ir.workspace = true\n\
        pf-harness = { path = \"../pf-harness\" }\n\n[dev-dependencies]\npf-eval.workspace = true\n";
    assert_eq!(
        outside("pf-cabinet", manifest).unwrap(),
        ["pf-harness", "pf-eval"]
    );
    assert_eq!(
        outside("pf-ir", "[dependencies]\npf-aspects.workspace = true\n").unwrap(),
        ["pf-aspects"]
    );
    assert!(outside("pf-new", "").is_err());
}
