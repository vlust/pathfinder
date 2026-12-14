use pf_aspects::{conductors, Finding, Outcome};
use std::collections::BTreeMap;

use pf_cabinet::{annotate, arrange, mounted, Arrangement, Layout, TOOL};
use pf_ir::{Connection, Design, End, Instance, InstanceKind, Net, Port, Provenance};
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
        io: vec![],
    });
}

/// A component with pins on nets of the cabinet, made on first use, and a
/// part that states a width when one is given, and a height of 60 mm with it.
fn part(design: &mut Design, path: &str, pins: &[(&str, &str)], width: Option<f64>) {
    let parent = path.rsplit_once('/').unwrap().0;
    let mut instance = Instance::new(path, Some(parent), InstanceKind::Component);
    let stated = match width {
        Some(width) => json!({"kind": "block", "width": {"value": width, "unit": "mm"},
            "height": {"value": 60, "unit": "mm"}}),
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

/// A conductor of the cabinet from pin `a` to pin `b`, by their ids under
/// the cabinet: `b`'s net joins `a`'s, as a sheet's free pin joins the net
/// at the other end.
fn wire(design: &mut Design, name: &str, a: &str, b: &str, length: Option<f64>) {
    let (a, b) = (format!("{CAB}/{a}"), format!("{CAB}/{b}"));
    let net = |pin: &str| {
        design
            .ports
            .iter()
            .find(|p| p.id == pin)
            .unwrap()
            .net
            .clone()
    };
    let (on, from) = (net(&a), net(&b));
    if on != from {
        for port in &mut design.ports {
            if port.net == from {
                port.net = on.clone();
            }
        }
        design.nets.retain(|n| n.id != from);
    }
    let mut connection = Connection::new(CAB, name, &on, "conductor", End::Port(a), End::Port(b));
    if let Some(length) = length {
        connection
            .attributes
            .insert("length".into(), json!({"value": length, "unit": "mm"}));
    }
    design.connections.push(connection);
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
    wire(&mut design, "W1", "X1.1:2", "K1:p", Some(180.0));
    wire(&mut design, "W2", "X1.2:2", "K1:n", Some(140.0));
    wire(&mut design, "W3", "X1.3:2", "K2:1", None);
    wire(&mut design, "W4", "X1.1:2", "X1.3:1", Some(130.0));
    design.validate().unwrap();
    design
}

const BRACKET: &str = "@hardware/test.star:BRACKET";
const RAIL: &str = "@hardware/test.star:RAIL";
const DUCT: &str = "@hardware/test.star:DUCT";

/// The library parts the test layout names, as a reader resolves them.
fn parts() -> BTreeMap<String, Value> {
    let mm = |v: f64| json!({"value": v, "unit": "mm"});
    BTreeMap::from([
        (
            BRACKET.into(),
            json!({"kind": "end-bracket", "mpn": "B1", "width": mm(10.0), "height": mm(50.0)}),
        ),
        (
            RAIL.into(),
            json!({"kind": "din-rail", "mpn": "R35", "width": mm(35.0)}),
        ),
        (
            DUCT.into(),
            json!({"kind": "wiring-duct", "mpn": "D40", "width": mm(40.0)}),
        ),
    ])
}

fn file(edit: &dyn Fn(&mut Value)) -> Result<Layout, pf_cabinet::LayoutError> {
    let mut file = json!({"assembly": "CAB-1", "units": "mm",
        "panel": {"width": 600, "height": 400},
        "rails": {
            "R1": {"part": RAIL, "at": [50, 100], "length": 500, "holds": ["K1", "K2"]},
            "R2": {"part": RAIL, "at": [50, 200], "length": 500, "holds": ["X1.1", "X1.2", "X1.3"]}},
        "ducts": {"D1": {"part": DUCT, "from": [0, 150], "to": [600, 150]}}});
    edit(&mut file);
    Layout::parse(&file.to_string())
}

fn arranged(design: &Design, layout: &Layout) -> (Arrangement, Vec<Finding>) {
    arrange(design, &conductors(design).unwrap(), CAB, layout, &parts()).unwrap()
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
    // Nothing on a rail is given an offset: each part starts where the one
    // before it ends, and is drawn about its centre at the size it states.
    let k2 = &cab.placed["plant/CAB/K2"];
    assert_eq!(
        (k2.at, k2.offset, k2.width, k2.height, k2.rail.as_deref()),
        (
            [100.0, 100.0],
            Some(44.0),
            Some(12.0),
            Some(60.0),
            Some("R1")
        )
    );
    assert_eq!(cab.rails["R1"].holds, ["plant/CAB/K1", "plant/CAB/K2"]);
    assert_eq!(
        cab.rails["R1"].profile, 35.0,
        "a rail's profile is its part's width"
    );
    assert_eq!(
        (cab.rails["R1"].used, cab.rails["R2"].used),
        (Some(56.0), Some(15.6))
    );
    assert_eq!(cab.ducts["D1"].width, 40.0, "a duct's width is its part's");
    assert_eq!(
        said(&findings, "rail-fill:plant/CAB#R1"),
        (
            Outcome::Pass,
            "rail R1 holds 2 parts in 56 mm of 500 mm".into()
        )
    );
    assert_eq!(
        said(&findings, "panel-fit:plant/CAB"),
        (
            Outcome::Pass,
            "5 parts, 2 rails and 1 duct fit the 600 × 400 mm panel without overlapping".into()
        )
    );
    // Hardware the layout does not mention is real and has no position.
    assert_eq!(
        cab.unplaced,
        ["plant/CAB/ENCLOSURE"],
        "a wire is not placed; it is routed"
    );

    // A wire goes to the duct, along it and out again, between two rails
    // and between neighbours on one alike.
    let length = |wire: &str| {
        cab.estimates
            .iter()
            .find(|e| e.conductor == format!("{CAB}/connection:{wire}"))
            .unwrap()
            .length
    };
    assert!((length("W1") - 119.4).abs() < 1e-9);
    assert!((length("W2") - 114.2).abs() < 1e-9);
    assert!((length("W4") - 110.4).abs() < 1e-9);
    assert_eq!(
        said(&findings, "conductor-length:plant/CAB/connection:W1"),
        (
            Outcome::Pass,
            "W1 is 180 mm and has 119.4 mm to cover between X1.1 and K1: 60.6 mm to spare".into()
        )
    );
    // A stated length is a constraint, and one the layout cannot meet fails.
    let near = file(&|f| f["rails"]["R2"]["at"] = json!([50, 260])).unwrap();
    let (_, findings) = arranged(&design, &near);
    assert_eq!(
        said(&findings, "conductor-length:plant/CAB/connection:W2"),
        (
            Outcome::Fail,
            "W2 is 140 mm and has 174.2 mm to cover between X1.2 and K1: 34.2 mm short".into()
        )
    );
}

#[test]
fn a_wire_runs_from_part_to_duct_along_it_and_out_to_the_other_part() {
    let design = cabinet();
    let (cab, _) = arranged(&design, &file(&|_| {}).unwrap());
    let estimate = |wire: &str| {
        cab.estimates
            .iter()
            .find(|e| e.conductor == format!("{CAB}/connection:{wire}"))
            .unwrap()
            .clone()
    };
    // X1.1 stands on R2 at y 200 and K1 on R1 at y 100; the duct runs
    // between them at y 150.
    let w1 = estimate("W1");
    assert_eq!(
        w1.route,
        [[52.6, 200.0], [52.6, 150.0], [72.0, 150.0], [72.0, 100.0]]
    );
    assert_eq!(w1.ducts, ["D1"]);
    let long: f64 = w1
        .route
        .windows(2)
        .map(|w| (w[0][0] - w[1][0]).abs() + (w[0][1] - w[1][1]).abs())
        .sum();
    assert!(
        (long - w1.length).abs() < 1e-9,
        "the route is as long as the estimate"
    );
    // Between neighbours on one rail it still runs in the duct: out,
    // along and back.
    let w4 = estimate("W4");
    assert_eq!(w4.ducts, ["D1"]);
    assert_eq!(
        w4.route,
        [[52.6, 200.0], [52.6, 150.0], [63.0, 150.0], [63.0, 200.0]]
    );
}

#[test]
fn a_wire_reaches_its_duct_without_crossing_another() {
    let design = cabinet();
    // R2 moves below a second duct, with a third standing between the two
    // at the left: X1.1 is below D2, and K1 above D1.
    let layout = file(&|f| {
        f["rails"]["R2"]["at"] = json!([50, 330]);
        f["ducts"]["D2"] = json!({"part": DUCT, "from": [0, 270], "to": [600, 270]});
        f["ducts"]["D3"] = json!({"part": DUCT, "from": [20, 150], "to": [20, 270]});
    })
    .unwrap();
    let (cab, _) = arranged(&design, &layout);
    let w1 = cab
        .estimates
        .iter()
        .find(|e| e.conductor.ends_with("W1"))
        .unwrap();
    // Straight up across D2 into D1 would be shorter; the wire goes into
    // D2, along it and up D3 to D1 instead.
    assert_eq!(
        w1.route,
        [
            [52.6, 330.0],
            [52.6, 270.0],
            [20.0, 270.0],
            [20.0, 150.0],
            [72.0, 150.0],
            [72.0, 100.0]
        ]
    );
    assert_eq!(w1.ducts, ["D2", "D3", "D1"]);
    assert!((w1.length - 314.6).abs() < 1e-9, "{}", w1.length);
}

#[test]
fn a_wire_lands_on_the_terminal_its_part_draws_at_the_bodys_size() {
    let mut design = cabinet();
    // K1 draws its front at its own 44 × 60 mm, terminal p 10 mm in from
    // its top left corner.
    design.types.insert(
        "relay".into(),
        json!({"representations": {"test.front": {"width": 44, "height": 60,
            "regions": [{"id": "p", "port": "p", "shape": "circle", "cx": 10, "cy": 10, "r": 2}]}}}),
    );
    let k1 = design
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/CAB/K1")
        .unwrap();
    k1.ty = Some("relay".into());
    k1.aspects.insert(
        "presentation".into(),
        json!({"representations": ["test.front"]}),
    );
    let (cab, _) = arranged(&design, &file(&|_| {}).unwrap());
    let w1 = cab
        .estimates
        .iter()
        .find(|e| e.conductor.ends_with("W1"))
        .unwrap();
    // K1's left edge is at 50 and its top at 70.
    assert_eq!(*w1.route.last().unwrap(), [60.0, 80.0]);
    assert!((w1.length - 127.4).abs() < 1e-9, "{}", w1.length);
    // Its other terminal draws no opening, so W2 lands on its centre.
    let w2 = cab
        .estimates
        .iter()
        .find(|e| e.conductor.ends_with("W2"))
        .unwrap();
    assert_eq!(*w2.route.last().unwrap(), [72.0, 100.0]);
}

#[test]
fn a_wire_with_no_stated_length_takes_the_one_its_layout_estimates() {
    let mut design = cabinet();
    let (cab, findings) = arranged(&design, &file(&|_| {}).unwrap());
    assert_eq!(
        said(&findings, "conductor-length:plant/CAB/connection:W3"),
        (
            Outcome::Pass,
            "W3 is cut to its run, 137 mm between X1.3 and K2 on the layout".into()
        )
    );
    annotate(&mut design, std::slice::from_ref(&cab));
    let wire = |design: &Design, name: &str| {
        let id = format!("{CAB}/connection:{name}");
        design
            .connections
            .iter()
            .find(|c| c.id == id)
            .unwrap()
            .clone()
    };
    let w3 = wire(&design, "W3");
    assert_eq!(
        w3.attributes["length"],
        json!({"value": 137.0, "unit": "mm"})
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
        said(&findings, "conductor-length:plant/CAB/connection:W3"),
        (
            Outcome::Pass,
            "W3 is cut to its run, 137 mm between X1.3 and K2 on the layout".into()
        )
    );
    // Move the rail and build again: the old value is forgotten first.
    design.clear_derived(TOOL);
    let moved = file(&|f| f["rails"]["R2"]["at"] = json!([50, 220])).unwrap();
    let (cab, _) = arranged(&design, &moved);
    annotate(&mut design, &[cab]);
    assert_eq!(
        wire(&design, "W3").attributes["length"],
        json!({"value": 157.0, "unit": "mm"})
    );
}

/// W3 made a cord of a type sold in `lengths`, in mm.
fn corded(lengths: &[f64]) -> Design {
    let mut design = cabinet();
    let sold: Vec<Value> = (lengths.iter())
        .map(|l| json!({"length": {"value": l, "unit": "mm"}, "part": {"kind": "patch-cord", "mpn": format!("P-{l}")}}))
        .collect();
    let face = json!({"name": "RJ45", "family": "8P8C"});
    design.types.insert(
        "t.Patch".into(),
        json!({"by": "cord", "cord": {"ends": [face, face],
            "category": {"name": "Cat.5e", "mbit": 1000}, "shielded": true, "sold": sold}}),
    );
    let w3 = (design.connections.iter_mut())
        .find(|c| c.id.ends_with("connection:W3"))
        .unwrap();
    w3.by = "cord".into();
    w3.ty = Some("t.Patch".into());
    w3.aspects
        .insert("part".into(), json!({"kind": "patch-cord"}));
    design
}

#[test]
fn a_cord_takes_the_shortest_length_it_is_sold_in_that_covers_its_run() {
    let mut design = corded(&[100.0, 500.0, 200.0]);
    let (cab, findings) = arranged(&design, &file(&|_| {}).unwrap());
    assert_eq!(
        said(&findings, "conductor-length:plant/CAB/connection:W3"),
        (
            Outcome::Pass,
            "W3 is bought as 200 mm, the shortest it is sold in that covers its run of 137 mm between X1.3 and K2"
                .into()
        )
    );
    annotate(&mut design, std::slice::from_ref(&cab));
    let w3 = (design.connections.iter())
        .find(|c| c.id.ends_with("connection:W3"))
        .unwrap();
    assert_eq!(
        w3.attributes["length"],
        json!({"value": 200.0, "unit": "mm"})
    );
    assert_eq!(
        w3.provenance["length"],
        Provenance::Derived { tool: TOOL.into() }
    );
    // The bill buys it as the part of that length.
    assert_eq!(pf_aspects::billed(&design, w3).unwrap()["mpn"], "P-200");

    // Sold no longer than the run, it takes no length, and says so.
    let mut design = corded(&[100.0]);
    let (cab, findings) = arranged(&design, &file(&|_| {}).unwrap());
    assert_eq!(
        said(&findings, "conductor-length:plant/CAB/connection:W3"),
        (
            Outcome::Fail,
            "W3 has 137 mm to cover between X1.3 and K2, and the longest it is sold in is 100 mm"
                .into()
        )
    );
    annotate(&mut design, &[cab]);
    let w3 = (design.connections.iter())
        .find(|c| c.id.ends_with("connection:W3"))
        .unwrap();
    assert!(!w3.attributes.contains_key("length"));
}

#[test]
fn what_a_layout_does_not_say_is_reported_and_never_guessed() {
    let design = cabinet();
    // A part with no stated width leaves the rail's fill unknown, and where
    // what follows it sits.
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
            "K2 is on rail R1 and its part states no width, so what follows it is not placed where it is".into()
        )
    );
    assert_eq!(
        said(&findings, "panel-fit:plant/CAB"),
        (
            Outcome::Insufficient,
            "K2 states no width or height, so whether everything fits the panel without overlapping is not known".into()
        )
    );
    // A rail too short for what it holds.
    let (_, findings) = arranged(
        &design,
        &file(&|f| f["rails"]["R1"]["length"] = json!(50)).unwrap(),
    );
    assert_eq!(
        said(&findings, "rail-fill:plant/CAB#R1"),
        (
            Outcome::Fail,
            "what rail R1 holds ends 56 mm along it, with K2, and the rail is 50 mm long: 6 mm too \
             much; its parts take 56 mm: move a part to another rail, or lengthen the rail in the \
             layout file"
                .into()
        )
    );
    // A duct where the parts are, and a rail past the edge of the plate.
    let (_, findings) = arranged(
        &design,
        &file(&|f| {
            f["ducts"]["D1"]["from"] = json!([0, 120]);
            f["ducts"]["D1"]["to"] = json!([600, 120]);
            f["rails"]["R2"]["length"] = json!(600);
        })
        .unwrap(),
    );
    assert_eq!(
        said(&findings, "panel-fit:plant/CAB"),
        (
            Outcome::Fail,
            "rail R2 by 50 mm reaches past the right edge of the 600 × 400 mm panel; rail R2 runs \
             from 50 mm to 650 mm on a plate 600 mm wide: move them in the layout file, or a wider \
             plate; K1 overlaps duct D1 by 30 mm; K2 overlaps duct D1 by 12 mm; rail R1 overlaps \
             duct D1 by 17.5 mm"
                .into()
        )
    );
    // A wire to a part with no position has no length to cover yet.
    let partial = file(&|f| f["rails"]["R1"]["holds"] = json!(["K1"])).unwrap();
    let (cab, findings) = arranged(&design, &partial);
    assert_eq!(cab.unplaced, ["plant/CAB/ENCLOSURE", "plant/CAB/K2"]);
    assert_eq!(
        said(&findings, "conductor-length:plant/CAB/connection:W3"),
        (
            Outcome::Insufficient,
            "end b of W3 lands on nothing the layout places, so its length is not estimated".into()
        )
    );
    assert!(cab
        .estimates
        .iter()
        .all(|e| e.conductor != "plant/CAB/connection:W3"));
}

