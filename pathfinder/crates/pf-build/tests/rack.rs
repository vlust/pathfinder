//! A 19-inch rack: each unit at the unit of the posts its sheet names, a
//! panel's rails at its maker's mounts or solved as a cabinet's plate, a
//! shelf's stacks, and every wire measured, on its plate through the ducts
//! or across the rack.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use pf_aspects::Outcome;
use pf_build::{Built, Provenance};
use pf_cabinet::rack::{Rack, OPENING, U};
use serde_json::Value;

/// The parts every rack here is built from: a terminal block, a supply, a
/// one-unit device for the posts, a scope to stand on a shelf; the rack,
/// a panel with two rail mounts, a plain panel, a shelf, a duct, an end
/// bracket.
const PARTS: &str = r#"
load("@pf/components.star", "ComponentType", "Pin"); load("@pf/generics.star", "ENCLOSURE", "END_BRACKET", "FEED_THROUGH_TERMINAL_BLOCK", "POWER", "POWER_SUPPLY", "RACK_PANEL", "TEST_INSTRUMENT", "WIRING_DUCT"); load("@pf/components.star", "part_with")
load("@pf/specs.star", "Landing", "UNLIMITED")

point = Landing(gauge = [(mm2(0.25), mm2(4))], insulation = UNLIMITED)
Block = ComponentType("t.Block", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = {"p1": "1", "p2": "2", "p": ["1", "2"]}, nets = [["1", "2"]],
    part = Part(width = mm(5), height = mm(50), depth = mm(40)),
    landing = {"p1": point, "p2": point})
Supply = ComponentType("t.Supply", parent = POWER_SUPPLY, pins = ["a", "b"],
    part = Part(width = mm(40), height = mm(90), depth = mm(120)),
    landing = {"a": point, "b": point})
Device = ComponentType("t.Device", parent = POWER, pins = ["a"],
    part = Part(units = 1, depth = mm(200)), landing = {"a": point})
Loose = ComponentType("t.Loose", parent = POWER, pins = ["a"], part = Part(depth = mm(200)),
    landing = {"a": point})
Scope = ComponentType("t.Scope", parent = TEST_INSTRUMENT, pins = {"a": Pin("A", optional = True)},
    part = Part(width = mm(140), height = mm(20), depth = mm(90)))

RACK = part_with(ENCLOSURE, units = 12, width = mm(600), height = mm(700), depth = mm(600),
    mounting_depth = mm(400))
PANEL = part_with(RACK_PANEL, units = 3, depth = mm(50), rails = [mm(20), mm(80)])
PLAIN = part_with(RACK_PANEL, units = 3, depth = mm(20))
SHELF = part_with(RACK_PANEL, units = 1, depth = mm(300), usable_width = mm(440))
DUCT = part_with(WIRING_DUCT, width = mm(25))
END = part_with(END_BRACKET, width = mm(10), height = mm(40))
Dc = net(Net, netclass = "dc24v")
"#;

/// The layout sheet's head: the loads, a policy with end brackets and no
/// duct, and a wiring policy that derives every wire.
const LAYOUT: &str = r#"
load("@pf/colours.star", "RD")
load("@pf/layout.star", "Duct", "Gap", "LayoutPolicy", "OnPlate", "Rail", "Row")
load("@pf/rack.star", "Elevation", "Plate", "Stack", "U", "Unit")
load("@pf/wiring.star", "Star", "WiringPolicy"); load("@pf/generics.star", "RACK_PANEL", "TERMINAL_BLOCK"); load("@pf/components.star", "part_with")
load("@hardware/cables.star", "HookupWire")
load("parts.star", "DUCT", "END", "PANEL", "PLAIN", "RACK", "SHELF")
Wiring = WiringPolicy(conductor = HookupWire, default_gauge = mm2(0.75), default_colour = RD,
    strategy = Star(hub = TERMINAL_BLOCK))
"#;

