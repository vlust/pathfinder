use pf_aspects::{conductors, resolve, terminations, Outcome};
use pf_eval::evaluate_source;
use pf_ir::Design;
use pf_wiring::{realize, terminate};

/// A clamp that takes one conductor: bare if solid, a ferrule if fine, two
/// fine ones in a twin ferrule. A wire of either stranding, two ferrules.
const PARTS: &str = r#"
load("@pf/components.star", "Attribute", "ComponentType", "ConductorType", "Pin")
load("@pf/specs.star", "Form", "Landing", "UNLIMITED")
load("@pf/wiring.star", "Star", "WiringPolicy")
load("@pf/terminations.star", "Ferrule", "TwinFerrule", "land", "terminate")

point = Landing(gauge = [(mm2(0.25), mm2(4))], insulation = UNLIMITED, forms = [
    Form("bare", stranding = "solid"),
    Form("ferrule", stranding = "fine"),
    Form("twin-ferrule", conductors = 2, gauge = [(mm2(0.5), mm2(1))]),
])
Block = ComponentType("t.Block", pins = {"p1": "1", "p2": "2"},
    nets = [["1", "2"]], part = Part(kind = "through-terminal-block"),
    landing = {"p1": point, "p2": point})
Card = ComponentType("t.Card", pins = ["a", "b"],
    landing = {"a": point, "b": point})
Wire = ConductorType("t.Wire", part = {"kind": "conductor"}, attributes = {
    "colour": Attribute(str, default = "WH"), "gauge": Attribute(mm2, default = mm2(0.5)),
    "stranding": Attribute(str, default = "fine")})
SINGLE = Part(kind = "ferrule", gauge = mm2(0.5), spec = "0.5")
TWIN = Part(kind = "twin-ferrule", gauge = mm2(0.5), spec = "2 x 0.5")
CATALOGUE = [{"form": "ferrule", "gauge": SINGLE["gauge"], "part": SINGLE},
             {"form": "twin-ferrule", "gauge": TWIN["gauge"], "part": TWIN}]
Policy = WiringPolicy(conductor = Wire, gauge = mm2(0.5), default_colour = "WH", catalogue = CATALOGUE)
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

#[test]
fn two_ends_in_a_one_conductor_clamp_share_a_twin_ferrule_and_a_solid_end_goes_in_bare() {
    let mut design = sheet(
        r#"
rail = Net("rail")
X1 = Block("X1", p1 = rail)
Wire("W1", a = X1.p1, b = Card("K1").a)
Wire("W2", a = X1.p1, b = Card("K2").a)
Wire("W3", a = X1.p2, b = Card("K3").a, stranding = "solid")
Cabinet(name = "CAB", wiring = Policy)
"#,
    );
    let (all, findings) = finish(&mut design);
    assert!(findings.is_empty(), "{findings:?}");
    let at = |port: &str| {
        all.iter()
            .filter(|t| t.at.as_deref() == Some(port))
            .collect::<Vec<_>>()
    };
    // Two ends where one is taken: the clamp's twin form takes them both.
    let [twin] = &at("plant/X1:1")[..] else {
        panic!("{all:?}")
    };
    assert_eq!(
        (twin.form.as_str(), spec(twin)),
        ("twin-ferrule", "2 x 0.5")
    );
    assert_eq!(
        twin.ends,
        ["plant/connection:W1#a", "plant/connection:W2#a"]
    );
    assert_eq!(twin.origin, "derived");
    // A fine end in a card's clamp takes a single ferrule; a solid one bare.
    assert_eq!(spec(at("plant/K1:a")[0]), "0.5");
    assert_eq!(at("plant/X1:2")[0].form, "bare");
    assert_eq!(at("plant/K3:a")[0].form, "bare");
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
fn a_stated_termination_stands_and_a_wrong_or_double_one_is_a_finding() {
    let mut design = sheet(
        r#"
rail = Net("rail")
X1 = Block("X1", p1 = rail)
k1 = Card("K1")
k2 = Card("K2")
w1 = Wire("W1", a = X1.p1, b = k1.a)
Wire("W2", a = X1.p1, b = k2.a)
# Two ends at one point as two single ferrules: the clamp takes no such form.
land(X1.p1, Ferrule(SINGLE, to = [k1.a]), Ferrule(SINGLE, to = [k2.a]))
# And W1's far end, finished twice.
land(k1.a, Ferrule(SINGLE))
terminate(Ferrule(SINGLE, ends = [k1.a, w1.b]))
Cabinet(name = "CAB", wiring = Policy)
"#,
    );
    let (all, findings) = finish(&mut design);
    // A stated termination is never replaced: X1 keeps two singles.
    let at_x1: Vec<_> = all
        .iter()
        .filter(|t| t.at.as_deref() == Some("plant/X1:1"))
        .collect();
    assert_eq!(at_x1.len(), 2);
    assert!(at_x1.iter().all(|t| t.origin == "authored"));
    // `to` named each wire by its far point.
    assert_eq!(at_x1[0].ends, ["plant/connection:W1#a"]);
    let messages: Vec<&str> = findings.iter().map(|f| f.message.as_str()).collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("plant/K1:a is not an end of a connection")),
        "{messages:?}"
    );
    let double = findings
        .iter()
        .find(|f| f.message.contains("is finished twice"))
        .unwrap();
    assert_eq!(double.outcome, Outcome::Fail);
    assert!(double
        .message
        .starts_with("plant/connection:W1#b is finished twice"));
    // Two ends in a single-ferrule form is not a form this clamp takes,
    // counted per end, so it passes; a twin stated on a card is refused.
    let mut design = sheet(
        r#"
k1 = Card("K1")
Wire("W1", a = k1.a, b = Card("K2").a)
land(k1.a, TwinFerrule(TWIN))
Cabinet(name = "CAB", wiring = Policy)
"#,
    );
    let (_, findings) = finish(&mut design);
    assert!(findings
        .iter()
        .all(|f| f.message != "plant/K1:a takes no twin-ferrule of 1 end"));
}