#[test]
fn mounting_hardware_is_placed_by_the_layout_and_billed_to_its_assembly() {
    let design = cabinet();
    let layout = file(&|f| {
        f["rails"]["R1"]["holds"] = json!([{"part": BRACKET}, "K1", "K2", {"gap": 5},
            {"part": BRACKET, "name": "EB2"}]);
    })
    .unwrap();
    assert_eq!(
        layout.references(),
        [BRACKET, DUCT, RAIL].map(String::from).into()
    );
    let (cab, findings) = arranged(&design, &layout);
    // A bracket takes rail like any part, and what follows it moves along.
    assert_eq!(cab.placed["plant/CAB/K1"].offset, Some(10.0));
    assert_eq!(
        cab.rails["R1"].holds,
        ["R1.1", "plant/CAB/K1", "plant/CAB/K2", "EB2"]
    );
    let eb2 = cab.items.iter().find(|item| item.id == "EB2").unwrap();
    assert_eq!((eb2.offset, eb2.at), (71.0, [126.0, 100.0]));
    assert_eq!(
        said(&findings, "rail-fill:plant/CAB#R1").1,
        "rail R1 holds 4 parts in 81 mm of 500 mm"
    );
    // On the bill: each rail and duct by its cut length, each bracket where it sits.
    let bill = mounted(&cab);
    let line = |mpn: &str| bill.iter().find(|line| line.part["mpn"] == mpn).unwrap();
    assert_eq!(
        (line("R35").at.clone(), line("R35").lengths.clone()),
        (
            vec!["rail R1".to_owned(), "rail R2".to_owned()],
            vec![500.0, 500.0]
        )
    );
    assert_eq!(line("D40").lengths, [600.0]);
    assert_eq!(
        line("B1").at,
        ["R1.1 on rail R1 at 0 mm", "EB2 on rail R1 at 71 mm"]
    );
    assert!(line("B1").lengths.is_empty());
    // A part the reader did not resolve is refused, never drawn as nothing.
    let error = arrange(
        &design,
        &conductors(&design).unwrap(),
        CAB,
        &layout,
        &BTreeMap::new(),
    )
    .unwrap_err()
    .0;
    assert!(error.contains("was not resolved"), "{error}");
}

