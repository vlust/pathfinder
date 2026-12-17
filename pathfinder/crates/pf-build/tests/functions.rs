//! Two loops, a shared input terminal and three workshops.
use pf_build::{bench, bom, build, load, locks, Outcome};
use std::path::{Path, PathBuf};

fn plant() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/pump-station/plant.star")
}

#[test]
fn the_same_card_on_two_sheets_is_placed_bought_and_wired_once() {
    let built = load(&plant(), Default::default(), &[]).unwrap();
    let derived = &built.derived;
    assert!(!derived.findings.iter().any(|f| f.outcome == Outcome::Fail));
    let panels = serde_json::to_value(&derived.arrangements).unwrap();
    assert_eq!(panels.as_array().unwrap().len(), 1);
    let placed = panels[0]["placed"].as_object().unwrap();
    assert_eq!(placed.len(), 7);
    assert!(placed.contains_key("plant/CAB/K2"));
    let bill = bom(&built);
    let card: Vec<_> = bill
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|assembly| {
            assembly["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|item| {
                    item["instances"]
                        .as_array()?
                        .iter()
                        .any(|p| p == "plant/CAB/K2")
                        .then_some((&assembly["assembly"], &item["quantity"]))
                })
        })
        .collect();
    assert_eq!(card.len(), 1);
    assert_eq!(card[0].0, "plant/CAB");
    assert_eq!(card[0].1, 1);
    let bench = bench(&built);
    let cabinet = bench
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["assembly"] == "plant/CAB")
        .unwrap();
    let wires = cabinet["wires"].as_array().unwrap();
    assert_eq!(
        wires
            .iter()
            .filter(|w| ["from", "to"]
                .iter()
                .any(|end| w[*end]["lands"][0]["part"] == "K2"))
            .count(),
        4
    );
    let channels = serde_json::to_value(&derived.channels).unwrap();
    for (n, name, number, pin) in [(1, "Feed", 101, 1), (2, "Return", 201, 5)] {
        let channel = channels
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == format!("plant/CAB/K2#ch{n}"))
            .unwrap();
        assert_eq!(
            channel["signal"],
            format!("plant/SKID-{n}/PT-{number}#loop")
        );
        let field = derived
            .boundaries
            .iter()
            .find(|b| b.module == format!("plant/{name}/Pressure") && b.field == "reading.n")
            .unwrap();
        assert_eq!(field.inside, [format!("plant/CAB/X{number}.2:2")]);
        assert_eq!(field.outside, [format!("plant/CAB/K2:{pin}")]);
        let run = derived
            .conductors
            .iter()
            .find(|c| c.id == format!("plant/connection:W{number}.2"))
            .unwrap();
        assert_eq!(run.a.lands, [format!("plant/SKID-{n}/PT-{number}:2")]);
        assert_eq!(run.b.lands, [format!("plant/CAB/X{number}.2:1")]);
    }
    let files = locks(&plant(), Default::default()).unwrap();
    assert!(files
        .keys()
        .any(|file| file.ends_with("plant.CAB.wiring.lock.json")));
    let rebuilt = build(built.design, vec![], built.layouts).unwrap();
    assert_eq!(bom(&rebuilt), bill);
    assert_eq!(rebuilt.derived.boundaries, derived.boundaries);
    assert_eq!(rebuilt.derived.conductors, derived.conductors);
}

#[test]
fn omitting_a_field_core_does_not_make_the_cabinet_wire_across_locations() {
    let mut built = load(&plant(), Default::default(), &[]).unwrap();
    built
        .design
        .connections
        .retain(|c| c.id != "plant/connection:W101.2");
    let rebuilt = build(built.design, vec![], built.layouts).unwrap();
    assert!(rebuilt.derived.findings.iter().any(|f| f.check == "open"
        && f.outcome == Outcome::Fail
        && f.message.contains("PT-101")
        && f.message.contains("X101.2")));
}

#[test]
fn a_saved_design_cannot_redirect_a_channel_to_an_unrelated_device() {
    let mut built = load(&plant(), Default::default(), &[]).unwrap();
    let feed = built
        .design
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/Feed")
        .unwrap();
    feed.aspects.get_mut("pf.show").unwrap()["plant/CAB/K2"] =
        serde_json::json!(["plant/net:K2.5"]);
    assert!(build(built.design, vec![], built.layouts)
        .unwrap_err()
        .to_string()
        .contains("both interfaces"));
}

#[test]
fn a_saved_design_cannot_redirect_an_io_to_an_unrelated_pin() {
    let mut built = load(&plant(), Default::default(), &[]).unwrap();
    let feed = built
        .design
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/Feed")
        .unwrap();
    feed.aspects.insert(
        pf_aspects::ENTRIES.into(),
        serde_json::json!({"reading.n":"plant/CAB/K2:5"}),
    );
    assert!(build(built.design, vec![], built.layouts)
        .unwrap_err()
        .to_string()
        .contains("internal port on its io net"));
}

#[test]
fn an_enclosing_wiring_policy_cannot_supply_a_missing_field_cable() {
    let mut design = load(&plant(), Default::default(), &[]).unwrap().design;
    pf_wiring::restore(&mut design);
    let wiring = design.instance("plant/CAB").unwrap().aspects["wiring"].clone();
    let outer = design
        .instances
        .iter_mut()
        .find(|i| i.path == "plant")
        .unwrap();
    outer
        .aspects
        .insert("assembly".into(), serde_json::json!({"kind":"cabinet"}));
    outer.aspects.insert("wiring".into(), wiring);
    design
        .connections
        .retain(|c| c.id != "plant/connection:W101.2");
    pf_wiring::realize(&mut design).unwrap();
    assert!(!design
        .connections
        .iter()
        .any(|c| c.net == "plant/net:Feed.Pressure.field.n"));
}
