//! What a build derives, read against the crates it asks.
use std::path::{Path, PathBuf};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples")
        .join(name)
}

#[test]
fn the_mates_a_build_writes_are_the_mates_of_its_design() {
    let built = pf_build::load(
        &example("stand-showcase/plant.star"),
        Default::default(),
        &[],
    )
    .unwrap();
    assert_eq!(built.derived.mates.len(), 3);
    assert_eq!(
        pf_aspects::mates(&built.design).unwrap(),
        built.derived.mates
    );
}

#[test]
fn a_saved_build_forgets_its_derived_wires_and_keeps_the_sheets_potentials() {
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
