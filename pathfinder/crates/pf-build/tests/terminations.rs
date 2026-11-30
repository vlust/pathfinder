use pf_aspects::{conductors, resolve, terminations, Outcome};
use pf_eval::evaluate_source;
use pf_ir::Design;
use pf_wiring::{realize, terminate};

/// A clamp that takes one conductor: bare if solid, a ferrule if fine, two
/// in a twin ferrule, in that order. A wire of either stranding.
const PARTS: &str = r#"
load("@pf/components.star", "Attribute", "ComponentType", "ConductorType", "Pin")
load("@pf/specs.star", "Form", "Landing", "UNLIMITED")
load("@pf/wiring.star", "Star", "WiringPolicy")
load("@pf/colours.star", "WH")
load("@pf/terminations.star", "Bare", "Ferrule", "TwinFerrule")

SINGLE = Ferrule(size = mm2(0.5), length = mm(8))
TWIN = TwinFerrule(size = mm2(0.5), length = mm(8))
point = Landing(gauge = [(mm2(0.25), mm2(4))], insulation = UNLIMITED, forms = [
    Form(Bare, stranding = "solid"),
    Form(SINGLE, stranding = "fine"),
    Form(TWIN, gauge = [(mm2(0.5), mm2(1))]),
])
Block = ComponentType("t.Block", pins = {"p1": "1", "p2": "2"},
    nets = [["1", "2"]], part = Part(kind = "through-terminal-block"),
    landing = {"p1": point, "p2": point})
Card = ComponentType("t.Card", pins = ["a", "b"],
    landing = {"a": point, "b": point})
Wire = ConductorType("t.Wire", part = {"kind": "conductor"}, attributes = {
    "colour": Attribute(str, default = "WH"), "gauge": Attribute(mm2, default = mm2(0.5)),
    "stranding": Attribute(str, default = "fine")})
SolidWire = ConductorType("t.SolidWire", part = {"kind": "conductor"}, attributes = {
    "colour": Attribute(str, default = "WH"), "gauge": Attribute(mm2, default = mm2(0.5)),
    "stranding": Attribute(str, default = "solid")})
Policy = WiringPolicy(conductor = Wire, gauge = mm2(0.5), default_colour = WH)
Solid = WiringPolicy(conductor = SolidWire, gauge = mm2(0.5), default_colour = WH)
"#;

fn sheet(body: &str) -> Design {
    evaluate_source("plant.star", &format!("{PARTS}\n{body}"))
        .unwrap_or_else(|e| panic!("{e}"))
        .design
}

/// Wire, then terminate, as a build does; the resolved terminations and every
/// finding the two passes and the resolution made.
fn finish(design: &mut Design) -> (Vec<pf_aspects::Termination>, Vec<pf_aspects::Finding>) {
    let mut findings = realize(design).unwrap();
    let wires = conductors(design).unwrap();
    findings.extend(terminate(design, &wires).unwrap());
    let all = terminations(design, &wires).unwrap();
    findings.extend(resolve(design, &wires).unwrap().1);
    (all, findings)
}

fn spec(t: &pf_aspects::Termination) -> &str {
    t.parts
        .first()
        .and_then(|p| p["spec"].as_str())
        .unwrap_or("-")
}

fn at<'a>(all: &'a [pf_aspects::Termination], port: &str) -> Vec<&'a pf_aspects::Termination> {
    all.iter()
        .filter(|t| t.at.as_deref() == Some(port))
        .collect()
}

