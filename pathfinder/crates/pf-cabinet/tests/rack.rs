//! A rack laid out from the elevation its sheet states, through the plate
//! surface this crate shares with cabinets and nothing else of it.
use std::collections::BTreeSet;

use pf_aspects::{conductors, Finding, Outcome};
use pf_cabinet::rack::{arrange, Rack, OPENING, U};
use pf_ir::{Connection, Design, End, Instance, InstanceKind, Net, Port, Provenance};
use serde_json::{json, Value};

const RACK: &str = "plant/R";

fn mm(v: f64) -> Value {
    json!({"value": v, "unit": "mm"})
}

fn module(design: &mut Design, path: &str, aspects: Value) {
    let parent = path.rsplit_once('/').unwrap().0;
    let mut instance = Instance::new(path, Some(parent), InstanceKind::Module);
    instance.aspects = serde_json::from_value(aspects).unwrap();
    design.instances.push(instance);
}

/// A component of the rack with `part`, its pins all on the rack's one net.
fn part(design: &mut Design, name: &str, pins: &[&str], part: Value) {
    let path = format!("{RACK}/{name}");
    let mut instance = Instance::new(&path, Some(RACK), InstanceKind::Component);
    instance.aspects.insert("part".into(), part);
    design.instances.push(instance);
    for pin in pins {
        design.ports.push(Port {
            id: format!("{path}:{pin}"),
            instance: path.clone(),
            name: (*pin).into(),
            domain: "electrical".into(),
            net: format!("{RACK}/net:feed"),
        });
    }
}

fn wire(design: &mut Design, name: &str, a: &str, b: &str) {
    let port = |p: &str| End::Port(format!("{RACK}/{p}"));
    design.connections.push(Connection::new(
        RACK,
        name,
        &format!("{RACK}/net:feed"),
        "conductor",
        port(a),
        port(b),
    ));
}

/// A 12 U rack with a panel of two rail mounts at U5, its first carrying a
/// duct and its second two blocks; a shelf at U9 with two scopes stacked;
/// and a one-unit device on the rear posts at U6. A wire from a block to
/// the other, and one from a block to the device.
fn rack(front: Value, rear: Value) -> Design {
    let mut design = Design::new("plant");
    design.nets.push(Net {
        id: format!("{RACK}/net:feed"),
        owner: RACK.into(),
        domain: "electrical".into(),
        class: None,
        name: "feed".into(),
        origin: None,
        ports: vec![],
        io: vec![],
    });
    let block = json!({"kind": "block", "width": mm(5.0), "height": mm(50.0)});
    let scope = json!({"kind": "scope", "width": mm(140.0), "height": mm(20.0), "depth": mm(90.0)});
    let at: Vec<String> = ["X1", "X2", "M1", "M2", "Q1"]
        .iter()
        .map(|n| format!("{RACK}/{n}"))
        .collect();
    module(
        &mut design,
        RACK,
        json!({
            "assembly": {"kind": "rack", "name": "R"},
            "layout": {"end": {"kind": "end-bracket", "width": mm(10.0), "height": mm(40.0)},
                "margin": mm(25.0)},
            "requirements": [{"check": "rack", "at": at, "params": {
                "part": {"kind": "rack", "units": 12, "depth": mm(600.0), "mounting_depth": mm(400.0)},
                "front": front, "rear": rear}}],
        }),
    );
    part(&mut design, "X1", &["1", "2"], block.clone());
    part(&mut design, "X2", &["1"], block);
    part(&mut design, "M1", &[], scope.clone());
    part(&mut design, "M2", &[], scope);
    part(
        &mut design,
        "Q1",
        &["a"],
        json!({"kind": "distribution", "units": 1, "depth": mm(200.0)}),
    );
    wire(&mut design, "W1", "X1:1", "X2:1");
    wire(&mut design, "W2", "X1:2", "Q1:a");
    design.validate().unwrap();
    design
}

fn placed() -> Design {
    rack(
        json!([
            {"at": 5, "part": {"kind": "rack-din-panel", "units": 3, "depth": mm(50.0),
                "rails": [mm(20.0), mm(80.0)]},
             "rails": [{"duct": {"kind": "wiring-duct", "width": mm(25.0)}},
                       {"rail": [{"row": ["plant/R/X1", "plant/R/X2"], "ends": "both"}]}]},
            {"at": 9, "part": {"kind": "rack-shelf", "units": 1, "depth": mm(300.0),
                "usable_width": mm(440.0)},
             "stacks": [{"stack": ["plant/R/M1", "plant/R/M2"]}]},
        ]),
        json!([{"at": 6, "instance": "plant/R/Q1"}]),
    )
}

