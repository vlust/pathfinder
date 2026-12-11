//! Earthing: a bond between two nets, a rail at a stated potential, and the
//! exposed conductive parts that have to reach protective earth.
use std::sync::atomic::{AtomicUsize, Ordering};

use pf_aspects::{Finding, Outcome};
use pf_ir::Design;

/// A library: a block, a PE block that stands on its rail by a foot, a
/// disconnect block that opens between its points, a box whose body and
/// door have earth studs, a contactor whose heatsink has an earth screw,
/// and a wire.
const PARTS: &str = r#"
load("@pf/components.star", "Attribute", "ComponentType", "ConductorType", "Pin"); load("@pf/generics.star", "CONDUCTOR", "DISCONNECT_TERMINAL_BLOCK", "ENCLOSURE", "FEED_THROUGH_TERMINAL_BLOCK", "MOUNTING_PLATE", "PE_TERMINAL_BLOCK", "SOLID_STATE_CONTACTOR"); load("@pf/components.star", "part_with")
load("@pf/specs.star", "Landing", "UNLIMITED")
load("@pf/wiring.star", "Star", "WiringPolicy")
load("@pf/colours.star", "BU", "GNYE", "WH")

point = Landing(gauge = [(mm2(0.25), mm2(4))], insulation = UNLIMITED)
Block = ComponentType("t.Block", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = {"p1": "1", "p2": "2", "p": ["1", "2"]},
    nets = [["1", "2"]], part = Part(width = mm(5)),
    landing = {"p1": point, "p2": point})
Earth = ComponentType("t.Earth", parent = PE_TERMINAL_BLOCK, pins = {"p1": "1", "p2": "2", "p": ["1", "2"],
    "rail": Pin("rail", optional = True)}, nets = [["1", "2", "rail"]], foot = "rail",
    part = Part(width = mm(5)), landing = {"p1": point, "p2": point})
Disconnect = ComponentType("t.Disconnect", parent = DISCONNECT_TERMINAL_BLOCK, pins = {"p1": "1", "p2": "2"}, opens = [("1", "2")],
    part = Part(width = mm(5)), landing = {"p1": point, "p2": point})
Box = ComponentType("t.Box", parent = ENCLOSURE, pins = {"body": Pin("PE1", earths = "body"),
    "door": Pin("PE2", earths = "door")},
    part = Part(width = mm(400), height = mm(400), depth = mm(200),
        mounting_panel = part_with(MOUNTING_PLATE, width = mm(350), height = mm(360))),
    landing = {"body": point, "door": point})
Contactor = ComponentType("t.Contactor", parent = SOLID_STATE_CONTACTOR, pins = {"a1": "A1", "a2": "A2",
    "pe": Pin("PE", optional = True, earths = "heatsink")},
    part = Part(width = mm(20)),
    landing = {"a1": point, "a2": point, "pe": point})
Wire = ConductorType("t.Wire", parent = CONDUCTOR,
    attributes = {"colour": Attribute(str, required = True), "gauge": Attribute(mm2, required = True)})