#[test]
fn an_end_nothing_finishes_is_reported_and_a_missing_part_says_which() {
    // No catalogue entry for 1.5 mm2: the end is left, with the reason.
    let mut design = sheet(
        r#"
Wire("W1", a = Card("K1").a, b = Card("K2").a, gauge = mm2(1.5))
Cabinet(name = "CAB", wiring = Policy)
"#,
    );
    let (all, findings) = finish(&mut design);
    assert!(all.is_empty());
    let messages: Vec<&str> = findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "plant/connection:W1#a lands on plant/K1:a and is not finished: the catalogue has no ferrule for 1.5 mm2",
            "plant/connection:W1#b lands on plant/K2:a and is not finished: the catalogue has no ferrule for 1.5 mm2",
        ]
    );
    assert!(findings
        .iter()
        .all(|f| f.check == "termination" && f.outcome == Outcome::Insufficient));

    // Without a policy nothing is terminated by rule, and an end on a port
    // that states what it takes is still an open question.
    let mut design = sheet("Wire(\"W1\", a = Card(\"K1\").a, b = Card(\"K2\").a)");
    let (all, findings) = finish(&mut design);
    assert!(all.is_empty());
    assert_eq!(
        findings[0].message,
        "plant/connection:W1#a lands on plant/K1:a and nothing says how it is finished"
    );
}

#[test]
fn a_harness_lead_and_a_cabinet_wire_in_one_ferrule_are_billed_to_the_cabinet() {
    // The lead belongs to the harness, the wire to the
    // cabinet, and the twin ferrule joining them to the cabinet that has both
    // in hand. A lead's own ferrule is the harness's.
    let root = std::env::temp_dir().join(format!("pf-term-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("parts.star"), PARTS).unwrap();
    std::fs::write(
        root.join("harness.star"),
        "load('parts.star', 'Wire', 'Card')\nend = io(Net)\nWire('L3', a = Card('K').a, b = end)\nHarness(name = 'H1')\n",
    )
    .unwrap();
    std::fs::write(
        root.join("plant.star"),
        "load('parts.star', 'Wire', 'Card', 'Block', 'TwinFerrule', 'TWIN', 'land')\nH = Module('harness.star')\npoint = Net('x3')\nH('H1', end = point)\nX1 = Block('X1', p1 = point)\nWire('WL1', a = X1.p1, b = Card('P1').a)\nland(X1.p1, TwinFerrule(TWIN))\nSkid(name = 'PLANT')\n",
    )
    .unwrap();
    let design = pf_eval::evaluate(&root.join("plant.star"));
    let mut design = design.unwrap_or_else(|e| panic!("{e}")).design;
    let (all, findings) = finish(&mut design);
    let twin = all.iter().find(|t| t.form == "twin-ferrule").unwrap();
    assert_eq!(
        twin.ends,
        ["plant/H1/connection:L3#b", "plant/connection:WL1#a"]
    );
    assert_eq!(twin.assembly, "plant");
    assert!(
        !findings
            .iter()
            .any(|f| f.check == "termination" && f.outcome == Outcome::Fail),
        "{findings:?}"
    );
}

#[test]
fn a_locked_termination_is_kept_and_a_catalogue_change_is_a_finding() {
    use pf_wiring::{lock_of, realize_locked, terminate_locked};
    use std::collections::BTreeMap;
    let body = "Wire(\"W1\", a = Card(\"K1\").a, b = Card(\"K2\").a)\nCabinet(name = \"CAB\", wiring = Policy)";
    let mut design = sheet(body);
    finish(&mut design);
    let lock = lock_of(&design, "plant");
    assert_eq!(lock.terminations.len(), 2);
    assert_eq!(lock.terminations[0].at, "K1:a");
    let locks = BTreeMap::from([(
        "plant".to_owned(),
        ("plant.wiring.lock.json".to_owned(), lock),
    )]);
    // The catalogue's single ferrule is now another product.
    let changed = format!("{PARTS}\nSINGLE2 = Part(kind = \"ferrule\", gauge = mm2(0.5), spec = \"0.5 new\")\n\
        Policy = WiringPolicy(conductor = Wire, gauge = mm2(0.5), default_colour = \"WH\", \
        catalogue = [{{\"form\": \"ferrule\", \"gauge\": SINGLE2[\"gauge\"], \"part\": SINGLE2}}])\n{body}");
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
            "K1:a is locked as a ferrule; the rule now chooses a ferrule (0.5 new)",
            "K2:a is locked as a ferrule; the rule now chooses a ferrule (0.5 new)",
        ]
    );
    // What was built stays: the locked part, as input.
    let all = terminations(&again, &wires).unwrap();
    assert!(
        all.iter().all(|t| t.origin == "input" && spec(t) == "0.5"),
        "{all:?}"
    );
}