#[test]
fn two_ends_in_a_one_conductor_clamp_share_a_twin_ferrule_and_a_solid_end_goes_in_bare() {
    let mut design = sheet(
        r#"
rail = Net("rail")
w1 = Wire("W1", rail)
w2 = Wire("W2", rail)
w3 = Wire("W3", stranding = "solid")
# Two ends at one point reach it as one termination over both.
X1 = Block("X1", p1 = TWIN(w1, w2), p2 = w3)
Card("K1", a = w1)
Card("K2", a = w2)
Card("K3", a = w3)
Cabinet(name = "CAB", wiring = Policy)
"#,
    );
    let (all, findings) = finish(&mut design);
    assert!(findings.is_empty(), "{findings:?}");
    // Two ends at one point: the twin the sheet passed takes them both.
    let [twin] = &at(&all, "plant/X1:1")[..] else {
        panic!("{all:?}")
    };
    assert_eq!(
        (twin.form.as_str(), spec(twin)),
        ("twin-ferrule", "2 x 0.5 mm2")
    );
    assert_eq!(
        twin.ends,
        ["plant/connection:W1#a", "plant/connection:W2#a"]
    );
    assert_eq!(twin.origin, "authored");
    // A fine end in a card's clamp takes a single ferrule; a solid one bare.
    assert_eq!(spec(at(&all, "plant/K1:a")[0]), "0.5 mm2");
    assert_eq!(at(&all, "plant/X1:2")[0].form, "bare");
    assert_eq!(at(&all, "plant/K3:a")[0].form, "bare");
    // The parts are the cabinet's to build.
    assert!(all.iter().all(|t| t.assembly == "plant"), "{all:?}");
    // Each termination sits on the ends it finishes, and on no net and no
    // module: the twin on both of its ends, each naming the other.
    let on = |id: &str| {
        let connection = design.connections.iter().find(|c| c.id == id).unwrap();
        connection.aspects["terminations"].clone()
    };
    assert_eq!(on("plant/connection:W1")["a"]["form"], "twin-ferrule");
    assert_eq!(
        on("plant/connection:W1")["a"]["with"],
        serde_json::json!(["plant/connection:W2#a"])
    );
    assert_eq!(on("plant/connection:W1")["a"]["at"], "plant/X1:1");
    assert_eq!(on("plant/connection:W3")["b"]["form"], "bare");
    assert!(design
        .instances
        .iter()
        .all(|i| !i.aspects.contains_key("terminations")));
}

#[test]
fn a_termination_passed_with_an_end_is_recorded_on_it_and_stands() {
    let mut design = sheet(
        r#"
rail = Net("rail")
w1 = Wire("W1", rail)
w2 = Wire("W2", rail)
# A single ferrule on each point: stated, so it stands.
X1 = Block("X1", p1 = SINGLE(w1), p2 = SINGLE(w2))
k1 = Card("K1", a = Bare(w1))
k2 = Card("K2", a = w2)
Cabinet(name = "CAB", wiring = Policy)
"#,
    );
    let (all, findings) = finish(&mut design);
    let at_x1: Vec<_> = at(&all, "plant/X1:1")
        .into_iter()
        .chain(at(&all, "plant/X1:2"))
        .collect();
    assert_eq!(at_x1.len(), 2);
    assert!(at_x1
        .iter()
        .all(|t| t.origin == "authored" && t.form == "ferrule"));
    assert_eq!(at_x1[0].ends, ["plant/connection:W1#a"]);
    assert_eq!(spec(at_x1[0]), "0.5 mm2");
    // Recorded on the end with its part, as a policy's is.
    let w1 = design
        .connections
        .iter()
        .find(|c| c.id == "plant/connection:W1")
        .unwrap();
    assert_eq!(
        w1.aspects["terminations"]["a"],
        serde_json::json!({"at": "plant/X1:1", "form": "ferrule", "module": "plant",
            "origin": "authored", "parts": [{"kind": "ferrule", "gauge": {"value": 0.5, "unit": "mm2"},
            "length": {"value": 8, "unit": "mm"}, "spec": "0.5 mm2"}]})
    );
    // Bare on purpose stands where the policy would have chosen a ferrule.
    assert_eq!(at(&all, "plant/K1:a")[0].form, "bare");
    assert_eq!(at(&all, "plant/K1:a")[0].origin, "authored");
    assert_eq!(at(&all, "plant/K2:a")[0].origin, "derived");
    // A ferrule of one end each is a form the clamp takes.
    assert!(
        !findings.iter().any(|f| f.check == "termination"),
        "{findings:?}"
    );
}

