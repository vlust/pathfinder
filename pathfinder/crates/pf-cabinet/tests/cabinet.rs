use pf_assemblies::{conductors, Finding, Outcome};
use pf_cabinet::{annotate, arrange, Arrangement, Layout, TOOL};
use pf_ir::{Design, Instance, InstanceKind, Net, Port, Provenance};
use serde_json::{json, Value};

const CAB: &str = "plant/CAB";

fn module(design: &mut Design, path: &str, aspects: Value) {
    let parent = path.rsplit_once('/').unwrap().0;
    let mut instance = Instance::new(path, Some(parent), InstanceKind::Module);
    instance.aspects = serde_json::from_value(aspects).unwrap();
    design.instances.push(instance);
}

fn net(design: &mut Design, owner: &str, name: &str, ports: &[&str]) {
    design.nets.push(Net {
        id: format!("{owner}/net:{name}"),
        owner: owner.into(),
        domain: "electrical".into(),
        class: None,
        name: name.into(),
        origin: None,
        ports: ports.iter().map(|p| format!("{owner}:{p}")).collect(),
        when: None,
    });
}

/// A component with pins on nets of the cabinet, made on first use, and a
/// part that states a width when one is given.
fn part(design: &mut Design, path: &str, pins: &[(&str, &str)], width: Option<f64>) {
    let parent = path.rsplit_once('/').unwrap().0;
    let mut instance = Instance::new(path, Some(parent), InstanceKind::Component);
    let stated = match width {
        Some(width) => json!({"kind": "block", "width": {"value": width, "unit": "mm"}}),
        None => json!({"kind": "block"}),
    };
    instance.aspects.insert("part".into(), stated);
    design.instances.push(instance);
    for (name, on) in pins {
        let id = format!("{CAB}/net:{on}");
        if !design.nets.iter().any(|net| net.id == id) {
            net(design, CAB, on, &[]);
        }
        design.ports.push(Port {
            id: format!("{path}:{name}"),
            instance: path.into(),
            name: (*name).into(),
            domain: "electrical".into(),
            net: id,
        });
    }
}

fn wire(design: &mut Design, path: &str, a: &str, b: &str, length: Option<f64>) {
    part(design, path, &[("a", a), ("b", b)], None);
    net(design, path, "a", &["a", "b"]);
    let instance = design.instances.last_mut().unwrap();
    instance
        .aspects
        .insert("conductor".into(), json!({"a": "a", "b": "b"}));
    if let Some(length) = length {
        instance
            .attributes
            .insert("length".into(), json!({"value": length, "unit": "mm"}));
    }
}

/// A coupler and a terminal on one rail, three blocks on another, and the
/// wires between them.
fn cabinet() -> Design {
    let mut design = Design::new("plant");
    module(
        &mut design,
        CAB,
        json!({"assembly": {"kind": "cabinet", "name": "CAB-1"}}),
    );
    part(
        &mut design,
        "plant/CAB/K1",
        &[("p", "k1.p"), ("n", "k1.n")],
        Some(44.0),
    );
    part(&mut design, "plant/CAB/K2", &[("1", "k2.1")], Some(12.0));
    part(&mut design, "plant/CAB/X1.1", &[("2", "x1.2")], Some(5.2));
    part(&mut design, "plant/CAB/X1.2", &[("2", "x2.2")], Some(5.2));
    part(
        &mut design,
        "plant/CAB/X1.3",
        &[("1", "x3.1"), ("2", "x3.2")],
        Some(5.2),
    );
    part(&mut design, "plant/CAB/ENCLOSURE", &[], None);
    wire(&mut design, "plant/CAB/W1", "x1.2", "k1.p", Some(180.0));
    wire(&mut design, "plant/CAB/W2", "x2.2", "k1.n", Some(140.0));
    wire(&mut design, "plant/CAB/W3", "x3.2", "k2.1", None);
    wire(&mut design, "plant/CAB/W4", "x1.2", "x3.1", Some(30.0));
    design.validate().unwrap();
    design
}

