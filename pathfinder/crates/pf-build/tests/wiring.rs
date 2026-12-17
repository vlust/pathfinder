use std::sync::atomic::{AtomicUsize, Ordering};

use pf_aspects::Outcome;
use pf_eval::evaluate_source;
use pf_ir::{Design, Provenance};
use pf_wiring::{realize, restore, TOOL};

/// A library of two parts and a conductor: a two-point terminal block, a
/// card with two points, and a wire; and a cabinet that wires by `strategy`.
const PARTS: &str = r#"
load("@pf/components.star", "Attribute", "ComponentType", "ConductorType", "Part", "Pin"); load("@pf/generics.star", "CONDUCTOR", "FEED_THROUGH_TERMINAL_BLOCK")
load("@pf/specs.star", "Landing", "Mating", "UNLIMITED")
load("@pf/wiring.star", "Chain", "Star", "WiringPolicy")
load("@pf/colours.star", "RD", "WH")

point = Landing(gauge = [(mm2(0.25), mm2(4))], insulation = UNLIMITED)
Block = ComponentType("t.Block", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = {"p1": "1", "p2": "2"},
    nets = [["1", "2"]],
    landing = {"p1": point, "p2": point})
Card = ComponentType("t.Card", pins = ["a", "b"],
    landing = {"a": point, "b": point})
Wire = ConductorType("t.Wire", parent = CONDUCTOR,
    attributes = {"colour": Attribute(str, required = True), "gauge": Attribute(mm2, required = True)})
Dc24 = net(Net, netclass = "dc24v")
"#;

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A plant of a schematic and its layout sheet, over the parts above and
/// [`RAIL`]; its layout sheet has `Policy`, which wires by `strategy`.
fn sheet(schematic: &str, layout: &str, strategy: &str) -> Design {
    evaluated(schematic, layout, strategy).unwrap_or_else(|e| panic!("{e}"))
}