#[test]
fn a_part_mounted_into_placed_parts_is_where_they_are() {
    let mut design = cabinet();
    // A two-way bridge in the shafts of X1.1 and X1.2: every pin of it is
    // joined by mounting.
    part(
        &mut design,
        "plant/CAB/BR",
        &[("1", "j1"), ("2", "j2")],
        None,
    );
    design.instances.last_mut().unwrap().ty = Some("test.Bridge".into());
    design
        .types
        .insert("test.Bridge".into(), json!({"construction": ["1", "2"]}));
    // Each block's shaft is joined by mounting as well; K1's clamp shares
    // j1, as a feed would, and holds no bridge.
    design
        .types
        .insert("test.Shafted".into(), json!({"construction": ["j"]}));
    for (block, on) in [("X1.1", "j1"), ("X1.2", "j2")] {
        let instance = design
            .instances
            .iter_mut()
            .find(|i| i.path == format!("{CAB}/{block}"));
        instance.unwrap().ty = Some("test.Shafted".into());
        design.ports.push(pf_ir::Port {
            id: format!("{CAB}/{block}:j"),
            instance: format!("{CAB}/{block}"),
            name: "j".into(),
            domain: "electrical".into(),
            net: format!("{CAB}/net:{on}"),
        });
    }
    design.ports.push(pf_ir::Port {
        id: format!("{CAB}/K1:feed"),
        instance: format!("{CAB}/K1"),
        name: "feed".into(),
        domain: "electrical".into(),
        net: format!("{CAB}/net:j1"),
    });
    let (cab, findings) = arranged(&design, &file(&|_| {}).unwrap());
    let bridge = &cab.placed["plant/CAB/BR"];
    assert_eq!(bridge.on, ["plant/CAB/X1.1", "plant/CAB/X1.2"]);
    assert!((bridge.at[0] - 55.2).abs() < 1e-9 && bridge.at[1] == 200.0);
    assert!((bridge.width.unwrap() - 10.4).abs() < 1e-9);
    assert!(!cab.unplaced.contains(&"plant/CAB/BR".to_owned()));
    // It sits in its hosts, so it overlaps nothing.
    assert_eq!(said(&findings, "panel-fit:plant/CAB").0, Outcome::Pass);
    assert_eq!(bridge.stand_off, None);

    // Seat a two-way jumper on the two slots, without taking any rail
    // length away from the next terminal. The slots are 3 mm above centre.
    let mm = |value: f64| json!({"unit": "mm", "value": value});
    for instance in &mut design.instances {
        match instance.path.as_str() {
            "plant/CAB/BR" => {
                instance.aspects.insert(
                    "part".into(),
                    json!({
                        "kind": "jumper", "ways": 2, "pitch": mm(5.2),
                        "width": mm(8.6), "height": mm(4.0), "depth": mm(19.0),
                    }),
                );
            }
            "plant/CAB/X1.1" | "plant/CAB/X1.2" => {
                instance.aspects.get_mut("part").unwrap()["jumper_slot"] =
                    json!([mm(33.0), mm(32.5)]);
            }
            _ => {}
        }
    }
    let (seated, _) = arranged(&design, &file(&|_| {}).unwrap());
    let jumper = &seated.placed["plant/CAB/BR"];
    assert_eq!(jumper.stand_off, Some(13.5));
    assert_eq!(jumper.at, [bridge.at[0], 197.0]);
    assert_eq!(
        seated.placed["plant/CAB/X1.3"],
        cab.placed["plant/CAB/X1.3"]
    );
    let scene = pf_cabinet::scene::cabinet(&design, &seated, &BTreeMap::new());
    let body = scene
        .items
        .iter()
        .find(|i| i.instance.as_deref() == Some("plant/CAB/BR"))
        .unwrap();
    // Front depth includes the 7.5 mm rail. This fixture has no STEP model.
    assert_eq!(body.transform[13], -40.0);
    // A block between the hosts breaks the pitch. Never stretch a bar over it.
    let split = file(&|v| v["rails"]["R2"]["holds"] = json!(["X1.1", "X1.3", "X1.2"])).unwrap();
    let (apart, _) = arranged(&design, &split);
    assert_eq!(apart.placed["plant/CAB/BR"].stand_off, None);
    let scene = pf_cabinet::scene::cabinet(&design, &apart, &BTreeMap::new());
    assert!(!scene
        .items
        .iter()
        .any(|i| i.instance.as_deref() == Some("plant/CAB/BR")));
}