fn laid_out(design: &Design) -> (Rack, Vec<Finding>) {
    let wired = conductors(design).unwrap();
    arrange(design, &wired, RACK).unwrap().unwrap()
}

fn said(findings: &[Finding], check: &str, suffix: &str) -> (Outcome, String) {
    let found = (findings.iter())
        .find(|f| f.check == check && f.id.ends_with(suffix))
        .unwrap_or_else(|| panic!("no {check} ending in {suffix}: {findings:#?}"));
    (found.outcome, found.message.clone())
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn each_unit_is_at_its_u_and_a_panels_rails_at_its_mounts() {
    let (rack, findings) = laid_out(&placed());
    let units: Vec<_> = rack
        .elevation
        .iter()
        .map(|u| (u.id.as_str(), u.at, u.units))
        .collect();
    assert_eq!(
        units,
        [("front-U5", 5, 3), ("front-U9", 9, 1), ("rear-U6", 6, 1)]
    );
    let plate = &rack.plates["front-U5"].arrangement;
    assert_eq!(plate.ducts["front-U5/D1"].from, [25.0, 20.0]);
    let rail = &plate.rails["front-U5/R2"];
    assert_eq!((rail.at, rail.length), ([25.0, 80.0], 400.0));
    assert_eq!(plate.placed["plant/R/X1"].at, [37.5, 80.0]);
    for (check, suffix) in [
        ("rack-units", "#units"),
        ("rack", "#0"),
        ("rail-fill", "#front-U5/R2"),
        ("panel-fit", "#front-U5"),
        ("shelf-fit", "#front-U9"),
    ] {
        assert_eq!(said(&findings, check, suffix).0, Outcome::Pass, "{check}");
    }
}

#[test]
fn a_shelf_stacks_its_parts_and_a_wire_crosses_the_rack_along_its_axes() {
    let mut design = placed();
    let (rack, _) = laid_out(&design);
    let stack = &rack.shelves["front-U9"].stacks[0];
    assert_eq!(stack.parts[1].bottom, 20.0);
    assert!(close(stack.parts[1].at[1], 8.0 * U + 30.0));
    // W1 is on the panel, through its duct; W2 runs to the rear device.
    let on_plate = &rack.plates["front-U5"].arrangement.estimates;
    assert_eq!(on_plate.len(), 1);
    assert_eq!(on_plate[0].ducts, ["front-U5/D1"]);
    let [across] = &rack.estimates[..] else {
        panic!("{:?}", rack.estimates)
    };
    let x1 = rack.plates["front-U5"].frame.point([37.5, 80.0]);
    let q1 = [OPENING / 2.0, 5.5 * U, 400.0 - 100.0];
    let along: f64 = (0..3).map(|k| (x1[k] - q1[k]).abs()).sum();
    assert!(close(across.length, along));
    let conductor = across.conductor.clone();
    assert!(conductor.ends_with("W2"), "{conductor}");
    pf_cabinet::rack::annotate(&mut design, &[rack]);
    let w2 = design
        .connections
        .iter()
        .find(|c| c.id == conductor)
        .unwrap();
    assert_eq!(
        w2.provenance.get("length"),
        Some(&Provenance::Derived {
            tool: pf_cabinet::TOOL.into()
        })
    );
}

#[test]
fn overlapping_units_are_a_finding_and_a_panel_short_of_mounts_is_refused() {
    let design = rack(
        json!([
            {"at": 5, "part": {"kind": "rack-panel", "units": 3},
             "rails": [{"rail": [{"row": ["plant/R/X1", "plant/R/X2"], "ends": "both"}]}]},
            {"at": 7, "part": {"kind": "rack-shelf", "units": 1},
             "stacks": [{"stack": ["plant/R/M1", "plant/R/M2"]}]},
        ]),
        json!([{"at": 12, "instance": "plant/R/Q1"}]),
    );
    let (_, findings) = laid_out(&design);
    assert_eq!(
        said(&findings, "rack-units", "#units"),
        (Outcome::Fail, "front-U5 and front-U7 both take U7".into())
    );
    let design = rack(
        json!([{"at": 5, "part": {"kind": "rack-din-panel", "units": 3, "rails": [mm(80.0)]},
            "rails": [{"rail": [{"row": ["plant/R/X1"], "ends": "both"}]},
                      {"rail": [{"row": ["plant/R/X2"], "ends": "both"}]}]}]),
        json!([]),
    );
    let wired = conductors(&design).unwrap();
    let error = arrange(&design, &wired, RACK).unwrap().unwrap_err();
    assert_eq!(
        error.0,
        "front-U5: 2 rails and ducts are stated, and rack-din-panel has 1 rail mounts"
    );
}

/// The `pub` items each file of this crate declares.
fn public(source: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in source.lines() {
        let Some(rest) = line.strip_prefix("pub ") else {
            continue;
        };
        let mut words = rest.split(|c: char| !(c.is_alphanumeric() || c == '_'));
        let (Some(kind), Some(name)) = (words.next(), words.find(|w| !w.is_empty())) else {
            continue;
        };
        if ["fn", "struct", "enum", "const", "type", "mod"].contains(&kind) {
            names.insert(name.to_owned());
        }
    }
    names
}

/// The rack is laid out from the plate surface the rest of the crate makes
/// public, so it can move to a crate of its own on top of one that holds
/// that surface; and the cabinet's code does not use the rack.
#[test]
fn the_rack_uses_only_the_plate_surface() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let read = |file: &str| std::fs::read_to_string(src.join(file)).unwrap();
    let rack = read("rack.rs");
    assert!(
        !rack.contains("super::"),
        "the rack names the crate as crate::"
    );
    // Every name the rack takes from the crate, with the file it is in.
    let mut used: Vec<(String, String)> = vec![];
    for (at, _) in rack.match_indices("crate::") {
        let rest = &rack[at + "crate::".len()..];
        let (module, rest) = match rest.split_once("::") {
            Some((m, r)) if ["solve", "tables", "faces", "scene"].contains(&m) => (m, r),
            _ => ("lib", rest),
        };
        let names: Vec<&str> = match rest.strip_prefix('{') {
            Some(list) => list.split('}').next().unwrap().split(',').collect(),
            None => vec![rest
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .next()
                .unwrap()],
        };
        for name in names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
            used.push((format!("{module}.rs"), name.to_owned()));
        }
    }
    assert!(!used.is_empty());
    let hidden: Vec<String> = (used.iter())
        .filter(|(file, name)| !public(&read(file)).contains(name))
        .map(|(file, name)| format!("{name} in {file}"))
        .collect();
    assert!(
        hidden.is_empty(),
        "the rack reaches past the surface: {hidden:?}"
    );
    for file in ["lib.rs", "solve.rs", "faces.rs", "scene.rs", "tables.rs"] {
        assert!(!read(file).contains("rack::"), "{file} uses the rack");
    }
}