/// [`sheet`], or the error that stops its evaluation. The layout sheet's own
/// lines start at line 5.
fn evaluated(schematic: &str, layout: &str, strategy: &str) -> Result<Design, String> {
    let root = std::env::temp_dir().join(format!(
        "pf-wiring-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("parts.star"), format!("{PARTS}{RAIL}")).unwrap();
    let parts =
        "load('parts.star', 'Block', 'Card', 'Wire', 'Dc24', 'Bus', 'Bridge', 'Ground', 'Socket', \
         'Coupler', 'Slice', 'Breaker', 'Busbar', 'Box', 'Gland')\n";
    std::fs::write(root.join("plant.star"), format!("{parts}{schematic}")).unwrap();
    std::fs::write(
        root.join("plant.layout.star"),
        format!(
            "load('parts.star', 'Wire', 'Dc24')\n\
             load('@pf/wiring.star', 'Chain', 'Star', 'Wired', 'WiringPolicy')\nload('@pf/colours.star', 'BU', 'RD', 'WH'); \
             load('@pf/layout.star', 'Panel', 'Rail', 'Row')\n\
             Policy = WiringPolicy(conductor = Wire, default_gauge = mm2(0.75), colour = {{Dc24: RD}}, \
             default_colour = WH, strategy = {strategy})\n{layout}"
        ),
    )
    .unwrap();
    let design = pf_eval::evaluate(&root.join("plant.star"))
        .map(|evaluation| evaluation.design)
        .map_err(|e| e.to_string());
    std::fs::remove_dir_all(&root).unwrap();
    design
}

/// What a layout sheet says to have its cabinet wired by the policy.
const CABINET: &str = "Cabinet(name = \"CAB\", wiring = Policy)\n";

/// The conductors the policy derived: the pins of each end, and its colour.
fn wires(design: &Design) -> Vec<(String, String, String)> {
    let derived = Some(Provenance::Derived { tool: TOOL.into() });
    let mut out: Vec<_> = (design.connections.iter())
        .filter(|c| c.origin == derived)
        .map(|c| {
            (
                c.a.port().unwrap().to_owned(),
                c.b.port().unwrap().to_owned(),
                c.attributes["colour"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    out.sort();
    out
}

/// Each net by id, with its pins.
fn nets(design: &Design) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = (design.nets.iter())
        .map(|net| {
            let mut pins: Vec<String> = (design.ports.iter())
                .filter(|p| p.net == net.id)
                .map(|p| p.id.clone())
                .collect();
            pins.sort();
            (net.id.clone(), pins)
        })
        .collect();
    out.sort();
    out
}

#[test]
fn a_net_across_three_groups_is_a_star_from_the_block_coloured_by_its_class() {
    let mut design = sheet(
        r#"
rail = Dc24("rail")
Block("X1", p1 = rail, p2 = rail)
Card("K1", a = rail)
Card("K2", a = rail)
"#,
        CABINET,
        "Star()",
    );
    let sheet_nets = nets(&design);
    let findings = realize(&mut design).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
    // The block is the hub: its first point, then its second, both of which
    // the sheet put on the net.
    assert_eq!(
        wires(&design),
        [
            ("plant/X1:1".into(), "plant/K1:a".into(), "RD".into()),
            ("plant/X1:2".into(), "plant/K2:a".into(), "RD".into()),
        ]
    );
    let wire = (design.connections.iter())
        .find(|c| c.id == "plant/connection:W1")
        .unwrap();
    assert_eq!(wire.net, "plant/net:rail");
    assert_eq!(wire.by, "conductor");
    assert_eq!(
        wire.provenance["gauge"],
        Provenance::Derived { tool: TOOL.into() }
    );
    assert_eq!(wire.ty.as_deref(), Some("t.Wire"));
    assert!(design.types.contains_key("t.Wire"));
    // The net the sheet stated is still there, with exactly the pins it
    // had, and the module says what built it.
    let rail = |design: &Design| {
        nets(design)
            .into_iter()
            .find(|(id, _)| id == "plant/net:rail")
            .unwrap()
            .1
    };
    assert_eq!(
        rail(&design),
        rail(&{
            let mut sheet = design.clone();
            restore(&mut sheet);
            sheet
        })
    );
    assert_eq!(nets(&design), sheet_nets);
    let realized = &design.instance("plant").unwrap().aspects["realized"]["plant/net:rail"];
    assert_eq!(realized["rule"], "star");
    assert_eq!(
        realized["conductors"],
        serde_json::json!(["plant/connection:W1", "plant/connection:W2"])
    );
    // Restored, the sheet is the sheet again.
    restore(&mut design);
    assert_eq!(nets(&design), sheet_nets);
    assert!(design.connections.is_empty());
    assert!(design.validate().is_ok());
}

#[test]
fn without_a_hub_the_groups_are_chained_and_a_full_group_is_a_finding() {
    let mut design = sheet(
        r#"
s = Net("s")
Card("K1", a = s)
Card("K2", a = s)
Card("K3", a = s)
"#,
        CABINET,
        "Chain()",
    );
    let findings = realize(&mut design).unwrap();
    // A chain lands two ends on K2, in its middle, and K2 has one point:
    // nothing is wired, and the finding says so. K2 is a card, which no
    // jumper joins a block to: the finding says what it lacks and no more.
    let [finding] = &findings[..] else {
        panic!("{findings:?}")
    };
    assert_eq!(finding.check, "wiring");
    assert_eq!(finding.outcome, Outcome::Fail);
    assert_eq!(
        finding.message,
        "s joins K1, K2 and K3 by 2 conductors, a chain in that order: 2 ends land on K2, which has \
         1 free point: 1 short"
    );
    assert!(wires(&design).is_empty());

    let mut design = sheet(
        r#"
s = Net("s")
Card("K1", a = s)
Card("K2", a = s)
"#,
        CABINET,
        "Chain()",
    );
    assert!(realize(&mut design).unwrap().is_empty());
    assert_eq!(
        wires(&design),
        [("plant/K1:a".into(), "plant/K2:a".into(), "WH".into())]
    );
}

#[test]
fn a_net_already_wired_or_outside_a_policy_is_left_alone() {
    let body = r#"
s = Net("s")
w = Net("W-1")
k1 = Card("K1", a = s, b = w)
Card("K2", a = s)
k3 = Card("K3", a = w)
"#;
    let wire = "Wire(\"W-1\", k1.b, k3.a, colour = \"BK\", gauge = mm2(1))\n";
    // No policy: nothing changes at all.
    let mut design = sheet(body, wire, "Star()");
    let unchanged = design.clone();
    assert!(realize(&mut design).unwrap().is_empty());
    assert_eq!(design, unchanged);
    // A policy: s gets a conductor; the net W-1 implies is built by it,
    // and keeps only that.
    let mut design = sheet(body, &format!("{wire}{CABINET}"), "Star()");
    realize(&mut design).unwrap();
    assert_eq!(
        wires(&design),
        [("plant/K1:a".into(), "plant/K2:a".into(), "WH".into())]
    );
}

#[test]
fn a_partly_stated_net_is_finished_by_the_policy() {
    // Three groups on one net, and one conductor the sheet states between
    // two of them: it joins those two and takes its points, and the policy
    // wires the third from the hub's free point.
    let mut design = sheet(
        r#"
rail = Dc24("rail")
x1 = Block("X1", p1 = rail, p2 = rail)
k1 = Card("K1", a = rail)
Card("K2", a = rail)
"#,
        &format!("Wire(\"W1\", x1.p1, k1.a, colour = \"BK\", gauge = mm2(1.5))\n{CABINET}"),
        "Star()",
    );
    realize(&mut design).unwrap();
    assert_eq!(
        wires(&design),
        [("plant/X1:2".into(), "plant/K2:a".into(), "RD".into())]
    );
    // The stated one keeps what the sheet gave it.
    let w1 = (design.connections.iter())
        .find(|c| c.id == "plant/connection:W1")
        .unwrap();
    assert_eq!(w1.attributes["colour"], "BK");
}

#[test]
fn a_net_through_a_connectors_face_is_wired_from_its_other_side() {
    // A signal arriving through the sheet's io on a panel socket's face:
    // the face is joined by what mates with it, and the rest of the net,
    // behind the wall, is the policy's around the wire the sheet states.
    let mut design = sheet(
        r#"
sig = io(Net)
x9 = Socket("X9", face1 = sig, back1 = sig)
x1 = Block("X1", p1 = sig, p2 = sig)
Card("K1", a = sig)
"#,
        &format!(
            "Wire(\"W1\", x9.back1, x1.p1, colour = \"BK\", gauge = mm2(0.5))\nbind(sig, x9.face1)\n{CABINET}"
        ),
        "Star()",
    );
    let findings = realize(&mut design).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
    assert_eq!(
        wires(&design),
        [("plant/X1:2".into(), "plant/K1:a".into(), "WH".into())]
    );
    // With nothing stated, the socket's back is one more point to join.
    let mut design = sheet(
        r#"
sig = io(Net)
x9 = Socket("X9", face1 = sig, back1 = sig)
x1 = Block("X1", p1 = sig, p2 = sig)
Card("K1", a = sig)
"#,
        &format!("bind(sig, x9.face1)\n{CABINET}"),
        "Star()",
    );
    realize(&mut design).unwrap();
    assert_eq!(
        wires(&design),
        [
            ("plant/X1:1".into(), "plant/K1:a".into(), "WH".into()),
            ("plant/X1:2".into(), "plant/X9:back.1".into(), "WH".into()),
        ]
    );
}

#[test]
fn a_lock_keeps_built_wires_and_reports_every_difference_the_rule_makes() {
    use pf_wiring::{lock_of, realize_locked, Lock};
    use std::collections::BTreeMap;
    let body = |third: &str| {
        format!(
            r#"
rail = Dc24("rail")
Block("X1", p1 = rail, p2 = rail)
Card("K1", a = rail)
{third}
"#
        )
    };
    let mut design = sheet(&body("Card(\"K2\", a = rail)"), CABINET, "Star()");
    realize(&mut design).unwrap();
    let lock: Lock = lock_of(&design, "plant");
    assert_eq!(lock.conductors.len(), 2);
    assert_eq!(
        (lock.conductors[0].a.as_str(), lock.conductors[0].b.as_str()),
        ("K1:a", "X1:1")
    );
    let locks = BTreeMap::from([(
        "plant".to_owned(),
        ("plant.wiring.lock.json".to_owned(), lock.clone()),
    )]);
    // Built again unchanged: the same conductors, under their locked names,
    // with their values as inputs, and nothing to report.
    let mut again = sheet(&body("Card(\"K2\", a = rail)"), CABINET, "Star()");
    assert!(realize_locked(&mut again, &BTreeMap::new(), &locks)
        .unwrap()
        .is_empty());
    assert_eq!(lock_of(&again, "plant"), lock);
    let w1 = |design: &Design| {
        (design.connections.iter())
            .find(|c| c.id == "plant/connection:W1")
            .cloned()
            .unwrap()
    };
    assert_eq!(again.connections, {
        let mut built = design.connections.clone();
        for c in &mut built {
            for source in c.provenance.values_mut() {
                *source = Provenance::Input {
                    source: "plant.wiring.lock.json".into(),
                };
            }
        }
        built
    });
    assert_eq!(
        w1(&again).provenance["colour"],
        Provenance::Input {
            source: "plant.wiring.lock.json".into()
        }
    );
    // K2 moves to its other point: the wire to K1 keeps X1 point 1, and the
    // change is two findings, one gone and one new.
    let mut moved = sheet(&body("Card(\"K2\", b = rail)"), CABINET, "Star()");
    let findings = realize_locked(&mut moved, &BTreeMap::new(), &locks).unwrap();
    let messages: Vec<&str> = findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "the rule derives a conductor from K2:b to X1:2 that plant.wiring.lock.json does not have; run pf lock to keep it",
            "plant.wiring.lock.json has W2 from K2:a to X1:2, and the rule no longer derives it",
        ]
    );
    assert!(findings
        .iter()
        .all(|f| f.check == "wiring-lock" && f.outcome == Outcome::Fail));
    assert_eq!(w1(&moved).attributes["colour"], "RD");
}

/// Two distribution blocks bridged into one rail: each offers a parameter
/// over both clamps beside one for each, and a slot a bridge is mounted in.
const RAIL: &str = r#"load("@pf/generics.star", "FEED_THROUGH_TERMINAL_BLOCK", "JUMPER", "PANEL_CONNECTOR", "PE_TERMINAL_BLOCK")
Bus = ComponentType("t.Bus", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = {"p1": "1", "p2": "2",
    "p": ["1", "2"], "bridge": Pin("bridge", optional = True)},
    nets = [["1", "2", "bridge"]], construction = ["bridge"],
    landing = {"p1": point, "p2": point}, part = Part(width = mm(5.2)))
Bridge = ComponentType("t.Bridge", parent = JUMPER, pins = ["a", "b"], nets = [["a", "b"]],
    construction = ["a", "b"])
Ground = ComponentType("t.Ground", parent = PE_TERMINAL_BLOCK, pins = {"p1": "1", "p2": "2",
    "foot": Pin("foot", optional = True)}, nets = [["1", "2", "foot"]], construction = ["foot"],
    landing = {"p1": point, "p2": point})
Coupler = ComponentType("t.Coupler", pins = {"up": "Up", "c24": "+24 V contact"},
    nets = [["Up", "+24 V contact"]], construction = ["+24 V contact"], landing = {"up": point})
Slice = ComponentType("t.Slice", pins = {"c24": "+24 V contact", "in1": "1"},
    construction = ["+24 V contact"], landing = {"in1": point})
Breaker = ComponentType("t.Breaker", pins = {"l": "L", "bus": "bus"}, nets = [["L", "bus"]],
    construction = ["bus"], landing = {"l": point})
Busbar = ComponentType("t.Busbar", pins = {"p1": "1", "p2": "2"}, construction = ["1", "2"])
Box = ComponentType("t.Box", pins = {"body": "PE body", "gland": "PE gland plate"},
    nets = [["PE body", "PE gland plate"]], construction = ["PE gland plate"], landing = {"body": point})
Gland = ComponentType("t.Gland", pins = ["pe"], construction = ["pe"])
Socket = ComponentType("t.Socket", parent = PANEL_CONNECTOR, pins = {"face1": "face.1", "back1": "back.1"},
    nets = [["face.1", "back.1"]], mating = Mating(face = ["face.1"], family = "t", role = "receptacle",
    cavities = ["1"]), landing = {"back1": point})
"#;

#[test]
fn a_net_short_of_points_is_said_whole_and_the_points_it_names_settle_it() {
    // Four cards fed from X1, whose two clamps are the hub's only points:
    // the star lands four ends on X1. The finding says so once, for the
    // net, and what another block like X1 takes on the rail.
    let schematic = r#"
l1 = Dc24("L1")
x1 = Bus("X1", p = l1)
Card("K1", a = l1)
Card("K2", a = l1)
Card("K3", a = l1)
Card("K4", a = l1)
"#;
    let mut design = sheet(schematic, CABINET, "Star()");
    let findings = realize(&mut design).unwrap();
    let [finding] = &findings[..] else {
        panic!("{findings:?}")
    };
    assert_eq!(
        finding.message,
        "L1 joins X1, K1, K2, K3 and K4 by 4 conductors, a star from X1: 4 ends land on X1, which has \
         2 free points: 2 short; for 2 more points on X1: a block with more clamps, or another block \
         joined to X1 by a jumper and put on L1; another block like X1 gives 2 points on L1 and takes \
         5.2 mm of rail"
    );
    assert!(wires(&design).is_empty());
    // A block on its own is one more group the hub feeds: X1 is as short
    // as before, and one more.
    let mut design = sheet(
        &format!("{schematic}Bus(\"X2\", p = l1)\n"),
        CABINET,
        "Star()",
    );
    let findings = realize(&mut design).unwrap();
    assert!(
        findings[0].message.starts_with(
            "L1 joins X1, K1, K2, K3, K4 and X2 by 5 conductors, a star from X1: 5 ends land on X1, \
             which has 2 free points: 3 short"
        ),
        "{findings:?}"
    );
    // Joined to X1 by a jumper, as the finding says, its two points are the
    // hub's, and the net is wired as a star from it.
    let mut design = sheet(
        &format!(
            "{schematic}x2 = Bus(\"X2\", p = l1)\nBridge(\"B1\", a = x1.bridge, b = x2.bridge)\n"
        ),
        CABINET,
        "Star()",
    );
    assert!(realize(&mut design).unwrap().is_empty());
    assert_eq!(wires(&design).len(), 4);
}

#[test]
fn a_star_whose_hub_is_short_feeds_no_group_from_another() {
    // X2 and X3, jumpered, are the hub, with four points for five groups;
    // X1 has two to spare. The star is built as stated: nothing is fed
    // from X1, nothing is wired, and the finding names the hub's need.
    let schematic = r#"
l1 = Dc24("L1")
Bus("X1", p = l1)
Card("K1", a = l1)
Card("K2", a = l1)
Card("K3", a = l1)
Card("K4", a = l1)
x2 = Bus("X2", p = l1)
x3 = Bus("X3", p = l1)
Bridge("B1", a = x2.bridge, b = x3.bridge)
"#;
    let mut design = sheet(schematic, CABINET, "Star()");
    let findings = realize(&mut design).unwrap();
    let [finding] = &findings[..] else {
        panic!("{findings:?}")
    };
    assert_eq!(
        finding.message,
        "L1 joins (X2, X3), K1, K2, K3, K4 and X1 by 5 conductors, a star from (X2, X3): 5 ends land \
         on (X2, X3), which has 4 free points: 1 short; for 1 more point on (X2, X3): a block with \
         more clamps, or another block joined to X2 or X3 by a jumper and put on L1; another block \
         like X2 gives 2 points on L1 and takes 5.2 mm of rail"
    );
    assert!(spans(&design).is_empty());

    // Exactly what it names, another block joined to X3 by a jumper and put
    // on L1, settles the net in one pass: a star from the hub, one end on
    // every other group.
    let mut design = sheet(
        &format!(
            "{schematic}x4 = Bus(\"X4\", p = l1)\nBridge(\"B2\", a = x3.bridge, b = x4.bridge)\n"
        ),
        CABINET,
        "Star()",
    );
    let findings = realize(&mut design).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
    let spans = spans(&design);
    assert_eq!(spans.len(), 5);
    let hub = |port: &str| {
        ["plant/X2:", "plant/X3:", "plant/X4:"]
            .iter()
            .any(|h| port.starts_with(h))
    };
    for (a, b) in &spans {
        assert!(
            hub(a) != hub(b),
            "{a} to {b} is not from the hub, in {spans:?}"
        );
    }
    let x1 = spans
        .iter()
        .filter(|(a, b)| a.starts_with("plant/X1:") || b.starts_with("plant/X1:"));
    assert_eq!(x1.count(), 1, "{spans:?}");
}

#[test]
fn a_bridged_block_left_off_the_net_gets_no_conductor_and_is_named() {
    let mut design = sheet(
        r#"
rail = Dc24("rail")
x1 = Bus("X1", p = rail)
x2 = Bus("X2")
Bridge("B1", a = x1.bridge, b = x2.bridge)
Card("K1", a = rail)
Card("K2", a = rail)
Card("K3", a = rail)
"#,
        CABINET,
        "Star()",
    );
    let findings = realize(&mut design).unwrap();
    // X1's two clamps take two of the three conductors; X2 is metal on the
    // rail but on no net, so nothing lands on it.
    assert!(wires(&design)
        .iter()
        .all(|(a, b, _)| !a.starts_with("plant/X2:") && !b.starts_with("plant/X2:")));
    let named = findings
        .iter()
        .find(|f| f.id == "wiring:plant/X2#off-net")
        .unwrap_or_else(|| panic!("{findings:?}"));
    assert_eq!(named.subjects, ["plant/X2"]);
    assert_eq!(
        named.message,
        "X2 is joined to rail through X1, and none of its ports is on a net, so nothing lands on it; put X2 on the net"
    );
    // Put on the net with one argument, it takes the third.
    let mut design = sheet(
        r#"
rail = Dc24("rail")
x1 = Bus("X1", p = rail)
x2 = Bus("X2", p = rail)
Bridge("B1", a = x1.bridge, b = x2.bridge)
Card("K1", a = rail)
Card("K2", a = rail)
Card("K3", a = rail)
"#,
        CABINET,
        "Star()",
    );
    let sheet_nets = nets(&design);
    assert!(realize(&mut design).unwrap().is_empty());
    assert_eq!(wires(&design).len(), 3);
    // Only a sheet changes a net: every one keeps its id and its ports.
    assert_eq!(nets(&design), sheet_nets);
}

/// The derived conductors, both ends, without their colour.
fn spans(design: &Design) -> Vec<(String, String)> {
    wires(design).into_iter().map(|(a, b, _)| (a, b)).collect()
}

/// What `pf_checks::open` says about a design.
fn opened(design: &Design) -> Vec<pf_aspects::Finding> {
    let conductors = pf_aspects::conductors(design).unwrap();
    pf_checks::open(design, &conductors).unwrap()
}

#[test]
fn power_contacts_on_the_net_conductors_land_on_are_joined_by_mounting() {
    // A coupler and two terminals: their +24 V contacts touch side by
    // side, and the coupler's own metal joins its Up clamp to its contact.
    // The sheet gives the contacts the +24 V net itself, which a supply
    // block and a card's clamp are on as well: one potential. Mounting
    // joins the contacts, the coupler joins them to Up, and the policy
    // wires only what is still apart: the card and Up, from the block.
    let schematic = r#"
p24 = Dc24("+24V IO")
Block("X1", p1 = p24, p2 = p24)
Card("K1", a = p24)
a10 = Coupler("A10", up = p24, c24 = p24)
a11 = Slice("A11", c24 = p24)
a12 = Slice("A12", c24 = p24)
"#;
    let expected = [
        ("plant/X1:1".to_owned(), "plant/A10:Up".to_owned()),
        ("plant/X1:2".to_owned(), "plant/K1:a".to_owned()),
    ];
    let mut design = sheet(schematic, CABINET, "Star()");
    assert!(realize(&mut design).unwrap().is_empty());
    assert_eq!(spans(&design), expected);
    assert!(opened(&design).is_empty(), "{:?}", opened(&design));
    // On a rail, side by side, the same.
    let mut design = sheet(
        schematic,
        &format!("Panel(Rail(Row(a10, a11, a12)))\n{CABINET}"),
        "Star()",
    );
    assert!(realize(&mut design).unwrap().is_empty());
    assert_eq!(spans(&design), expected);
    assert!(opened(&design).is_empty(), "{:?}", opened(&design));
    // Given a net of their own, the contacts are wired exactly as before.
    let mut design = sheet(
        &schematic.replace("c24 = p24", "c24 = rail").replace(
            "p24 = Dc24(\"+24V IO\")",
            "p24 = Dc24(\"+24V IO\")\nrail = Net(\"PC +24V\")",
        ),
        CABINET,
        "Star()",
    );
    assert!(realize(&mut design).unwrap().is_empty());
    assert_eq!(spans(&design), expected);
    assert!(opened(&design).is_empty(), "{:?}", opened(&design));
}

#[test]
fn contacts_that_do_not_stand_side_by_side_are_named_with_what_stands_between() {
    // K9 stands between A10 and A11 on the rail and has no contact on the
    // net, so A11 and A12 touch each other and not A10. Nothing of theirs
    // takes a conductor: the net is not wired, and both findings say which
    // contacts are apart and why, beside what the net needs.
    let mut design = sheet(
        r#"
p24 = Dc24("+24V IO")
Block("X1", p1 = p24, p2 = p24)
a10 = Coupler("A10", up = p24, c24 = p24)
k9 = Card("K9")
a11 = Slice("A11", c24 = p24)
a12 = Slice("A12", c24 = p24)
"#,
        &format!("Panel(Rail(Row(a10, k9, a11, a12)))\n{CABINET}"),
        "Star()",
    );
    let cause = "mounting joins the ports of a net only where their parts stand side by side: K9 \
                 stands between A10 and A11 with no port on +24V IO; stand them side by side on one \
                 rail, or a conductor joins them";
    let wiring = realize(&mut design).unwrap();
    let said = (wiring.iter())
        .find(|f| f.id == "wiring:plant/net:+24V IO")
        .unwrap_or_else(|| panic!("{wiring:?}"));
    assert_eq!(
        said.message,
        format!(
            "+24V IO joins X1, A10 and (A11, A12) by 2 conductors, a star from X1: (A11, A12) has no \
             port on +24V IO that takes a conductor, and needs one; {cause}"
        )
    );
    let open = opened(&design);
    assert_eq!(
        (open.iter())
            .find(|f| f.subjects == ["plant/net:+24V IO"])
            .unwrap_or_else(|| panic!("{open:?}"))
            .message,
        format!("+24V IO is not built in plant: A10, (A11, A12) and X1 are not joined; {cause}")
    );
}

#[test]
fn a_pin_busbar_and_a_gland_plate_join_by_mounting_on_a_wired_net() {
    // A pin busbar is fitted into the breakers it feeds, not stood on the
    // rail, so it joins every breaker's bus port on its net, whatever
    // stands between them; the feed lands on one breaker's clamp.
    let mut design = sheet(
        r#"
l1 = Net("L1")
Card("K1", a = l1)
f1 = Breaker("F1", l = l1, bus = l1)
k9 = Card("K9")
f2 = Breaker("F2", l = l1, bus = l1)
Busbar("B1", p1 = l1, p2 = l1)
"#,
        &format!("Panel(Rail(Row(f1, k9, f2)))\n{CABINET}"),
        "Star()",
    );
    assert!(realize(&mut design).unwrap().is_empty());
    assert_eq!(
        spans(&design),
        [("plant/F1:L".to_owned(), "plant/K1:a".to_owned())]
    );
    assert!(opened(&design).is_empty(), "{:?}", opened(&design));
    // A gland plate is joined to the body it is bolted into, and a gland's
    // earth to the plate it is fitted in: all on PE, which the body's stud
    // and a card's clamp are on, and one conductor joins the card.
    let mut design = sheet(
        r#"
pe = Net("PE")
Card("K1", a = pe)
Box("A1", body = pe, gland = pe)
Gland("G1", pe = pe)
"#,
        CABINET,
        "Star()",
    );
    assert!(realize(&mut design).unwrap().is_empty());
    assert_eq!(
        spans(&design),
        [("plant/A1:PE body".to_owned(), "plant/K1:a".to_owned())]
    );
    assert!(opened(&design).is_empty(), "{:?}", opened(&design));
}

#[test]
fn a_block_whose_one_port_is_on_a_field_net_is_on_a_net() {
    // X2 lands the field's PE, the only port of that net in the cabinet,
    // and its foot earths it on the rail; its other clamp is open on
    // purpose. It is on a net, so nothing is said about it.
    let mut design = sheet(
        r#"
pe = Net("PE")
rail = Net("RAIL")
field = io(Net)
Ground("X1", p1 = pe, foot = rail)
x2 = Ground("X2", p1 = field, p2 = NotConnected(), foot = rail)
Card("K1", a = pe)
Card("K2", a = pe)
"#,
        &format!("bind(field, x2.p1)\n{CABINET}"),
        "Star()",
    );
    let findings = realize(&mut design).unwrap();
    assert!(
        !findings.iter().any(|f| f.id == "wiring:plant/X2#off-net"),
        "{findings:?}"
    );
}

#[test]
fn a_port_is_given_through_one_parameter_and_a_conductor_lands_on_a_free_one() {
    let error = evaluate_source(
        "plant.star",
        &format!("{PARTS}\n{RAIL}\nBus(\"X1\", p = Net(\"a\"), p1 = Net(\"b\"))"),
    )
    .unwrap_err();
    assert!(
        error
            .diagnostic
            .message
            .contains("pin 1 is given through both p1 and p; a pin is given once"),
        "{error}"
    );
    assert!(error.diagnostic.at.contains("plant.star:"), "{error}");

    // A conductor stated at a port lands where it says; one stated at the
    // parameter over both clamps lands on the first free one, and the
    // connection says the evaluator chose it.
    let design = sheet(
        r#"
rail = Dc24("rail")
x1 = Bus("X1", p1 = rail, p2 = rail)
x2 = Bus("X2", p = rail)
k1 = Card("K1", a = rail)
k2 = Card("K2", a = rail)
"#,
        r#"
Wire("W1", x1.p1, k1.a, colour = "RD", gauge = mm2(0.75))
Wire("W2", x2.p, k2.a, colour = "RD", gauge = mm2(0.75))
"#,
        "Star()",
    );
    let connection = |id: &str| design.connections.iter().find(|c| c.id == id).unwrap();
    let w1 = connection("plant/connection:W1");
    assert_eq!(w1.a.port(), Some("plant/X1:1"));
    assert!(!w1.aspects.contains_key("pf.chosen"));
    let w2 = connection("plant/connection:W2");
    assert_eq!(w2.a.port(), Some("plant/X2:1"));
    assert_eq!(w2.aspects["pf.chosen"], serde_json::json!(["a"]));
    let net = |id: &str| &design.ports.iter().find(|p| p.id == id).unwrap().net;
    assert_eq!((net("plant/X2:1"), net("plant/X2:2")), (&w2.net, &w2.net));
    // A parameter takes one value.
    let error = evaluate_source(
        "plant.star",
        &format!("{PARTS}\n{RAIL}\nrail = Dc24(\"rail\")\nBus(\"X1\", p = [rail, rail])"),
    )
    .unwrap_err();
    assert!(
        error
            .diagnostic
            .message
            .contains("parameter p is given a list; it takes one value"),
        "{error}"
    );
}

#[test]
fn a_net_inside_an_assembly_is_open_until_its_ports_are_joined() {
    let mut design = sheet(
        r#"
rail = Dc24("rail")
Block("X1", p1 = rail, p2 = rail)
Card("K1", a = rail)
Card("K2", a = rail)
"#,
        CABINET,
        "Star()",
    );
    let open = |design: &Design| {
        let conductors = pf_aspects::conductors(design).unwrap();
        pf_checks::open(design, &conductors).unwrap()
    };
    // Stated and not built: the block's clamps are one, the cards are not.
    let [finding] = &open(&design)[..] else {
        panic!("{:?}", open(&design))
    };
    assert_eq!(finding.check, "open");
    assert_eq!(finding.outcome, Outcome::Fail);
    assert_eq!(finding.subjects, ["plant/net:rail"]);
    assert_eq!(
        finding.message,
        "rail is not built in plant: K1, K2 and X1 are not joined"
    );
    // A part in two of the pieces is named by its ports.
    let two = sheet(
        "rail = Dc24(\"rail\")\nCard(\"K1\", a = rail, b = rail)\nCard(\"K2\", a = rail)\n",
        CABINET,
        "Star()",
    );
    assert_eq!(
        open(&two)[0].message,
        "rail is not built in plant: K1:a, K1:b and K2 are not joined"
    );
    // Fully wired, it reports nothing.
    realize(&mut design).unwrap();
    assert!(open(&design).is_empty(), "{:?}", open(&design));
}

#[test]
fn wire_designators_are_unique_per_assembly() {
    // Two plain modules inside one cabinet, each with a net of two blocks:
    // their wires are numbered with the cabinet's, not each from W1.
    let root = std::env::temp_dir().join(format!("pf-wiring-units-{}", std::process::id()));
    let files = [
        ("parts.star", PARTS.to_owned()),
        (
            "plant.star",
            "\"\"\"A plant.\"\"\"\nModule(\"cabinet.star\")(name = \"CAB\")\n".to_owned(),
        ),
        (
            "cabinet.star",
            "\"\"\"A cabinet.\"\"\"\nSub = Module(\"sub.star\")\nSub(name = \"M1\")\nSub(name = \"M2\")\n"
                .to_owned(),
        ),
        (
            "cabinet.layout.star",
            "load(\"parts.star\", \"Wire\")\nload(\"@pf/wiring.star\", \"WiringPolicy\")\n\
             Cabinet(name = \"CAB\", wiring = WiringPolicy(conductor = Wire, default_gauge = mm2(0.75)))\n"
                .to_owned(),
        ),
        (
            "sub.star",
            "\"\"\"A plain module.\"\"\"\nload(\"parts.star\", \"Block\")\nrail = Net()\n\
             Block(\"X1\", p1 = rail)\nBlock(\"X2\", p1 = rail)\n"
                .to_owned(),
        ),
    ];
    for (path, source) in &files {
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join(path), source).unwrap();
    }
    let mut design = pf_eval::evaluate(&root.join("plant.star"))
        .unwrap_or_else(|e| panic!("{e}"))
        .design;
    std::fs::remove_dir_all(&root).unwrap();
    realize(&mut design).unwrap();
    let mut named: Vec<(String, String)> = (design.connections.iter())
        .map(|c| (c.owner.clone(), c.name().to_owned()))
        .collect();
    named.sort();
    assert_eq!(
        named,
        [
            ("plant/CAB/M1".to_owned(), "W1".to_owned()),
            ("plant/CAB/M2".to_owned(), "W2".to_owned())
        ]
    );
}

#[test]
fn a_derived_conductor_skips_every_name_its_assembly_has_taken() {
    // W1 is a part of the cabinet and W2 a conductor its sheet states: the
    // policy's wires are W3 and on, whatever kind of thing took a name.
    let mut design = sheet(
        r#"
rail = Dc24("rail")
x1 = Block("X1", p1 = rail, p2 = rail)
w1 = Card("W1", a = rail)
x2 = Block("X2", p1 = rail, p2 = rail)
x3 = Block("X3", p1 = rail, p2 = rail)
"#,
        &format!("Wire(\"W2\", x1.p1, w1.a, colour = \"RD\", gauge = mm2(0.75))\n{CABINET}"),
        "Chain()",
    );
    let findings = realize(&mut design).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
    let mut named: Vec<&str> = design.connections.iter().map(|c| c.name()).collect();
    named.sort();
    assert_eq!(named, ["W2", "W3", "W4"]);
}

#[test]
fn a_board_inside_a_cabinet_is_joined_by_its_copper_not_by_the_policy() {
    let root = std::env::temp_dir().join(format!(
        "pf-wiring-board-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("parts.star"), format!("{PARTS}{RAIL}")).unwrap();
    let parts = "load('parts.star', 'Block', 'Card', 'Wire', 'Dc24')\n";
    std::fs::write(
        root.join("board.star"),
        format!("{parts}n = io(Net)\nk1 = Card(\"K1\", a = n)\nk2 = Card(\"K2\", a = n)\n"),
    )
    .unwrap();
    std::fs::write(root.join("board.layout.star"), "bind(n, k1.a)\nBoard()\n").unwrap();
    std::fs::write(
        root.join("plant.star"),
        format!(
            "{parts}OnBoard = Module(\"board.star\")\nrail = Dc24(\"rail\")\n\
             Block(\"X1\", p1 = rail, p2 = rail)\nOnBoard(name = \"A1\", n = rail)\n"
        ),
    )
    .unwrap();
    std::fs::write(
        root.join("plant.layout.star"),
        format!(
            "load('parts.star', 'Wire', 'Dc24')\n\
             load('@pf/wiring.star', 'Star', 'WiringPolicy')\nload('@pf/colours.star', 'RD', 'WH')\n\
             Policy = WiringPolicy(conductor = Wire, default_gauge = mm2(0.75), colour = {{Dc24: RD}}, \
             default_colour = WH, strategy = Star())\n{CABINET}"
        ),
    )
    .unwrap();
    let mut design = pf_eval::evaluate(&root.join("plant.star"))
        .unwrap_or_else(|e| panic!("{e}"))
        .design;
    std::fs::remove_dir_all(&root).unwrap();
    // The cabinet's policy lands nothing on the board's parts: K1 and K2
    // are joined by copper its layout lays, and X1 is wired to them by
    // whatever the sheet states.
    realize(&mut design).unwrap();
    assert!(
        wires(&design)
            .iter()
            .all(|(a, b, _)| !a.contains("/A1/") && !b.contains("/A1/")),
        "{:?}",
        wires(&design)
    );
}

#[test]
fn a_net_is_built_through_a_harness_inside_the_assembly() {
    let root = std::env::temp_dir().join(format!(
        "pf-wiring-through-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("parts.star"), format!("{PARTS}{RAIL}")).unwrap();
    let parts = "load('parts.star', 'Block', 'Card', 'Wire', 'Dc24')\n";
    // A harness whose one part, a bridged block, the cabinet wires both
    // cards to: K1 and K2 meet only inside it.
    std::fs::write(
        root.join("lead.star"),
        format!("{parts}n = io(Net)\nother = io(Net)\nx1 = Block(\"X1\", p1 = n, p2 = other)\n"),
    )
    .unwrap();
    std::fs::write(
        root.join("lead.layout.star"),
        "bind(n, x1.p1)\nbind(other, x1.p2)\nHarness()\n",
    )
    .unwrap();
    std::fs::write(
        root.join("plant.star"),
        format!(
            "{parts}Lead = Module(\"lead.star\")\nrail = Dc24(\"rail\")\n\
             k1 = Card(\"K1\", a = rail)\nk2 = Card(\"K2\", a = rail)\nw = Lead(name = \"W\", n = rail, other = rail)\n"
        ),
    )
    .unwrap();
    std::fs::write(
        root.join("plant.layout.star"),
        "load('parts.star', 'Wire')\n\
         Wire(\"W1\", k1.a, w.n, gauge = mm2(0.75), colour = \"RD\")\n\
         Wire(\"W2\", w.other, k2.a, gauge = mm2(0.75), colour = \"RD\")\n\
         Cabinet(name = \"CAB\")\n",
    )
    .unwrap();
    let design = pf_eval::evaluate(&root.join("plant.star"))
        .unwrap_or_else(|e| panic!("{e}"))
        .design;
    std::fs::remove_dir_all(&root).unwrap();
    let conductors = pf_aspects::conductors(&design).unwrap();
    let open = pf_checks::open(&design, &conductors).unwrap();
    assert!(
        open.is_empty(),
        "{:?}",
        open.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
}

#[test]
fn a_harness_lead_landed_on_a_block_joins_its_contact_and_the_policy_wires_the_rest() {
    // A harness in the cabinet: its connector's two contacts on one net
    // each leave on a lead with an open end, landed on X1 and X2. The
    // policy joins X1 to X2 and nothing to the connector, and the harness
    // is not open for being joined only where its leads land.
    let root = std::env::temp_dir().join(format!("pf-wiring-lead-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let parts = "load('parts.star', 'Block', 'Card', 'Wire', 'Dc24')\n";
    let files = [
        ("parts.star", format!("{PARTS}{RAIL}")),
        (
            "harness.star",
            format!("{parts}rail = io(Dc24)\nsecond = io(Dc24)\np1 = Card('P1', a = rail, b = second)\n"),
        ),
        (
            "harness.layout.star",
            format!(
                "{parts}load('@pf/colours.star', 'RD')\n\
                 leads = {{'a': Wire('W1', p1.a, colour = RD, gauge = mm2(0.5)), \
                 'b': Wire('W2', p1.b, colour = RD, gauge = mm2(0.5))}}\n\
                 bind(rail, leads['a'])\nbind(second, leads['b'])\nHarness(name = 'W-1')\n"
            ),
        ),
        (
            "plant.star",
            format!(
                "{parts}H = Module('harness.star')\nrail = Dc24('rail')\n\
                 x1 = Block('X1', p1 = rail, p2 = rail)\nx2 = Block('X2', p1 = rail, p2 = rail)\n\
                 h = H(name = 'W-1', rail = rail, second = rail)\n"
            ),
        ),
        (
            "plant.layout.star",
            "load('parts.star', 'Wire', 'Dc24')\nload('@pf/wiring.star', 'Star', 'WiringPolicy')\n\
             load('@pf/colours.star', 'RD', 'WH')\n\
             Policy = WiringPolicy(conductor = Wire, default_gauge = mm2(0.75), colour = {Dc24: RD}, \
             default_colour = WH, strategy = Star())\n\
             land(h.rail, x1.p1)\nland(h.second, x2.p1)\nCabinet(name = 'CAB', wiring = Policy)\n"
                .to_owned(),
        ),
    ];
    for (name, body) in files {
        std::fs::write(root.join(name), body).unwrap();
    }
    let design = pf_eval::evaluate(&root.join("plant.star"));
    std::fs::remove_dir_all(&root).unwrap();
    let mut design = design.unwrap_or_else(|e| panic!("{e}")).design;
    let findings = realize(&mut design).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
    let derived = Some(Provenance::Derived { tool: TOOL.into() });
    let joined: Vec<(String, String)> = (design.connections.iter())
        .filter(|c| c.origin == derived)
        .map(|c| {
            (
                c.a.port().unwrap().to_owned(),
                c.b.port().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(joined, [("plant/X1:2".into(), "plant/X2:2".into())]);
    let conductors = pf_aspects::conductors(&design).unwrap();
    let failed: Vec<_> = (pf_checks::open(&design, &conductors).unwrap().iter())
        .filter(|f| f.outcome == Outcome::Fail)
        .map(|f| f.message.clone())
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}

/// Each conductor of the design by name: its two ports, colour and size.
fn sized(design: &Design) -> Vec<(String, String, String, String, f64)> {
    let mut out: Vec<_> = (design.connections.iter())
        .map(|c| {
            (
                c.name().to_owned(),
                c.a.port().unwrap().to_owned(),
                c.b.port().unwrap().to_owned(),
                c.attributes["colour"].as_str().unwrap().to_owned(),
                c.attributes["gauge"]["value"].as_f64().unwrap(),
            )
        })
        .collect();
    out.sort_by(|x, y| (&x.1, &x.2).cmp(&(&y.1, &y.2)));
    out
}

/// A rail, a branch of the same class fused off it, and a signal.
const BRANCHED: &str = r#"
rail = Dc24("rail")
branch = Dc24("branch")
sig = Net("sig")
x1 = Block("X1", p1 = rail, p2 = rail)
x2 = Block("X2", p1 = branch, p2 = branch)
k1 = Card("K1", a = rail, b = sig)
k2 = Card("K2", a = branch, b = sig)
k3 = Card("K3", a = branch)
"#;

#[test]
fn a_derived_conductor_is_sized_by_its_class_and_a_wired_net_by_the_sheet() {
    let mut design = sheet(
        BRANCHED,
        r#"
Sized = WiringPolicy(conductor = Wire, gauge = {Dc24: mm2(1.5)}, default_gauge = mm2(0.5),
    colour = {Dc24: RD}, default_colour = WH)
# The branch is wired heavier than its class, and in its own colour.
Wired(branch, gauge = mm2(2.5), colour = BU)
# One wire on it is stated, and is built as stated.
Wire("W9", x2.p1, k2.a, gauge = mm2(1), colour = "BK")
Cabinet(name = "CAB", wiring = Sized)
"#,
        "Star()",
    );
    let findings = realize(&mut design).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
    let s = |s: &str| s.to_owned();
    assert_eq!(
        sized(&design),
        [
            // The signal has no class: the default.
            (s("W3"), s("plant/K1:b"), s("plant/K2:b"), s("WH"), 0.5),
            // The rail by its class.
            (s("W2"), s("plant/X1:1"), s("plant/K1:a"), s("RD"), 1.5),
            (s("W9"), s("plant/X2:1"), s("plant/K2:a"), s("BK"), 1.0),
            // The rest of the branch as the sheet gives it.
            (s("W1"), s("plant/X2:2"), s("plant/K3:a"), s("BU"), 2.5),
        ]
    );
    let w1 = (design.connections.iter())
        .find(|c| c.id == "plant/connection:W1")
        .unwrap();
    assert_eq!(
        w1.provenance["gauge"],
        Provenance::Derived { tool: TOOL.into() }
    );

    // A policy that sizes only a class leaves every other net unsized, and
    // says so.
    let mut design = sheet(
        BRANCHED,
        "Sized = WiringPolicy(conductor = Wire, gauge = {Dc24: mm2(1.5)}, default_colour = WH)\n\
         Cabinet(name = \"CAB\", wiring = Sized)\n",
        "Star()",
    );
    let findings = realize(&mut design).unwrap();
    let messages: Vec<&str> = findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(
        messages,
        ["sig carries no class, and the policy gives that no size"]
    );
    let w1 = (design.connections.iter())
        .find(|c| c.net == "plant/net:sig")
        .unwrap();
    assert!(!w1.attributes.contains_key("gauge"));
}

#[test]
fn a_locked_conductor_keeps_its_size_and_a_new_one_from_the_sheet_is_a_finding() {
    use pf_wiring::{lock_of, realize_locked};
    use std::collections::BTreeMap;
    let mut design = sheet(BRANCHED, CABINET, "Star()");
    realize(&mut design).unwrap();
    let locks = BTreeMap::from([(
        "plant".to_owned(),
        (
            "plant.wiring.lock.json".to_owned(),
            lock_of(&design, "plant"),
        ),
    )]);
    let mut again = sheet(
        BRANCHED,
        &format!("Wired(rail, gauge = mm2(1.5))\n{CABINET}"),
        "Star()",
    );
    let findings = realize_locked(&mut again, &BTreeMap::new(), &locks).unwrap();
    let messages: Vec<&str> = findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(
        messages,
        ["W3 is locked 0.75 mm2; the rule now makes it 1.5 mm2"]
    );
    assert!(sized(&again).iter().all(|(.., gauge)| *gauge == 0.75));
}

#[test]
fn a_wired_net_and_a_sized_policy_are_refused_at_their_line() {
    let refused = |schematic: &str, layout: &str| {
        evaluated(schematic, layout, "Star()").expect_err("the sheet is refused")
    };
    let cases = [
        // A net given twice is given two answers: the second line says so.
        (
            refused(
                BRANCHED,
                &format!(
                    "Wired(rail, gauge = mm2(1.5))\nWired(branch, rail, colour = BU)\n{CABINET}"
                ),
            ),
            "plant.layout.star:6:",
            "rail is given in another Wired already; a net is given in one at most",
        ),
        // With no policy, nothing is derived to size.
        (
            refused(BRANCHED, "Wired(rail, gauge = mm2(1.5))\n"),
            "plant.layout.star:5:",
            "Wired sizes the conductors a wiring policy derives, and no policy wires plant",
        ),
        (
            refused(
                BRANCHED,
                &format!("Wired(\"rail\", gauge = mm2(1.5))\n{CABINET}"),
            ),
            "plant.layout.star:5:",
            "Wired takes nets, such as fused_k1; got string",
        ),
        (
            refused(BRANCHED, &format!("Wired(rail)\n{CABINET}")),
            "plant.layout.star:5:",
            "Wired gives the nets a gauge, a colour or both",
        ),
        (
            refused(
                BRANCHED,
                "WiringPolicy(conductor = Wire, gauge = mm2(0.75))\n",
            ),
            "plant.layout.star:5:",
            "a size for every net is default_gauge = mm2(0.75)",
        ),
        // It says how a net is built: the schematic is told where it goes.
        (
            refused(
                &format!(
                    "load('@pf/wiring.star', 'Wired')\n{BRANCHED}Wired(rail, gauge = mm2(1.5))\n"
                ),
                "",
            ),
            "plant.star:12:",
            "Wired(...) says how a net is built: it is stated in the layout sheet",
        ),
    ];
    for (error, at, message) in cases {
        assert!(
            error.contains(at) && error.contains(message),
            "expected {message:?} at {at}, got {error}"
        );
    }
}