#[test]
fn a_termination_on_a_net_finishes_whatever_the_policy_derives_to_the_port() {
    // The policy's wire is solid, so it would choose bare; the stated
    // ferrule is not replaced.
    let mut design = sheet(
        r#"
rail = Net("rail")
X1 = Block("X1", p1 = SINGLE(rail))
Card("K1", a = rail)
Cabinet(name = "CAB", wiring = Solid)
"#,
    );
    let (all, findings) = finish(&mut design);
    assert!(findings.is_empty(), "{findings:?}");
    let [stated] = &at(&all, "plant/X1:1")[..] else {
        panic!("{all:?}")
    };
    assert_eq!(
        (stated.form.as_str(), stated.origin.as_str(), spec(stated)),
        ("ferrule", "authored", "0.5 mm2")
    );
    assert_eq!(stated.ends, ["plant/connection:W1#a"]);
    let [chosen] = &at(&all, "plant/K1:a")[..] else {
        panic!("{all:?}")
    };
    assert_eq!(
        (chosen.form.as_str(), chosen.origin.as_str()),
        ("bare", "derived")
    );
}

#[test]
fn a_twin_ferrule_on_a_net_takes_the_two_conductors_derived_there_and_counts_otherwise() {
    let two = |cards: &str| {
        let mut design = sheet(&format!(
            "rail = Net(\"rail\")\nX1 = Block(\"X1\", p1 = TWIN(rail))\n{cards}Cabinet(name = \"CAB\", wiring = Policy)\n"
        ));
        finish(&mut design)
    };
    let (all, findings) = two("Card(\"K1\", a = rail)\nCard(\"K2\", a = rail)\n");
    assert!(findings.is_empty(), "{findings:?}");
    let [twin] = &at(&all, "plant/X1:1")[..] else {
        panic!("{all:?}")
    };
    assert_eq!(
        (twin.form.as_str(), twin.origin.as_str(), twin.ends.len()),
        ("twin-ferrule", "authored", 2)
    );
    // The bill counts one part for the two ends.
    assert_eq!(twin.parts.len(), 1);
    // One the policy derives, or three leads from three harnesses.
    let three = || {
        let root = std::env::temp_dir().join(format!("pf-three-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("parts.star"), PARTS).unwrap();
        std::fs::write(
            root.join("harness.star"),
            "load('parts.star', 'Wire', 'Card')\nl = Wire('L')\nCard('K', a = l)\nend = io(l)\nHarness()\n",
        )
        .unwrap();
        std::fs::write(
            root.join("plant.star"),
            "load('parts.star', 'Block', 'TWIN')\nH = Module('harness.star')\npoint = Net('x')\n\
             H('H1', end = point)\nH('H2', end = point)\nH('H3', end = point)\n\
             X1 = Block('X1', p1 = TWIN(point))\nSkid(name = 'PLANT')\n",
        )
        .unwrap();
        let mut design = pf_eval::evaluate(&root.join("plant.star")).unwrap().design;
        let findings = finish(&mut design).1;
        std::fs::remove_dir_all(root).unwrap();
        findings
    };
    for (findings, count) in [
        (two("Card(\"K1\", a = rail)\n").1, "1 arrives"),
        (three(), "3 arrive"),
    ] {
        let found = findings
            .iter()
            .find(|f| f.message.contains("is to take one twin-ferrule of 2 ends"))
            .unwrap_or_else(|| panic!("{findings:?}"));
        assert!(found.message.ends_with(count), "{}", found.message);
        assert_eq!(found.outcome, Outcome::Fail);
    }
}

#[test]
fn an_end_nothing_finishes_is_reported_and_a_missing_part_says_which() {
    // The port's ferrule form names no ferrule for 1.5 mm2: the end is
    // left, with the reason.
    let mut design = sheet(
        r#"
w1 = Wire("W1", gauge = mm2(1.5))
Card("K1", a = w1)
Card("K2", a = w1)
Cabinet(name = "CAB", wiring = Policy)
"#,
    );
    let (all, findings) = finish(&mut design);
    assert!(all.is_empty());
    let messages: Vec<&str> = findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "plant/connection:W1#a lands on plant/K1:a and is not finished: the port takes 1 fine end of 1.5 mm2 in a ferrule, and names no ferrule for 1.5 mm2: its ferrules are for 0.5 mm2",
            "plant/connection:W1#b lands on plant/K2:a and is not finished: the port takes 1 fine end of 1.5 mm2 in a ferrule, and names no ferrule for 1.5 mm2: its ferrules are for 0.5 mm2",
        ]
    );
    assert!(findings
        .iter()
        .all(|f| f.check == "termination" && f.outcome == Outcome::Insufficient));

    // No policy is asked: with none, the port finishes the end as its type
    // states, a fine 0.5 mm2 end in the ferrule it names.
    let mut design = sheet("w1 = Wire(\"W1\")\nCard(\"K1\", a = w1)\nCard(\"K2\", a = w1)");
    let (all, findings) = finish(&mut design);
    assert!(findings.is_empty(), "{findings:?}");
    assert_eq!(
        all.iter()
            .map(|t| (t.form.as_str(), spec(t), t.origin.as_str()))
            .collect::<Vec<_>>(),
        [
            ("ferrule", "0.5 mm2", "derived"),
            ("ferrule", "0.5 mm2", "derived")
        ]
    );

    // A port whose landing states no form leaves the end to the sheet, and
    // says that nothing does.
    let mut design = sheet(
        "Lands = ComponentType(\"t.Lands\", pins = [\"a\"], landing = {\"a\": Landing()})\n\
         w1 = Wire(\"W1\")\nLands(\"K1\", a = w1)\nLands(\"K2\", a = w1)",
    );
    let (all, findings) = finish(&mut design);
    assert!(all.is_empty());
    assert_eq!(
        findings[0].message,
        "plant/connection:W1#a lands on plant/K1:a and nothing says how it is finished"
    );
}