Dc0 = net(Net, netclass = "dc0v")
Pe = net(Net, netclass = "pe")
"#;

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A cabinet of a schematic and its layout sheet over the parts above,
/// wired as a star from its terminal blocks; or the error that stops it.
fn evaluated(schematic: &str, layout: &str) -> Result<Design, String> {
    let root = std::env::temp_dir().join(format!(
        "pf-earthing-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("parts.star"), PARTS).unwrap();
    let parts =
        "load('parts.star', 'Block', 'Earth', 'Disconnect', 'Box', 'Contactor', 'Dc0', 'Pe')\n";
    std::fs::write(root.join("plant.star"), format!("{parts}{schematic}")).unwrap();
    std::fs::write(
        root.join("plant.layout.star"),
        format!(
            "load('parts.star', 'Wire', 'Dc0', 'Pe')\n\
             load('@pf/wiring.star', 'Star', 'WiringPolicy')\nload('@pf/colours.star', 'BU', 'GNYE', 'WH')\n\
             load('@pf/layout.star', 'Enclosure', 'Panel', 'Rail', 'Row')\n\
             Policy = WiringPolicy(conductor = Wire, default_gauge = mm2(0.75), \
             colour = {{Dc0: BU, Pe: GNYE}}, default_colour = WH, strategy = Star())\n{layout}\n\
             Cabinet(name = \"CAB\", wiring = Policy)\n"
        ),
    )
    .unwrap();
    let design = pf_eval::evaluate(&root.join("plant.star"))
        .map(|evaluation| evaluation.design)
        .map_err(|e| e.to_string());
    std::fs::remove_dir_all(&root).unwrap();
    design
}

/// The findings of a check a cabinet's build makes.
fn findings(schematic: &str, layout: &str, check: &str) -> Vec<Finding> {
    let design = evaluated(schematic, layout).unwrap_or_else(|e| panic!("{e}"));
    let built = pf_build::derive(design, vec![]).unwrap();
    (built.derived.findings.into_iter())
        .filter(|f| f.check == check)
        .collect()
}

fn one(found: Vec<Finding>) -> Finding {
    assert_eq!(found.len(), 1, "{found:#?}");
    found.into_iter().next().unwrap()
}

/// Two PE blocks on each of two rails, and a fifth part on PE.
const TWO_RAILS: &str = r#"
pe = Pe("PE")
x1 = Earth("X1", p = pe)
x2 = Earth("X2", p = pe)
x3 = Earth("X3", p = pe)
x4 = Earth("X4", p = pe)
k1 = Contactor("K1", pe = pe)
"#;

#[test]
fn a_rail_at_a_potential_joins_the_feet_on_it_and_no_other_rail() {
    let layout = "Panel(Rail(Row(x1, x2), potential = pe), Rail(Row(x3, x4), potential = pe), Rail(Row(k1)))";
    let design = evaluated(TWO_RAILS, layout).unwrap();
    let groups = pf_aspects::groups(&design).unwrap();
    let group_of = |port: &str| {
        (groups.iter())
            .position(|g| g.ports.iter().any(|p| p == port))
            .unwrap()
    };
    // Each rail is one place to land on, and the two rails are two.
    assert_eq!(group_of("plant/X1:1"), group_of("plant/X2:2"));
    assert_eq!(group_of("plant/X3:1"), group_of("plant/X4:1"));
    assert_ne!(group_of("plant/X1:1"), group_of("plant/X3:1"));
    // So the policy wires each rail, and K1, with a conductor of its own:
    // three groups, two conductors from the hub.
    let built = pf_build::derive(design, vec![]).unwrap();
    let derived: Vec<_> = (built.design.connections.iter())
        .filter(|c| c.net == "plant/net:PE")
        .collect();
    assert_eq!(derived.len(), 2, "{derived:#?}");
    let rails: Vec<_> = (built.derived.findings.iter())
        .filter(|f| f.check == "rail")
        .map(|f| (f.outcome, f.message.as_str()))
        .collect();
    assert_eq!(
        rails,
        [
            (
                Outcome::Pass,
                "the rail of X1 to X2 is at PE: the feet of X1 and X2 join it"
            ),
            (
                Outcome::Pass,
                "the rail of X3 to X4 is at PE: the feet of X3 and X4 join it"
            ),
        ]
    );
}

#[test]
fn a_rail_that_states_no_potential_joins_nothing_and_is_told_what_to_write() {
    let layout = "Panel(Rail(Row(x1, x2)), Rail(Row(x3, x4), potential = pe), Rail(Row(k1)))";
    let design = evaluated(TWO_RAILS, layout).unwrap();
    let groups = pf_aspects::groups(&design).unwrap();
    assert!(!(groups.iter())
        .any(|g| g.ports.contains(&"plant/X1:1".into()) && g.ports.contains(&"plant/X2:1".into())));
    let rail = (findings(TWO_RAILS, layout, "rail").into_iter())
        .find(|f| f.outcome == Outcome::Fail)
        .unwrap();
    assert_eq!(
        rail.message,
        "the rail of X1 to X2 states no potential, and the feet of the parts on it join it: X1 and X2 \
         join it to PE. State the net it is at, `Rail(..., potential = pe)`, where `pe` is the net PE"
    );
}

#[test]
fn a_rail_at_a_potential_needs_a_foot_on_it_and_every_foot_on_its_net() {
    let schematic = format!("{TWO_RAILS}zero_v = Dc0(\"0V\")\nx5 = Earth(\"X5\", p = zero_v)\nx6 = Block(\"X6\", p = zero_v)\n");
    let layout = "Panel(Rail(Row(x1, x2, x5), potential = pe), Rail(Row(x3, x4)), Rail(Row(k1, x6), potential = pe))";
    let rails: Vec<String> = (findings(&schematic, layout, "rail").into_iter())
        .filter(|f| f.outcome == Outcome::Fail)
        .map(|f| f.message)
        .collect();
    assert_eq!(
        rails,
        [
            "the rail of X1 to X5 is at PE, and the feet on it join it to another net: X5 is on 0V. \
             Move the part to a rail at its own net, or put it on PE",
            "the rail of X3 to X4 states no potential, and the feet of the parts on it join it: X3 and \
             X4 join it to PE. State the net it is at, `Rail(..., potential = pe)`, where `pe` is the \
             net PE",
            "the rail of K1 to X6 is at PE, and nothing on it bonds it: stand a part with a foot on it, \
             a PE block on PE, which a conductor reaches",
        ]
    );
}

#[test]
fn a_sheet_gives_a_foot_no_net() {
    let error = evaluated(
        "pe = Pe('PE')\nrail = Pe('RAIL')\nEarth('X1', p = pe, rail = rail)\n",
        "",
    )
    .unwrap_err();
    assert!(
        error.contains(
            "t.Earth: rail is the foot X1 stands on its rail by, and the rail joins it: give it \
             no net, and state the rail's potential in the layout sheet, Rail(..., potential = pe)"
        ),
        "{error}"
    );
}

/// 0 V, PE and the part between them.
const BONDED: &str = r#"
pe = Pe("PE")
zero_v = Dc0("0V")
x1 = Earth("X1", p = pe)
x2 = Block("X2", p = zero_v)
x9 = Disconnect("X9", p1 = zero_v, p2 = pe)
"#;

#[test]
fn a_bond_through_a_part_that_opens_keeps_two_nets_each_with_its_class() {
    let schematic = format!("{BONDED}Bond(zero_v, pe, via = x9)\n");
    let design = evaluated(&schematic, "").unwrap();
    // The design records the bond, by net and part.
    assert_eq!(
        design.instances[0].aspects["pf.bonds"],
        serde_json::json!([{"circuit": "plant/net:0V", "earth": "plant/net:PE", "via": "plant/X9"}])
    );
    let built = pf_build::derive(design, vec![]).unwrap();
    let bond = one((built.derived.findings.iter())
        .filter(|f| f.check == "bond")
        .cloned()
        .collect());
    assert_eq!(bond.outcome, Outcome::Pass);
    assert_eq!(
        bond.message,
        "0V is bonded to PE at X9, which opens between them for an insulation test"
    );
    // Each side is wired in its own class's colour, and no node carries two.
    let colour = |port: &str| {
        (built.design.connections.iter())
            .find(|c| c.a.port() == Some(port) || c.b.port() == Some(port))
            .map(|c| c.attributes["colour"].as_str().unwrap().to_owned())
    };
    assert_eq!(colour("plant/X9:1").as_deref(), Some("BU"));
    assert_eq!(colour("plant/X9:2").as_deref(), Some("GNYE"));
    assert!(!built
        .derived
        .findings
        .iter()
        .any(|f| f.check == "net-class"));
}

#[test]
fn a_bond_through_a_part_that_does_not_open_or_made_twice_is_a_finding() {
    let schematic = format!(
        "{BONDED}x8 = Disconnect(\"X8\", p1 = zero_v, p2 = pe)\nk1 = Contactor(\"K1\", a1 = zero_v, a2 = pe)\n\
         Bond(zero_v, pe, via = x9)\nBond(zero_v, pe, via = x8)\nBond(zero_v, pe, via = k1)\n"
    );
    let bonds: Vec<(Outcome, String)> = (findings(&schematic, "", "bond").into_iter())
        .map(|f| (f.outcome, f.message))
        .collect();
    assert_eq!(
        bonds,
        [
            (
                Outcome::Pass,
                "0V is bonded to PE at X9, which opens between them for an insulation test".into()
            ),
            (
                Outcome::Pass,
                "0V is bonded to PE at X8, which opens between them for an insulation test".into()
            ),
            (
                Outcome::Fail,
                "0V is bonded to PE at K1, which does not open between them: a bond is made through a \
                 part an insulation test can open, a disconnect terminal block"
                    .into()
            ),
            (
                Outcome::Fail,
                "0V is bonded to earth at X9, X8 and K1: a circuit is bonded at one point, so that no \
                 current flows in the protective conductor between two"
                    .into()
            ),
        ]
    );
}

#[test]
fn a_bond_is_stated_in_the_schematic_through_a_part_on_both_nets() {
    let error = |schematic: &str| evaluated(&format!("{BONDED}{schematic}"), "").unwrap_err();
    assert!(error("Bond(zero_v, pe, via = x2)\n")
        .contains("Bond: component(plant/X2) has no pin on plant/net:PE; the part a bond is made through has a pin on each net"));
    assert!(error("Bond(zero_v, zero_v, via = x9)\n").contains("Bond bonds two nets"));
    assert!(error("Bond(zero_v, 'PE', via = x9)\n")
        .contains("Bond takes the earth as a net, a value such as pe; got string"));
    let layout = evaluated(BONDED, "Bond(zero_v, pe, via = x9)").unwrap_err();
    assert!(layout.contains("Bond is the schematic's"), "{layout}");
}

#[test]
fn a_type_that_opens_names_two_of_its_pins_on_two_nodes() {
    let error = evaluated(
        "load('@pf/components.star', 'ComponentType')\n\
         ComponentType('t.Link', pins = ['1', '2'], nets = [['1', '2']], opens = [('1', '2')])\n",
        "",
    )
    .unwrap_err();
    assert!(
        error.contains("t.Link: 1 and 2 are on one of its own nets, joined for good"),
        "{error}"
    );
}

#[test]
fn every_exposed_conductive_part_is_listed_at_once_until_it_reaches_protective_earth() {
    let schematic = r#"
pe = Pe("PE")
a1 = Box("A1", body = pe)
k1 = Contactor("K1")
x1 = Earth("X1", p = pe)
"#;
    let layout = "Panel(Rail(Row(x1, k1), potential = pe))\nEnclosure(a1)";
    let exposed = one(findings(schematic, layout, "exposed"));
    assert_eq!(exposed.outcome, Outcome::Fail);
    assert_eq!(
        exposed.message,
        "A1's door (PE2) and K1's heatsink (PE) of CAB do not reach protective earth: put each earth \
         point on the PE net, and its conductor, an earth strap or a wire, is built as the net is"
    );
    let earthed = schematic
        .replace("body = pe)", "body = pe, door = pe)")
        .replace("Contactor(\"K1\")", "Contactor(\"K1\", pe = pe)");
    let exposed = one(findings(&earthed, layout, "exposed"));
    assert_eq!(exposed.outcome, Outcome::Pass);
    assert_eq!(
        exposed.message,
        "every exposed conductive part of CAB reaches protective earth: A1's body (PE1), A1's door \
         (PE2) and K1's heatsink (PE)"
    );
    // The enclosure is placed as the enclosure, not left off the panel,
    // and its mounting plate is the panel's size.
    let panel = one(findings(&earthed, layout, "panel"));
    assert_eq!(panel.outcome, Outcome::Pass, "{}", panel.message);
    let built = pf_build::derive(evaluated(&earthed, layout).unwrap(), vec![]).unwrap();
    let plate = built.derived.arrangements[0].panel.as_ref().unwrap();
    assert_eq!((plate.width, plate.height), (350.0, 360.0));
    // The bill has it once, as A1: not again as the enclosure mounted.
    let bill = pf_build::bom(&built);
    let enclosures: Vec<_> = (bill.as_array().unwrap().iter())
        .flat_map(|a| a["items"].as_array().unwrap().iter())
        .filter(|item| item["part"]["kind"] == "enclosure")
        .collect();
    assert_eq!(enclosures.len(), 1, "{enclosures:?}");
    assert_eq!(enclosures[0]["instances"], serde_json::json!(["plant/A1"]));
}

#[test]
fn an_exposed_part_with_no_protective_earth_in_the_design_is_told_the_class() {
    let schematic = "pe = Net('PE')\nk1 = Contactor('K1', pe = pe)\nx1 = Block('X1', p = pe)\n";
    let exposed = one(findings(schematic, "Panel(Rail(Row(x1, k1)))", "exposed"));
    assert_eq!(
        exposed.message,
        "K1's heatsink (PE) of CAB does not reach protective earth: no net of this design is \
         protective earth: PE's net type carries the class pe, `Pe = net(Net, netclass = \"pe\")`"
    );
}

#[test]
fn pe_blocks_on_one_rail_at_pe_need_no_conductor_between_them() {
    let alone = "pe = Pe(\"PE\")\nx1 = Earth(\"X1\", p1 = Pe(\"M1.PE\"), p2 = pe)\nx2 = Earth(\"X2\", p1 = Pe(\"M2.PE\"), p2 = pe)\n";
    let unbuilt = |layout: &str| -> Vec<String> {
        (findings(alone, layout, "termination").into_iter())
            .filter(|f| f.id.ends_with("#unbuilt"))
            .map(|f| f.message)
            .collect()
    };
    assert_eq!(
        unbuilt("Panel(Rail(Row(x1, x2), potential = pe))"),
        Vec::<String>::new()
    );
}
