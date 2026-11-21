//! What a bench builds the pilot's assemblies from: for a harness the cut
//! list, a termination table per connector, the label list and the bill;
//! for a cabinet the wire list, the terminal strip table and the bill.
use std::path::Path;

use serde_json::Value;

fn pilot() -> pf_build::Built {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/methalox/plant.star");
    pf_build::load(&root, Default::default(), &[]).unwrap_or_else(|e| panic!("{e}"))
}

fn assembly<'a>(bench: &'a Value, path: &str) -> &'a Value {
    (bench.as_array().unwrap().iter())
        .find(|entry| entry["assembly"] == path)
        .unwrap_or_else(|| panic!("no bench entry for {path}"))
}

#[test]
fn a_harness_prints_its_cut_list_its_termination_tables_its_labels_and_its_bill() {
    let built = pilot();
    let bench = pf_build::bench(&built);
    let harness = assembly(&bench, "plant/VEHICLE/W-VEH-1");
    assert_eq!(harness["kind"], "harness");
    assert_eq!(harness["sheet"], "vehicle/harness.star");
    // One table per connector, its cavities in the connector's order.
    let tables = harness["terminations"].as_array().unwrap();
    assert_eq!(tables.len(), 13);
    let p1 = tables.iter().find(|t| t["designator"] == "P1").unwrap();
    let cavities: Vec<&str> = p1["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["cavity"].as_str().unwrap())
        .collect();
    assert_eq!(cavities, ["A", "B", "C", "D", "E", "F", "G", "H", "J", "K"]);
    // A landed cavity names its conductor, colour, size and contact; a spare
    // one what fills it.
    let a = &p1["rows"][0];
    assert_eq!(
        (a["conductor"].as_str(), a["colour"].as_str()),
        (Some("W1/1"), Some("WHRD"))
    );
    assert_eq!(a["gauge"]["value"], 22.0);
    assert_eq!(a["parts"][0]["mpn"], "M39029/56-351");
    let h = &p1["rows"][7];
    assert_eq!(h["spare"], true);
    let fills: Vec<&str> = h["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["mpn"].as_str().unwrap())
        .collect();
    assert_eq!(fills, ["M39029/56-351", "MS27488-20-2"]);
    // The labels and the cut list are this harness's, and the bill is its
    // group of the project's bill.
    assert_eq!(harness["labels"].as_array().unwrap().len(), 71);
    let cuts = harness["cutlist"].as_array().unwrap();
    assert!(cuts.iter().all(|row| {
        let at = row
            .get("instance")
            .or_else(|| row.get("connection"))
            .and_then(Value::as_str)
            .unwrap();
        at.starts_with("plant/VEHICLE/W-VEH-1/")
    }));
    assert!(!harness["bill"].as_array().unwrap().is_empty());
    // `pf terminations` and `pf labels` print the same tables, per harness.
    let printed = pf_build::termination_tables(&built);
    let vehicle = (printed.as_array().unwrap().iter())
        .find(|h| h["harness"] == "plant/VEHICLE/W-VEH-1")
        .unwrap();
    assert_eq!(vehicle["connectors"], harness["terminations"]);
    let labels = pf_build::label_lists(&built);
    let vehicle = (labels.as_array().unwrap().iter())
        .find(|h| h["harness"] == "plant/VEHICLE/W-VEH-1")
        .unwrap();
    assert_eq!(vehicle["labels"], harness["labels"]);
}

#[test]
fn a_cabinet_prints_its_wire_list_its_terminal_strips_and_its_bill() {
    let built = pilot();
    let bench = pf_build::bench(&built);
    let cabinet = assembly(&bench, "plant/STATION/CAB-1");
    assert_eq!(cabinet["kind"], "cabinet");
    // The wire list in the order a reader counts, each end with its finish.
    let wires = cabinet["wires"].as_array().unwrap();
    let names: Vec<&str> = wires
        .iter()
        .map(|w| w["conductor"].as_str().unwrap())
        .collect();
    assert_eq!(&names[..3], ["W1", "W2", "W3"]);
    assert!(names.contains(&"WC1"));
    let w1 = &wires[0];
    assert_eq!(w1["from"]["lands"][0]["part"], "F1");
    assert_eq!(w1["from"]["form"], "ferrule");
    // A strip is the blocks that stand together on a rail, named by what
    // their designators share.
    let strips: Vec<&str> = (cabinet["strips"].as_array().unwrap().iter())
        .map(|s| s["strip"].as_str().unwrap())
        .collect();
    assert_eq!(strips, ["X0", "F1", "X1", "X2", "X3"]);
    let x3 = (cabinet["strips"].as_array().unwrap().iter())
        .find(|s| s["strip"] == "X3")
        .unwrap();
    let p1 = &x3["blocks"][0];
    assert_eq!(p1["block"], "X3.P1");
    assert_eq!(p1["purpose"], "+24 V distribution");
    // A bridge is fitted to its point with no wire; an empty bridge slot is
    // no line of the table.
    let bridge = (p1["points"].as_array().unwrap().iter())
        .find(|p| p["point"] == "bridge")
        .unwrap();
    assert_eq!(bridge["fitted"], serde_json::json!(["X3.BP1:1"]));
    let x2 = (cabinet["strips"].as_array().unwrap().iter())
        .find(|s| s["strip"] == "X2")
        .unwrap();
    assert!(!(x2["blocks"][0]["points"].as_array().unwrap().iter()).any(|p| p["point"] == "bridge"));
}