#[test]
fn a_locked_termination_is_kept_and_a_change_to_the_ports_type_is_a_finding() {
    use pf_wiring::{lock_of, realize_locked, terminate_locked};
    use std::collections::BTreeMap;
    let body = "w1 = Wire(\"W1\")\nCard(\"K1\", a = w1)\nCard(\"K2\", a = w1)\nCabinet(name = \"CAB\", wiring = Policy)";
    let mut design = sheet(body);
    finish(&mut design);
    let lock = lock_of(&design, "plant");
    assert_eq!(lock.terminations.len(), 2);
    assert_eq!(lock.terminations[0].at, "K1:a");
    let locks = BTreeMap::from([(
        "plant".to_owned(),
        ("plant.wiring.lock.json".to_owned(), lock),
    )]);
    // The card's type now names another product for its ferrule.
    let changed = format!("{PARTS}\nNEW = Ferrule(size = mm2(0.5), length = mm(8), mpn = \"F-NEW\")\n\
        point = Landing(gauge = [(mm2(0.25), mm2(4))], forms = [Form(Bare, stranding = \"solid\"), Form(NEW, stranding = \"fine\")])\n\
        Card = ComponentType(\"t.Card\", pins = [\"a\", \"b\"], landing = {{\"a\": point, \"b\": point}})\n{body}");
    let mut again = evaluate_source("plant.star", &changed).unwrap().design;
    realize_locked(&mut again, &BTreeMap::new(), &locks).unwrap();
    let wires = conductors(&again).unwrap();
    let findings = terminate_locked(&mut again, &wires, &locks).unwrap();
    let drift: Vec<&str> = findings
        .iter()
        .filter(|f| f.check == "wiring-lock")
        .map(|f| f.message.as_str())
        .collect();
    assert_eq!(
        drift,
        [
            "K1:a is locked as a ferrule; the rule now chooses a ferrule (F-NEW)",
            "K2:a is locked as a ferrule; the rule now chooses a ferrule (F-NEW)",
        ]
    );
    // What was built stays: the locked part, as input.
    let all = terminations(&again, &wires).unwrap();
    assert!(
        all.iter()
            .all(|t| t.origin == "input" && spec(t) == "0.5 mm2"),
        "{all:?}"
    );
}

