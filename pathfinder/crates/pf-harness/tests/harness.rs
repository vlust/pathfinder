use pf_aspects::{conductors, Finding, Outcome};
use pf_harness::{route, unrouted, Formboard, Harness, MemberKind};
use pf_ir::{Design, Instance, InstanceKind, Net, Port};
use serde_json::{json, Value};

const H: &str = "plant/H";

fn module(design: &mut Design, path: &str, aspects: Value) {
    let parent = path.rsplit_once('/').unwrap().0;
    let mut instance = Instance::new(path, Some(parent), InstanceKind::Module);
    instance.aspects = serde_json::from_value(aspects).unwrap();
    design.instances.push(instance);
}

fn net(design: &mut Design, owner: &str, name: &str, ports: &[&str]) -> String {
    let id = format!("{owner}/net:{name}");
    design.nets.push(Net {
        id: id.clone(),
        owner: owner.into(),
        domain: "electrical".into(),
        class: None,
        name: name.into(),
        origin: None,
        ports: ports.iter().map(|p| format!("{owner}:{p}")).collect(),
    });
    id
}

/// A component with one pin per given net name, each net owned by the
/// harness and made on first use.
fn part(design: &mut Design, path: &str, pins: &[(&str, &str)]) {
    let parent = path.rsplit_once('/').unwrap().0;
    design
        .instances
        .push(Instance::new(path, Some(parent), InstanceKind::Component));
    for (name, on) in pins {
        let id = format!("{H}/net:{on}");
        if !design.nets.iter().any(|net| net.id == id) {
            net(design, H, on, &[]);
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

/// A conductor from net `a` to net `b`, cut to `length` mm when given one.
fn wire(design: &mut Design, path: &str, a: &str, b: &str, length: Option<f64>) {
    part(design, path, &[("a", a), ("b", b)]);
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

/// Three connectors and a splice on one harness, wired as the branched
/// example is: three cuts joined at the splice and three that pass the
/// breakout unchanged.
fn split() -> Design {
    let mut design = Design::new("plant");
    module(
        &mut design,
        H,
        json!({"assembly": {"kind": "harness", "name": "SPLIT"}}),
    );
    part(
        &mut design,
        "plant/H/X1",
        &[("1", "x1.1"), ("2", "x1.2"), ("3", "x1.3"), ("4", "x1.4")],
    );
    part(
        &mut design,
        "plant/H/X2",
        &[("1", "x2.1"), ("2", "x2.2"), ("3", "x2.3")],
    );
    part(&mut design, "plant/H/X3", &[("1", "x3.1"), ("2", "x3.2")]);
    part(
        &mut design,
        "plant/H/SP1",
        &[("1", "sp.1"), ("2", "sp.2"), ("3", "sp.3")],
    );
    net(&mut design, "plant/H/SP1", "1", &["1", "2", "3"]);
    wire(&mut design, "plant/H/W1", "x1.1", "sp.1", Some(700.0));
    wire(&mut design, "plant/H/W2", "sp.2", "x2.1", Some(500.0));
    wire(&mut design, "plant/H/W3", "sp.3", "x3.1", Some(600.0));
    wire(&mut design, "plant/H/W4", "x1.2", "x2.2", Some(1100.0));
    wire(&mut design, "plant/H/W5", "x1.3", "x3.2", Some(900.0));
    wire(&mut design, "plant/H/W6", "x1.4", "x2.3", None);
    design.validate().unwrap();
    design
}

fn board(extra: Value) -> Formboard {
    let mut file = json!({"assembly": "SPLIT", "units": "mm",
        "nodes": {
            "X1": {"instance": "X1", "at": [0, 150], "label": "Controller end"},
            "X2": {"instance": "X2", "at": [760, 60]},
            "X3": {"instance": "X3", "at": [760, 250]},
            "SP1": {"instance": "SP1", "at": [470, 300]},
            "B1": {"at": [420, 150], "label": "Breakout"}},
        "segments": {
            "S1": {"from": "X1", "to": "B1", "length": 600, "label": "Trunk"},
            "S2": {"from": "B1", "to": "X2", "length": 400},
            "S3": {"from": "B1", "to": "X3", "length": 500},
            "S4": {"from": "B1", "to": "SP1", "length": 60}}});
    for (section, records) in extra.as_object().unwrap() {
        for (id, record) in records.as_object().unwrap() {
            file[section][id] = record.clone();
        }
    }
    Formboard::parse(&file.to_string()).unwrap()
}

fn routed(design: &Design, board: &Formboard) -> (Harness, Vec<Finding>) {
    route(design, &conductors(design).unwrap(), H, board).unwrap()
}

fn finding<'a>(findings: &'a [Finding], check: &str, carrier: &str) -> &'a Finding {
    let id = format!("{check}:{H}/{carrier}");
    findings
        .iter()
        .find(|f| f.id == id)
        .unwrap_or_else(|| panic!("no finding {id}"))
}

fn said(findings: &[Finding], check: &str, carrier: &str) -> (Outcome, String) {
    let finding = finding(findings, check, carrier);
    (finding.outcome, finding.message.clone())
}

#[test]
fn a_route_is_derived_from_where_a_conductors_ends_land() {
    let design = split();
    let (harness, findings) = routed(&design, &board(json!({})));
    // No segment was told what it carries. Each wire's ends land on placed
    // hardware, and the board has one run between any two of its nodes.
    let route = |wire: &str| {
        let route = harness
            .routes
            .iter()
            .find(|r| r.carrier == format!("{H}/{wire}"))
            .unwrap();
        (
            route.from.clone().unwrap(),
            route.to.clone().unwrap(),
            route.segments.join(" "),
            route.length,
        )
    };
    assert_eq!(
        route("W1"),
        ("X1".into(), "SP1".into(), "S1 S4".into(), Some(660.0))
    );
    assert_eq!(
        route("W2"),
        ("SP1".into(), "X2".into(), "S4 S2".into(), Some(460.0))
    );
    assert_eq!(
        route("W5"),
        ("X1".into(), "X3".into(), "S1 S3".into(), Some(1100.0))
    );
    assert_eq!(
        harness.segments["S1"].carries,
        ["plant/H/W1", "plant/H/W4", "plant/H/W5", "plant/H/W6"],
        "what a segment carries is an answer, for the drawing"
    );
    assert_eq!(
        harness.segments["S4"].carries,
        ["plant/H/W1", "plant/H/W2", "plant/H/W3"]
    );
    assert_eq!(harness.nodes["X1"].instance.as_deref(), Some("plant/H/X1"));
    assert_eq!(harness.nodes["B1"].instance, None);

    // Cut length is the wire's and routed length is the board's.
    assert_eq!(
        said(&findings, "route-membership", "W1"),
        (
            Outcome::Pass,
            "W1 runs from X1 to SP1 through S1, S4".into()
        )
    );
    assert_eq!(
        said(&findings, "route-length", "W4"),
        (
            Outcome::Pass,
            "W4 is cut 1100 mm and routed 1000 mm: 100 mm to spare".into()
        )
    );
    assert_eq!(
        said(&findings, "route-length", "W5"),
        (
            Outcome::Fail,
            "W5 is cut 900 mm and routed 1100 mm: 200 mm short".into()
        )
    );
    // A wire nobody gave a length is routed all the same; only the cut is
    // missing, and the board cannot supply it.
    assert_eq!(
        said(&findings, "route-length", "W6"),
        (
            Outcome::Insufficient,
            "W6 is routed 1000 mm and has no cut length".into()
        )
    );
    let finding = finding(&findings, "route-length", "W5");
    assert_eq!(finding.subjects, ["plant/H/W5"]);
    assert_eq!(finding.coverage, ["plant/H/W5"]);
    assert!(findings.iter().all(|f| f.check != "route-continuity"));
    assert_eq!(findings.len(), 12);
}

#[test]
fn a_segment_says_what_it_carries_only_to_send_it_another_way() {
    let design = split();
    // A second way from X1 to X2, longer than the trunk and the leg.
    let loop_ = json!({"segments": {"S9": {"from": "X1", "to": "X2", "length": 1500}}});
    let (harness, _) = routed(&design, &board(loop_.clone()));
    let of = |harness: &Harness, wire: &str| {
        let route = harness
            .routes
            .iter()
            .find(|r| r.carrier == format!("{H}/{wire}"))
            .unwrap();
        (route.segments.join(" "), route.length)
    };
    assert_eq!(
        of(&harness, "W4"),
        ("S1 S2".into(), Some(1000.0)),
        "the shorter run"
    );

    let mut sent = loop_.clone();
    sent["segments"]["S9"]["carries"] = json!(["W4"]);
    let (harness, findings) = routed(&design, &board(sent));
    assert_eq!(of(&harness, "W4"), ("S9".into(), Some(1500.0)));
    assert_eq!(
        of(&harness, "W6"),
        ("S1 S2".into(), Some(1000.0)),
        "and nothing else moved"
    );
    assert_eq!(harness.segments["S9"].carries, ["plant/H/W4"]);
    assert_eq!(
        said(&findings, "route-continuity", "W4"),
        (
            Outcome::Pass,
            "W4 is sent through S9, one unbroken run from X1 to X2".into()
        )
    );
    assert_eq!(said(&findings, "route-length", "W4").0, Outcome::Fail);

    // Sent through segments that do not reach, it is not routed at all.
    let broken = json!({"segments": {"S1": {"from": "X1", "to": "B1", "length": 600, "carries": ["W4"]},
        "S3": {"from": "B1", "to": "X3", "length": 500, "carries": ["W4"]}}});
    let (harness, findings) = routed(&design, &board(broken));
    assert_eq!(of(&harness, "W4"), (String::new(), None));
    assert_eq!(
        said(&findings, "route-continuity", "W4"),
        (
            Outcome::Fail,
            "W4 is sent through S1, S3, which is not one unbroken run from X1 to X2".into()
        )
    );
    assert_eq!(
        said(&findings, "route-membership", "W4").0,
        Outcome::Insufficient
    );
    assert_eq!(
        said(&findings, "route-length", "W4").0,
        Outcome::NotApplicable
    );
}

#[test]
fn what_the_board_does_not_say_is_reported_and_never_guessed() {
    let design = split();
    // X3 is not on the board: what lands there is not routed.
    let mut file = serde_json::to_value(board(json!({}))).unwrap();
    file["nodes"].as_object_mut().unwrap().remove("X3");
    file["segments"].as_object_mut().unwrap().remove("S3");
    let without = Formboard::parse(&file.to_string()).unwrap();
    let (harness, findings) = routed(&design, &without);
    assert_eq!(
        said(&findings, "route-membership", "W5"),
        (
            Outcome::Insufficient,
            "end b of W5 lands on nothing the formboard places, so where it runs is not recorded"
                .into()
        )
    );
    assert_eq!(
        said(&findings, "route-length", "W5"),
        (Outcome::NotApplicable, "W5 is not routed".into())
    );
    let route = harness
        .routes
        .iter()
        .find(|r| r.carrier == "plant/H/W5")
        .unwrap();
    assert_eq!(
        (route.from.as_deref(), route.segments.len(), route.cut),
        (None, 0, Some(900.0))
    );

    // Placed, with no segment that reaches it: the board is broken there.
    file["nodes"]["X3"] = json!({"instance": "X3", "at": [1, 1]});
    let (_, findings) = routed(&design, &Formboard::parse(&file.to_string()).unwrap());
    assert_eq!(
        said(&findings, "route-membership", "W5"),
        (
            Outcome::Fail,
            "W5 runs from X1 to X3, and no segments join them".into()
        )
    );

    // A segment nobody measured gives no routed length to compare.
    let unmeasured = json!({"segments": {"S2": {"from": "B1", "to": "X2"}}});
    let (harness, findings) = routed(&design, &board(unmeasured));
    assert_eq!(
        said(&findings, "route-length", "W4"),
        (
            Outcome::Insufficient,
            "W4 runs through S2, which has no length".into()
        )
    );
    assert_eq!(
        harness
            .routes
            .iter()
            .find(|r| r.carrier == "plant/H/W4")
            .unwrap()
            .length,
        None
    );
    assert_eq!(said(&findings, "route-length", "W1").0, Outcome::Pass);
}

/// A screened two-core cable from X1 with a flying-lead end, its screen
/// bonded through a short lead to a stud.
fn cabled() -> Design {
    let mut design = Design::new("plant");
    module(&mut design, H, json!({"assembly": {"kind": "harness"}}));
    part(&mut design, "plant/H/X1", &[("1", "a.1"), ("2", "a.2")]);
    part(&mut design, "plant/H/PE", &[("1", "pe")]);
    module(
        &mut design,
        "plant/H/W1",
        json!({"part": {"kind": "cable"}}),
    );
    design
        .instances
        .last_mut()
        .unwrap()
        .attributes
        .insert("length".into(), json!({"value": 900, "unit": "mm"}));
    wire(&mut design, "plant/H/W1/1", "a.1", "b.1", Some(900.0));
    wire(&mut design, "plant/H/W1/2", "a.2", "b.2", Some(900.0));
    wire(&mut design, "plant/H/W1/S", "screen", "b.s", Some(900.0));
    wire(&mut design, "plant/H/W-D", "screen", "pe", Some(120.0));
    design.validate().unwrap();
    design
}

#[test]
fn a_cable_is_routed_as_one_and_a_free_end_is_where_the_cable_is_placed() {
    let design = cabled();
    let file = json!({"units": "mm",
        "nodes": {"X1": {"instance": "X1", "at": [0, 0]}, "PE": {"instance": "PE", "at": [0, 50]},
            "LEADS": {"instance": "W1", "at": [500, 0], "label": "Flying leads"}},
        "segments": {"S1": {"from": "X1", "to": "LEADS", "length": 800},
            "S2": {"from": "X1", "to": "PE", "length": 100}}});
    let (harness, findings) = routed(&design, &Formboard::parse(&file.to_string()).unwrap());
    // Three conductors, one route: the screen rides with the cores, and the
    // end that lands on nothing is at the node that places the cable.
    let cable = harness
        .routes
        .iter()
        .find(|r| r.carrier == "plant/H/W1")
        .unwrap();
    assert_eq!(
        cable.conductors,
        ["plant/H/W1/1", "plant/H/W1/2", "plant/H/W1/S"]
    );
    assert_eq!(
        (cable.from.as_deref(), cable.to.as_deref()),
        (Some("X1"), Some("LEADS"))
    );
    assert_eq!((cable.length, cable.cut), (Some(800.0), Some(900.0)));
    assert_eq!(harness.segments["S1"].carries, cable.conductors);
    assert_eq!(said(&findings, "route-length", "W1").0, Outcome::Pass);
    // The bond lead lands on the screen, which is no place: its end is
    // where the screen's end is.
    assert_eq!(
        said(&findings, "route-membership", "W-D"),
        (Outcome::Pass, "W-D runs from X1 to PE through S2".into())
    );
    assert_eq!(findings.len(), 4, "one cable and one wire, two checks each");

    // Land the cores on two different connectors and the cable is routed
    // core by core.
    let mut parted = cabled();
    part(&mut parted, "plant/H/X2", &[("1", "b.2")]);
    part(&mut parted, "plant/H/X3", &[("1", "b.1")]);
    let mut file = file.clone();
    file["nodes"]["X2"] = json!({"instance": "X2", "at": [500, 80]});
    file["nodes"]["X3"] = json!({"instance": "X3", "at": [500, -80]});
    file["segments"]["S3"] = json!({"from": "LEADS", "to": "X2", "length": 300});
    file["segments"]["S4"] = json!({"from": "LEADS", "to": "X3", "length": 50});
    let (harness, findings) = routed(&parted, &Formboard::parse(&file.to_string()).unwrap());
    let carriers: Vec<_> = harness.routes.iter().map(|r| r.carrier.as_str()).collect();
    assert_eq!(
        carriers,
        [
            "plant/H/W-D",
            "plant/H/W1/1",
            "plant/H/W1/2",
            "plant/H/W1/S"
        ]
    );
    assert_eq!(
        said(&findings, "route-length", "W1/2"),
        (
            Outcome::Fail,
            "W1/2 is cut 900 mm and routed 1100 mm: 200 mm short".into()
        )
    );
    assert_eq!(said(&findings, "route-length", "W1/1").0, Outcome::Pass);
    // On its own the screen lands only on its bond lead, and the lead only
    // on the screen: neither says where that end is, and nothing guesses.
    assert_eq!(
        said(&findings, "route-membership", "W1/S").0,
        Outcome::Insufficient
    );
}

#[test]
fn a_harness_is_its_own_unit_and_one_without_a_board_says_so() {
    let mut design = split();
    // A harness inside the harness is laid out on its own board.
    module(
        &mut design,
        "plant/H/SUB",
        json!({"assembly": {"kind": "harness"}}),
    );
    wire(&mut design, "plant/H/SUB/W9", "x1.1", "x2.1", Some(10.0));
    module(
        &mut design,
        "plant/CAB",
        json!({"assembly": {"kind": "cabinet"}}),
    );
    let found = conductors(&design).unwrap();
    let (harness, _) = route(&design, &found, H, &board(json!({}))).unwrap();
    assert!(harness.routes.iter().all(|r| r.carrier != "plant/H/SUB/W9"));
    let finding = unrouted(&design, &found, "plant/H/SUB", "sub.formboard.json").unwrap();
    assert_eq!(
        (finding.outcome, finding.message.as_str(), finding.id.as_str()),
        (Outcome::Insufficient,
            "plant/H/SUB has no formboard (sub.formboard.json), so where its 1 conductors run is not recorded",
            "route-membership:plant/H/SUB")
    );
    module(
        &mut design,
        "plant/EMPTY",
        json!({"assembly": {"kind": "harness"}}),
    );
    assert_eq!(
        unrouted(&design, &found, "plant/EMPTY", "e.formboard.json"),
        None
    );
    assert!(route(&design, &found, "plant/CAB", &board(json!({})))
        .unwrap_err()
        .0
        .contains("is not a harness"));
}

#[test]
fn a_board_that_does_not_read_or_does_not_fit_is_refused() {
    let file = |edit: &dyn Fn(&mut Value)| {
        let mut file = serde_json::to_value(board(json!({}))).unwrap();
        edit(&mut file);
        Formboard::parse(&file.to_string())
    };
    let refused = |edit: &dyn Fn(&mut Value)| file(edit).unwrap_err().0;
    assert!(refused(&|f| f["units"] = json!("in")).contains("a formboard is in mm"));
    assert!(refused(&|f| f["sections"] = json!({})).contains("unknown field `sections`"));
    assert!(refused(&|f| f["segments"]["S1"]["to"] = json!("B7"))
        .contains("segment S1 ends at B7, which is not a node"));
    assert!(refused(&|f| f["segments"]["S1"]["to"] = json!("X1"))
        .contains("segment S1 starts and ends at X1"));
    assert!(refused(&|f| f["segments"]["S1"]["length"] = json!(0))
        .contains("segment S1 needs a positive length"));
    assert!(refused(&|f| f["nodes"]["B1"]["instance"] = json!("X1"))
        .contains("X1 is placed twice, at B1 and at X1"));
    assert!(refused(&|f| f["nodes"]["B1"]["at"] = json!([1])).contains("at"));

    // Read, and then held against the harness it lies beside.
    let design = split();
    let found = conductors(&design).unwrap();
    let unfit = |edit: &dyn Fn(&mut Value)| {
        route(&design, &found, H, &file(edit).unwrap())
            .unwrap_err()
            .0
    };
    assert_eq!(
        unfit(&|f| f["assembly"] = json!("OTHER")),
        "the formboard is for \"OTHER\", and plant/H is \"SPLIT\""
    );
    // A board serves every configuration of its sheet, so naming what
    // this build left out is not an error. It is said, and the rest stands.
    let partial = file(&|f| {
        f["nodes"]["X9"] = json!({"instance": "X9", "at": [0, 0]});
        f["segments"]["S1"]["carries"] = json!(["W77"]);
    });
    let (harness, findings) = route(&design, &found, H, &partial.unwrap()).unwrap();
    assert_eq!(
        harness.absent,
        [
            "node X9 places X9, which plant/H does not contain",
            "segment S1 carries W77, which plant/H does not contain"
        ]
    );
    assert_eq!(harness.nodes["X9"].instance, None);
    assert_eq!(findings.len(), 12);
    // The name is the harness's own, or the name its parent gave it.
    assert!(route(
        &design,
        &found,
        H,
        &file(&|f| f["assembly"] = json!("H")).unwrap()
    )
    .is_ok());
}

#[test]
fn a_section_lists_its_cables_with_their_cores_in_their_own_order_then_its_wires() {
    let mut design = Design::new("plant");
    module(&mut design, H, json!({"assembly": {"kind": "harness"}}));
    part(
        &mut design,
        "plant/H/X1",
        &[
            ("1", "c.x"),
            ("2", "c.y"),
            ("3", "screen"),
            ("4", "d.1"),
            ("5", "e.1"),
            ("6", "f.1"),
        ],
    );
    part(&mut design, "plant/H/X2", &[("1", "e.2"), ("2", "f.2")]);
    // W10 declares its end A as y, then x: its own order puts core 2,
    // which is on y, before core 1. Its screen's drain follows the screen.
    module(
        &mut design,
        "plant/H/W10",
        json!({"part": {"kind": "cable", "diameter": {"value": 6.1, "unit": "mm"}},
               "pf.io": {"A": {"type": "Ends", "at": 0, "fields": ["A.y", "A.x"]}}}),
    );
    let cable = design.instances.last_mut().unwrap();
    cable.io.insert("A.y".into(), format!("{H}/net:c.y"));
    cable.io.insert("A.x".into(), format!("{H}/net:c.x"));
    wire(&mut design, "plant/H/W10/1", "c.x", "w10.1", None);
    wire(&mut design, "plant/H/W10/2", "c.y", "w10.2", None);
    wire(&mut design, "plant/H/W10/S", "screen", "w10.s", None);
    wire(&mut design, "plant/H/W10/D", "screen", "w10.s", None);
    (design.instances.last_mut().unwrap().attributes).insert("shield".into(), json!("S"));
    module(
        &mut design,
        "plant/H/W2",
        json!({"part": {"kind": "cable"}}),
    );
    wire(&mut design, "plant/H/W2/1", "d.1", "w2.1", None);
    // Two single wires; one states its insulation's outside diameter.
    wire(&mut design, "plant/H/W-A10", "e.1", "e.2", None);
    wire(&mut design, "plant/H/W-A2", "f.1", "f.2", None);
    (design.instances.last_mut().unwrap().attributes)
        .insert("insulation".into(), json!({"value": 1.6, "unit": "mm"}));
    design.validate().unwrap();
    let file = json!({"units": "mm",
        "nodes": {"X1": {"instance": "X1", "at": [0, 0]}, "B": {"at": [200, 0]},
            "X2": {"instance": "X2", "at": [400, 0]},
            "L10": {"instance": "W10", "at": [400, 50]}, "L2": {"instance": "W2", "at": [400, 100]}},
        "segments": {"TRUNK": {"from": "X1", "to": "B", "length": 200},
            "S2": {"from": "B", "to": "X2", "length": 200},
            "S10": {"from": "B", "to": "L10", "length": 200},
            "S20": {"from": "B", "to": "L2", "length": 200}}});
    let (harness, _) = routed(&design, &Formboard::parse(&file.to_string()).unwrap());
    let trunk = &harness.segments["TRUNK"];
    let shape: Vec<(&str, MemberKind, Vec<&str>, Option<f64>)> = (trunk.members.iter())
        .map(|m| {
            (
                m.path.as_str(),
                m.kind.clone(),
                m.cores.iter().map(String::as_str).collect(),
                m.diameter,
            )
        })
        .collect();
    assert_eq!(
        shape,
        vec![
            ("plant/H/W2", MemberKind::Cable, vec!["plant/H/W2/1"], None),
            (
                "plant/H/W10",
                MemberKind::Cable,
                vec![
                    "plant/H/W10/2",
                    "plant/H/W10/1",
                    "plant/H/W10/S",
                    "plant/H/W10/D"
                ],
                Some(6.1)
            ),
            ("plant/H/W-A2", MemberKind::Wire, vec![], Some(1.6)),
            ("plant/H/W-A10", MemberKind::Wire, vec![], None),
        ]
    );
    assert_eq!(trunk.without_diameter, ["plant/H/W2", "plant/H/W-A10"]);
    // A branch carries only what runs through it.
    let leads: Vec<&str> = (harness.segments["S10"].members.iter())
        .map(|m| m.path.as_str())
        .collect();
    assert_eq!(leads, ["plant/H/W10"]);
}