fn file(edit: &dyn Fn(&mut Value)) -> Result<Layout, pf_cabinet::LayoutError> {
    let mut file = json!({"assembly": "CAB-1", "units": "mm",
        "enclosure": {"width": 600, "height": 400},
        "rails": {"R1": {"at": [50, 100], "length": 500}, "R2": {"at": [50, 200], "length": 500}},
        "ducts": {"D1": {"from": [50, 150], "to": [550, 150], "width": 40}},
        "placements": {
            "K1": {"rail": "R1", "offset": 0}, "K2": {"rail": "R1", "offset": 44},
            "X1.1": {"rail": "R2", "offset": 0}, "X1.2": {"rail": "R2", "offset": 5.2},
            "X1.3": {"rail": "R2", "offset": 10.4}}});
    edit(&mut file);
    Layout::parse(&file.to_string())
}

fn arranged(design: &Design, layout: &Layout) -> (Arrangement, Vec<Finding>) {
    arrange(design, &conductors(design).unwrap(), CAB, layout).unwrap()
}

fn said(findings: &[Finding], id: &str) -> (Outcome, String) {
    let finding = findings
        .iter()
        .find(|f| f.id == id)
        .unwrap_or_else(|| panic!("no finding {id}"));
    (finding.outcome, finding.message.clone())
}

#[test]
fn a_measured_layout_fills_its_rails_and_says_how_far_each_wire_has_to_go() {
    let design = cabinet();
    let (cab, findings) = arranged(&design, &file(&|_| {}).unwrap());
    assert!(cab.measured);
    // A part on a rail is at the rail's start plus its offset, and takes
    // the width its part states.
    let k2 = &cab.placed["plant/CAB/K2"];
    assert_eq!(
        (k2.at, k2.width, k2.rail.as_deref()),
        ([94.0, 100.0], Some(12.0), Some("R1"))
    );
    assert_eq!(cab.rails["R1"].holds, ["plant/CAB/K1", "plant/CAB/K2"]);
    assert_eq!(
        (cab.rails["R1"].used, cab.rails["R2"].used),
        (Some(56.0), Some(15.6))
    );
    assert_eq!(
        said(&findings, "rail-fill:plant/CAB#R1"),
        (
            Outcome::Pass,
            "rail R1 holds 2 parts in 56 mm of 500 mm".into()
        )
    );
    // Hardware the layout does not mention is real and has no position.
    assert_eq!(
        cab.unplaced,
        ["plant/CAB/ENCLOSURE"],
        "a wire is not placed; it is routed"
    );

    // Between two rails a wire goes to the duct, along it and out again.
    // On one rail it goes straight along.
    let length = |wire: &str| {
        cab.estimates
            .iter()
            .find(|e| e.conductor == format!("{CAB}/{wire}"))
            .unwrap()
            .length
    };
    assert_eq!(length("W1"), 100.0);
    assert!((length("W2") - 105.2).abs() < 1e-9);
    assert!((length("W4") - 10.4).abs() < 1e-9);
    assert_eq!(
        said(&findings, "wire-length:plant/CAB/W1"),
        (
            Outcome::Pass,
            "W1 is 180 mm and has 100 mm to cover between X1.1 and K1: 80 mm to spare".into()
        )
    );
    // A stated length is a constraint, and one the layout cannot meet fails.
    let near = file(&|f| f["rails"]["R2"]["at"] = json!([50, 260])).unwrap();
    let (_, findings) = arranged(&design, &near);
    assert_eq!(
        said(&findings, "wire-length:plant/CAB/W2"),
        (
            Outcome::Fail,
            "W2 is 140 mm and has 165.2 mm to cover between X1.2 and K1: 25.2 mm short".into()
        )
    );
}

