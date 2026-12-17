//! What a build derives, read against the crates it asks.
use std::path::{Path, PathBuf};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples")
        .join(name)
}

/// A copy of an example in a directory of its own, reaching the shared
/// hardware library, so a test can write files beside its sheets.
fn copy_of(name: &str) -> PathBuf {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                copy(&path, &to.join(entry.file_name()));
            } else {
                std::fs::copy(&path, to.join(entry.file_name())).unwrap();
            }
        }
    }
    let root = std::env::temp_dir().join(format!("pf-build-{name}-{}", std::process::id()));
    copy(&example(name), &root);
    let hardware = example("../libraries/hardware").canonicalize().unwrap();
    std::fs::write(
        root.join("pathfinder.json"),
        serde_json::json!({"libraries": {"hardware": hardware}}).to_string(),
    )
    .unwrap();
    root
}

#[test]
fn a_locked_pilot_builds_to_the_same_terminations() {
    let root = copy_of("methalox");
    let sheet = root.join("plant.star");
    let unlocked = pf_build::load(&sheet, Default::default(), &[]).unwrap();
    for (file, lock) in pf_build::locks(&sheet, Default::default()).unwrap() {
        std::fs::write(file, serde_json::to_string(&lock).unwrap()).unwrap();
    }
    let locked = pf_build::load(&sheet, Default::default(), &[]).unwrap();
    // What a policy chose is input once locked; every termination is the
    // same: the same form and parts on the same ends at the same port.
    let same = |built: &pf_build::Built| {
        let mut all: Vec<_> = (built.derived.terminations.iter())
            .map(|t| {
                (
                    t.ends.clone(),
                    t.form.clone(),
                    t.at.clone(),
                    t.parts.clone(),
                    t.origin == "authored",
                )
            })
            .collect();
        all.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        all
    };
    assert_eq!(same(&locked), same(&unlocked));
    assert!(locked
        .derived
        .terminations
        .iter()
        .any(|t| t.origin == "input"));
    assert!(!(locked.derived.findings.iter()).any(|f| f.check == "wiring-lock"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_end_passed_nowhere_is_a_finding_unless_it_is_marked_not_connected() {
    let free = |example_name: &str| {
        let built = pf_build::load(&example(example_name), Default::default(), &[]).unwrap();
        (built.derived.findings.into_iter())
            .filter(|f| f.message.contains("is free"))
            .collect::<Vec<_>>()
    };
    // The data link's screen is passed only to the earth stud, and nothing
    // says its far end is cut back on purpose.
    let found = free("harnessing/plant.star");
    let link: Vec<_> = found
        .iter()
        .filter(|f| f.id.contains("DATA-LINK"))
        .collect();
    assert_eq!(link.len(), 1, "{found:?}");
    assert_eq!(link[0].id, "open:plant/DATA-LINK/connection:W1.S#b");
    assert_eq!(link[0].outcome, pf_aspects::Outcome::Insufficient);
    assert_eq!(
        link[0].message,
        "W1/S, end b, is free: the sheet passes it nowhere; land it on a port, or say it is free on \
         purpose in the layout sheet, NotConnected(w.bS), w being the cable"
    );
    // The vehicle harness's W1 screen is cut back at the avionics,
    // NotConnected(w1.bS): free on purpose, and not reported.
    assert!(free("methalox/plant.star").is_empty());
    let built = pf_build::load(&example("methalox/plant.star"), Default::default(), &[]).unwrap();
    let screen = (built.design.connections.iter())
        .find(|c| c.id == "plant/VEHICLE/W-VEH-1/connection:W1.S")
        .unwrap();
    assert_eq!(screen.b, pf_ir::End::Free);
    assert_eq!(screen.aspects["pf.not_connected"], serde_json::json!(["b"]));
}

#[test]
fn the_mates_a_build_writes_are_the_mates_of_its_design() {
    let built = pf_build::load(&example("methalox/plant.star"), Default::default(), &[]).unwrap();
    assert_eq!(built.derived.mates.len(), 22);
    assert_eq!(
        pf_aspects::mates(&built.design).unwrap(),
        built.derived.mates
    );
}

#[test]
fn a_saved_build_forgets_its_derived_conductors_and_keeps_the_sheets_nets() {
    let built = pf_build::load(&example("cabinet-io/plant.star"), Default::default(), &[]).unwrap();
    let mut restored = built.design.clone();
    pf_wiring::restore(&mut restored);
    assert!(!restored.instances.iter().any(|i| i.origin.is_some()));
    assert!(restored
        .nets
        .iter()
        .any(|n| n.id == "plant/CAB-IO/net:+24V-F"));
}

#[test]
fn a_panel_is_verified_by_pf_cabinet_and_a_connection_by_pf_checks() {
    assert!(pf_cabinet::IMPLEMENTED.contains(&"panel"));
    assert!(pf_checks::IMPLEMENTED.contains(&"connected"));
    let built = pf_build::load(
        &example("relay-cabinet/plant.star"),
        Default::default(),
        &[],
    )
    .unwrap();
    let panel = (built.derived.findings.iter())
        .find(|f| f.check == "panel")
        .unwrap();
    assert_eq!(panel.outcome, pf_build::Outcome::Pass);
}

#[test]
fn two_designs_differ_by_record_and_field_and_a_record_one_has_alone() {
    use pf_build::{differences, Difference, Side};
    use serde_json::json;
    let old = json!({
        "instances": [{"path": "plant/X", "attributes": {"tag": "X", "length": 1}}],
        "nets": [{"id": "plant/net:a"}],
        "types": {"t": {"doc": "one"}}});
    let new = json!({
        "instances": [{"path": "plant/X", "attributes": {"tag": "X", "length": 2}}],
        "nets": [{"id": "plant/net:b"}],
        "types": {"t": {"doc": "one"}}});
    let found = differences(&old, &new);
    assert_eq!(
        found,
        [
            Difference::Field {
                kind: "instance",
                id: "plant/X".into(),
                field: "attributes.length".into(),
                old: json!(1),
                new: json!(2),
            },
            Difference::Only {
                kind: "net",
                id: "plant/net:a".into(),
                side: Side::Old
            },
            Difference::Only {
                kind: "net",
                id: "plant/net:b".into(),
                side: Side::New
            },
        ]
    );
    assert_eq!(
        found[0].to_string(),
        "instance plant/X: attributes.length: 1 -> 2"
    );
    assert!(differences(&old, &old).is_empty());
}

/// A directory of its own holding `files`, for a design of a few sheets.
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("pf-build-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, source) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    root
}

#[test]
fn a_jumper_is_centred_on_its_slots_in_rail_order() {
    let sheet = r#"
load("@pf/components.star", "ComponentType")
load("@pf/generics.star", "FEED_THROUGH_TERMINAL_BLOCK", "JUMPER")
Narrow = ComponentType("t.Narrow", parent = FEED_THROUGH_TERMINAL_BLOCK,
    pins = ["slot"], construction = ["slot"],
    part = Part(width = mm(4), height = mm(60), jumper_slot = (mm(33), mm(32))))
Wide = ComponentType("t.Wide", parent = FEED_THROUGH_TERMINAL_BLOCK,
    pins = ["slot"], construction = ["slot"],
    part = Part(width = mm(6), height = mm(60), jumper_slot = (mm(33), mm(32))))
Bar = ComponentType("t.Bar", parent = JUMPER, pins = ["a", "b"],
    nets = [["a", "b"]], construction = ["a", "b"],
    part = Part(ways = 2, pitch = mm(5), width = mm(8), height = mm(4), depth = mm(19)))
x9 = Narrow("X9")
x10 = Wide("X10")
Bar("J", a = x9.slot, b = x10.slot)
"#;
    let layout = r#"
load("@pf/layout.star", "Panel", "Rail", "Row")
Panel(Rail(Row(x9, x10, ends = None)))
Cabinet(name = "CAB")
"#;
    let root = project(
        "jumper",
        &[("cabinet.star", sheet), ("cabinet.layout.star", layout)],
    );
    let built = pf_build::load(&root.join("cabinet.star"), Default::default(), &[]).unwrap();
    let placed = &built.derived.arrangements[0].placed;
    let left = placed["cabinet/X9"].at;
    let right = placed["cabinet/X10"].at;
    let jumper = &placed["cabinet/J"];
    assert_eq!(jumper.at, [(left[0] + right[0]) / 2.0, left[1] - 3.0]);
    assert_eq!(jumper.stand_off, Some(13.0));
    std::fs::remove_dir_all(root).unwrap();
}

/// A motor feeder: a protection switch, a contactor and a motor terminal
/// with its end cover, wired inside by its own layout sheet.
const FEEDER: [(&str, &str); 4] = [
    (
        "types.star",
        r#"
load("@pf/components.star", "Attribute", "ComponentType", "ConductorType"); load("@pf/generics.star", "CONDUCTOR", "CONTACTOR", "FEED_THROUGH_TERMINAL_BLOCK"); load("@pf/generics.star", "END_COVER", "MOTOR_PROTECTION_SWITCH"); load("@pf/components.star", "part_with")
load("@pf/specs.star", "Landing", "UNLIMITED")
point = Landing(gauge = [(mm2(0.25), mm2(4))], insulation = UNLIMITED)
Switch = ComponentType("t.Switch", parent = MOTOR_PROTECTION_SWITCH, pins = {"l": "1", "t": "2"},
    part = Part(width = mm(45), height = mm(90)),
    landing = {"l": point, "t": point})
Contactor = ComponentType("t.Contactor", parent = CONTACTOR, pins = {"a": "1", "b": "2"},
    part = Part(width = mm(45), height = mm(80)),
    landing = {"a": point, "b": point})
Block = ComponentType("t.Block", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = {"p1": "1", "p2": "2", "p": ["1", "2"]}, nets = [["1", "2"]],
    part = Part(width = mm(5), height = mm(60)),
    accessories = {"end-cover": part_with(END_COVER, width = mm(2))},
    landing = {"p1": point, "p2": point})
Wire = ConductorType("t.Wire", parent = CONDUCTOR,
    attributes = {"colour": Attribute(str, required = True), "gauge": Attribute(mm2, required = True)})
"#,
    ),
    (
        "feeder.star",
        r#""""A motor feeder."""
load("types.star", "Block", "Contactor", "Switch")
supply = io(Net)
motor = io(Net)
fed = Net()
q1 = Switch("Q1", l = supply, t = fed)
k1 = Contactor("K1", a = fed, b = motor)
x1 = Block("X1", p = motor)
"#,
    ),
    (
        "feeder.layout.star",
        r#""""How a feeder is built, wherever it is fitted."""
load("@pf/colours.star", "BK")
load("types.star", "Wire")
w1 = Wire("W1", q1.t, k1.a, colour = BK, gauge = mm2(2.5))
w2 = Wire("W2", k1.b, x1.p1, colour = BK, gauge = mm2(2.5))
bind(supply, q1.l)
bind(motor, x1.p2)
Strip(q1, k1, x1)
"#,
    ),
    (
        "plant.star",
        "\"\"\"A plant.\"\"\"\nModule(\"cabinet.star\")(name = \"CAB\")\n",
    ),
];

/// The parts the wires of `assembly` land on, as its wire list names them.
fn landed_parts(built: &pf_build::Built, assembly: &str) -> Vec<String> {
    let bench = pf_build::bench(built);
    let entry = (bench.as_array().unwrap().iter())
        .find(|a| a["assembly"] == assembly)
        .unwrap();
    (entry["wires"].as_array().unwrap().iter())
        .flat_map(|w| [&w["from"], &w["to"]])
        .flat_map(|end| end["lands"].as_array().unwrap().iter())
        .map(|at| at["part"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_part_of_a_plain_module_is_named_by_its_path_below_the_cabinet() {
    let cabinet = r#""""A cabinet of two feeders."""
load("types.star", "Block")
Feeder = Module("feeder.star")
mains = Net()
motor1 = Net()
motor2 = Net()
x0 = Block("X0", p = mains)
m1 = Feeder(name = "M1", supply = mains, motor = motor1)
m2 = Feeder(name = "M2", supply = mains, motor = motor2)
"#;
    // The feeder has no layout sheet: the cabinet places its parts and
    // states its wires, the one inside each feeder too.
    let layout = r#""""How CAB is built."""
load("@pf/colours.star", "BK", "WH")
load("@pf/layout.star", "Panel", "Rail", "Row")
load("@pf/wiring.star", "Star", "WiringPolicy"); load("@pf/generics.star", "TERMINAL_BLOCK")
load("types.star", "Wire")
Wire("W1", m1.q1.t, m1.k1.a, colour = BK, gauge = mm2(2.5))
Wire("W2", m2.q1.t, m2.k1.a, colour = BK, gauge = mm2(2.5))
Panel(Rail(Row(x0), Row(m1.q1, m1.k1, m2.q1, m2.k1), Row(m1.x1, m2.x1)))
Cabinet(name = "CAB", wiring = WiringPolicy(conductor = Wire, default_gauge = mm2(1.5),
    default_colour = WH, strategy = Star(hub = TERMINAL_BLOCK)))
"#;
    let mut files: Vec<(&str, &str)> = (FEEDER.iter().copied())
        .filter(|(name, _)| *name != "feeder.layout.star")
        .collect();
    files.extend([("cabinet.star", cabinet), ("cabinet.layout.star", layout)]);
    let root = project("plain-feeders", &files);
    let built = pf_build::load(&root.join("plant.star"), Default::default(), &[]).unwrap();
    // Two feeders hold a Q1 each: the wire list tells them apart as a
    // drawing nests designations, and never by a path.
    let parts = landed_parts(&built, "plant/CAB");
    assert!(
        parts.contains(&"M1-Q1".to_owned()) && parts.contains(&"M2-K1".to_owned()),
        "{parts:?}"
    );
    assert!(!parts.iter().any(|part| part.contains('/')), "{parts:?}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_unit_on_a_rail_fitted_twice_is_placed_whole_in_its_row_and_wired_inside_once() {
    let cabinet = r#""""A cabinet of two feeders."""
load("types.star", "Block")
Feeder = Module("feeder.star")
mains = Net()
motor1 = Net()
motor2 = Net()
x0 = Block("X0", p = mains)
m1 = Feeder(name = "M1", supply = mains, motor = motor1)
m2 = Feeder(name = "M2", supply = mains, motor = motor2)
"#;
    let layout = r#""""How CAB is built."""
load("@pf/colours.star", "BK", "WH")
load("@pf/layout.star", "Panel", "Rail", "Row")
load("@pf/wiring.star", "Star", "WiringPolicy"); load("@pf/generics.star", "TERMINAL_BLOCK")
load("types.star", "Wire")
Panel(Rail(Row(x0), Row(m1, m2)))
Cabinet(name = "CAB", wiring = WiringPolicy(conductor = Wire, default_gauge = mm2(1.5),
    default_colour = WH, strategy = Star(hub = TERMINAL_BLOCK)))
"#;
    let mut files = FEEDER.to_vec();
    files.extend([("cabinet.star", cabinet), ("cabinet.layout.star", layout)]);
    let root = project("feeders", &files);
    let built = pf_build::load(&root.join("plant.star"), Default::default(), &[]).unwrap();
    // Each feeder stands whole in the row, its parts in its own order and
    // closed by its terminal's cover; its width is theirs.
    let cab = (built.derived.arrangements.iter())
        .find(|a| a.assembly == "plant/CAB")
        .unwrap();
    let r1: Vec<String> = cab.rails["R1"].holds.clone();
    let at = |name: &str| r1.iter().position(|h| h == &format!("plant/CAB/{name}"));
    let order: Vec<Option<usize>> = ["X0", "M1/Q1", "M1/K1", "M1/X1", "M2/Q1", "M2/K1", "M2/X1"]
        .iter()
        .map(|name| at(name))
        .collect();
    assert!(order.iter().all(Option::is_some), "{r1:?}");
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{r1:?}");
    assert!(cab.unplaced.is_empty(), "{:?}", cab.unplaced);
    // X0 and its cover, the gap between rows, then each feeder's 45 mm
    // switch, 45 mm contactor, 5 mm terminal and its 2 mm cover, between
    // the two feeders too.
    assert_eq!(r1[5], "R1.2");
    assert_eq!(
        cab.rails["R1"].length,
        5.0 + 2.0 + 10.0 + 2.0 * (45.0 + 45.0 + 5.0 + 2.0)
    );
    let panel = (built.derived.findings.iter())
        .find(|f| f.check == "panel")
        .unwrap();
    assert_eq!(panel.outcome, pf_build::Outcome::Pass);
    // Its wires are stated once and built in each, numbered in each.
    let connection = |id: &str| (built.design.connections.iter()).find(|c| c.id == id);
    for unit in ["M1", "M2"] {
        let w1 = connection(&format!("plant/CAB/{unit}/connection:W1")).unwrap();
        assert_eq!(
            (w1.a.port(), w1.b.port()),
            (
                Some(format!("plant/CAB/{unit}/Q1:2").as_str()),
                Some(format!("plant/CAB/{unit}/K1:1").as_str())
            )
        );
    }
    // The cabinet's policy wires its own nets to what each feeder exposes.
    let derived: Vec<(Option<&str>, Option<&str>)> = (built.design.connections.iter())
        .filter(|c| c.origin.is_some())
        .map(|c| (c.a.port(), c.b.port()))
        .collect();
    for unit in ["M1", "M2"] {
        let supply = format!("plant/CAB/{unit}/Q1:1");
        assert!(
            derived
                .iter()
                .any(|(a, b)| *a == Some(supply.as_str()) || *b == Some(supply.as_str())),
            "{derived:?}"
        );
    }
    // A feeder is built on its cabinet's panel: the open check holds the
    // cabinet's wires and the feeder's together, and finds nothing open.
    let open: Vec<&str> = (built.derived.findings.iter())
        .filter(|f| f.check == "open")
        .map(|f| f.message.as_str())
        .collect();
    assert!(open.is_empty(), "{open:?}");
    // The unit is built as a strip, so the wire list names each of its
    // parts as a terminal of it.
    let parts = landed_parts(&built, "plant/CAB");
    assert!(
        parts.contains(&"M1:Q1".to_owned()) && parts.contains(&"M2:Q1".to_owned()),
        "{parts:?}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_part_screwed_to_the_plate_is_placed_by_the_panel_and_a_pinned_file_is_held_to_it() {
    let types = r#"
load("@pf/components.star", "ComponentType", "OnWall"); load("@pf/generics.star", "FEED_THROUGH_TERMINAL_BLOCK"); load("@pf/generics.star", "TRANSFORMER")
Block = ComponentType("t.Block", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = {"p": "1"},
    part = Part(width = mm(5), height = mm(60)))
Transformer = ComponentType("t.Transformer", parent = TRANSFORMER, pins = {"p": "1"},
    part = Part(width = mm(80), height = mm(90)), mount = OnWall())
"#;
    let cabinet = r#""""A cabinet with a transformer."""
load("types.star", "Block", "Transformer")
feed = Net()
x0 = Block("X0", p = feed)
t1 = Transformer("T1", p = feed)
"#;
    let layout = r#""""How CAB is built."""
load("@pf/layout.star", "Panel", "Rail", "Row")
Panel(Rail(Row(x0, ends = None)), t1)
Cabinet(name = "CAB")
"#;
    let root = project(
        "on-plate",
        &[
            ("types.star", types),
            ("cabinet.star", cabinet),
            ("cabinet.layout.star", layout),
            (
                "plant.star",
                "\"\"\"A plant.\"\"\"\nModule(\"cabinet.star\")(name = \"CAB\")\n",
            ),
        ],
    );
    let panel = |built: &pf_build::Built| {
        (built.derived.findings.iter())
            .find(|f| f.check == "panel")
            .map(|f| (f.outcome, f.message.clone()))
            .unwrap()
    };
    let built = pf_build::load(&root.join("plant.star"), Default::default(), &[]).unwrap();
    let cab = (built.derived.arrangements.iter())
        .find(|a| a.assembly == "plant/CAB")
        .unwrap();
    let t1 = &cab.placed["plant/CAB/T1"];
    assert_eq!((t1.rail.as_ref(), t1.width), (None, Some(80.0)));
    assert!(cab.unplaced.is_empty(), "{:?}", cab.unplaced);
    assert_eq!(panel(&built).0, pf_build::Outcome::Pass);

    // A file that pins the rails and leaves the transformer off the plate
    // disagrees with the panel the sheet states.
    std::fs::write(
        root.join("cabinet.layout.json"),
        r#"{"units": "mm", "panel": {"width": 300, "height": 300},
            "rails": {"R1": {"at": [30, 50], "length": 240, "holds": ["X0"]}}}"#,
    )
    .unwrap();
    let built = pf_build::load(&root.join("plant.star"), Default::default(), &[]).unwrap();
    assert_eq!(
        panel(&built),
        (
            pf_build::Outcome::Fail,
            "the panel the sheet states screws T1 to the plate, and the layout file places nothing off the rails".into()
        )
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_panel_past_the_plate_says_by_how_much_what_adds_up_and_what_to_change() {
    let types = r#"
load("@pf/components.star", "ComponentType", "OnWall"); load("@pf/generics.star", "CONTACTOR", "FEED_THROUGH_TERMINAL_BLOCK"); load("@pf/generics.star", "TRANSFORMER", "WIRING_DUCT"); load("@pf/components.star", "part_with")
Block = ComponentType("t.Block", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = {"p": "1"},
    part = Part(width = mm(5), height = mm(60)))
Contactor = ComponentType("t.Contactor", parent = CONTACTOR, pins = {"a": "1"},
    part = Part(width = mm(45), height = mm(80)))
Transformer = ComponentType("t.Transformer", parent = TRANSFORMER, pins = {"p": "1"},
    part = Part(width = mm(180), height = mm(90)), mount = OnWall())
DUCT = part_with(WIRING_DUCT, width = mm(60), height = mm(60))
"#;
    let cabinet = r#""""A cabinet too tall for its plate."""
load("types.star", "Block", "Contactor", "Transformer")
feed = Net()
x1 = Block("X1", p = feed)
k1 = Contactor("K1", a = feed)
t1 = Transformer("T1", p = feed)
t2 = Transformer("T2", p = feed)
"#;
    let layout = r#""""How CAB is built."""
load("@pf/layout.star", "Duct", "LayoutPolicy", "OnPlate", "Panel", "Rail", "Row")
load("types.star", "DUCT")
Layout = LayoutPolicy(clearance = mm(10), margin = mm(30))
Panel(Rail(Row(x1, ends = None)), Duct(DUCT), Rail(Row(k1, ends = None)), Duct(DUCT),
    OnPlate(Row(t1, t2)), plate = (mm(300), mm(300)))
Cabinet(name = "CAB", layout = Layout)
"#;
    let root = project(
        "past-the-plate",
        &[
            ("types.star", types),
            ("cabinet.star", cabinet),
            ("cabinet.layout.star", layout),
            (
                "plant.star",
                "\"\"\"A plant.\"\"\"\nModule(\"cabinet.star\")(name = \"CAB\")\n",
            ),
        ],
    );
    let built = pf_build::load(&root.join("plant.star"), Default::default(), &[]).unwrap();
    let fit = (built.derived.findings.iter())
        .find(|f| f.check == "panel-fit")
        .unwrap();
    assert_eq!(fit.outcome, pf_build::Outcome::Fail);
    assert_eq!(
        fit.message,
        "T1 by 100 mm and T2 by 100 mm reach past the bottom edge of the 300 × 300 mm panel; \
         T2 by 90 mm reaches past the right edge of the 300 × 300 mm panel; from the top, the \
         plate holds 10 mm, rail R1 60 mm (X1 the tallest on it), 10 mm, duct D1 60 mm, 10 mm, \
         rail R2 80 mm (K1 the tallest on it), 10 mm, duct D2 60 mm, 10 mm, T1 and T2 on the \
         plate 90 mm: 400 mm down a plate 300 mm tall, 100 mm too many: drop one of the 2 Ducts \
         the Panel states, move a rail's rows onto another rail, or a taller plate, plate = \
         (mm(300), mm(400)); the row on the plate from 30 mm holds T1 180 mm, T2 180 mm: it ends \
         at 390 mm on a plate 300 mm wide: move a part to another OnPlate or Rail, or a wider plate"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_point_rated_in_awg_takes_a_conductor_in_mm2_by_the_standard_equivalence() {
    // K1's point is rated 24–12 AWG only; the wires are in mm2. By the
    // equivalence of IEC 60947-1 that is 0.2–4 mm2: 0.75 and 1 mm2 are
    // taken, 6 mm2 is not.
    let schematic = r#""""Cards rated in AWG."""
load("@pf/components.star", "ComponentType")
load("@pf/specs.star", "Landing", "UNLIMITED")
Card = ComponentType("t.Card", pins = ["a"],
    landing = {"a": Landing(gauge = [(awg(24), awg(12))], insulation = UNLIMITED)})
n = Net("n")
k1 = Card("K1", a = n)
k2 = Card("K2", a = n)
"#;
    let fit = |gauge: &str| {
        let layout = format!(
            "load('@hardware/cables.star', 'hookup_wire')\nload('@pf/colours.star', 'RD')\n\
             hookup_wire(RD, gauge = {gauge})('W1', k1.a, k2.a, length = mm(300))\n\
             Skid(name = 'PLANT')\n"
        );
        let root = project(
            "awg-fit",
            &[
                ("plant.star", schematic),
                ("plant.layout.star", &layout),
                (
                    "pathfinder.json",
                    &serde_json::json!({"libraries": {"hardware":
                        example("../libraries/hardware").canonicalize().unwrap()}})
                    .to_string(),
                ),
            ],
        );
        let built = pf_build::load(&root.join("plant.star"), Default::default(), &[]).unwrap();
        std::fs::remove_dir_all(root).unwrap();
        (built.derived.findings.into_iter())
            .filter(|f| f.check == "fit" && f.subjects.iter().any(|s| s.ends_with("K1:a")))
            .map(|f| (f.outcome, f.message))
            .collect::<Vec<_>>()
    };
    for gauge in ["mm2(0.75)", "mm2(1)"] {
        let found = fit(gauge);
        assert!(
            matches!(&found[..], [(pf_aspects::Outcome::Pass, m)]
                if m.ends_with(", its size by the AWG–mm2 equivalence of IEC 60947-1")),
            "{gauge}: {found:?}"
        );
    }
    let found = fit("mm2(6)");
    assert!(
        matches!(&found[..], [(pf_aspects::Outcome::Fail, m)]
            if m.ends_with("6 mm2 is outside the accepted sizes (24–12 AWG)")),
        "{found:?}"
    );
}

#[test]
fn a_core_free_at_one_end_says_the_statement_that_leaves_it_free_and_a_spare_needs_none() {
    let schematic = r#""""Three cards and a cable between them."""
load("@pf/components.star", "ComponentType")
load("@pf/specs.star", "Landing", "UNLIMITED")
Card = ComponentType("t.Card", pins = ["a"],
    landing = {"a": Landing(gauge = [(mm2(0.25), mm2(4))], insulation = UNLIMITED)})
n = Net("n")
k1 = Card("K1", a = n)
k2 = Card("K2", a = n)
k3 = Card("K3")
"#;
    let open = |layout: &str| {
        let root = project(
            "free-core",
            &[
                ("plant.star", schematic),
                (
                    "plant.layout.star",
                    &format!("{layout}Skid(name = 'PLANT')\n"),
                ),
                (
                    "pathfinder.json",
                    &serde_json::json!({"libraries": {"hardware":
                        example("../libraries/hardware").canonicalize().unwrap()}})
                    .to_string(),
                ),
            ],
        );
        let built = pf_build::load(&root.join("plant.star"), Default::default(), &[]).unwrap();
        std::fs::remove_dir_all(root).unwrap();
        (built.derived.findings.into_iter())
            .filter(|f| f.check == "open")
            .map(|f| f.message)
            .collect::<Vec<_>>()
    };
    let cable = "load('@hardware/cables.star', 'TwoCore05')\n\
                 w1 = TwoCore05('W1', length = mm(500), a1 = k1.a, b1 = k2.a, a2 = k3.a)\n";
    // Core 2 lands at K3 only: its end b is free, and the finding names
    // the statement that says so on purpose.
    assert_eq!(
        open(cable),
        ["W1/2, end b, is free: the sheet passes it nowhere; land it on a port, or say it is free on \
          purpose in the layout sheet, NotConnected(w.b2), w being the cable"]
    );
    assert!(open(&format!("{cable}NotConnected(w1.b2)\n")).is_empty());
    // A core the sheet lands nowhere is a spare, which the cable's record
    // lists: no statement, and no finding.
    assert!(open(
        "load('@hardware/cables.star', 'TwoCore05')\n\
         w1 = TwoCore05('W1', length = mm(500), a1 = k1.a, b1 = k2.a)\n"
    )
    .is_empty());
}

#[test]
fn a_lock_is_written_beside_the_projects_sheets_and_never_into_a_library() {
    // The same wired cabinet twice: once a module of a library the plant
    // loads, once a sheet of the project's own built from that library.
    let cabinet = r#""""A cabinet of one feeder."""
load("types.star", "Block")
Feeder = Module("feeder.star")
mains = Net()
motor = Net()
x0 = Block("X0", p = mains)
m1 = Feeder(name = "M1", supply = mains, motor = motor)
"#;
    let layout = r#""""How CAB is built."""
load("@pf/colours.star", "WH")
load("@pf/layout.star", "Panel", "Rail", "Row")
load("@pf/wiring.star", "Star", "WiringPolicy"); load("@pf/generics.star", "TERMINAL_BLOCK")
load("types.star", "Wire")
Panel(Rail(Row(x0), Row(m1)))
Cabinet(name = "CAB", wiring = WiringPolicy(conductor = Wire, default_gauge = mm2(1.5),
    default_colour = WH, strategy = Star(hub = TERMINAL_BLOCK)))
"#;
    let from_library = |source: &str| {
        (source.replace("\"types.star\"", "\"@lib/types.star\""))
            .replace("\"feeder.star\"", "\"@lib/feeder.star\"")
            .replace("name = \"CAB\"", "name = \"OWN\"")
    };
    let (own, own_layout) = (from_library(cabinet), from_library(layout));
    let mut files: Vec<(String, &str)> = (FEEDER.iter())
        .filter(|(name, _)| *name != "plant.star")
        .map(|(name, source)| (format!("lib/{name}"), *source))
        .collect();
    files.extend([
        ("lib/cabinet.star".to_owned(), cabinet),
        ("lib/cabinet.layout.star".to_owned(), layout),
        ("own.star".to_owned(), own.as_str()),
        ("own.layout.star".to_owned(), own_layout.as_str()),
        (
            "plant.star".to_owned(),
            "\"\"\"A plant.\"\"\"\nModule(\"@lib/cabinet.star\")(name = \"CAB\")\n\
             Module(\"own.star\")(name = \"OWN\")\n",
        ),
    ]);
    let files: Vec<(&str, &str)> = files.iter().map(|(n, s)| (n.as_str(), *s)).collect();
    let root = project("lock-library", &files);
    let library = root.join("lib").canonicalize().unwrap();
    std::fs::write(
        root.join("pathfinder.json"),
        serde_json::json!({"libraries": {"lib": library}}).to_string(),
    )
    .unwrap();
    let sheet = root.join("plant.star");
    let written = pf_build::locks(&sheet, Default::default()).unwrap();
    let files: Vec<_> = written.keys().cloned().collect();
    assert_eq!(files, [root.join("own.wiring.lock.json")]);
    for (file, lock) in written {
        std::fs::write(file, serde_json::to_string(&lock).unwrap()).unwrap();
    }
    // The library's cabinet is still derived, and the project's is held.
    let built = pf_build::load(&sheet, Default::default(), &[]).unwrap();
    assert!(!(built.derived.findings.iter()).any(|f| f.check == "wiring-lock"));
    assert!(!library.join("cabinet.wiring.lock.json").exists());
    std::fs::remove_dir_all(root).unwrap();
}