#[test]
fn placing_one_child_places_only_it_and_a_nested_assembly_is_one_object() {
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
    let layout = Layout::parse(
        &json!({"units": "mm", "placements": {
        "K1": {"at": [0, 0], "rotation": 90}, "BANK/X7": {"at": [10, 0]}, "PCB": {"at": [50, 0]}}})
        .to_string(),
    )
    .unwrap();
    let (cab, _) = arranged(&design, &layout);
    assert_eq!(cab.placed["plant/CAB/K1"].rotation, Some(90.0));
    // Placing one child of a module does not place the others. A nested
    // assembly is one object here, and what is in it is its own layout's.
    assert!(cab.unplaced.contains(&"plant/CAB/BANK/X8".to_owned()));
    assert!(!cab
        .unplaced
        .iter()
        .any(|path| path.starts_with("plant/CAB/PCB")));
    let placed =
        Layout::parse(&json!({"units": "mm", "placements": {"BANK": {"at": [0, 0]}}}).to_string())
            .unwrap();
    assert!(!arranged(&design, &placed)
        .0
        .unplaced
        .iter()
        .any(|path| path.contains("BANK")));
    // This crate lays out cabinets; a board is not one.
    let refused = arrange(&design, &[], "plant/CAB/PCB", &layout, &BTreeMap::new()).unwrap_err();
    assert!(
        refused
            .0
            .contains("plant/CAB/PCB is a board, and this crate lays out cabinets"),
        "{refused}"
    );
}

#[test]
fn a_layout_that_does_not_read_or_does_not_fit_is_refused() {
    let refused = |edit: &dyn Fn(&mut Value)| file(edit).unwrap_err().0;
    assert!(refused(&|f| f["units"] = json!("in")).contains("a layout is measured, in mm"));
    assert!(refused(&|f| f["sections"] = json!([])).contains("unknown field `sections`"));
    assert!(refused(&|f| {
        f.as_object_mut().unwrap().remove("units");
    })
    .contains("missing field `units`"));
    // A position on a rail follows from what comes before it; it is not stated.
    assert!(
        refused(&|f| f["placements"] = json!({"K1": {"rail": "R1", "offset": 0}}))
            .contains("unknown field `offset`")
    );
    assert!(
        refused(&|f| f["placements"] = json!({"K1": {"at": [0, 0]}}))
            .contains("K1 is placed and already named in this layout")
    );
    assert!(refused(&|f| f["rails"]["R1"]["length"] = json!(0))
        .contains("rail R1 needs a position and a positive length"));
    assert!(
        refused(&|f| f["rails"]["R1"]["holds"] = json!([{"gap": 0}]))
            .contains("a gap on rail R1 needs a positive length")
    );
    assert!(refused(&|f| f["rails"]["R1"]["part"] = json!("NS35"))
        .contains("rail R1: \"NS35\" names no library part"));
    assert!(refused(&|f| f["ducts"]["D1"]["width"] = json!(40))
        .contains("duct D1 has a part and a width; its width is its part's"));

    let design = cabinet();
    let found = conductors(&design).unwrap();
    let unfit = |edit: &dyn Fn(&mut Value)| {
        arrange(&design, &found, CAB, &file(edit).unwrap(), &parts())
            .unwrap_err()
            .0
    };
    assert_eq!(
        unfit(&|f| f["assembly"] = json!("OTHER")),
        "the layout is for \"OTHER\", and plant/CAB is \"CAB-1\""
    );
    // A layout serves every configuration of its sheet, so placing what
    // this build left out is not an error. It is said, and the rest stands.
    let partial = file(&|f| {
        f["placements"] = json!({"K9": {"at": [0, 0]}});
        f["rails"]["R2"]["holds"] = json!(["X1.1", "X1.9", "X1.2", "X1.3"]);
    })
    .unwrap();
    let (cab, _) = arrange(&design, &found, CAB, &partial, &parts()).unwrap();
    assert_eq!(
        cab.absent,
        [
            "X1.9 is on rail R2, and plant/CAB does not contain it",
            "K9 is placed, and plant/CAB does not contain it"
        ]
    );
    assert_eq!(cab.placed.len(), 5);
    assert!(arrange(
        &design,
        &found,
        "plant/CAB/K1",
        &file(&|_| {}).unwrap(),
        &parts()
    )
    .unwrap_err()
    .0
    .contains("is not an assembly"));
}

/// The cabinet with a panel stated on it and a layout policy: K1 and K2 on
/// one rail, a gap, then the strip on another with its family's end cover.
fn with_panel(rails: Value, plate: Option<Value>) -> Design {
    let mut design = cabinet();
    let mm = |v: f64| json!({"value": v, "unit": "mm"});
    let mut params = json!({"rails": rails});
    if let Some(plate) = plate {
        params["plate"] = plate;
    }
    let cab = design.instances.iter_mut().find(|i| i.path == CAB).unwrap();
    cab.aspects.insert(
        "requirements".into(),
        json!([{"check": "panel", "at": ["plant/CAB/K1"], "params": params}]),
    );
    cab.aspects.insert(
        "layout".into(),
        json!({"rail": {"kind": "din-rail", "mpn": "R35", "width": mm(35.0)},
               "duct": {"kind": "wiring-duct", "mpn": "D40", "width": mm(40.0)},
               "end": {"kind": "end-bracket", "mpn": "B1", "width": mm(10.0), "height": mm(50.0)},
               "gap": mm(10.0), "clearance": mm(10.0), "margin": mm(30.0), "spare": 0.2}),
    );
    // The strip's family names the cover that closes a row of it.
    for block in ["X1.1", "X1.2", "X1.3"] {
        let i = design
            .instances
            .iter_mut()
            .find(|i| i.path == format!("{CAB}/{block}"))
            .unwrap();
        i.ty = Some("t.Block".into());
    }
    design.types.insert(
        "t.Block".into(),
        json!({"accessories": {"end-cover": {"kind": "end-cover", "mpn": "C2", "width": mm(2.0), "height": mm(48.0)}}}),
    );
    design
}

fn solved(design: &Design) -> (Arrangement, Vec<Finding>, Layout) {
    let (layout, parts) = pf_cabinet::solve::solve(design, CAB).unwrap().unwrap();
    let (cab, findings) =
        arrange(design, &conductors(design).unwrap(), CAB, &layout, &parts).unwrap();
    (cab, findings, layout)
}