/// A block, a supply and a device on the supply's feed, two blocks on its
/// output, and three scopes.
const SCHEMATIC: &str = r#"
load("parts.star", "Block", "Dc", "Device", "Loose", "Scope", "Supply")
feed = Dc("FEED")
out = Dc("OUT")
x1 = Block("X1", p = feed)
x2 = Block("X2", p = out)
g1 = Supply("G1", a = feed, b = out)
x3 = Block("X3", p = out)
q1 = Device("Q1", a = feed)
m1 = Scope("M1")
m2 = Scope("M2")
m3 = Scope("M3")
"#;

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Build a rack from its schematic and the rest of its layout sheet, where
/// the project's libraries are found.
fn build(schematic: &str, layout: &str) -> Result<Built, String> {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("rack-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("parts.star"), PARTS).unwrap();
    std::fs::write(root.join("rack.star"), schematic).unwrap();
    std::fs::write(root.join("rack.layout.star"), format!("{LAYOUT}{layout}")).unwrap();
    pf_build::load(&root.join("rack.star"), BTreeMap::new(), &[]).map_err(|e| e.to_string())
}

fn built(layout: &str) -> Built {
    build(SCHEMATIC, layout).unwrap_or_else(|e| panic!("{e}"))
}

fn rack(built: &Built) -> &Rack {
    &built.derived.racks[0]
}

/// The outcome and message of the finding of `check` whose id ends in
/// `suffix`.
fn said(built: &Built, check: &str, suffix: &str) -> (Outcome, String) {
    let found = (built.derived.findings.iter())
        .find(|f| f.check == check && f.id.ends_with(suffix))
        .unwrap_or_else(|| panic!("no {check} finding ending in {suffix}"));
    (found.outcome, found.message.clone())
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Everything placed: the panel at U5 and its blocks and supply, the
/// device on the rear posts at U6, the scopes on the shelf at U9.
const PLACED: &str = r#"
Elevation(RACK,
    front = [
        Unit(U(5), PANEL, Duct(DUCT), Rail(Row(x1, x2), Row(g1, x3, ends = None))),
        Unit(U(9), SHELF, Stack(m1, m2), Gap(mm(20)), Stack(m3)),
    ],
    rear = [Unit(U(6), q1)])
Rack(name = "R1", wiring = Wiring, layout = LayoutPolicy(end = END, margin = mm(25)))
"#;

#[test]
fn a_unit_takes_its_parts_units_from_the_one_its_sheet_names_and_covers_their_holes() {
    let built = built(PLACED);
    let rack = rack(&built);
    assert_eq!(rack.units, 12);
    assert_eq!(rack.depth, Some(400.0));
    let ids: Vec<(&str, u32, u32)> = (rack.elevation.iter())
        .map(|u| (u.id.as_str(), u.at, u.units))
        .collect();
    assert_eq!(
        ids,
        [("front-U5", 5, 3), ("front-U9", 9, 1), ("rear-U6", 6, 1)]
    );
    // Three holes in each unit on each post, EIA-310's, counted up from
    // U1's bottom, the posts' holes 465.1 mm apart across the opening.
    let panel = &rack.elevation[0];
    assert_eq!(panel.holes.len(), 18);
    let left = (OPENING - 465.1) / 2.0;
    assert!(close(panel.holes[0][0], left) && close(panel.holes[0][1], 4.0 * U + 6.35));
    assert!(close(panel.holes[1][0], left + 465.1) && close(panel.holes[1][1], 4.0 * U + 6.35));
    assert!(close(panel.holes[2][1], 4.0 * U + 22.225));
    assert!(close(panel.holes[17][1], 6.0 * U + 38.1));
    // The device on the rear posts is the rack's component.
    assert_eq!(rack.elevation[2].instance.as_deref(), Some("rack/Q1"));
    assert_eq!(
        said(&built, "rack-units", "#units"),
        (
            Outcome::Pass,
            "3 units take 5 U of the 12 U rack, none overlapping, front and rear clear of each other"
                .into()
        )
    );
    assert_eq!(
        said(&built, "rack", "#0"),
        (
            Outcome::Pass,
            "every part of rack is in its rack: at a unit, on a rail or on a shelf".into()
        )
    );
}

#[test]
fn a_panels_rails_are_at_its_makers_mounts_and_filled_as_a_cabinets() {
    let built = built(PLACED);
    let plate = &rack(&built).plates["front-U5"];
    let arranged = &plate.arrangement;
    // A panel of three units is 0.79 mm short of them, and as wide as the
    // opening.
    let panel = arranged.panel.as_ref().unwrap();
    assert!(close(panel.width, OPENING));
    assert!(close(panel.height, 3.0 * U - 0.79));
    // The first mount carries the duct, the second the rail, both the
    // opening less the policy's margin on each side.
    let duct = &arranged.ducts["front-U5/D1"];
    assert_eq!(
        (duct.from, duct.to, duct.width),
        ([25.0, 20.0], [425.0, 20.0], 25.0)
    );
    let rail = &arranged.rails["front-U5/R2"];
    assert_eq!((rail.at, rail.length), ([25.0, 80.0], 400.0));
    assert_eq!(rail.part, None, "a panel's own rail is not billed apart");
    // A row is closed by the policy's brackets, a row with no ends by none.
    assert_eq!(
        rail.holds,
        [
            "front-U5/R2.1",
            "rack/X1",
            "rack/X2",
            "front-U5/R2.2",
            "rack/G1",
            "rack/X3"
        ]
    );
    assert_eq!(arranged.placed["rack/X1"].at, [37.5, 80.0]);
    assert_eq!(
        arranged.placed["rack/G1"].at,
        [25.0 + 30.0 + 10.0 + 20.0, 80.0]
    );
    assert_eq!(
        said(&built, "rail-fill", "#front-U5/R2"),
        (
            Outcome::Pass,
            "rail front-U5/R2 holds 6 parts in 85 mm of 400 mm".into()
        )
    );
    assert_eq!(
        said(&built, "panel-fit", "#front-U5"),
        (
            Outcome::Pass,
            "6 parts, 1 rail and 1 duct fit the 450 × 132.6 mm panel and the rack above and below it without overlapping".into()
        )
    );
    // The plate's top left corner is at the top of U7, less half of what
    // the panel is short.
    assert!(close(plate.frame.origin[1], 7.0 * U - 0.79 / 2.0));
    assert_eq!(
        plate.frame.point([0.0, 10.0])[1],
        plate.frame.origin[1] - 10.0
    );
}

#[test]
fn a_panel_with_no_mounts_of_its_own_is_solved_as_a_cabinets_plate() {
    let built = built(
        r#"
Elevation(RACK,
    front = [Unit(U(5), PLAIN, Rail(Row(x1, x2, x3)), Rail(Row(g1, ends = None)))],
    rear = [Unit(U(1), q1)])
Rack(name = "R1", wiring = Wiring, layout = LayoutPolicy(end = END, duct = DUCT, margin = mm(25)))
"#,
    );
    let arranged = &rack(&built).plates["front-U5"].arrangement;
    assert_eq!(
        arranged.rails.keys().collect::<Vec<_>>(),
        ["front-U5/R1", "front-U5/R2"]
    );
    // The policy's duct runs above every rail, below the last and down
    // each side, as on a cabinet's plate: the rails run between the side
    // ducts, a clearance from each.
    assert_eq!(arranged.ducts.len(), 5);
    assert!(close(
        arranged.rails["front-U5/R1"].length,
        OPENING - 2.0 * 35.0
    ));
    // A supply 90 mm tall and two ducts do not fit three units.
    let (outcome, message) = said(&built, "panel-fit", "#front-U5");
    assert_eq!(outcome, Outcome::Fail, "{message}");
    assert!(
        message.starts_with(
            "rail front-U5/R2 by 59.9 mm, duct front-U5/D3 by 122.4 mm, duct front-U5/D4 by \
             109.9 mm and duct front-U5/D5 by 109.9 mm reach past the bottom edge of the 450 × \
             132.6 mm panel and the rack above and below it; from the top, the plate holds duct \
             front-U5/D1 25 mm, 10 mm, rail front-U5/R1 50 mm (X1 the tallest on it), 10 mm, duct \
             front-U5/D2 25 mm, 10 mm, rail front-U5/R2 90 mm (G1 the tallest on it), 10 mm, duct \
             front-U5/D3 25 mm: 255 mm down a plate 132.6 mm tall, 122.4 mm too many: state the \
             Ducts the Unit needs"
        ),
        "{message}"
    );
}

#[test]
fn a_shelf_stands_its_stacks_side_by_side_each_from_the_bottom() {
    let built = built(PLACED);
    let rack = rack(&built);
    let shelf = &rack.shelves["front-U9"];
    assert_eq!((shelf.width, shelf.depth), (440.0, Some(300.0)));
    // Clear up to the top of the rack: nothing is above it on the front.
    assert!(close(shelf.clear, 4.0 * U));
    let lefts: Vec<f64> = shelf.stacks.iter().map(|s| s.left).collect();
    assert_eq!(lefts, [0.0, 160.0]);
    let m2 = &shelf.stacks[0].parts[1];
    assert_eq!((m2.path.as_str(), m2.bottom), ("rack/M2", 20.0));
    // Its centre: 5 mm in from the opening, on the shelf at the bottom of
    // U9, half its depth back from the front posts.
    let at = m2.at;
    assert!(close(at[0], 5.0 + 70.0) && close(at[1], 8.0 * U + 30.0) && close(at[2], 45.0));
    assert_eq!(
        said(&built, "shelf-fit", "#front-U9"),
        (
            Outcome::Pass,
            "2 stacks of 3 parts take 300 mm of front-U9's 440 mm, the tallest 40 mm of 177.8 mm clear"
                .into()
        )
    );
}

#[test]
fn a_stack_too_tall_too_deep_or_too_wide_for_its_shelf_is_a_finding() {
    let built = built(
        r#"
Elevation(RACK,
    front = [
        Unit(U(5), PANEL, Rail(Row(x1, x2, g1, x3))),
        Unit(U(3), SHELF, Stack(m1, m2, m3), Gap(mm(400))),
    ],
    rear = [Unit(U(1), q1)])
Rack(name = "R1", wiring = Wiring, layout = LayoutPolicy(end = END, margin = mm(25)))
"#,
    );
    let (outcome, message) = said(&built, "shelf-fit", "#front-U3");
    assert_eq!(outcome, Outcome::Fail);
    // Two units up to the panel at U5 is clear for three 20 mm scopes;
    // a stack 140 mm wide and 400 mm left free is not.
    assert_eq!(
        message,
        "the stacks on front-U3 take 540 mm across, and it is 440 mm wide"
    );
    // Two units up to the top of the rack are clear for a scope 20 mm
    // tall.
    let built = built_with(
        "m1 = Scope(\"M1\")\n",
        r#"
Elevation(RACK, front = [Unit(U(11), SHELF, Stack(m1))])
Rack(name = "R1", layout = LayoutPolicy(end = END))
"#,
    );
    assert_eq!(said(&built, "shelf-fit", "#front-U11").0, Outcome::Pass);
    // A shelf 80 mm deep is not deep enough for a scope 90 mm deep.
    let built = built_with(
        "m1 = Scope(\"M1\")\n",
        r#"load("@pf/generics.star", "RACK_PANEL"); load("@pf/components.star", "part_with")
Elevation(RACK, front = [Unit(U(11), part_with(RACK_PANEL, units = 1, depth = mm(80)), Stack(m1))])
Rack(name = "R1", layout = LayoutPolicy(end = END))
"#,
    );
    assert_eq!(
        said(&built, "shelf-fit", "#front-U11"),
        (
            Outcome::Fail,
            "M1 is 90 mm deep, and front-U11 is 80 mm deep".into()
        )
    );
    // One unit is not clear for three.
    let built = built_with(
        "m1 = Scope(\"M1\")\nm2 = Scope(\"M2\")\nm3 = Scope(\"M3\")\n",
        r#"
Elevation(RACK, front = [Unit(U(12), SHELF, Stack(m1, m2, m3))])
Rack(name = "R1", layout = LayoutPolicy(end = END))
"#,
    );
    assert_eq!(
        said(&built, "shelf-fit", "#front-U12"),
        (
            Outcome::Fail,
            "the stack of M1, M2, M3 stands 60 mm tall, and front-U12 has 44.5 mm clear above it"
                .into()
        )
    );
}

/// A rack of only the parts `schematic` makes, over PARTS.
fn built_with(schematic: &str, layout: &str) -> Built {
    let schematic = format!(
        "load(\"parts.star\", \"Block\", \"Dc\", \"Device\", \"Loose\", \"Scope\", \"Supply\")\n{schematic}"
    );
    build(&schematic, layout).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn units_past_the_top_too_wide_on_one_another_or_meeting_in_depth_are_findings() {
    let built = built(
        r#"load("@pf/generics.star", "RACK_PANEL"); load("@pf/components.star", "part_with")
Elevation(RACK,
    front = [
        Unit(U(5), PANEL, Rail(Row(x1, x2, g1, x3))),
        Unit(U(7), SHELF, Stack(m1)),
        Unit(U(9), part_with(RACK_PANEL, units = 1, width = mm(500))),
        Unit(U(11), PLAIN),
    ],
    rear = [Unit(U(5), q1)])
Rack(name = "R1", wiring = Wiring, layout = LayoutPolicy(end = END, margin = mm(25)))
"#,
    );
    let (outcome, message) = said(&built, "rack-units", "#units");
    assert_eq!(outcome, Outcome::Fail);
    assert_eq!(
        message.split("; ").collect::<Vec<_>>(),
        [
            "front-U9 is 500 mm wide, and a 19-inch panel is 482.6 mm",
            "front-U11 takes U11 to U13, and the rack has 12",
            "front-U5 and front-U7 both take U7",
        ]
    );
    // A rear device 200 mm deep and a panel 50 mm deep share U5 within the
    // 400 mm between the posts; with a panel 250 mm deep they do not.
    let built = build(
        SCHEMATIC,
        r#"load("@pf/generics.star", "RACK_PANEL"); load("@pf/components.star", "part_with")
Elevation(RACK,
    front = [Unit(U(5), part_with(RACK_PANEL, units = 3, depth = mm(250), rails = [mm(80)]),
        Rail(Row(x1, x2, g1, x3))), Unit(U(9), SHELF, Stack(m1, m2, m3))],
    rear = [Unit(U(7), q1)])
Rack(name = "R1", wiring = Wiring, layout = LayoutPolicy(end = END, margin = mm(25)))
"#,
    )
    .unwrap();
    assert_eq!(
        said(&built, "rack-units", "#units"),
        (
            Outcome::Fail,
            "front-U5 reaches 250 mm back and rear-U7 200 mm forward at U7, and the posts are 400 mm apart"
                .into()
        )
    );
}

#[test]
fn a_wire_on_one_panel_runs_in_its_ducts_and_one_between_units_crosses_the_rack() {
    let built = built(PLACED);
    let rack = rack(&built);
    let plate = &rack.plates["front-U5"];
    // Every wire on the panel is the panel's, routed through its duct.
    assert!(!plate.arrangement.estimates.is_empty());
    for estimate in &plate.arrangement.estimates {
        assert_eq!(estimate.ducts, ["front-U5/D1"], "{estimate:?}");
        assert!(close(pf_cabinet::length(&estimate.route), estimate.length));
    }
    // The wire to the device on the rear posts covers the distance along
    // the rack's three axes, from where it lands on the panel to the
    // device's centre: half its depth in front of the rear posts.
    let [to_q1] = &rack.estimates[..] else {
        let said: Vec<_> = (built.derived.findings.iter())
            .filter(|f| f.check != "fit")
            .map(|f| format!("{} {:?} {}", f.id, f.outcome, f.message))
            .collect();
        panic!("{:#?}", said)
    };
    let block = if to_q1.to == "rack/Q1" {
        &to_q1.from
    } else {
        assert_eq!(to_q1.from, "rack/Q1");
        &to_q1.to
    };
    assert!(to_q1.route.is_empty());
    let from = plate.frame.point(plate.arrangement.placed[block].at);
    let q1 = [OPENING / 2.0, 5.5 * U, 400.0 - 100.0];
    let along: f64 = (0..3).map(|k| (from[k] - q1[k]).abs()).sum();
    assert!(close(to_q1.length, along), "{} {along}", to_q1.length);
    // A wire the sheet gives no length takes the estimate, derived by
    // pf-cabinet.
    let wire = (built.design.connections.iter())
        .find(|c| c.id == to_q1.conductor)
        .unwrap();
    assert_eq!(
        wire.provenance.get("length"),
        Some(&Provenance::Derived {
            tool: pf_cabinet::TOOL.into()
        })
    );
    assert_eq!(
        wire.attributes["length"]["value"].as_f64(),
        Some((along * 10.0).round() / 10.0)
    );
}

#[test]
fn a_racks_sides_and_door_are_plates_the_size_its_part_states() {
    let built = built(
        r#"
Elevation(RACK,
    front = [Unit(U(9), SHELF, Stack(m1, m2, m3))],
    rear = [Unit(U(1), q1)],
    left = Plate(Rail(Row(x1, x2)), Gap(mm(20)), Rail(Row(g1, x3, ends = None))))
Rack(name = "R1", wiring = Wiring, layout = LayoutPolicy(end = END, margin = mm(25)))
"#,
    );
    let rack = rack(&built);
    let left = &rack.plates["left"];
    let panel = left.arrangement.panel.as_ref().unwrap();
    assert_eq!((panel.width, panel.height), (600.0, 700.0));
    assert_eq!(
        left.arrangement.rails.keys().collect::<Vec<_>>(),
        ["left/R1", "left/R2"]
    );
    // Seen from outside on the left, its x runs from the rear to the front,
    // and what is on it stands out to the left.
    assert_eq!(
        (left.frame.right, left.frame.out),
        ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0])
    );
    assert_eq!(said(&built, "panel-fit", "#left").0, Outcome::Pass);
    assert_eq!(said(&built, "rack", "#0").0, Outcome::Pass);

    // A part may be screwed to a side between its rails, as to a cabinet's
    // plate; a panel whose rail mounts are fixed takes none.
    let built = build(
        SCHEMATIC,
        r#"
Elevation(RACK,
    front = [Unit(U(9), SHELF, Stack(m1, m2, m3))],
    rear = [Unit(U(1), q1)],
    left = Plate(Rail(Row(x1, x2)), OnPlate(g1), Rail(Row(x3))))
Rack(name = "R1", wiring = Wiring, layout = LayoutPolicy(end = END, margin = mm(25)))
"#,
    )
    .unwrap();
    let screwed = &built.derived.racks[0];
    // A plain panel's ducts are where its sheet states them, as a
    // cabinet's: one duct above the rail, and none from the policy.
    let plain = build(
        SCHEMATIC,
        r#"
Elevation(RACK, front = [Unit(U(5), PLAIN, Duct(DUCT), Rail(Row(x1, x2, g1, x3)))], rear = [Unit(U(1), q1)])
Rack(name = "R1", wiring = Wiring, layout = LayoutPolicy(end = END, margin = mm(25)))
"#,
    )
    .unwrap();
    let plate = &plain.derived.racks[0].plates["front-U5"].arrangement;
    assert_eq!(plate.ducts.keys().collect::<Vec<_>>(), ["front-U5/D1"]);
    assert_eq!(plate.ducts["front-U5/D1"].from[1], 12.5);
    let g1 = &screwed.plates["left"].arrangement.placed["rack/G1"];
    assert_eq!((g1.rail.as_ref(), g1.width), (None, Some(40.0)));
    assert!(screwed.unplaced.is_empty(), "{:?}", screwed.unplaced);
    assert_eq!(said(&built, "panel-fit", "#left").0, Outcome::Pass);
    let error = build(
        SCHEMATIC,
        r#"
Elevation(RACK, front = [Unit(U(5), PANEL, Rail(Row(x1, x2)), OnPlate(g1))], rear = [Unit(U(1), q1)])
Rack(name = "R1", wiring = Wiring)
"#,
    )
    .unwrap_err();
    assert!(
        error.contains("nothing is screwed to it between them"),
        "{error}"
    );
}

#[test]
fn a_part_the_elevation_leaves_out_is_said_and_one_placed_twice_stops_the_build() {
    let built = built(
        r#"
Elevation(RACK, front = [Unit(U(5), PANEL, Rail(Row(x1, x2, g1)))], rear = [Unit(U(1), q1)])
Rack(name = "R1", wiring = Wiring, layout = LayoutPolicy(end = END, margin = mm(25)))
"#,
    );
    assert_eq!(
        rack(&built).unplaced,
        ["rack/M1", "rack/M2", "rack/M3", "rack/X3"]
    );
    assert_eq!(
        said(&built, "rack", "#0"),
        (
            Outcome::Insufficient,
            "M1, M2, M3, X3 are nowhere in the elevation the sheet states, so they are not placed"
                .into()
        )
    );
    let error = build(
        SCHEMATIC,
        r#"
Elevation(RACK, front = [Unit(U(5), PANEL, Rail(Row(x1, x2, g1, x3))), Unit(U(9), SHELF, Stack(x1, m1))])
Rack(name = "R1", layout = LayoutPolicy(end = END))
"#,
    )
    .unwrap_err();
    assert!(
        error.contains(
            "X1 is placed twice: on rail front-U5/R1 of front-U5 and in a stack on front-U9"
        ),
        "{error}"
    );
}

#[test]
fn what_an_elevation_cannot_build_says_why() {
    let fails = |layout: &str, expected: &str| {
        let error = build(SCHEMATIC, layout).unwrap_err();
        assert!(
            error.contains(expected),
            "expected {expected:?} in: {error}"
        );
    };
    let rack = "Rack(name = \"R1\", layout = LayoutPolicy(end = END))\n";
    // At the sheet's line.
    fails(
        &format!("Elevation(RACK, front = [Unit(5, PANEL, Rail(Row(x1)))])\n{rack}"),
        "Unit is at a unit of the rack, U(n)",
    );
    fails(
        &format!("Elevation(RACK, front = [Unit(U(0), PANEL, Rail(Row(x1)))])\n{rack}"),
        "U takes a unit of the rack, counted from U1 at the bottom",
    );
    fails(
        &format!("Elevation(RACK, front = [Unit(U(5), DUCT, Rail(Row(x1)))])\n{rack}"),
        "goes in a rack and its part states no units",
    );
    fails(
        &format!("Elevation(RACK, front = [Unit(U(5), SHELF, Stack(m1), Rail(Row(x1)))])\n{rack}"),
        "a Unit that holds Stack(...)s takes Stack(...)s and Gap(...)s",
    );
    // From the elevation, naming the unit.
    fails(
        &format!(
            "Elevation(RACK, front = [Unit(U(5), PANEL, Rail(Row(x1)), Rail(Row(x2)), Rail(Row(x3)))])\n{rack}"
        ),
        "front-U5: 3 rails and ducts are stated, and rack-panel has 2 rail mounts",
    );
    fails(
        &format!("Elevation(RACK, front = [Unit(U(5), PANEL, Rail(Row(x1)), Gap(mm(5)))])\n{rack}"),
        "front-U5: rack-panel's rails are where its part states, so no Gap goes between them",
    );
    let error = build(
        &SCHEMATIC.replace("Device(\"Q1\"", "Loose(\"Q1\""),
        &format!("Elevation(RACK, rear = [Unit(U(1), q1)])\n{rack}"),
    )
    .unwrap_err();
    assert!(
        error.contains("Q1 is at U1 on the rear, and its part states no units"),
        "{error}"
    );
}

#[test]
fn a_rack_bills_its_hardware_and_tables_its_wires_and_strips() {
    let built = built(PLACED);
    let bill = pf_build::bom(&built);
    let group = (bill.as_array().unwrap().iter())
        .find(|g| g["assembly"] == "rack")
        .unwrap();
    let kinds: Vec<&str> = (group["items"].as_array().unwrap().iter())
        .filter_map(|item| item["part"]["kind"].as_str())
        .collect();
    for kind in [
        "enclosure",
        "rack-panel",
        "wiring-duct",
        "end-bracket",
    ] {
        assert!(kinds.contains(&kind), "{kind} not in {kinds:?}");
    }
    let bench = pf_build::bench(&built);
    let entry = (bench.as_array().unwrap().iter())
        .find(|e| e["assembly"] == "rack")
        .unwrap();
    assert_eq!(entry["kind"], "rack");
    assert!(!entry["wires"].as_array().unwrap().is_empty());
    assert!(entry["strips"].as_array().is_some_and(|s| !s.is_empty()));
    let _: &Value = &entry["bill"];
}

/// Two supplies 90 mm tall and a block on 1 U rail units: a unit with one
/// rail at its middle, and a blank.
const TALL: &str = r#"
load("parts.star", "Block", "Dc", "Supply")
feed = Dc("FEED")
out = Dc("OUT")
g1 = Supply("G1", a = feed, b = out)
g2 = Supply("G2", a = feed, b = out)
x1 = Block("X1", p = feed)
"#;

fn rail_units(units: &str) -> Built {
    let layout = format!(
        "RAIL_1U = part_with(RACK_PANEL, units = 1, rails = [mm(21.83)])\n\
         BLANK = part_with(RACK_PANEL, units = 1)\n\
         Elevation(RACK, front = [{units}])\n\
         Rack(name = \"R1\", layout = LayoutPolicy(margin = mm(25)))\n"
    );
    build(TALL, &layout).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn parts_taller_than_their_rail_unit_stand_into_free_units_and_not_into_taken_ones() {
    // Free above and below: the supply stands 23 mm into U4 and U6.
    let built = rail_units("Unit(U(5), RAIL_1U, Rail(Row(g1, g2, x1, ends = None)))");
    assert_eq!(said(&built, "panel-fit", "#front-U5").0, Outcome::Pass);
    assert_eq!(said(&built, "rack-units", "#units").0, Outcome::Pass);
    // A blank in the unit above is in their way: the supplies' and the
    // block's, 50 mm tall, which stands 2.8 mm past its unit too.
    let built =
        rail_units("Unit(U(5), RAIL_1U, Rail(Row(g1, g2, x1, ends = None))), Unit(U(6), BLANK)");
    assert_eq!(said(&built, "panel-fit", "#front-U5").0, Outcome::Pass);
    let (outcome, message) = said(&built, "rack-units", "#units");
    assert_eq!(outcome, Outcome::Fail);
    assert_eq!(
        message,
        "front-U5's G1 reaches into front-U6; front-U5's G2 reaches into front-U6; front-U5's X1 reaches into front-U6"
    );
    // Two rail units one free unit apart: their supplies meet in it.
    let built = rail_units(
        "Unit(U(5), RAIL_1U, Rail(Row(g1, ends = None))), Unit(U(7), RAIL_1U, Rail(Row(g2, ends = None)))",
    );
    assert_eq!(
        said(&built, "rack-units", "#units"),
        (
            Outcome::Fail,
            "front-U5's G1 and front-U7's G2 meet at U6".into()
        )
    );
    // At the top of the rack, it stands past it.
    let built = rail_units("Unit(U(12), RAIL_1U, Rail(Row(g1, g2, x1, ends = None)))");
    let (outcome, message) = said(&built, "rack-units", "#units");
    assert_eq!(outcome, Outcome::Fail);
    assert!(
        message.starts_with("front-U12's G1 reaches past the top of the rack"),
        "{message}"
    );
}