#[test]
fn a_conductor_passed_alone_gets_the_first_form_that_takes_it() {
    // A ferrule where one is for its size, else the next form: a 24 AWG end
    // goes in bare, since no ferrule here is for an AWG size.
    let mut design = sheet(
        r#"
Thin = ConductorType("t.Thin", part = {"kind": "conductor"}, attributes = {
    "gauge": Attribute(awg, default = awg(24)), "stranding": Attribute(str, default = "fine")})
plug = Landing(gauge = [(mm2(0.2), mm2(2.5)), (awg(24), awg(12))], forms = [
    Form(Bare, stranding = "solid"),
    Form(SINGLE, stranding = "fine", gauge = [(mm2(0.25), mm2(2.5))]),
    Form(Bare, stranding = "fine", gauge = [(mm2(0.2), mm2(2.5)), (awg(24), awg(12))]),
])
Plug = ComponentType("t.Plug", pins = ["a", "b"], landing = {"a": plug, "b": plug})
w1 = Wire("W1")
w2 = Thin("W2")
Plug("X1", a = w1, b = w2)
Plug("X2", a = w1, b = w2)
"#,
    );
    let (all, findings) = finish(&mut design);
    assert!(findings.is_empty(), "{findings:?}");
    let on = |port: &str| {
        let found = at(&all, port);
        assert_eq!(found.len(), 1, "{port}");
        (
            found[0].form.as_str(),
            spec(found[0]),
            found[0].origin.as_str(),
        )
    };
    assert_eq!(on("plant/X1:a"), ("ferrule", "0.5 mm2", "derived"));
    assert_eq!(on("plant/X1:b"), ("bare", "-", "derived"));
    // A termination the sheet states wins where the port takes it.
    let mut design = sheet("w1 = Wire(\"W1\")\nCard(\"K1\", a = Bare(w1))\nCard(\"K2\", a = w1)");
    let (all, _) = finish(&mut design);
    assert_eq!(
        at(&all, "plant/K1:a")
            .iter()
            .map(|t| (t.form.as_str(), t.origin.as_str()))
            .collect::<Vec<_>>(),
        [("bare", "authored")]
    );
    assert_eq!(at(&all, "plant/K2:a")[0].form, "ferrule");
}

#[test]
fn a_contact_the_connector_brings_goes_on_every_end_and_on_the_connectors_bill() {
    let mut design = sheet(
        r#"
load("@pf/terminations.star", "Crimp")
CONTACT = Crimp(Part(kind = "contact", mpn = "C-1"), gauge = [mm2(0.5)])
Housing = ComponentType("t.Housing", pins = ["c1", "c2"],
    landing = {"c1": Landing(contact = CONTACT), "c2": Landing(contact = CONTACT)})
w1 = Wire("W1")
w2 = Wire("W2")
Housing("X1", c1 = w1, c2 = w2)
Card("K1", a = w1)
Card("K2", a = w2)
"#,
    );
    let (all, findings) = finish(&mut design);
    assert!(findings.is_empty(), "{findings:?}");
    for port in ["plant/X1:c1", "plant/X1:c2"] {
        let found = at(&all, port);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (
                found[0].form.as_str(),
                found[0].parts[0]["mpn"].as_str(),
                found[0].origin.as_str(),
                found[0].brought
            ),
            ("crimp", Some("C-1"), "derived", true)
        );
    }
    // The cards' ends are the conductors' business, and take a ferrule.
    assert!(at(&all, "plant/K1:a")
        .iter()
        .all(|t| !t.brought && t.form == "ferrule"));
}

#[test]
fn a_port_that_takes_a_conductor_and_that_no_conductor_reaches_is_a_finding() {
    let body = "n = Net(\"n\")\nCard(\"K1\", a = n)\nCard(\"K2\", a = n)";
    let mut design = sheet(body);
    let (_, findings) = finish(&mut design);
    let unbuilt: Vec<&str> = (findings.iter())
        .filter(|f| f.id.ends_with("#unbuilt"))
        .map(|f| f.message.as_str())
        .collect();
    assert_eq!(
        unbuilt,
        [
            "plant/K1:a takes a conductor and is on plant/net:n, and no conductor lands on that net: nothing builds it",
            "plant/K2:a takes a conductor and is on plant/net:n, and no conductor lands on that net: nothing builds it",
        ]
    );
    // In a cabinet the wiring policy derives the conductor first.
    let mut design = sheet(&format!("{body}\nCabinet(name = \"CAB\", wiring = Policy)"));
    let (all, findings) = finish(&mut design);
    assert!(
        !findings.iter().any(|f| f.id.ends_with("#unbuilt")),
        "{findings:?}"
    );
    assert_eq!(all.len(), 2);
}

