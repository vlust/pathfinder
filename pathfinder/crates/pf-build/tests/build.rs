//! What a build derives, read against the crates it asks.
use std::path::{Path, PathBuf};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples")
        .join(name)
}

/// A copy of an example in a directory of its own, reaching the shared
/// hardware library, so a test can write files beside its sheets.
fn copy_of(name: &str) -> PathBuf {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                copy(&path, &to.join(entry.file_name()));
            } else {
                std::fs::copy(&path, to.join(entry.file_name())).unwrap();
            }
        }
    }
    let root = std::env::temp_dir().join(format!("pf-build-{name}-{}", std::process::id()));
    copy(&example(name), &root);
    let hardware = example("../libraries/hardware").canonicalize().unwrap();
    std::fs::write(
        root.join("pathfinder.json"),
        serde_json::json!({"libraries": {"hardware": hardware}}).to_string(),
    )
    .unwrap();
    root
}

#[test]
fn a_locked_pilot_builds_to_the_same_terminations() {
    let root = copy_of("methalox");
    let sheet = root.join("plant.star");
    let unlocked = pf_build::load(&sheet, Default::default(), &[]).unwrap();
    for (file, lock) in pf_build::locks(&sheet, Default::default()).unwrap() {
        std::fs::write(file, serde_json::to_string(&lock).unwrap()).unwrap();
    }
    let locked = pf_build::load(&sheet, Default::default(), &[]).unwrap();
    // What a policy chose is input once locked; every termination is the
    // same: the same form and parts on the same ends at the same port.
    let same = |built: &pf_build::Built| {
        let mut all: Vec<_> = (built.derived.terminations.iter())
            .map(|t| {
                (
                    t.ends.clone(),
                    t.form.clone(),
                    t.at.clone(),
                    t.parts.clone(),
                    t.origin == "authored",
                )
            })
            .collect();
        all.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        all
    };
    assert_eq!(same(&locked), same(&unlocked));
    assert!(locked
        .derived
        .terminations
        .iter()
        .any(|t| t.origin == "input"));
    assert!(!(locked.derived.findings.iter()).any(|f| f.check == "wiring-lock"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_end_passed_nowhere_is_a_finding_unless_it_is_marked_not_connected() {
    let free = |example_name: &str| {
        let built = pf_build::load(&example(example_name), Default::default(), &[]).unwrap();
        (built.derived.findings.into_iter())
            .filter(|f| f.message.contains("is free"))
            .collect::<Vec<_>>()
    };
    // The data link's screen is passed only to the earth stud, and nothing
    // says its far end is cut back on purpose.
    let found = free("harnessing/plant.star");
    let link: Vec<_> = found
        .iter()
        .filter(|f| f.id.contains("DATA-LINK"))
        .collect();
    assert_eq!(link.len(), 1, "{found:?}");
    assert_eq!(link[0].id, "open:plant/DATA-LINK/connection:W1.S#b");
    assert_eq!(link[0].outcome, pf_aspects::Outcome::Insufficient);
    assert_eq!(
        link[0].message,
        "W1/S, end b, is free: the sheet passes it nowhere"
    );
    // The vehicle harness's W1 screen is cut back at the avionics,
    // NotConnected(w1.bS): free on purpose, and not reported.
    assert!(free("methalox/plant.star").is_empty());
    let built = pf_build::load(&example("methalox/plant.star"), Default::default(), &[]).unwrap();
    let screen = (built.design.connections.iter())
        .find(|c| c.id == "plant/VEHICLE/W-VEH-1/connection:W1.S")
        .unwrap();
    assert_eq!(screen.b, pf_ir::End::Free);
    assert_eq!(screen.aspects["pf.not_connected"], serde_json::json!(["b"]));
}

#[test]
fn the_mates_a_build_writes_are_the_mates_of_its_design() {
    let built = pf_build::load(&example("methalox/plant.star"), Default::default(), &[]).unwrap();
    assert_eq!(built.derived.mates.len(), 21);
    assert_eq!(
        pf_aspects::mates(&built.design).unwrap(),
        built.derived.mates
    );
}

#[test]
fn a_saved_build_forgets_its_derived_conductors_and_keeps_the_sheets_nets() {
    let built = pf_build::load(&example("cabinet-io/plant.star"), Default::default(), &[]).unwrap();
    let mut restored = built.design.clone();
    pf_wiring::restore(&mut restored);
    assert!(!restored.instances.iter().any(|i| i.origin.is_some()));
    assert!(restored
        .nets
        .iter()
        .any(|n| n.id == "plant/CAB-IO/net:+24V-F"));
}

#[test]
fn a_panel_is_verified_by_pf_cabinet_and_a_connection_by_pf_checks() {
    assert!(pf_cabinet::IMPLEMENTED.contains(&"panel"));
    assert!(pf_checks::IMPLEMENTED.contains(&"connected"));
    let built = pf_build::load(
        &example("relay-cabinet/plant.star"),
        Default::default(),
        &[],
    )
    .unwrap();
    let panel = (built.derived.findings.iter())
        .find(|f| f.check == "panel")
        .unwrap();
    assert_eq!(panel.outcome, pf_build::Outcome::Pass);
}

#[test]
fn two_designs_differ_by_record_and_field_and_a_record_one_has_alone() {
    use pf_build::{differences, Difference, Side};
    use serde_json::json;
    let old = json!({
        "instances": [{"path": "plant/X", "attributes": {"tag": "X", "length": 1}}],
        "nets": [{"id": "plant/net:a"}],
        "types": {"t": {"doc": "one"}}});
    let new = json!({
        "instances": [{"path": "plant/X", "attributes": {"tag": "X", "length": 2}}],
        "nets": [{"id": "plant/net:b"}],
        "types": {"t": {"doc": "one"}}});
    let found = differences(&old, &new);
    assert_eq!(
        found,
        [
            Difference::Field {
                kind: "instance",
                id: "plant/X".into(),
                field: "attributes.length".into(),
                old: json!(1),
                new: json!(2),
            },
            Difference::Only {
                kind: "net",
                id: "plant/net:a".into(),
                side: Side::Old
            },
            Difference::Only {
                kind: "net",
                id: "plant/net:b".into(),
                side: Side::New
            },
        ]
    );
    assert_eq!(
        found[0].to_string(),
        "instance plant/X: attributes.length: 1 -> 2"
    );
    assert!(differences(&old, &old).is_empty());
}