#[test]
fn a_panel_the_sheet_states_is_built_exactly_and_only_the_millimetres_are_derived() {
    let rails = json!([
        {"rail": [{"row": ["plant/CAB/K1", "plant/CAB/K2"], "ends": "right"}]},
        {"gap": {"value": 20, "unit": "mm"}},
        {"rail": [{"row": ["plant/CAB/X1.1"], "ends": "both"},
                  {"row": ["plant/CAB/X1.2", "plant/CAB/X1.3"], "ends": "none"}]}]);
    let design = with_panel(rails.clone(), None);
    let (cab, findings, layout) = solved(&design);
    assert_eq!(layout.source.as_deref(), Some(pf_cabinet::solve::SOLVED));
    // Rows in the order stated, closed by brackets where the row says and by
    // the family's cover after its last block; two rows with nothing between
    // them keep the policy's gap.
    assert_eq!(
        cab.rails["R1"].holds,
        ["plant/CAB/K1", "plant/CAB/K2", "R1.1"]
    );
    assert_eq!(
        cab.rails["R2"].holds,
        [
            "R2.1",
            "plant/CAB/X1.1",
            "R2.2",
            "R2.3",
            "plant/CAB/X1.2",
            "plant/CAB/X1.3",
            "R2.4"
        ]
    );
    assert_eq!(
        cab.placed["plant/CAB/X1.2"].offset,
        Some(10.0 + 5.2 + 2.0 + 10.0 + 10.0)
    );
    // Along: the longest rail is 66 mm, and a fifth of every rail is spare.
    // A duct runs down each side, and a rail starts the clearance beside it.
    assert_eq!(cab.rails["R1"].length, 82.5);
    assert_eq!(cab.rails["R1"].at[0], 40.0 + 10.0);
    // Down: a duct, each rail as close under it as its tallest part allows,
    // the stated gap between rails, and a duct below the last; the side
    // ducts join the first to the last.
    assert_eq!(
        (cab.rails["R1"].at[1], cab.rails["R2"].at[1]),
        (80.0, 220.0)
    );
    assert_eq!(cab.ducts.len(), 5);
    let sides: Vec<_> = (cab.ducts.values())
        .filter(|d| d.from[0] == d.to[0])
        .map(|d| (d.from, d.to))
        .collect();
    assert_eq!(
        sides,
        [
            ([20.0, 20.0], [20.0, 280.0]),
            ([162.5, 20.0], [162.5, 280.0])
        ]
    );
    assert_eq!(
        cab.panel.as_ref().map(|p| (p.width, p.height)),
        Some((182.5, 300.0))
    );
    assert!(
        cab.unplaced == ["plant/CAB/ENCLOSURE"],
        "only what the panel leaves out"
    );
    assert_eq!(said(&findings, "panel-fit:plant/CAB").0, Outcome::Pass);
    // On the bill: the policy's rail, duct and brackets, and the cover.
    let bill = mounted(&cab);
    let line = |mpn: &str| bill.iter().find(|l| l.part["mpn"] == mpn).unwrap();
    assert_eq!(line("B1").at.len(), 3);
    assert_eq!(
        line("C2").at,
        ["R2.2 on rail R2 at 15.2 mm", "R2.4 on rail R2 at 47.6 mm"]
    );
    assert_eq!(line("R35").lengths, [82.5, 82.5]);

    // A plate the sheet fixes sets the rails' length and the plate's height.
    let fixed = with_panel(
        rails.clone(),
        Some(json!({"width": {"value": 300, "unit": "mm"},
        "height": {"value": 400, "unit": "mm"}})),
    );
    let (cab, _, _) = solved(&fixed);
    assert_eq!(cab.rails["R1"].length, 200.0);
    assert_eq!(
        cab.panel.as_ref().map(|p| (p.width, p.height)),
        Some((300.0, 400.0))
    );

    // With no plate stated, the enclosure's own mounting panel is the plate.
    let mut boxed = with_panel(rails, None);
    let cab = boxed.instances.iter_mut().find(|i| i.path == CAB).unwrap();
    let mm = |v: f64| json!({"value": v, "unit": "mm"});
    let stated = cab.aspects.get_mut("requirements").unwrap();
    stated.as_array_mut().unwrap().push(json!({
        "check": "enclosure", "at": ["plant/CAB/K1"],
        "params": {"part": {"kind": "enclosure", "width": mm(300.0), "height": mm(400.0), "depth": mm(200.0),
            "mounting_panel": {"kind": "mounting-plate", "width": mm(250.0), "height": mm(350.0)}},
            "faces": {}}}));
    let (cab, _, _) = solved(&boxed);
    assert_eq!(
        cab.panel.as_ref().map(|p| (p.width, p.height)),
        Some((250.0, 350.0))
    );
    assert_eq!(cab.rails["R1"].length, 150.0);
}

#[test]
fn a_panel_places_only_its_own_parts_and_a_sheet_without_one_has_none() {
    assert!(pf_cabinet::solve::solve(&cabinet(), CAB).is_none());
    let outside = with_panel(
        json!([{"rail": [{"row": ["plant/OTHER/X9"], "ends": "both"}]}]),
        None,
    );
    let error = pf_cabinet::solve::solve(&outside, CAB)
        .unwrap()
        .unwrap_err()
        .0;
    assert_eq!(
        error,
        "the panel places plant/OTHER/X9, which is not part of plant/CAB"
    );
    let twice = with_panel(
        json!([{"rail": [{"row": ["plant/CAB/K1"], "ends": "both"}]},
               {"rail": [{"row": ["plant/CAB/K1"], "ends": "both"}]}]),
        None,
    );
    let error = pf_cabinet::solve::solve(&twice, CAB)
        .unwrap()
        .unwrap_err()
        .0;
    assert!(
        error.contains("K1 is on rail R2 and already named"),
        "{error}"
    );
}

/// The cabinet with its panel and an enclosure: K2 on the door, a gland on
/// the bottom, in an enclosure of the size given.
fn with_enclosure(width: f64) -> Design {
    let rails = json!([
        {"rail": [{"row": ["plant/CAB/K1"], "ends": "both"}]},
        {"rail": [{"row": ["plant/CAB/X1.1", "plant/CAB/X1.2", "plant/CAB/X1.3"], "ends": "both"}]}]);
    let mut design = with_panel(rails, None);
    let mm = |v: f64| json!({"value": v, "unit": "mm"});
    let k2 = design
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/CAB/K2")
        .unwrap();
    k2.aspects.insert(
        "part".into(),
        json!({"kind": "button", "width": mm(30.0), "height": mm(46.0)}),
    );
    let gland = json!({"kind": "cable-gland", "mpn": "G20", "front": [mm(27.8), mm(27.8)]});
    let enclosure = json!({"check": "enclosure", "at": ["plant/CAB/K2"], "params": {
        "part": {"kind": "enclosure", "mpn": "E1", "width": mm(width), "height": mm(600.0), "depth": mm(210.0)},
        "faces": {"door": [{"row": ["plant/CAB/K2"]}], "bottom": [{"row": [{"part": gland}, {"part": gland}]}]}}});
    let cab = design.instances.iter_mut().find(|i| i.path == CAB).unwrap();
    cab.aspects
        .get_mut("requirements")
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(enclosure);
    design
}

#[test]
fn an_enclosure_places_what_is_on_its_faces_and_a_wire_to_one_has_a_length() {
    let design = with_enclosure(600.0);
    let (cab, findings, _) = solved(&design);
    let enclosure = cab.enclosure.as_ref().unwrap();
    // The door is the enclosure's width and height, the bottom its width
    // and depth; each row starts at the policy's margin.
    assert_eq!(enclosure.faces["door"].size, [600.0, 600.0]);
    assert_eq!(enclosure.faces["bottom"].size, [600.0, 210.0]);
    let k2 = &enclosure.faces["door"].items[0];
    assert_eq!((k2.id.as_str(), k2.at), ("plant/CAB/K2", [45.0, 53.0]));
    let glands = &enclosure.faces["bottom"].items;
    assert!((glands[1].at[0] - glands[0].at[0] - (27.8 + 10.0)).abs() < 1e-9);
    // On the door, so on no rail and not unplaced.
    assert!(
        !cab.unplaced.iter().any(|p| p == "plant/CAB/K2"),
        "{:?}",
        cab.unplaced
    );
    assert_eq!(
        said(&findings, "enclosure:plant/CAB#enclosure").0,
        Outcome::Pass
    );
    // A wire from the plate to the door has a length: across the plate, and
    // the enclosure's depth.
    let w3 = cab
        .estimates
        .iter()
        .find(|e| e.conductor.ends_with("W3"))
        .unwrap();
    assert_eq!(w3.to, "plant/CAB/K2");
    assert!(w3.length > 210.0, "{}", w3.length);
    // The enclosure and the glands are on the bill, where each is.
    let bill = mounted(&cab);
    let gland = bill.iter().find(|line| line.part["mpn"] == "G20").unwrap();
    assert_eq!(gland.at.len(), 2);
    assert!(bill
        .iter()
        .any(|line| line.part["mpn"] == "E1" && line.at == ["enclosure"]));
}

#[test]
fn a_face_its_parts_do_not_fit_is_a_finding_and_they_are_still_drawn() {
    // 100 mm wide: the door's row takes 30 mm and two 30 mm margins, the
    // bottom's two glands and their gap and margins 125.6 mm.
    let design = with_enclosure(100.0);
    let (cab, findings, _) = solved(&design);
    let (outcome, message) = said(&findings, "enclosure:plant/CAB#enclosure");
    assert_eq!(outcome, Outcome::Fail);
    assert_eq!(
        message,
        "row 1 of the bottom takes 125.6 mm with its margins, and the bottom is 100 mm wide: 25.6 mm \
         too much; it holds 30 mm margin, bottom:1.1 27.8 mm, 10 mm, bottom:1.2 27.8 mm, 30 mm margin: \
         move a part to another row of the Face, or an enclosure with a wider bottom"
    );
    assert_eq!(cab.enclosure.unwrap().faces["bottom"].items.len(), 2);

    // Rows down a face that take more than it has say what adds up.
    let mut design = with_enclosure(600.0);
    let gland = json!({"part": {"kind": "cable-gland", "mpn": "G20",
        "front": [{"value": 27.8, "unit": "mm"}, {"value": 27.8, "unit": "mm"}]}});
    let cab = design.instances.iter_mut().find(|i| i.path == CAB).unwrap();
    let requirements = cab.aspects.get_mut("requirements").unwrap();
    let enclosure = (requirements.as_array_mut().unwrap().iter_mut())
        .find(|r| r["check"] == "enclosure")
        .unwrap();
    enclosure["params"]["faces"]["bottom"] = json!([{"row": [gland]},
        {"gap": {"value": 100, "unit": "mm"}}, {"row": [gland]}, {"row": [gland]}]);
    let (_, findings, _) = solved(&design);
    // A stated Gap stands in place of the policy's gap between two rows.
    assert_eq!(
        said(&findings, "enclosure:plant/CAB#enclosure").1,
        "the bottom's rows take 253.4 mm with its margins, and it is 210 mm tall: 43.4 mm too much; \
         from the top, 30 mm margin, row 1 27.8 mm (bottom:1.1 the tallest), Gap 100 mm, row \
         2 27.8 mm (bottom:2.1 the tallest), 10 mm, row 3 27.8 mm (bottom:3.1 the tallest), 30 mm \
         margin: move a part into a row with room, take out a Gap, or an enclosure with a taller \
         bottom"
    );
}

