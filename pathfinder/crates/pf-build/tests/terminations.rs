use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use pf_aspects::{conductors, resolve, terminations, Finding, Outcome};
use pf_ir::Design;
use pf_wiring::{realize, terminate};

/// A clamp that takes one conductor: bare if solid, a ferrule if fine, two
/// in a twin ferrule, in that order. A wire of either stranding.
const PARTS: &str = r#"
load("@pf/components.star", "Attribute", "ComponentType", "ConductorType", "Pin"); load("@pf/generics.star", "CONDUCTOR", "FEED_THROUGH_TERMINAL_BLOCK")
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
Block = ComponentType("t.Block", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = {"p1": "1", "p2": "2"},
    nets = [["1", "2"]],
    landing = {"p1": point, "p2": point})
Card = ComponentType("t.Card", pins = ["a", "b"],
    landing = {"a": point, "b": point})
Wire = ConductorType("t.Wire", parent = CONDUCTOR, attributes = {
    "colour": Attribute(str, default = "WH"), "gauge": Attribute(mm2, default = mm2(0.5)),
    "stranding": Attribute(str, default = "fine")})
SolidWire = ConductorType("t.SolidWire", parent = CONDUCTOR, attributes = {
    "colour": Attribute(str, default = "WH"), "gauge": Attribute(mm2, default = mm2(0.5)),
    "stranding": Attribute(str, default = "solid")})
Policy = WiringPolicy(conductor = Wire, default_gauge = mm2(0.5), default_colour = WH)
Solid = WiringPolicy(conductor = SolidWire, default_gauge = mm2(0.5), default_colour = WH)
"#;

/// What every sheet of a project here loads: the parts above, and what a
/// sheet needs to state a type or a termination of its own.
const LOAD: &str = "load('parts.star', 'Block', 'Card', 'Wire', 'SolidWire', 'Policy', 'Solid', 'SINGLE', 'TWIN')\n\
    load('@pf/components.star', 'Attribute', 'ComponentType', 'ConductorType')\n\
    load('@pf/specs.star', 'Form', 'Landing')\n\
    load('@pf/terminations.star', 'Bare', 'Crimp', 'Ferrule')\n";

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A project in its own folder: `parts` as parts.star, and the sheets by
/// name, each loading it; its root is plant.star.
fn project(parts: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "pf-terminations-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("parts.star"), parts).unwrap();
    for (file, source) in files {
        std::fs::write(root.join(file), format!("{LOAD}{source}")).unwrap();
    }
    root.join("plant.star")
}

fn evaluate(plant: &Path) -> Design {
    pf_eval::evaluate(plant)
        .unwrap_or_else(|e| panic!("{e}"))
        .design
}