#[test]
fn a_wire_with_no_stated_length_takes_the_one_its_layout_estimates() {
    let mut design = cabinet();
    let (cab, findings) = arranged(&design, &file(&|_| {}).unwrap());
    assert_eq!(
        said(&findings, "wire-length:plant/CAB/W3"),
        (
            Outcome::NotApplicable,
            "W3 states no length; 133.6 mm between X1.3 and K2 is estimated from the layout".into()
        )
    );
    annotate(&mut design, std::slice::from_ref(&cab));
    let wire =
        |design: &Design, name: &str| design.instance(&format!("{CAB}/{name}")).unwrap().clone();
    let w3 = wire(&design, "W3");
    assert_eq!(
        w3.attributes["length"],
        json!({"value": 133.6, "unit": "mm"})
    );
    assert_eq!(
        w3.provenance["length"],
        Provenance::Derived { tool: TOOL.into() }
    );
    // What the sheet stated stands, and carries no provenance.
    let w1 = wire(&design, "W1");
    assert_eq!(
        w1.attributes["length"],
        json!({"value": 180.0, "unit": "mm"})
    );
    assert!(w1.provenance.is_empty());
    design.validate().unwrap();

    // Read again with the value in place, as a saved build is, the estimate
    // is still an estimate and never a length the sheet stated.
    let (again, findings) = arranged(&design, &file(&|_| {}).unwrap());
    assert_eq!(again.estimates, cab.estimates);
    assert_eq!(
        said(&findings, "wire-length:plant/CAB/W3").0,
        Outcome::NotApplicable
    );
    // Move the rail and build again: the old value is forgotten first.
    design.clear_derived(TOOL);
    let moved = file(&|f| f["rails"]["R2"]["at"] = json!([50, 220])).unwrap();
    let (cab, _) = arranged(&design, &moved);
    annotate(&mut design, &[cab]);
    assert_eq!(
        wire(&design, "W3").attributes["length"],
        json!({"value": 153.6, "unit": "mm"})
    );
}

#[test]
fn what_a_layout_does_not_say_is_reported_and_never_guessed() {
    let design = cabinet();
    // A part with no stated width leaves the rail's fill unknown.
    let mut unsized_ = cabinet();
    unsized_
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/CAB/K2")
        .unwrap()
        .aspects
        .insert("part".into(), json!({"kind": "cap"}));
    let (cab, findings) = arranged(&unsized_, &file(&|_| {}).unwrap());
    assert_eq!(cab.rails["R1"].used, None);
    assert_eq!(
        said(&findings, "rail-fill:plant/CAB#R1"),
        (
            Outcome::Insufficient,
            "K2 is on rail R1 and its part states no width".into()
        )
    );
    // Two parts in one place, and a part past the end of its rail.
    let (_, findings) = arranged(
        &design,
        &file(&|f| f["placements"]["K2"]["offset"] = json!(40)).unwrap(),
    );
    assert_eq!(
        said(&findings, "rail-fill:plant/CAB#R1"),
        (
            Outcome::Fail,
            "on rail R1, K1 is 44 mm wide from 0 mm and K2 starts at 40 mm".into()
        )
    );
    let (_, findings) = arranged(
        &design,
        &file(&|f| f["rails"]["R1"]["length"] = json!(50)).unwrap(),
    );
    assert_eq!(
        said(&findings, "rail-fill:plant/CAB#R1"),
        (
            Outcome::Fail,
            "K2 ends 56 mm along rail R1, which is 50 mm long".into()
        )
    );
    // A wire to a part with no position has no length to cover yet.
    let partial = file(&|f| {
        f["placements"].as_object_mut().unwrap().remove("K2");
    })
    .unwrap();
    let (cab, findings) = arranged(&design, &partial);
    assert_eq!(cab.unplaced, ["plant/CAB/ENCLOSURE", "plant/CAB/K2"]);
    assert_eq!(
        said(&findings, "wire-length:plant/CAB/W3"),
        (
            Outcome::Insufficient,
            "end b of W3 lands on nothing the layout places, so its length is not estimated".into()
        )
    );
    assert!(cab.estimates.iter().all(|e| e.conductor != "plant/CAB/W3"));
}