#[test]
fn a_gap_in_a_row_on_a_face_is_the_space_there_so_columns_line_up() {
    let mut design = with_enclosure(600.0);
    let mm = |v: f64| json!({"value": v, "unit": "mm"});
    let gland =
        json!({"part": {"kind": "cable-gland", "mpn": "G20", "front": [mm(27.8), mm(27.8)]}});
    let cab = design.instances.iter_mut().find(|i| i.path == CAB).unwrap();
    let requirements = cab.aspects.get_mut("requirements").unwrap();
    let enclosure = (requirements.as_array_mut().unwrap().iter_mut())
        .find(|r| r["check"] == "enclosure")
        .unwrap();
    // A row's first gland after the margin and a Gap, its second a stated
    // 50 mm on, in place of the policy's 10; the row below, its own.
    enclosure["params"]["faces"]["bottom"] = json!([
        {"row": [{"gap": mm(20.0)}, gland, {"gap": mm(50.0)}, gland]},
        {"row": [gland, gland]}]);
    let (cab, findings, _) = solved(&design);
    let glands = &cab.enclosure.as_ref().unwrap().faces["bottom"].items;
    let x: Vec<f64> = glands
        .iter()
        .map(|g| (g.at[0] * 10.0).round() / 10.0)
        .collect();
    assert_eq!(x, [63.9, 141.7, 43.9, 81.7]);
    assert_eq!(glands[1].id, "bottom:1.2");
    assert_eq!(
        said(&findings, "enclosure:plant/CAB#enclosure").0,
        Outcome::Pass
    );
}

/// The cabinet with K1 a switch whose shaft comes out of its front, in an
/// enclosure whose door is `distance` from the plate and 2 mm thick, and a
/// handle on its door `door` describes.
fn with_switch(door: Value, distance: f64) -> Design {
    let mut design = with_enclosure(600.0);
    let mm = |v: f64| json!({"value": v, "unit": "mm"});
    let k1 = design
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/CAB/K1")
        .unwrap();
    k1.aspects.insert(
        "part".into(),
        json!({"kind": "switch-disconnector", "width": mm(35.0), "height": mm(68.0), "depth": mm(56.0),
               "shaft": {"pf": "shaft", "at": [mm(17.5), mm(34.0), mm(56.15)], "axis": [0.0, 0.0, 1.0],
                         "size": mm(6.0)}}),
    );
    let cab = design.instances.iter_mut().find(|i| i.path == CAB).unwrap();
    let requirements = cab.aspects.get_mut("requirements").unwrap();
    let enclosure = (requirements.as_array_mut().unwrap().iter_mut())
        .find(|r| r["check"] == "enclosure")
        .unwrap();
    enclosure["params"]["part"]["installation_depth"] = mm(distance);
    enclosure["params"]["part"]["door_thickness"] = mm(2.0);
    enclosure["params"]["faces"]["door"] = door;
    design
}

/// A 65 mm square handle with its shaft in its middle, 14 mm behind the
/// door, that takes 6 mm shafts 120, 160, 180 and 250 mm long and of them
/// 31 to 48 mm more than from its switch's front to the door's outside.
fn handle() -> Value {
    let mm = |v: f64| json!({"value": v, "unit": "mm"});
    let shaft = |length: f64| {
        json!({"kind": "handle-shaft", "mpn": format!("S{length}"), "length": mm(length),
        "size": mm(6.0)})
    };
    json!({"kind": "door-handle", "mpn": "H65", "width": mm(65.0), "height": mm(65.0), "depth": mm(48.0),
           "behind": mm(14.0),
           "shaft": {"pf": "shaft", "at": [mm(32.5), mm(32.5)], "axis": [0.0, 0.0, 1.0], "size": mm(6.0),
                     "overlap": {"least": mm(31.0), "most": mm(48.0)}},
           "shafts": [shaft(250.0), shaft(120.0), shaft(160.0), shaft(180.0)]})
}

#[test]
fn a_handle_through_its_switch_stands_where_the_shaft_meets_the_door_on_the_shortest_shaft_that_serves(
) {
    let door = json!([{"through": {"switch": "plant/CAB/K1", "handle": handle()}}, {"row": ["plant/CAB/K2"]}]);
    let design = with_switch(door, 200.0);
    let (cab, findings, _) = solved(&design);
    let enclosure = cab.enclosure.as_ref().unwrap();
    let plate = cab.panel.as_ref().unwrap();
    let k1 = &cab.placed["plant/CAB/K1"];
    // The shaft comes out 17.5 mm from K1's left and 34 mm above its
    // bottom; the plate is centred in the enclosure, and the door, closed,
    // is in front of it as seen from outside.
    let shaft = [
        (600.0 - plate.width) / 2.0 + k1.at[0] - 35.0 / 2.0 + 17.5,
        (600.0 - plate.height) / 2.0 + k1.at[1] + 68.0 / 2.0 - 34.0,
    ];
    let on_door = (enclosure.faces["door"].items.iter())
        .find(|i| i.turns.as_deref() == Some("plant/CAB/K1"))
        .unwrap();
    assert!((on_door.at[0] - shaft[0]).abs() < 1e-9 && (on_door.at[1] - shaft[1]).abs() < 1e-9);
    // On a 7.5 mm rail, its front 63.65 mm out of the plate; the door's
    // outside 202 mm: 138.35 mm between, so a shaft 169.35 to 186.35 mm
    // long, the 180 mm one.
    let used = &enclosure.shafts[0];
    assert_eq!((used.length, used.out), (Some(180.0), 63.65));
    let (outcome, message) = said(&findings, "door-handle:plant/CAB#handle:K1");
    assert_eq!(outcome, Outcome::Pass, "{message}");
    assert!(
        message.contains("so its shaft is 169.4 mm to 186.4 mm long: it takes S180, 180 mm long"),
        "{message}"
    );
    // Handle and shaft are on the bill.
    let bill = mounted(&cab);
    assert!(bill
        .iter()
        .any(|l| l.part["mpn"] == "H65" && l.at[0].starts_with("handle of K1 on the door")));
    assert!(bill
        .iter()
        .any(|l| l.part["mpn"] == "S180" && l.at[0].starts_with("shaft of K1")));

    // A door no shaft it takes serves; a shaft the sheet states is held
    // against the range.
    let door = json!([{"through": {"switch": "plant/CAB/K1", "handle": handle()}}]);
    let (_, findings, _) = solved(&with_switch(door, 400.0));
    let (outcome, message) = said(&findings, "door-handle:plant/CAB#handle:K1");
    assert_eq!(outcome, Outcome::Fail);
    assert!(
        message
            .ends_with("the handle takes shafts of 120 mm, 160 mm, 180 mm, 250 mm: none of them"),
        "{message}"
    );
    let stated = handle()["shafts"][0].clone();
    let door =
        json!([{"through": {"switch": "plant/CAB/K1", "handle": handle(), "shaft": stated}}]);
    let (_, findings, _) = solved(&with_switch(door, 200.0));
    let (outcome, message) = said(&findings, "door-handle:plant/CAB#handle:K1");
    assert_eq!(outcome, Outcome::Fail);
    assert!(
        message.ends_with("and it is S250, 250 mm long"),
        "{message}"
    );

    // A plate set at a depth, 210 to 260 mm from the door's inside: the
    // door's outside is 148.35 to 198.35 mm from K1's front, so a shaft
    // 179.35 to 246.35 mm long; the 180 mm one serves with the door's
    // outside 148.35 to 149 mm from K1's front, and the plate is set so.
    let door = json!([{"through": {"switch": "plant/CAB/K1", "handle": handle()}}]);
    let mut design = with_switch(door, 0.0);
    let cab = design.instances.iter_mut().find(|i| i.path == CAB).unwrap();
    let requirements = cab.aspects.get_mut("requirements").unwrap();
    let enclosure = (requirements.as_array_mut().unwrap().iter_mut())
        .find(|r| r["check"] == "enclosure")
        .unwrap();
    enclosure["params"]["part"]["installation_depth"] =
        json!([{"value": 210.0, "unit": "mm"}, {"value": 260.0, "unit": "mm"}]);
    let (cab, findings, _) = solved(&design);
    let (outcome, message) = said(&findings, "door-handle:plant/CAB#handle:K1");
    assert_eq!(outcome, Outcome::Pass, "{message}");
    assert!(
        message.contains(
            "the door's outside is 148.4 mm to 198.4 mm from K1's front: the enclosure's installation depth \
             210 mm to 260 mm, as its plate is set, and its door 2 mm, so its shaft is 179.4 mm to 246.4 mm long: \
             it takes S180, 180 mm long; the plate is set so the door's outside is 148.4 mm to 149 mm from it"
        ),
        "{message}"
    );
    assert_eq!(cab.enclosure.as_ref().unwrap().shafts[0].distance, 148.35);
}