/// A plant of a schematic and its layout sheet.
fn sheets(schematic: &str, layout: &str) -> Design {
    evaluate(&project(
        PARTS,
        &[("plant.star", schematic), ("plant.layout.star", layout)],
    ))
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
    let mut design = sheets(
        r#"
rail = Net("rail")
solid = Net("solid")
X1 = Block("X1", p1 = rail, p2 = solid)
k1 = Card("K1", a = rail)
k2 = Card("K2", a = rail)
k3 = Card("K3", a = solid)
"#,
        r#"
# Two ends at one point reach it as one termination over both.
twin = TWIN(X1.p1)
Wire("W1", twin, k1.a)
Wire("W2", twin, k2.a)
Wire("W3", X1.p2, k3.a, stranding = "solid")
Cabinet(name = "CAB", wiring = Policy)
"#,
    );
    let (all, findings) = finish(&mut design);
    assert!(findings.is_empty(), "{findings:?}");
    // Two ends at one point: the twin the sheet states takes them both.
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
fn a_termination_stated_on_an_end_is_recorded_on_it_and_stands() {
    let mut design = sheets(
        r#"
rail = Net("rail")
X1 = Block("X1", p1 = rail, p2 = rail)
k1 = Card("K1", a = rail)
k2 = Card("K2", a = rail)
"#,
        r#"
# A single ferrule on each point: stated, so it stands.
Wire("W1", SINGLE(X1.p1), Bare(k1.a))
Wire("W2", SINGLE(X1.p2), k2.a)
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
            "origin": "authored", "parts": [{"kind": "ferrule", "kinds": ["part", "wiring", "termination", "ferrule"], "gauge": {"value": 0.5, "unit": "mm2"},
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
fn a_termination_at_a_port_finishes_whatever_the_policy_derives_to_it() {
    // The policy's wire is solid, so it would choose bare; the stated
    // ferrule is not replaced.
    let mut design = sheets(
        r#"
rail = Net("rail")
X1 = Block("X1", p1 = rail)
Card("K1", a = rail)
"#,
        r#"
SINGLE(X1.p1)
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
fn a_twin_ferrule_at_a_port_takes_the_two_conductors_derived_there_and_counts_otherwise() {
    let two = |cards: &str| {
        let mut design = sheets(
            &format!("rail = Net(\"rail\")\nX1 = Block(\"X1\", p1 = rail)\n{cards}"),
            "TWIN(X1.p1)\nCabinet(name = \"CAB\", wiring = Policy)\n",
        );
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
        let plant = project(
            PARTS,
            &[
                ("harness.star", "end = io(Net)\nk = Card('K', a = end)\n"),
                (
                    "harness.layout.star",
                    "l = Wire('L', k.a)\nbind(end, l)\nHarness()\n",
                ),
                (
                    "plant.star",
                    "H = Module('harness.star')\npoint = Net('x')\n\
                     H('H1', end = point)\nH('H2', end = point)\nH('H3', end = point)\n\
                     X1 = Block('X1', p1 = point)\n",
                ),
                ("plant.layout.star", "TWIN(X1.p1)\nSkid(name = 'PLANT')\n"),
            ],
        );
        finish(&mut evaluate(&plant)).1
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
fn a_point_short_of_conductors_says_what_would_take_them() {
    // K2 sits between K1 and K3 on a chain and has one point on the net:
    // its point takes two in a twin ferrule, so the finding says to state
    // one there.
    let chain = "s = Net(\"s\")\nk1 = Card(\"K1\", a = s)\nk2 = Card(\"K2\", a = s)\nk3 = Card(\"K3\", a = s)\n";
    let mut design = sheets(chain, "Cabinet(name = \"CAB\", wiring = Policy)\n");
    let (_, findings) = finish(&mut design);
    assert!(
        findings.iter().any(|f| f.message
            == "s joins K1, K2 and K3 by 2 conductors, a chain in that order: 2 ends land on K2, \
                which has 1 free point: 1 short; K2:a takes 2 conductors as twin-ferrule: state a \
                twin-ferrule there in the layout sheet for 1 more point"),
        "{findings:?}"
    );
    // Stated, it does.
    let mut design = sheets(
        chain,
        "TWIN(k2.a)\nCabinet(name = \"CAB\", wiring = Policy)\n",
    );
    let (_, findings) = finish(&mut design);
    assert!(findings.is_empty(), "{findings:?}");

    // A point that takes one ferrule refuses a twin, and says what it takes
    // and what would take the two.
    let one = "One = ComponentType(\"t.One\", pins = [\"a\"], landing = {\"a\": Landing(forms = [Form(SINGLE)])})\n\
               s = Net(\"s\")\nk1 = One(\"K1\", a = s)\nk2 = One(\"K2\", a = s)\nk3 = One(\"K3\", a = s)\n";
    let mut design = sheets(
        one,
        "TWIN(k2.a)\nCabinet(name = \"CAB\", wiring = Policy)\n",
    );
    let (_, findings) = finish(&mut design);
    assert!(
        findings.iter().any(|f| f.message
            == "plant/K2:a takes no twin-ferrule of 2 ends: it takes ferrule. 2 conductors there need 2 \
                points: a block with more clamps on its net, or one joined to it by a jumper"),
        "{findings:?}"
    );
    // And unstated, the chain is short a point, and nothing there takes two.
    let mut design = sheets(one, "Cabinet(name = \"CAB\", wiring = Policy)\n");
    let (_, findings) = finish(&mut design);
    assert!(
        findings.iter().any(|f| f.message
            == "s joins K1, K2 and K3 by 2 conductors, a chain in that order: 2 ends land on K2, \
                which has 1 free point: 1 short; a block on s with 3 clamps or more is the star's hub, \
                and lands one conductor on each"),
        "{findings:?}"
    );
}

#[test]
fn a_ferrule_hint_is_only_given_where_stating_it_lands_two() {
    // K3's box clamp takes one fine end in a ferrule, or two, each in a
    // ferrule of its own, as a Finder relay's does. K3 is in the middle of
    // the chain: the finding says to state a ferrule there, and stated, it
    // takes the two, each finished on its own, and nothing is said.
    let relay = |two: &str| {
        format!(
            "box = Landing(gauge = [(mm2(0.25), mm2(4))], forms = [\
             Form(Bare, stranding = \"solid\"), Form(SINGLE, stranding = \"fine\"), \
             Form(Bare, stranding = \"solid\", conductors = 2), \
             Form(SINGLE, stranding = \"fine\", conductors = 2, gauge = [{two}])])\n\
             Relay = ComponentType(\"t.Relay\", pins = [\"L1\"], landing = {{\"L1\": box}})\n\
             s = Net(\"F3-L1\")\nCard(\"K1\", a = s)\nk3 = Relay(\"K3\", L1 = s)\nCard(\"K4\", a = s)\n"
        )
    };
    let fits = relay("(mm2(0.5), mm2(1.5))");
    let mut design = sheets(&fits, "Cabinet(name = \"CAB\", wiring = Policy)\n");
    let (_, findings) = finish(&mut design);
    let said: Vec<&str> = (findings.iter())
        .filter(|f| f.check == "wiring")
        .map(|f| f.message.as_str())
        .collect();
    assert_eq!(
        said,
        ["F3-L1 joins K1, K3 and K4 by 2 conductors, a chain in that order: 2 ends land on K3, \
          which has 1 free point: 1 short; K3:L1 takes 2 conductors as ferrule: state a ferrule there in the layout sheet for \
          1 more point"]
    );
    let mut design = sheets(
        &fits,
        "SINGLE(k3.L1)\nCabinet(name = \"CAB\", wiring = Policy)\n",
    );
    let (all, findings) = finish(&mut design);
    assert!(findings.is_empty(), "{findings:?}");
    let here = at(&all, "plant/K3:L1");
    assert_eq!(here.len(), 2, "{all:?}");
    assert!(here
        .iter()
        .all(|t| t.form == "ferrule" && t.ends.len() == 1));
    // Where two ferrules in the clamp are for smaller conductors than the
    // policy's, stating one would not pass, so the finding does not say to.
    let mut design = sheets(
        &relay("(mm2(0.14), mm2(0.34))"),
        "Cabinet(name = \"CAB\", wiring = Policy)\n",
    );
    let (_, findings) = finish(&mut design);
    let said = (findings.iter())
        .find(|f| f.check == "wiring")
        .unwrap_or_else(|| panic!("{findings:?}"));
    assert_eq!(
        said.message,
        "F3-L1 joins K1, K3 and K4 by 2 conductors, a chain in that order: 2 ends land on K3, which \
         has 1 free point: 1 short; a block on F3-L1 with 3 clamps or more is the star's hub, and \
         lands one conductor on each"
    );
}

#[test]
fn a_clamp_that_takes_two_conductors_is_given_two_each_finished_on_its_own() {
    // K2's clamp takes two conductors, as its datasheet states: the policy
    // lands two there, each in a ferrule of its own, and nothing needs
    // stating.
    let two = "two = Landing(conductors = 2, forms = [Form(SINGLE, stranding = \"fine\"), \
               Form(SINGLE, stranding = \"fine\", conductors = 2)])\n\
               Two = ComponentType(\"t.Two\", pins = [\"a\"], landing = {\"a\": two})\n\
               s = Net(\"s\")\nk1 = Two(\"K1\", a = s)\nk2 = Two(\"K2\", a = s)\nk3 = Two(\"K3\", a = s)\n";
    let mut design = sheets(two, "Cabinet(name = \"CAB\", wiring = Policy)\n");
    let (all, findings) = finish(&mut design);
    assert!(findings.is_empty(), "{findings:?}");
    let here = at(&all, "plant/K2:a");
    assert_eq!(here.len(), 2, "{all:?}");
    assert!(here
        .iter()
        .all(|t| t.form == "ferrule" && t.ends.len() == 1));
}

#[test]
fn every_net_short_of_points_is_said_at_once_with_all_that_takes_its_conductors() {
    // Three nets short of points, each said as a whole: the ends the star
    // lands on its hub, the points the hub has, and twins on the hub's
    // points for the rest. c has X4 as well, a block with points to spare:
    // the star lands on X3 and on X4 once each, and feeds nothing from X4.
    let schematic = "a = Net(\"a\")\nx1 = Block(\"X1\", p1 = a, p2 = a)\n\
        Card(\"K1\", a = a)\nCard(\"K2\", a = a)\nCard(\"K3\", a = a)\nCard(\"K4\", a = a)\n\
        b = Net(\"b\")\nx2 = Block(\"X2\", p1 = b, p2 = b)\n\
        Card(\"L1\", a = b)\nCard(\"L2\", a = b)\nCard(\"L3\", a = b)\n\
        c = Net(\"c\")\nx3 = Block(\"X3\", p1 = c, p2 = c)\nx4 = Block(\"X4\", p1 = c, p2 = c)\n\
        Card(\"M1\", a = c)\nCard(\"M2\", a = c)\nCard(\"M3\", a = c)\n";
    let cabinet = "Cabinet(name = \"CAB\", wiring = Policy)\n";
    // A build says each once: not again as a net that is not built, or
    // that nothing builds.
    let plant = project(
        PARTS,
        &[("plant.star", schematic), ("plant.layout.star", cabinet)],
    );
    let built = pf_build::load(&plant, Default::default(), &[]).unwrap();
    let checks: Vec<&str> = (built.derived.findings.iter())
        .filter(|f| f.outcome != Outcome::Pass && f.outcome != Outcome::NotApplicable)
        // The blocks are the generic's, not chosen; that is said apart.
        .filter(|f| f.check != "chosen")
        .map(|f| f.check.as_str())
        .collect();
    assert_eq!(checks, ["wiring"; 3], "{:?}", built.derived.findings);
    let mut design = sheets(schematic, cabinet);
    let (_, findings) = finish(&mut design);
    let said: Vec<&str> = (findings.iter())
        .filter(|f| f.check == "wiring")
        .map(|f| f.message.as_str())
        .collect();
    assert_eq!(
        said,
        [
            "a joins X1, K1, K2, K3 and K4 by 4 conductors, a star from X1: 4 ends land on X1, which \
             has 2 free points: 2 short; X1:1 and X1:2 each take 2 conductors as twin-ferrule: state a \
             twin-ferrule on each in the layout sheet for 2 more points",
            "b joins X2, L1, L2 and L3 by 3 conductors, a star from X2: 3 ends land on X2, which has 2 \
             free points: 1 short; X2:1 takes 2 conductors as twin-ferrule: state a twin-ferrule there \
             in the layout sheet for 1 more point",
            "c joins X3, M1, M2, M3 and X4 by 4 conductors, a star from X3: 4 ends land on X3, which \
             has 2 free points: 2 short; X3:1 and X3:2 each take 2 conductors as twin-ferrule: state a \
             twin-ferrule on each in the layout sheet for 2 more points",
        ]
    );
    // One round of what they say, and everything is wired.
    let mut design = sheets(
        schematic,
        &format!("TWIN(x1.p1)\nTWIN(x1.p2)\nTWIN(x2.p1)\nTWIN(x3.p1)\nTWIN(x3.p2)\n{cabinet}"),
    );
    let (_, findings) = finish(&mut design);
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn an_end_nothing_finishes_is_reported_and_a_missing_part_says_which() {
    // The port's ferrule form names no ferrule for 1.5 mm2: the end is
    // left, with the reason.
    let cards = "n = Net(\"n\")\nk1 = Card(\"K1\", a = n)\nk2 = Card(\"K2\", a = n)\n";
    let mut design = sheets(
        cards,
        "Wire(\"W1\", k1.a, k2.a, gauge = mm2(1.5))\nCabinet(name = \"CAB\", wiring = Policy)\n",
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
    let mut design = sheets(cards, "Wire(\"W1\", k1.a, k2.a)\n");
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
    let mut design = sheets(
        "Lands = ComponentType(\"t.Lands\", pins = [\"a\"], landing = {\"a\": Landing()})\n\
         n = Net(\"n\")\nk1 = Lands(\"K1\", a = n)\nk2 = Lands(\"K2\", a = n)\n",
        "Wire(\"W1\", k1.a, k2.a)\n",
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
    let schematic = "n = Net(\"n\")\nk1 = Card(\"K1\", a = n)\nk2 = Card(\"K2\", a = n)\n";
    let layout = "Wire(\"W1\", k1.a, k2.a)\nCabinet(name = \"CAB\", wiring = Policy)\n";
    let mut design = sheets(schematic, layout);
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
        Card = ComponentType(\"t.Card\", pins = [\"a\", \"b\"], landing = {{\"a\": point, \"b\": point}})\n");
    let mut again = evaluate(&project(
        &changed,
        &[("plant.star", schematic), ("plant.layout.star", layout)],
    ));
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
fn a_conductor_stated_alone_gets_the_first_form_that_takes_it() {
    // A ferrule where one is for its size, else the next form: a 24 AWG end
    // goes in bare, since no ferrule here is for an AWG size.
    let mut design = sheets(
        r#"
plug = Landing(gauge = [(mm2(0.2), mm2(2.5)), (awg(24), awg(12))], forms = [
    Form(Bare, stranding = "solid"),
    Form(SINGLE, stranding = "fine", gauge = [(mm2(0.25), mm2(2.5))]),
    Form(Bare, stranding = "fine", gauge = [(mm2(0.2), mm2(2.5)), (awg(24), awg(12))]),
])
Plug = ComponentType("t.Plug", pins = ["a", "b"], landing = {"a": plug, "b": plug})
a = Net("a")
b = Net("b")
x1 = Plug("X1", a = a, b = b)
x2 = Plug("X2", a = a, b = b)
"#,
        r#"load("@pf/generics.star", "CONDUCTOR")
Thin = ConductorType("t.Thin", parent = CONDUCTOR, attributes = {
    "gauge": Attribute(awg, default = awg(24)), "stranding": Attribute(str, default = "fine")})
Wire("W1", x1.a, x2.a)
Thin("W2", x1.b, x2.b)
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
    let mut design = sheets(
        "n = Net(\"n\")\nk1 = Card(\"K1\", a = n)\nk2 = Card(\"K2\", a = n)\n",
        "Wire(\"W1\", Bare(k1.a), k2.a)\n",
    );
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
fn a_stranded_conductor_takes_the_form_for_stranded_and_no_form_for_fine() {
    // A spring clamp whose datasheet gives solid, stranded and fine-stranded
    // their own rows: stranded goes in bare, fine in a ferrule.
    let schematic = r#"
clamp = Landing(gauge = [(mm2(0.25), mm2(4))], forms = [
    Form(Bare, stranding = "solid"),
    Form(Bare, stranding = "stranded"),
    Form(SINGLE, stranding = "fine"),
])
Clamp = ComponentType("t.Clamp", pins = ["a", "b"], landing = {"a": clamp, "b": clamp})
a = Net("a")
b = Net("b")
x1 = Clamp("X1", a = a, b = b)
k1 = Card("K1", a = a)
x2 = Clamp("X2", a = b)
"#;
    let mut design = sheets(
        schematic,
        "Wire(\"W1\", x1.a, k1.a, stranding = \"stranded\")\n\
         Wire(\"W2\", x1.b, x2.a)\n",
    );
    let (all, findings) = finish(&mut design);
    let on = |port: &str| {
        let found = at(&all, port);
        found.first().map(|t| (t.form.as_str(), spec(t)))
    };
    assert_eq!(on("plant/X1:a"), Some(("bare", "-")));
    assert_eq!(on("plant/X1:b"), Some(("ferrule", "0.5 mm2")));
    // A card's clamp states a ferrule for fine-stranded and nothing for
    // stranded: the stranded end is not finished as if it were fine.
    assert_eq!(on("plant/K1:a"), None);
    let messages: Vec<&str> = findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(
        messages,
        ["plant/connection:W1#b lands on plant/K1:a and is not finished: the port takes \
          bare, solid; ferrule, fine; 2 ends in one twin-ferrule, 0.5–1 mm2, and none of it is for 1 stranded end of 0.5 mm2"]
    );
}

#[test]
fn a_contact_the_connector_brings_goes_on_every_end_and_on_the_connectors_bill() {
    let mut design = sheets(
        r#"load("@pf/generics.star", "CONTACT"); load("@pf/components.star", "part_with")
CONTACT = Crimp(part_with(CONTACT, mpn = "C-1"), gauge = [mm2(0.5)])
Housing = ComponentType("t.Housing", pins = ["c1", "c2"],
    landing = {"c1": Landing(contact = CONTACT), "c2": Landing(contact = CONTACT)})
a = Net("a")
b = Net("b")
x1 = Housing("X1", c1 = a, c2 = b)
k1 = Card("K1", a = a)
k2 = Card("K2", a = b)
"#,
        r#"
Wire("W1", x1.c1, k1.a)
Wire("W2", x1.c2, k2.a)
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
    let body = "n = Net(\"n\")\nCard(\"K1\", a = n)\nCard(\"K2\", a = n)\n";
    let mut design = sheets(body, "");
    let (_, findings) = finish(&mut design);
    let unbuilt: Vec<&str> = (findings.iter())
        .filter(|f| f.id.ends_with("#unbuilt"))
        .map(|f| f.message.as_str())
        .collect();
    assert_eq!(
        unbuilt,
        [
            "nothing builds net n of plant: 2 ports take a conductor there, and none lands; plant is in \
             no assembly: a layout sheet beside its sheet states the conductors that build them, or \
             makes it one, Cabinet(...), whose wiring policy derives them",
        ]
    );
    // Many nets are one finding, which names a few and counts the rest, and
    // its subjects are every port that waits.
    let many: String = (1..=6)
        .map(|i| {
            format!("n{i} = Net(\"n{i}\")\nCard(\"A{i}\", a = n{i})\nCard(\"B{i}\", a = n{i})\n")
        })
        .collect();
    let mut design = sheets(&many, "");
    let (_, findings) = finish(&mut design);
    let unbuilt: Vec<&Finding> = (findings.iter())
        .filter(|f| f.id.ends_with("#unbuilt"))
        .collect();
    assert_eq!(unbuilt.len(), 1, "{unbuilt:?}");
    assert!(
        unbuilt[0]
            .message
            .starts_with("nothing builds 6 nets, n1, n2, n3 and 3 more, of plant: 12 ports take"),
        "{}",
        unbuilt[0].message
    );
    assert_eq!(unbuilt[0].subjects.len(), 12);
    // An assembly with no policy says its layout sheet states none.
    let mut design = sheets(body, "Cabinet(name = \"CAB\")\n");
    let (_, findings) = finish(&mut design);
    assert!(
        findings.iter().any(|f| f.message.ends_with(
            "plant's layout sheet states no conductor on them, and has no wiring policy to derive one"
        )),
        "{findings:?}"
    );
    // In a cabinet the wiring policy derives the conductor first.
    let mut design = sheets(body, "Cabinet(name = \"CAB\", wiring = Policy)\n");
    let (all, findings) = finish(&mut design);
    assert!(
        !findings.iter().any(|f| f.id.ends_with("#unbuilt")),
        "{findings:?}"
    );
    assert_eq!(all.len(), 2);
}

#[test]
fn a_module_with_no_layout_sheet_says_so_once_and_what_that_sheet_states() {
    let unbuilt = |design: &mut Design| -> Vec<String> {
        let (_, findings) = finish(design);
        (findings.iter())
            .filter(|f| f.id.ends_with("#unbuilt"))
            .map(|f| f.message.clone())
            .collect()
    };
    // A schematic checked before its layout sheet is written.
    let body =
        "a = Net(\"a\")\nb = Net(\"b\")\nCard(\"K1\", a = a, b = b)\nCard(\"K2\", a = a, b = b)\n";
    let mut design = evaluate(&project(PARTS, &[("plant.star", body)]));
    assert_eq!(
        unbuilt(&mut design),
        [
            "nothing builds nets a and b of plant: 4 ports take a conductor there, and none lands; plant \
             has no layout sheet: plant.layout.star beside plant.star states the conductors that build \
             them, the Panel that places its parts and the kind call, Cabinet(...), whose wiring policy \
             derives the rest"
        ]
    );
    // A cabinet in a system, before its own layout sheet: the cabinet's
    // nets are its own sheet's to build, not the system's.
    let mut design = evaluate(&project(
        PARTS,
        &[
            ("cabinet.star", body),
            ("plant.star", "Module('cabinet.star')(name = 'CAB')\n"),
            ("plant.layout.star", "System(name = 'PLANT')\n"),
        ],
    ));
    assert_eq!(
        unbuilt(&mut design),
        [
            "nothing builds nets a and b of CAB: 4 ports take a conductor there, and none lands; CAB has \
             no layout sheet: cabinet.layout.star beside cabinet.star states the conductors that build \
             them, the Panel that places its parts and the kind call, Cabinet(...), whose wiring policy \
             derives the rest"
        ]
    );
}

#[test]
fn a_net_the_cabinets_io_names_is_wired_inside_it_from_where_the_field_enters() {
    // The cabinet's schematic puts its io on a block first and a card
    // second: the policy joins the two with one conductor, owned by the
    // cabinet, on the net the plant made.
    let plant = project(
        PARTS,
        &[
            (
                "cabinet.star",
                "feed = io(Net)\nx1 = Block('X1', p1 = feed)\nCard('K1', a = feed)\n",
            ),
            (
                "cabinet.layout.star",
                "bind(feed, x1.p1)\nCabinet(name = 'CAB', wiring = Policy)\n",
            ),
            (
                "plant.star",
                "Cab = Module('cabinet.star')\nfeed = Net('feed')\n\
                 Card('S1', a = feed)\nCab('CAB', feed = feed)\n",
            ),
            ("plant.layout.star", "System(name = 'PLANT')\n"),
        ],
    );
    let mut design = evaluate(&plant);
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
    // The lead belongs to the harness and lands where the cabinet's
    // schematic has the field enter, X1's first point, which its layout
    // sheet gives a twin ferrule: the policy wires onward from that point,
    // and the twin over the lead and the wire is the cabinet's, which has
    // both in hand.
    let plant = project(
        PARTS,
        &[
            ("harness.star", "end = io(Net)\nk = Card('K', a = end)\n"),
            (
                "harness.layout.star",
                "l3 = Wire('L3', k.a)\nbind(end, l3)\nHarness(name = 'H1')\n",
            ),
            (
                "cabinet.star",
                "feed = io(Net)\nx1 = Block('X1', p1 = feed)\nCard('P1', a = feed)\n",
            ),
            (
                "cabinet.layout.star",
                "TWIN(x1.p1)\nbind(feed, x1.p1)\nCabinet(name = 'CAB', wiring = Policy)\n",
            ),
            (
                "plant.star",
                "H = Module('harness.star')\nCab = Module('cabinet.star')\npoint = Net('x3')\n\
                 H('H1', end = point)\nCab('CAB', feed = point)\n",
            ),
            ("plant.layout.star", "System(name = 'PLANT')\n"),
        ],
    );
    let mut design = evaluate(&plant);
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