#[test]
fn a_layout_without_units_orders_a_drawing_and_computes_nothing() {
    let mut design = cabinet();
    module(&mut design, "plant/CAB/BANK", json!({}));
    part(&mut design, "plant/CAB/BANK/X7", &[], None);
    part(&mut design, "plant/CAB/BANK/X8", &[], None);
    module(
        &mut design,
        "plant/CAB/PCB",
        json!({"assembly": {"kind": "board"}}),
    );
    part(&mut design, "plant/CAB/PCB/P1", &[], None);
    let drawing = Layout::parse(
        &json!({"placements": {
        "K1": {"at": [0, 0], "rotation": 90}, "BANK/X7": {"at": [10, 0]}, "PCB": {"at": [50, 0]}}})
        .to_string(),
    )
    .unwrap();
    let (cab, findings) = arranged(&design, &drawing);
    assert!(!cab.measured);
    assert!(findings.is_empty() && cab.estimates.is_empty() && cab.rails.is_empty());
    assert_eq!(cab.placed["plant/CAB/K1"].rotation, Some(90.0));
    // Placing one child of a module does not place the others. A nested
    // assembly is one object here, and what is in it is its own layout's.
    assert!(cab.unplaced.contains(&"plant/CAB/BANK/X8".to_owned()));
    assert!(!cab
        .unplaced
        .iter()
        .any(|path| path.starts_with("plant/CAB/PCB")));
    assert_eq!(
        pf_cabinet::assemblies(&design)
            .iter()
            .map(|i| i.path.as_str())
            .collect::<Vec<_>>(),
        ["plant/CAB", "plant/CAB/PCB"]
    );
    let placed =
        Layout::parse(&json!({"placements": {"BANK": {"at": [0, 0]}}}).to_string()).unwrap();
    assert!(!arranged(&design, &placed)
        .0
        .unplaced
        .iter()
        .any(|path| path.contains("BANK")));
}

#[test]
fn a_layout_that_does_not_read_or_does_not_fit_is_refused() {
    let refused = |edit: &dyn Fn(&mut Value)| file(edit).unwrap_err().0;
    assert!(refused(&|f| f["units"] = json!("in")).contains("a measured layout is in mm"));
    assert!(refused(&|f| f["sections"] = json!([])).contains("unknown field `sections`"));
    assert!(refused(&|f| {
        f.as_object_mut().unwrap().remove("units");
    })
    .contains("an enclosure, a rail or a duct is a dimension"));
    assert!(refused(&|f| f["placements"]["K1"]["rail"] = json!("R9"))
        .contains("K1 is on rail R9, which the layout does not have"));
    assert!(refused(&|f| f["placements"]["K1"] = json!({"rail": "R1"}))
        .contains("either `at` a point or on a `rail` at an `offset`"));
    assert!(
        refused(&|f| f["placements"]["K1"]["at"] = json!([0, 0])).contains("either `at` a point")
    );
    assert!(refused(&|f| f["rails"]["R1"]["length"] = json!(0))
        .contains("rail R1 needs a position and a positive length"));

    let design = cabinet();
    let found = conductors(&design).unwrap();
    let unfit = |edit: &dyn Fn(&mut Value)| {
        arrange(&design, &found, CAB, &file(edit).unwrap())
            .unwrap_err()
            .0
    };
    assert_eq!(
        unfit(&|f| f["assembly"] = json!("OTHER")),
        "the layout is for \"OTHER\", and plant/CAB is \"CAB-1\""
    );
    // A layout serves every configuration of its sheet, so placing what
    // this build left out is not an error. It is said, and the rest stands.
    let partial = file(&|f| f["placements"]["K9"] = json!({"at": [0, 0]})).unwrap();
    let (cab, _) = arrange(&design, &found, CAB, &partial).unwrap();
    assert_eq!(
        cab.absent,
        ["K9 is placed, and plant/CAB does not contain it"]
    );
    assert_eq!(cab.placed.len(), 5);
    assert!(
        arrange(&design, &found, "plant/CAB/K1", &file(&|_| {}).unwrap())
            .unwrap_err()
            .0
            .contains("is not an assembly")
    );
}