#[test]
fn a_rack_stands_in_space_as_its_elevation_places_it() {
    let design = placed();
    let (rack, _) = laid_out(&design);
    let scene = pf_cabinet::rack::scene(&design, &rack, &Default::default());
    assert_eq!(scene.assembly, RACK);
    // Every placed part is one box, the instance it is; the scene's frame
    // is z up and y back from the front posts.
    let at = |path: &str| {
        let item = (scene.items.iter())
            .find(|i| i.instance.as_deref() == Some(path))
            .unwrap_or_else(|| panic!("{path} is not in the scene"));
        [item.transform[12], item.transform[13], item.transform[14]]
    };
    for part in ["X1", "X2", "M1", "M2", "Q1"] {
        at(&format!("{RACK}/{part}"));
    }
    // The device on the rear posts reaches 200 mm forward from them.
    assert!(close(at("plant/R/Q1")[1], 400.0 - 200.0));
    // M2 stands on M1, on the shelf at the bottom of U9.
    assert!(close(at("plant/R/M1")[2], 8.0 * U));
    assert!(close(at("plant/R/M2")[2], 8.0 * U + 20.0));
    // The blocks state no depth: drawn nominally, and said.
    assert_eq!(
        scene.notes,
        ["X1, X2 state no depth, and are drawn 20 mm deep"]
    );
}
