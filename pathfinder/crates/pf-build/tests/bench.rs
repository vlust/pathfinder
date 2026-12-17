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
    assert_eq!(harness["sheet"], "vehicle/vehicle.layout.star");
    let lead = &harness["leads"]["plant/VEHICLE/W-VEH-1/connection:W29#b"];
    assert_eq!(lead["parts"][0]["stud"], "M5");
    assert!(!harness["drawing"].to_string().contains("/net:"));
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
    // W27's screen continues past the other conductors to SP3. The cable
    // must be cut once to accommodate this extra section.
    let w27: Vec<_> = cuts
        .iter()
        .filter(|r| r["instance"] == "plant/VEHICLE/W-VEH-1/W27")
        .collect();
    assert_eq!(w27.len(), 1);
    assert_eq!(w27[0]["length"]["value"], 1780.0);
    assert_eq!(
        w27[0]["route"]["segments"],
        serde_json::json!(["S19", "S18", "S16", "S3"])
    );
    assert_eq!(
        cuts.iter().filter(|row| row["section"].is_string()).count(),
        3
    );
    let plug = harness["terminations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["designator"] == "J-UMB")
        .unwrap();
    let row = plug["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["conductor"] == "W27/1")
        .unwrap();
    assert_eq!(row["length"]["value"], 1780.0);
    assert_eq!(row["marker"], "W27/1 J-UMB-A");
    assert_eq!(row["destinations"][0]["name"], "back.E");
    assert_eq!(row["end"], "a");

    assert!(cuts.iter().all(|row| {
        if row["section"].is_string() {
            return row["assembly"] == harness["assembly"] && row["part"]["kind"] == "sleeve";
        }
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
    assert_eq!(strips, ["X0", "F1", "X1", "X2", "X3", "X4"]);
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

#[test]
fn work_survives_without_a_formboard_and_edits_invalidate_only_the_changed_assembly() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/harnessing/plant.star");
    let mut built = pf_build::load(&root, Default::default(), &[]).unwrap();
    let first = pf_build::render_live_html(&built, None).unwrap();
    let work = |html: &str| -> Value {
        let (_, payload) = html.split_once(r#"id="work">"#).unwrap();
        serde_json::from_str(payload.split_once("</script>").unwrap().0).unwrap()
    };
    let before = work(&first.manufacturing);
    let scheme = assembly(&before["bench"], "plant/SCHEME-CABLE");
    assert_eq!(scheme["has_layout"], false);
    assert_eq!(scheme["cutlist"].as_array().unwrap().len(), 1);
    let rows = &scheme["other"][0]["rows"];
    assert_eq!(rows[1]["cavity"], "2");
    assert_eq!(rows[11]["cavity"], "12");
    assert_eq!(rows[11]["conductor"], "W1/12");
    assert!(scheme.get("bill").is_none());
    assert!(!first.manufacturing.contains("id=\"design\""));
    assert!(!first.manufacturing.contains("/net:"));
    assert!(!first.manufacturing.contains("id=\"sources\""));

    let link = "plant/DATA-LINK";
    let name = "</script><b>__PF_WORK_JSON__</b>";
    let instance = built
        .design
        .instances
        .iter_mut()
        .find(|i| i.path == link)
        .unwrap();
    instance.aspects.get_mut("assembly").unwrap()["name"] = name.into();
    let second = pf_build::render_live_html(&built, None).unwrap();
    let after = work(&second.manufacturing);
    let changed = assembly(&after["bench"], link);
    assert_eq!(changed["name"], name);
    assert_ne!(
        changed["revision"],
        assembly(&before["bench"], link)["revision"]
    );
    assert_eq!(assembly(&after["bench"], "plant/SCHEME-CABLE"), scheme);
    assert_eq!(
        changed["revision"],
        assembly(
            &serde_json::from_str::<Value>(&second.bench).unwrap()["bench"],
            link
        )["revision"]
    );
}

#[test]
fn three_location_harnesses_keep_their_own_bench_and_the_functions_keep_their_parts() {
    let built = pilot();
    let bench = pf_build::bench(&built);
    let instance = |id: &str| built.design.instance(id).unwrap();
    for (id, sheet) in [
        ("plant/W-UMB-1", "plant.layout.star"),
        ("plant/STATION/W-FLD-1", "station/station.layout.star"),
        ("plant/VEHICLE/W-VEH-1", "vehicle/vehicle.layout.star"),
    ] {
        assert!(instance(id).aspects.contains_key("pf.location"));
        assert!(!instance(id).aspects.contains_key("pf.io"));
        assert_eq!(assembly(&bench, id)["sheet"], sheet);
        assert!(assembly(&bench, id)["cutlist"]
            .as_array()
            .is_some_and(|cuts| !cuts.is_empty()));
    }
    for id in [
        "plant/VEHICLE/PT-101",
        "plant/VEHICLE/W-VEH-1/P4",
        "plant/VEHICLE/W-VEH-1/W1",
    ] {
        assert_eq!(
            instance(id).aspects["pf.sheet"],
            "plant/VEHICLE/LOX monitoring/Pressure"
        );
    }
    let station = instance("plant/STATION");
    assert_eq!(
        station.aspects["pf.entries"]["mains.PE"],
        "plant/STATION/CAB-1/X0.PE:1"
    );
    for core in 1..=5 {
        assert_eq!(
            station.aspects["pf.lands"][format!("plant/STATION/CAB-1/connection:W304.{core}#a")],
            format!("plant/STATION/SKID-1/W304.S:back.{core}")
        );
    }
}