/// `with_switch`'s cabinet in an enclosure the plate's size, 168.8 by 288
/// mm, so a point of the door is the point of the plate behind it.
fn fitted_switch(door: Value, distance: f64) -> Design {
    let mut design = with_switch(door, distance);
    let cab = design.instances.iter_mut().find(|i| i.path == CAB).unwrap();
    let requirements = cab.aspects.get_mut("requirements").unwrap();
    let enclosure = (requirements.as_array_mut().unwrap().iter_mut())
        .find(|r| r["check"] == "enclosure")
        .unwrap();
    enclosure["params"]["part"]["width"] = json!({"value": 168.8, "unit": "mm"});
    enclosure["params"]["part"]["height"] = json!({"value": 288, "unit": "mm"});
    design
}

#[test]
fn a_handle_that_overlaps_a_door_part_or_reaches_into_a_part_beneath_it_is_a_finding() {
    // K1's shaft is at 77.5, 84 on the plate, and so on the door: the
    // handle covers 45 to 110 across and 51.5 to 116.5 down. K2, the first
    // row's, would cover 30 to 60 and 30 to 76: it goes on past the
    // handle, the policy's 10 mm clear of it, which this door is too
    // narrow for, and the finding says by how much.
    let door = json!([{"row": ["plant/CAB/K2"]}, {"through": {"switch": "plant/CAB/K1", "handle": handle()}}]);
    let (cab, findings, _) = solved(&fitted_switch(door.clone(), 200.0));
    let items = &cab.enclosure.as_ref().unwrap().faces["door"].items;
    assert_eq!(items[1].at, [77.5, 84.0]);
    assert_eq!(items[0].at, [135.0, 53.0]);
    assert_eq!(
        said(&findings, "enclosure:plant/CAB#enclosure"),
        (
            Outcome::Fail,
            "row 1 of the door takes 180 mm with its margins, and the door is 168.8 mm wide: 11.2 mm \
             too much; it holds 30 mm margin, 90 mm round the handle H65, K2 30 mm, 30 mm margin: \
             move a part to another row of the Face, or an enclosure with a wider door"
                .to_owned()
        )
    );
    // On a door wide enough, the row stands round the handle and nothing
    // overlaps; the plate, centred behind it, moves the handle 15.6 mm.
    let mut wide = fitted_switch(door, 200.0);
    let cab = wide.instances.iter_mut().find(|i| i.path == CAB).unwrap();
    let requirements = cab.aspects.get_mut("requirements").unwrap();
    let enclosure = (requirements.as_array_mut().unwrap().iter_mut())
        .find(|r| r["check"] == "enclosure")
        .unwrap();
    enclosure["params"]["part"]["width"] = json!({"value": 200, "unit": "mm"});
    let (cab, findings, _) = solved(&wide);
    assert_eq!(
        said(&findings, "enclosure:plant/CAB#enclosure").0,
        Outcome::Pass
    );
    let items = &cab.enclosure.as_ref().unwrap().faces["door"].items;
    assert_eq!(items[0].at, [150.6, 53.0]);

    // K2 moved down over X1's blocks by Gaps, reaching 50 mm behind a
    // door 100 mm from the plate; the blocks, 60 mm deep on their 7.5 mm
    // rail, stand 67.5 mm out of it. The handle reaches 14 mm behind the
    // door, over its own switch and nothing else.
    let gap = |v: f64| json!({"gap": {"value": v, "unit": "mm"}});
    let door = json!([gap(155.0), {"row": [gap(17.6), "plant/CAB/K2"]},
        {"through": {"switch": "plant/CAB/K1", "handle": handle()}}]);
    let mut design = fitted_switch(door, 100.0);
    for (block, depth) in [("X1.1", 60.0), ("X1.2", 60.0), ("X1.3", 60.0), ("K2", 70.0)] {
        let i = design
            .instances
            .iter_mut()
            .find(|i| i.path == format!("{CAB}/{block}"))
            .unwrap();
        let part = i.aspects.get_mut("part").unwrap();
        part["depth"] = json!({"value": depth, "unit": "mm"});
        if block == "K2" {
            part["behind"] = json!({"value": 50, "unit": "mm"});
            part["height"] = json!({"value": 46, "unit": "mm"});
            part["width"] = json!({"value": 30, "unit": "mm"});
        }
    }
    let (_, findings, _) = solved(&design);
    let (outcome, message) = said(&findings, "door-clearance:plant/CAB#door-clearance");
    assert_eq!(outcome, Outcome::Fail, "{message}");
    assert!(
        message.starts_with(
            "with the door closed, K2 reaches 50 mm behind the door, to 50 mm from the plate, and X1.1 \
             beneath it stands 67.5 mm out of the plate: 17.5 mm into it"
        ),
        "{message}"
    );
    assert!(message.ends_with("the door's inside is 100 mm from the plate: the enclosure's installation depth 100 mm and its door 2 mm"), "{message}");

    // A door far enough off clears it, and says by how much.
    let door = json!([gap(155.0), {"row": [gap(17.6), "plant/CAB/K2"]}]);
    let mut far = fitted_switch(door, 200.0);
    for i in far
        .instances
        .iter_mut()
        .filter(|i| i.path.ends_with("K2") || i.path.contains("X1."))
    {
        let part = i.aspects.get_mut("part").unwrap();
        part["depth"] = json!({"value": 60, "unit": "mm"});
        if i.path.ends_with("K2") {
            part["behind"] = json!({"value": 50, "unit": "mm"});
        }
    }
    let (_, findings, _) = solved(&far);
    let (outcome, message) = said(&findings, "door-clearance:plant/CAB#door-clearance");
    assert_eq!(outcome, Outcome::Pass, "{message}");
    assert!(
        message.contains("K2 the closest, 82.5 mm clear of X1.1"),
        "{message}"
    );
}

#[test]
fn a_handle_a_row_places_is_held_against_its_switchs_shaft() {
    let door = json!([{"row": [{"part": handle()}]}]);
    let (_, findings, _) = solved(&with_switch(door, 200.0));
    let found: Vec<&Finding> = findings
        .iter()
        .filter(|f| f.check == "door-handle")
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].outcome, Outcome::Fail, "{}", found[0].message);
    assert!(
        found[0]
            .message
            .contains("place it Through(k1, handle), which stands it there"),
        "{}",
        found[0].message
    );
}

/// Give a part of the cabinet a `mount`.
fn mount(design: &mut Design, path: &str, mount: Value) {
    let instance = (design.instances.iter_mut())
        .find(|i| i.path == format!("{CAB}/{path}"))
        .unwrap();
    instance.aspects.insert("mount".into(), mount);
}