/// A project of the parts above in its own folder: the files by name, and
/// the root sheet.
fn project(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("pf-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("parts.star"), PARTS).unwrap();
    for (file, source) in files {
        std::fs::write(root.join(file), source).unwrap();
    }
    root.join("plant.star")
}

#[test]
fn a_net_the_cabinets_io_names_is_wired_inside_it_from_where_the_field_enters() {
    // The cabinet's sheet passes its io into a block first and a card
    // second: the policy joins the two with one conductor, owned by the
    // cabinet, on the net the plant made.
    let plant = project(
        "io-net",
        &[
            (
                "cabinet.star",
                "load('parts.star', 'Block', 'Card', 'Policy')\nfeed = io(Net)\n\
                 Block('X1', p1 = feed)\nCard('K1', a = feed)\nCabinet(name = 'CAB', wiring = Policy)\n",
            ),
            (
                "plant.star",
                "load('parts.star', 'Card')\nCab = Module('cabinet.star')\nfeed = Net('feed')\n\
                 Card('S1', a = feed)\nCab('CAB', feed = feed)\nSystem(name = 'PLANT')\n",
            ),
        ],
    );
    let mut design = pf_eval::evaluate(&plant)
        .unwrap_or_else(|e| panic!("{e}"))
        .design;
    let cab = design
        .instances
        .iter()
        .find(|i| i.path == "plant/CAB")
        .unwrap();
    assert_eq!(
        cab.aspects["pf.entries"],
        serde_json::json!({"feed": "plant/CAB/X1:1"})
    );
    let (_, findings) = finish(&mut design);
    assert!(
        !findings.iter().any(|f| f.check == "wiring"),
        "{findings:?}"
    );
    let derived: Vec<_> = (design.connections.iter())
        .filter(|c| c.origin.is_some())
        .map(|c| (c.owner.as_str(), c.net.as_str(), c.a.port(), c.b.port()))
        .collect();
    assert_eq!(
        derived,
        [(
            "plant/CAB",
            "plant/net:feed",
            Some("plant/CAB/X1:1"),
            Some("plant/CAB/K1:a")
        )]
    );
}

#[test]
fn a_harness_lead_and_a_derived_cabinet_wire_at_one_port_share_its_twin_ferrule() {
    // The lead belongs to the harness and lands where the cabinet's sheet
    // has the field enter, X1's first point, which the sheet gives a twin
    // ferrule: the policy wires onward from that point, and the twin over
    // the lead and the wire is the cabinet's, which has both in hand.
    let plant = project(
        "twin-lead",
        &[
            (
                "harness.star",
                "load('parts.star', 'Wire', 'Card')\nl3 = Wire('L3')\nCard('K', a = l3)\nend = io(l3)\n\
                 Harness(name = 'H1')\n",
            ),
            (
                "cabinet.star",
                "load('parts.star', 'Block', 'Card', 'TWIN', 'Policy')\nfeed = io(Net)\n\
                 Block('X1', p1 = TWIN(feed))\nCard('P1', a = feed)\nCabinet(name = 'CAB', wiring = Policy)\n",
            ),
            (
                "plant.star",
                "H = Module('harness.star')\nCab = Module('cabinet.star')\npoint = Net('x3')\n\
                 H('H1', end = point)\nCab('CAB', feed = point)\nSystem(name = 'PLANT')\n",
            ),
        ],
    );
    let mut design = pf_eval::evaluate(&plant)
        .unwrap_or_else(|e| panic!("{e}"))
        .design;
    let (all, findings) = finish(&mut design);
    let wire = (design.connections.iter())
        .find(|c| c.origin.is_some())
        .unwrap_or_else(|| panic!("no derived wire: {findings:?}"));
    assert_eq!(wire.owner, "plant/CAB");
    let lead = pf_aspects::conductors(&design)
        .unwrap()
        .into_iter()
        .find(|c| c.designator == "L3")
        .unwrap();
    assert_eq!(lead.b.lands, ["plant/CAB/X1:1"]);
    let twin = all.iter().find(|t| t.form == "twin-ferrule").unwrap();
    assert_eq!(
        twin.ends,
        [
            "plant/CAB/connection:W1#a".to_owned(),
            "plant/H1/connection:L3#b".to_owned()
        ]
    );
    assert_eq!(twin.assembly, "plant/CAB");
    assert!(
        !findings
            .iter()
            .any(|f| f.check == "termination" && f.outcome == Outcome::Fail),
        "{findings:?}"
    );
}