#[test]
fn a_part_sits_on_its_rail_at_its_line_and_one_on_a_wall_is_never_on_a_rail() {
    // K2 is 60 mm tall and its rail runs across it 20 mm above its bottom:
    // it reaches 40 mm above the rail and 20 mm below, so its middle is
    // 10 mm above the rail. K1 states no mount and is centred on it.
    let mut design = cabinet();
    mount(
        &mut design,
        "K2",
        json!({"on": "rail", "line": {"value": 20, "unit": "mm"}}),
    );
    let (cab, _) = arranged(&design, &file(&|_| {}).unwrap());
    assert_eq!(cab.placed["plant/CAB/K1"].at[1], 100.0);
    assert_eq!(cab.placed["plant/CAB/K2"].at[1], 90.0);

    // A solved panel keeps the rail as far below the duct above it as the
    // part reaching farthest above the rail needs: K2's 40 mm, not 30.
    let rails = json!([{"rail": [{"row": ["plant/CAB/K1", "plant/CAB/K2"], "ends": "none"}]}]);
    let mut panel = with_panel(rails, None);
    mount(
        &mut panel,
        "K2",
        json!({"on": "rail", "line": {"value": 20, "unit": "mm"}}),
    );
    let (cab, _, _) = solved(&panel);
    assert_eq!(cab.rails["R1"].at[1], 40.0 + 10.0 + 40.0);

    // A part screwed to a wall cannot be listed on a rail.
    mount(&mut design, "K1", json!({"on": "wall"}));
    let refused = arrange(
        &design,
        &conductors(&design).unwrap(),
        CAB,
        &file(&|_| {}).unwrap(),
        &parts(),
    )
    .unwrap_err();
    assert_eq!(
        refused.0,
        "K1 is on rail R1, and it mounts on a wall; place it on the plate"
    );
}

#[test]
fn a_part_screwed_to_the_plate_takes_its_place_in_the_panels_order() {
    // The blocks on a rail, then a band of the plate: K1, 20 mm, K2, both
    // screwed to it.
    let rails = json!([
        {"rail": [{"row": ["plant/CAB/X1.1", "plant/CAB/X1.2", "plant/CAB/X1.3"], "ends": "both"}]},
        {"plate": [{"row": ["plant/CAB/K1"], "ends": "both"},
                   {"gap": {"value": 20, "unit": "mm"}},
                   {"row": ["plant/CAB/K2"], "ends": "both"}]}]);
    let mut design = with_panel(rails.clone(), None);
    for part in ["K1", "K2"] {
        mount(&mut design, part, json!({"on": "wall"}));
    }
    let (cab, findings, layout) = solved(&design);
    // Across: each part where the one before it ends, from the clearance
    // beside the side duct; the band is 76 mm, the longest, with a fifth
    // spare. Down: a duct, the rail, a duct, the band centred on its line
    // as far below the duct as its 60 mm parts need, and a duct below.
    assert_eq!(layout.placements["K1"].at, [50.0 + 22.0, 200.0]);
    assert_eq!(
        layout.placements["K2"].at,
        [50.0 + 44.0 + 20.0 + 6.0, 200.0]
    );
    assert_eq!(cab.rails["R1"].at[1], 80.0);
    assert_eq!(cab.rails["R1"].length, 95.0);
    assert_eq!(
        cab.panel.as_ref().map(|p| (p.width, p.height)),
        Some((195.0, 280.0))
    );
    let k1 = &cab.placed["plant/CAB/K1"];
    assert_eq!((k1.rail.as_ref(), k1.width), (None, Some(44.0)));
    assert!(
        cab.unplaced == ["plant/CAB/ENCLOSURE"],
        "{:?}",
        cab.unplaced
    );
    assert_eq!(said(&findings, "panel-fit:plant/CAB").0, Outcome::Pass);
    // A wire to a part on the plate runs in the ducts as any other.
    let w1 = cab
        .estimates
        .iter()
        .find(|e| e.conductor.ends_with("W1"))
        .unwrap();
    assert_eq!(w1.to, "plant/CAB/K1");
    assert!(!w1.ducts.is_empty());

    // On a plate too narrow for it, K2 stands in the side duct: a finding,
    // and still placed.
    let mut narrow = with_panel(
        rails.clone(),
        Some(
            json!({"width": {"value": 150, "unit": "mm"}, "height": {"value": 300, "unit": "mm"}}),
        ),
    );
    for part in ["K1", "K2"] {
        mount(&mut narrow, part, json!({"on": "wall"}));
    }
    let (cab, findings, _) = solved(&narrow);
    let (outcome, message) = said(&findings, "panel-fit:plant/CAB");
    assert_eq!(outcome, Outcome::Fail);
    assert!(
        message.contains("K2 overlaps duct D5 by 12 mm"),
        "{message}"
    );
    assert!(cab.placed.contains_key("plant/CAB/K2"));

    // A part that snaps onto a rail goes on a rail.
    let mut on_rail = with_panel(rails, None);
    mount(
        &mut on_rail,
        "K2",
        json!({"on": "rail", "line": {"value": 20, "unit": "mm"}}),
    );
    let error = pf_cabinet::solve::solve(&on_rail, CAB)
        .unwrap()
        .unwrap_err()
        .0;
    assert_eq!(
        error,
        "K2 is on the plate, and it snaps onto a rail; put it in a Rail(...)"
    );
}

#[test]
fn a_panel_that_states_its_ducts_has_them_there_and_the_policy_lays_none() {
    let mm = |v: f64| json!({"value": v, "unit": "mm"});
    let wide = json!({"kind": "wiring-duct", "mpn": "D60", "width": mm(60.0)});
    // One duct, between the two rails: none above the first or below the
    // last, and with one duct across, none down the sides, so a rail runs
    // from the margin.
    let rails = json!([
        {"rail": [{"row": ["plant/CAB/K1", "plant/CAB/K2"], "ends": "none"}]},
        {"duct": wide},
        {"rail": [{"row": ["plant/CAB/X1.1", "plant/CAB/X1.2", "plant/CAB/X1.3"], "ends": "none"}]}]);
    let (cab, findings, _) = solved(&with_panel(rails, None));
    assert_eq!(cab.ducts.len(), 1);
    let d1 = &cab.ducts["D1"];
    assert_eq!(
        (d1.part.as_ref().unwrap()["mpn"].clone(), d1.from[1]),
        (json!("D60"), 110.0)
    );
    assert_eq!(cab.rails["R1"].at, [30.0, 40.0]);
    assert_eq!(cab.rails["R2"].at[1], 180.0);
    assert_eq!(cab.panel.as_ref().unwrap().height, 220.0);
    assert_eq!(said(&findings, "panel-fit:plant/CAB").0, Outcome::Pass);
    let bill = mounted(&cab);
    assert!(bill.iter().any(|l| l.part["mpn"] == "D60"));
    assert!(!bill.iter().any(|l| l.part["mpn"] == "D40"));

    // Two stated ducts: the policy's duct runs down each side between them.
    let rails = json!([
        {"duct": wide},
        {"rail": [{"row": ["plant/CAB/K1", "plant/CAB/K2"], "ends": "none"}]},
        {"rail": [{"row": ["plant/CAB/X1.1"], "ends": "none"}]},
        {"duct": wide}]);
    let (cab, _, _) = solved(&with_panel(rails, None));
    let sides: Vec<_> = (cab.ducts.values())
        .filter(|d| d.from[0] == d.to[0])
        .map(|d| d.part.as_ref().unwrap()["mpn"].clone())
        .collect();
    assert_eq!(sides, [json!("D40"), json!("D40")]);
    assert_eq!(cab.rails["R1"].at[0], 40.0 + 10.0);

    // A duct whose part states no width takes no place on the plate.
    let rails = json!([{"duct": {"kind": "wiring-duct"}},
                       {"rail": [{"row": ["plant/CAB/K1"], "ends": "none"}]}]);
    let error = pf_cabinet::solve::solve(&with_panel(rails, None), CAB)
        .unwrap()
        .unwrap_err()
        .0;
    assert_eq!(
        error,
        "a Duct's part states no width, so how much plate it takes is not known"
    );
}
