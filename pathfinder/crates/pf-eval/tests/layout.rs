//! A sheet and its layout sheet: the schematic makes the parts and the nets,
//! and `<sheet>.layout.star` beside it says how it is built, in its scope.
use pf_eval::{evaluate, EvalError, Evaluation};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Project(PathBuf);
impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!(
            "pf-layout-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let project = Self(root);
        for (path, source) in files {
            let path = project.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, source).unwrap();
        }
        project
    }
    fn build(&self, sheet: &str) -> Result<Evaluation, EvalError> {
        evaluate(&self.0.join(sheet))
    }
    fn design(&self) -> Evaluation {
        self.build("plant.star")
            .unwrap_or_else(|error| panic!("{error}"))
    }
    /// The error building `plant.star` stops with, checked to say
    /// `expected` and to stand at `at`, a file and line.
    fn fails(&self, expected: &str, at: &str) -> EvalError {
        let error = self.build("plant.star").unwrap_err();
        assert!(
            error.diagnostic.message.contains(expected),
            "expected {expected:?} in: {error}"
        );
        assert!(
            error.diagnostic.at.contains(at),
            "expected the error at {at}, not {}",
            error.diagnostic.at
        );
        error
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

/// A cabinet of two terminals on one net, and the plant that fits it.
const PLANT: &str = r#""""A plant."""
Cab = Module("cabinet.star")
Cab(name = "CAB-1")
"#;
const CABINET: &str = r#""""A cabinet."""
supply = Net()
x1 = Component("X1", ports = {"1": supply, "2": None})
x2 = Component("X2", ports = {"1": supply})
spares = [x1, x2]
"#;

#[test]
fn a_layout_sheet_states_how_its_schematic_is_built_in_its_scope() {
    let project = Project::new(&[
        ("plant.star", PLANT),
        ("cabinet.star", CABINET),
        (
            "cabinet.layout.star",
            r#""""CAB-1 as built."""
load("@pf/layout.star", "Panel", "Rail", "Row")

Panel(Rail(Row(x1, x2)))
Cabinet(name = "CAB-1")
"#,
        ),
    ]);
    let design = project.design();
    let cab = design.instance("plant/CAB-1").unwrap();
    assert_eq!(cab.aspects["assembly"]["kind"], "cabinet");
    let panel = &cab.aspects["requirements"][0];
    assert_eq!(panel["check"], "panel");
    assert_eq!(
        panel["at"],
        serde_json::json!(["plant/CAB-1/X1", "plant/CAB-1/X2"])
    );
    assert_eq!(
        design.layouts["cabinet.star"],
        project.0.join("cabinet.layout.star")
    );
}

/// The cabinet with `layout` as its layout sheet, after a load of what a
/// panel is stated with.
fn panel(layout: &str) -> Project {
    Project::new(&[
        ("plant.star", PLANT),
        ("cabinet.star", CABINET),
        (
            "cabinet.layout.star",
            &format!(
                "load(\"@pf/layout.star\", \"Duct\", \"Gap\", \"OnPlate\", \"Panel\", \"Rail\", \"Row\", \"RIGHT\"); \
                 load(\"@pf/components.star\", \"part_with\"); \
                 load(\"@pf/generics.star\", \"DOOR_HANDLE\", \"ENCLOSURE\", \"WIRING_DUCT\")\n{layout}\nCabinet(name = \"CAB-1\")\n"
            ),
        ),
    ])
}

#[test]
fn a_part_screwed_to_the_plate_takes_a_place_in_the_panels_order() {
    // On its own, or in a band of the plate from the left.
    let design = panel("Panel(Rail(Row(x1)), x2)").design();
    let stated = &design.instance("plant/CAB-1").unwrap().aspects["requirements"][0];
    assert_eq!(
        stated["params"]["rails"][1],
        serde_json::json!({"plate": [{"row": ["plant/CAB-1/X2"], "ends": "both"}]})
    );
    let design = panel("Panel(OnPlate(Row(x1), Gap(mm(20)), x2))").design();
    let stated = &design.instance("plant/CAB-1").unwrap().aspects["requirements"][0];
    assert_eq!(
        stated["params"]["rails"][0]["plate"][1],
        serde_json::json!({"gap": {"value": 20, "unit": "mm"}})
    );
    assert_eq!(
        stated["at"],
        serde_json::json!(["plant/CAB-1/X1", "plant/CAB-1/X2"])
    );
    // A row on the plate takes no brackets, and a Row in the Panel is on
    // neither a rail nor the plate.
    panel("Panel(\n    OnPlate(Row(x1, ends = RIGHT)))").fails(
        "a Row on the plate takes no end brackets",
        "cabinet.layout.star:3",
    );
    panel("Panel(\n    Row(x1))").fails(
        "a Row in a Panel stands on a Rail(...), or on the plate in an OnPlate(...)",
        "cabinet.layout.star:2",
    );
}

#[test]
fn a_duct_takes_a_place_in_the_panels_order() {
    let design =
        panel("Panel(Rail(Row(x1)), Duct(part_with(WIRING_DUCT, width = mm(40))), Rail(Row(x2)))")
            .design();
    let stated = &design.instance("plant/CAB-1").unwrap().aspects["requirements"][0];
    assert_eq!(
        stated["params"]["rails"][1]["duct"]["width"],
        serde_json::json!({"value": 40, "unit": "mm"})
    );
    panel("Panel(Rail(Row(x1)),\n    Duct(x2))")
        .fails("Duct takes a part's type", "cabinet.layout.star:3");
    panel("Panel(Rail(Row(x1)),\n    Duct(part_with(WIRING_DUCT)))").fails(
        "Duct takes a part that states its width",
        "cabinet.layout.star:3",
    );
}

/// An enclosure and a door handle, before the layout sheet's own lines,
/// which start at line 6.
const DOOR: &str = "load(\"@pf/layout.star\", \"Enclosure\", \"Face\", \"Through\")
load(\"@pf/components.star\", \"Shaft\")
BOX = part_with(ENCLOSURE, width = mm(400), height = mm(400), depth = mm(200))
H65 = part_with(DOOR_HANDLE, mpn = \"H65\", shaft = Shaft(at = (mm(32.5), mm(32.5)), size = mm(6), overlap = (mm(31), mm(48))))
";

#[test]
fn a_handle_stands_through_its_switch_and_a_gap_spaces_a_row_on_a_face() {
    let design = panel(&format!(
        "{DOOR}Panel(Rail(Row(x1)))\nEnclosure(BOX, door = Face(Through(x1, H65), Row(x2, Gap(mm(24)))))"
    ))
    .design();
    let requirements = &design.instance("plant/CAB-1").unwrap().aspects["requirements"];
    let enclosure = (requirements.as_array().unwrap().iter())
        .find(|r| r["check"] == "enclosure")
        .unwrap();
    let door = &enclosure["params"]["faces"]["door"];
    assert_eq!(door[0]["through"]["switch"], "plant/CAB-1/X1");
    assert_eq!(door[0]["through"]["handle"]["mpn"], "H65");
    assert_eq!(
        door[1]["row"],
        serde_json::json!(["plant/CAB-1/X2", {"gap": {"value": 24, "unit": "mm"}}])
    );
    assert_eq!(
        enclosure["at"],
        serde_json::json!(["plant/CAB-1/X1", "plant/CAB-1/X2"])
    );
    // A handle is on the door, through a switch, and never in a row; a
    // handle that says nowhere a shaft enters it is no handle to place so.
    let fails = |layout: &str, expected: &str, line: usize| {
        panel(&format!("{DOOR}Panel(Rail(Row(x1)))\n{layout}"))
            .fails(expected, &format!("cabinet.layout.star:{line}"));
    };
    fails(
        "Enclosure(BOX, left = Face(Through(x1, H65)))",
        "a handle Through(...) a switch stands on the door; the left is a wall",
        7,
    );
    fails(
        "Enclosure(BOX, door = Face(Row(Through(x1, H65))))",
        "a door handle placed Through(...) its switch stands where the shaft meets the door, in the Face itself",
        7,
    );
    fails(
        "Enclosure(BOX, door = Face(\n    Through(x1, part_with(DOOR_HANDLE, mpn = \"H0\"))))",
        "H0 states no shaft = Shaft(...)",
        8,
    );
    // Where a shaft is, and how much of it a handle takes, are values that
    // read as one.
    fails(
        "Shaft(at = (mm(17.5), mm(34), mm(56)), axis = (0, 0, 2))",
        "a shaft's axis is a unit direction of its part's frame",
        7,
    );
    fails(
        "Shaft(at = (mm(32.5), mm(32.5)), overlap = (mm(48), mm(31)))",
        "a shaft's overlap is its least, then its most",
        7,
    );
    // On a rail, a Gap stands between rows; in a row it spaces only a face.
    panel("Panel(\n    Rail(Row(x1, Gap(mm(10)), x2)))").fails(
        "a Gap on a rail stands between its Rows",
        "cabinet.layout.star:3",
    );
}

#[test]
fn a_layout_sheet_is_evaluated_once_for_each_instance_of_its_schematic() {
    let project = Project::new(&[
        (
            "plant.star",
            r#""""A plant."""
Cab = Module("cabinet.star")
Cab(name = "CAB-1", unit = "CAB-1")
Cab(name = "CAB-2", unit = "CAB-2")
"#,
        ),
        (
            "cabinet.star",
            r#""""A cabinet."""
unit = config(str)
x1 = Component("X1", ports = {"1": None})
"#,
        ),
        ("cabinet.layout.star", "Cabinet(name = unit)\n"),
    ]);
    let design = project.design();
    for unit in ["CAB-1", "CAB-2"] {
        let cab = design.instance(&format!("plant/{unit}")).unwrap();
        assert_eq!(cab.aspects["assembly"]["name"], unit);
    }
}

#[test]
fn the_schematic_s_names_are_read_only_in_its_layout_sheet() {
    let project = Project::new(&[
        ("plant.star", PLANT),
        ("cabinet.star", CABINET),
        ("cabinet.layout.star", "\nspares.append(x1)\n"),
    ]);
    project.fails("Immutable", "cabinet.layout.star:2");
}

#[test]
fn a_layout_sheet_binds_no_name_its_schematic_binds() {
    let project = Project::new(&[
        ("plant.star", PLANT),
        ("cabinet.star", CABINET),
        (
            "cabinet.layout.star",
            "load(\"@pf/layout.star\", \"Row\")\nrow = Row(x1)\n\nx2 = x1\n",
        ),
    ]);
    project.fails("x2 is cabinet.star's (bound at", "cabinet.layout.star:4");
}

#[test]
fn a_layout_sheet_needs_its_schematic() {
    let project = Project::new(&[
        ("plant.star", PLANT),
        ("cabinet.star", CABINET),
        ("cabnet.layout.star", "Cabinet(name = \"CAB-1\")\n"),
    ]);
    project.fails(
        "cabnet.layout.star is the layout sheet of cabnet.star, and there is no cabnet.star",
        "cabnet.layout.star:1",
    );
}

#[test]
fn a_layout_sheet_is_no_sheet_of_its_own() {
    let project = Project::new(&[
        ("cabinet.star", CABINET),
        ("cabinet.layout.star", "Cabinet(name = \"CAB-1\")\n"),
    ]);
    let built = project.build("cabinet.layout.star").unwrap_err();
    assert!(
        (built.diagnostic.message)
            .contains("is a layout sheet: it is evaluated with its schematic, cabinet.star"),
        "{built}"
    );
    for (plant, at) in [
        ("Cab = Module(\"cabinet.layout.star\")\n", "plant.star:1"),
        ("load(\"cabinet.layout.star\", \"x\")\n", "plant.star:1"),
    ] {
        let project = Project::new(&[
            ("plant.star", plant),
            ("cabinet.star", CABINET),
            ("cabinet.layout.star", "Cabinet(name = \"CAB-1\")\n"),
        ]);
        project.fails("is a layout sheet", at);
    }
}

#[test]
fn a_layout_sheet_makes_no_net_and_puts_no_port_on_one() {
    let refused = [
        ("Net()", "a net is made in the schematic, cabinet.star"),
        ("Supply()", "a net is made in the schematic, cabinet.star"),
        (
            "net(Net, \"N\")",
            "a net is made in the schematic, cabinet.star",
        ),
        ("io(Net)", "io is declared in the schematic, cabinet.star"),
        (
            "config(int, default = 1)",
            "config is declared in the schematic, cabinet.star",
        ),
        (
            "Module(\"plant.star\")",
            "Module is the schematic's, cabinet.star",
        ),
        (
            "interface(p = Net)",
            "an interface is defined in the schematic, cabinet.star",
        ),
        (
            "Pair()",
            "an interface instance is made in the schematic, cabinet.star",
        ),
        (
            "Pair(p = supply, n = supply)",
            "an interface instance is made in the schematic",
        ),
        (
            "Component(\"X9\", ports = {\"1\": None})",
            "X9 has ports: a part with ports is made in the schematic, cabinet.star",
        ),
        (
            "Presentation(kind = \"cabinet\")",
            "Presentation is the schematic's, cabinet.star",
        ),
        (
            "Function(\"supply\", x1)",
            "Function is the schematic's, cabinet.star",
        ),
        (
            "Sub(name = \"M1\")",
            "a module is made in the schematic, cabinet.star",
        ),
    ];
    for (call, expected) in refused {
        let project = Project::new(&[
            ("plant.star", PLANT),
            (
                "cabinet.star",
                &format!(
                    "{CABINET}Supply = net(Net, netclass = \"dc24v\")\nPair = interface(p = Net, n = Net)\nSub = Module(\"sub.star\")\n"
                ),
            ),
            ("sub.star", "x = Component(\"X\", ports = {\"1\": None})\n"),
            ("cabinet.layout.star", &format!("\"\"\"How CAB-1 is built.\"\"\"\n{call}\n")),
        ]);
        project.fails(expected, "cabinet.layout.star:2");
    }
}

#[test]
fn a_file_a_layout_sheet_loads_is_neither_sheet_s() {
    // A library that defines a module and a net type is read for its
    // definitions, whoever loads it; only what the layout sheet itself
    // calls is refused there.
    let project = Project::new(&[
        ("plant.star", PLANT),
        ("cabinet.star", CABINET),
        ("sub.star", "x = Component(\"X\", ports = {\"1\": None})\n"),
        (
            "lib.star",
            "Sub = Module(\"sub.star\")\nSupply = net(Net, netclass = \"dc24v\")\nNAME = \"CAB-1\"\n",
        ),
        (
            "cabinet.layout.star",
            "load(\"lib.star\", \"NAME\", \"Sub\")\nCabinet(name = NAME)\n\nSub(name = \"M1\")\n",
        ),
    ]);
    project.fails(
        "a module is made in the schematic, cabinet.star",
        "cabinet.layout.star:4",
    );
}

/// A library: a wire, a pipe, a two-conductor cable, a ferrule, and parts a
/// conductor lands on.
const TYPES: &str = r#"
load("@pf/components.star", "Attribute", "ComponentType", "ConductorType"); load("@pf/generics.star", "CONDUCTOR")
load("@pf/harness.star", "CableType", "Conductor")
load("@pf/specs.star", "Landing", "UNLIMITED")
load("@pf/terminations.star", "Ferrule", "TwinFerrule")
point = Landing(gauge = [(mm2(0.25), mm2(4))], insulation = UNLIMITED)
Block = ComponentType("t.Block", pins = {"p1": "1", "p2": "2", "p": ["1", "2"]},
    nets = [["1", "2"]], landing = {"p1": point, "p2": point})
Face = ComponentType("t.Face", pins = ["1"])
Plug = ComponentType("t.Plug", pins = ["face.1", "face.2"])
Wire = ConductorType("t.Wire", parent = CONDUCTOR, attributes = {"gauge": Attribute(mm2, default = mm2(0.75))})
Pipe = ConductorType("t.Pipe", domain = Line)
Pair = CableType("t.Pair", conductors = {"1": Conductor("WH", mm2(0.5)), "2": Conductor("BN", mm2(0.5))})
FERRULE_075 = Ferrule(size = mm2(0.75), length = mm(8))
TWIN_05 = TwinFerrule(size = mm2(0.5), length = mm(8))
"#;

/// A cabinet of three blocks: X1 and X2 on `supply`, X3 on `other`, and a
/// face that takes a net only; and a tank and a valve on one line.
const BLOCKS: &str = r#""""A cabinet."""
load("types.star", "Block", "Face")
supply = Net()
other = Net()
x1 = Block("X1", p = supply)
x2 = Block("X2", p = supply)
x3 = Block("X3", p = other)
f1 = Face("F1", pins = {"1": supply})
line = Line()
tank = Component("TK", ports = {"out": line})
valve = Component("V1", ports = {"in": line})
"#;

/// A plant of one cabinet of `BLOCKS`, whose layout sheet is `layout`.
fn blocks(layout: &str) -> Project {
    Project::new(&[
        ("plant.star", PLANT),
        ("types.star", TYPES),
        ("cabinet.star", BLOCKS),
        (
            "cabinet.layout.star",
            &format!("\"\"\"How CAB-1 is built.\"\"\"\nload(\"types.star\", \"FERRULE_075\", \"Pair\", \"Pipe\", \"TWIN_05\", \"Wire\")\n{layout}"),
        ),
    ])
}

fn connection<'a>(design: &'a Evaluation, name: &str) -> &'a pf_ir::Connection {
    let id = format!("plant/CAB-1/connection:{name}");
    (design.connections.iter())
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("no {id}"))
}

#[test]
fn a_conductor_in_a_layout_sheet_names_the_two_ports_it_joins() {
    let design = blocks("w1 = Wire(\"W1\", x1.p1, x2.p2, gauge = mm2(1.5))\n").design();
    let w1 = connection(&design, "W1");
    assert_eq!(
        (w1.a.port(), w1.b.port()),
        (Some("plant/CAB-1/X1:1"), Some("plant/CAB-1/X2:2"))
    );
    // It is a span of the net its schematic put both ports on, and joins
    // nothing.
    assert_eq!(w1.net, "plant/CAB-1/net:supply");
    assert_eq!(w1.attributes["gauge"]["value"], 1.5);
    let supply = (design.ports.iter()).filter(|p| p.net == "plant/CAB-1/net:supply");
    assert_eq!(supply.count(), 5);
}

#[test]
fn a_conductor_between_two_nets_stops_the_build_at_its_line() {
    blocks("\nWire(\"W1\", x1.p1, x3.p1)\n").fails(
        "W1 joins X1:1 on net supply and X3:1 on net other: a layout sheet connects nothing, and these are two nets",
        "cabinet.layout.star:4",
    );
}

#[test]
fn a_conductor_lands_only_where_a_port_takes_one() {
    blocks("Wire(\"W1\", x1.p1, f1[\"1\"])\n").fails(
        "F1: port 1 takes a net only: t.Face states nothing a conductor could land on there",
        "cabinet.layout.star:3",
    );
}

#[test]
fn an_end_given_no_port_is_free_and_one_of_several_ports_is_the_first_free() {
    let design = blocks(
        "Wire(\"W1\", x1.p)\nw3 = Wire(\"W3\", x2.p1)\nNotConnected(w3)\nWire(\"W2\", x1.p, x2.p)\n",
    )
    .design();
    let w1 = connection(&design, "W1");
    assert_eq!((w1.a.port(), w1.b.port()), (Some("plant/CAB-1/X1:1"), None));
    assert_eq!(w1.net, "plant/CAB-1/net:supply");
    // X1's point 1 has W1, so W2 takes point 2; X2's point 1 has W3.
    let w2 = connection(&design, "W2");
    assert_eq!(
        (w2.a.port(), w2.b.port()),
        (Some("plant/CAB-1/X1:2"), Some("plant/CAB-1/X2:2"))
    );
    let w3 = connection(&design, "W3");
    assert_eq!(w3.aspects["pf.not_connected"], serde_json::json!(["b"]));
}

#[test]
fn a_termination_on_a_port_finishes_the_end_there_or_what_is_derived_there() {
    let design = blocks("Wire(\"W1\", FERRULE_075(x1.p1), x2.p1)\nTWIN_05(x2.p2)\n").design();
    let w1 = connection(&design, "W1");
    let on = &w1.aspects["terminations"]["a"];
    assert_eq!(on["form"], "ferrule");
    assert_eq!(on["at"], "plant/CAB-1/X1:1");
    // Stated on its own, it says how whatever is derived there ends: a twin
    // ferrule takes two conductors.
    let cab = design.instance("plant/CAB-1").unwrap();
    let stated = &cab.aspects["terminations"][0];
    assert_eq!(
        (&stated["at"], &stated["conductors"]),
        (
            &serde_json::json!("plant/CAB-1/X2:2"),
            &serde_json::json!(2)
        )
    );
    // A termination is for the sizes its type states.
    blocks("\nWire(\"W1\", FERRULE_075(x1.p1), x2.p1, gauge = mm2(1.5))\n")
        .fails("is for 0.75 mm2; W1 is 1.5 mm2", "cabinet.layout.star:4");
    blocks("\nWire(\"W1\", FERRULE_075(supply), x2.p1)\n").fails(
        "is stated on a port in a layout sheet",
        "cabinet.layout.star:4",
    );
}

#[test]
fn a_twin_ferrule_is_the_end_of_each_conductor_it_takes() {
    let design = blocks(
        "t = TWIN_05(x1.p)\nWire(\"W1\", t, x2.p1, gauge = mm2(0.5))\nWire(\"W2\", t, x2.p2, gauge = mm2(0.5))\n",
    )
    .design();
    let (w1, w2) = (connection(&design, "W1"), connection(&design, "W2"));
    // Both ends in one ferrule, on one point of X1.
    assert_eq!(
        (w1.a.port(), w2.a.port()),
        (Some("plant/CAB-1/X1:1"), Some("plant/CAB-1/X1:1"))
    );
    let on = &w1.aspects["terminations"]["a"];
    assert_eq!(on["form"], "twin-ferrule");
    assert_eq!(
        on["with"],
        serde_json::json!(["plant/CAB-1/connection:W2#a"])
    );
    // One given a single conductor holds an end that lands nowhere.
    blocks("t = TWIN_05(x1.p)\n\nWire(\"W1\", t, x2.p1, gauge = mm2(0.5))\n").fails(
        "TWIN_05 at X1:1 takes the end of more than one conductor, and only W1 gives it one",
        "cabinet.layout.star:5",
    );
    // It is for the sizes its type states.
    blocks("t = TWIN_05(x1.p)\n\nWire(\"W1\", t, x2.p1)\n")
        .fails("is for 0.5 mm2; W1 is 0.75 mm2", "cabinet.layout.star:5");
}

#[test]
fn a_cable_in_a_layout_sheet_names_a_port_for_each_end_that_lands() {
    let design = blocks("Pair(\"W2\", a1 = x1.p1, b1 = x2.p1)\n").design();
    let core = connection(&design, "W2.1");
    assert_eq!(
        (core.a.port(), core.b.port(), core.cable.as_deref()),
        (
            Some("plant/CAB-1/X1:1"),
            Some("plant/CAB-1/X2:1"),
            Some("plant/CAB-1/W2")
        )
    );
    // Conductor 2 lands nowhere: a spare, no connection.
    assert!(!design.connections.iter().any(|c| c.id.ends_with("W2.2")));
}

#[test]
fn a_pipe_is_stated_between_ports_as_a_conductor_is() {
    let design = blocks("Pipe(\"L1\", tank.out, valve[\"in\"])\n").design();
    let l1 = connection(&design, "L1");
    assert_eq!(l1.by, "pipe");
    assert_eq!(
        (l1.a.port(), l1.b.port(), l1.net.as_str()),
        (
            Some("plant/CAB-1/TK:out"),
            Some("plant/CAB-1/V1:in"),
            "plant/CAB-1/net:line"
        )
    );
}

#[test]
fn a_layout_sheet_names_ports_and_gives_a_conductor_no_net() {
    blocks("\nWire(\"W1\", supply)\n").fails(
        "W1 is given a net: in a layout sheet a conductor names the two ports it joins",
        "cabinet.layout.star:4",
    );
}

/// Everything that says how a module is built is refused in its schematic,
/// at the line, with the layout sheet it goes in; the refusal comes before
/// anything else the line gets wrong, so it never steers back to the old way.
#[test]
fn a_schematic_states_nothing_of_how_it_is_built() {
    for (statement, expected) in [
        (
            "Wire(\"W1\", x1.p1, colour = 1)",
            "W1 is a conductor: it is stated in the layout sheet, cabinet.layout.star, between the ports it joins",
        ),
        ("Pipe(\"L1\")", "L1 is a pipe: it is stated in the layout sheet, cabinet.layout.star"),
        ("Pair(\"W2\")", "W2 is a cable: it is stated in the layout sheet, cabinet.layout.star"),
        (
            "FERRULE_075(supply, other)",
            "FERRULE_075 is how an end is finished: it is stated in the layout sheet, cabinet.layout.star",
        ),
        ("Panel(1)", "Panel(...) says how the cabinet is built: it is stated in the layout sheet, cabinet.layout.star"),
        ("Enclosure(1)", "Enclosure(...) says how the cabinet is built"),
        ("Cabinet(name = 1, wiring = 2)", "Cabinet(...) says how the module is built"),
        ("Harness()", "Harness(...) says how the module is built"),
        ("Rack(name = 1)", "Rack(...) says how the module is built"),
        ("Elevation(1)", "Elevation(...) says how the rack is built"),
        ("Section(1, 2, 3)", "Section(...) says how the harness is built"),
        ("Labels()", "Labels(...) says how the harness is built"),
        ("aspect(\"wiring\", {})", "aspect \"wiring\" says how the module is built"),
    ] {
        let project = Project::new(&[
            ("plant.star", PLANT),
            ("types.star", TYPES),
            (
                "cabinet.star",
                &format!(
                    "{BLOCKS}load(\"types.star\", \"Wire\", \"Pipe\", \"Pair\", \"FERRULE_075\"); \
                     load(\"@pf/layout.star\", \"Panel\", \"Enclosure\"); \
                     load(\"@pf/harness.star\", \"Section\", \"Labels\"); \
                     load(\"@pf/rack.star\", \"Elevation\")\n{statement}\n"
                ),
            ),
        ]);
        project.fails(expected, "cabinet.star:13");
    }
    // In the layout sheet, the kind's crate reads what it is given.
    let error = blocks("aspect(\"assembly\", {\"kind\": \"gantry\"})\n")
        .build("plant.star")
        .unwrap_err();
    assert!(
        error
            .diagnostic
            .message
            .contains("unknown variant `gantry`"),
        "{error}"
    );
}

/// A cabinet whose field arrives on two blocks, X1 first, and whose
/// supply stays inside; the plant has a block of its own on the field.
fn exposing(layout: &str) -> Project {
    Project::new(&[
        (
            "plant.star",
            r#""""A plant."""
load("types.star", "Block")
Cab = Module("cabinet.star")
field = Net()
Block("X9", p1 = field)
Cab(name = "CAB-1", field = field)
"#,
        ),
        ("types.star", TYPES),
        (
            "cabinet.star",
            r#""""A cabinet."""
load("types.star", "Block")
field = io(Net)
supply = Net()
x1 = Block("X1", p1 = field, p2 = supply)
x2 = Block("X2", p1 = field)
x3 = Block("X3", p = supply)
x4 = Block("X4", p1 = supply)
"#,
        ),
        (
            "cabinet.layout.star",
            &format!("\"\"\"How CAB-1 is built.\"\"\"\nload(\"types.star\", \"Wire\")\n{layout}"),
        ),
    ])
}

#[test]
fn a_conductor_from_outside_lands_on_the_port_its_assembly_exposes() {
    // Its schematic passes the field into X1 first; what is exposed is X2,
    // where a conductor the policy derives from outside lands.
    let design = exposing("bind(field, x2)\n").design();
    let cab = design.instance("plant/CAB-1").unwrap();
    assert_eq!(
        cab.aspects["pf.entries"],
        serde_json::json!({"field": "plant/CAB-1/X2:1"})
    );
    // A port exposes itself.
    let design = exposing("bind(field, x1.p1)\n").design();
    let cab = design.instance("plant/CAB-1").unwrap();
    assert_eq!(
        cab.aspects["pf.entries"],
        serde_json::json!({"field": "plant/CAB-1/X1:1"})
    );
}

#[test]
fn binding_checks_the_net_at_the_call_and_completeness_at_the_io() {
    exposing("Cabinet()\n").fails("has no binding", "cabinet.star:3");
    exposing("bind(field, x3.p1)\n").fails("cannot bind io field", "cabinet.layout.star:3");
    exposing("bind(field, x1.p2)\n").fails("cannot bind io field", "cabinet.layout.star:3");
    exposing("bind(supply, x1.p2)\n").fails("requires an io", "cabinet.layout.star:3");
    exposing("bind(field, x1.p1)\nbind(field, x2.p1)")
        .fails("already bound", "cabinet.layout.star:4");
    exposing("bind(field, [x1, x2])").fails("multiple ports", "cabinet.layout.star:3");
    exposing("expose(x1)").fails("Variable `expose` not found", "cabinet.layout.star:3");
}

#[test]
fn a_strip_returns_its_parts_and_only_the_chosen_field_is_public() {
    let design = exposing("bind(field, Strip(x2, x3))\n").design();
    let cab = design.instance("plant/CAB-1").unwrap();
    assert_eq!(
        cab.aspects["pf.entries"],
        serde_json::json!({"field": "plant/CAB-1/X2:1"})
    );
    assert_eq!(
        cab.aspects["assembly"]["parts"],
        serde_json::json!(["plant/CAB-1/X2", "plant/CAB-1/X3"])
    );
}

#[test]
fn two_fields_of_one_net_keep_their_separate_physical_entries() {
    let project = exposing("Strip(x1, x2)\nbind(a[0], x1.p1)\nbind(a[1], x2.p1)\n");
    let plant = "\"\"\"A plant.\"\"\"\nload(\"types.star\", \"Block\")\nfield = Net()\n\
        Block(\"X9\", p1 = field)\nModule(\"cabinet.star\")(name = \"CAB-1\", a = [field, field])\n";
    let cabinet =
        "\"\"\"A cabinet.\"\"\"\nload(\"types.star\", \"Block\")\na = io(array(Net, 2))\n\
        x1 = Block(\"X1\", p1 = a[0])\nx2 = Block(\"X2\", p1 = a[1])\n";
    fs::write(project.0.join("plant.star"), plant).unwrap();
    fs::write(project.0.join("cabinet.star"), cabinet).unwrap();
    let counted = project.design();
    let cab = counted.instance("plant/CAB-1").unwrap();
    assert_eq!(cab.io["a[0]"], cab.io["a[1]"]);
    assert_eq!(
        cab.aspects["pf.entries"],
        serde_json::json!({"a[0]": "plant/CAB-1/X1:1", "a[1]": "plant/CAB-1/X2:1"})
    );
    let written = exposing("Strip(x1, x2)\nbind(field, x1.p1)\n").design();
    let ports = |design: &pf_ir::Design| -> Vec<(String, String)> {
        (design.ports.iter())
            .filter(|p| p.net == "plant/net:field")
            .map(|p| (p.id.clone(), p.net.clone()))
            .collect()
    };
    assert_eq!(ports(&counted), ports(&written));
}

#[test]
fn a_conductor_with_a_free_end_on_an_io_net_is_exposed_by_that_end() {
    // A plant that passes the field as a net, and lands nothing on it.
    let lead = |layout: &str| {
        let project = exposing(layout);
        let plant = "\"\"\"A plant.\"\"\"\nfield = Net()\nModule(\"cabinet.star\")(name = \"CAB-1\", field = field)\n";
        fs::write(project.0.join("plant.star"), plant).unwrap();
        project
    };
    lead("w5 = Wire(\"W5\", x1.p1)\nbind(field, w5)\n").design();
    lead("w5 = Wire(\"W5\", x1.p1, x2.p1)\nbind(field, w5)\n")
        .fails("W5 has no single free end", "cabinet.layout.star:4");
}

#[test]
fn an_error_in_a_layout_sheet_reads_as_one_in_a_schematic() {
    // Built by its absolute path, a module's layout sheet is named as the
    // project names it, and a refusal std raises is said at the sheet line
    // alone.
    let error = exposing("\nWire(\"W1\", x1.p1, bad = 1)\n")
        .build("plant.star")
        .unwrap_err();
    assert!(
        error.diagnostic.at.starts_with("cabinet.layout.star:4:"),
        "{error}"
    );
    assert!(!error.diagnostic.message.contains("raised at"), "{error}");
    // So is the schematic's.
    let project = exposing("\n");
    fs::write(
        project.0.join("cabinet.star"),
        "load(\"types.star\", \"Wire\")\nfield = io(Net)\nWire(\"W1\")\n",
    )
    .unwrap();
    let error = project.build("plant.star").unwrap_err();
    assert!(
        error.diagnostic.at.starts_with("cabinet.star:3:"),
        "{error}"
    );
    assert!(!error.diagnostic.message.contains("raised at"), "{error}");
    // One a project's own file raises keeps where, by that file's name.
    let project = exposing("load(\"lib.star\", \"broken\")\nbroken()\n");
    fs::write(
        project.0.join("lib.star"),
        "def broken():\n    fail(\"broken here\")\n",
    )
    .unwrap();
    let error = project.build("plant.star").unwrap_err();
    assert!(
        error.diagnostic.at.starts_with("cabinet.layout.star:4:"),
        "{error}"
    );
    assert!(
        error
            .diagnostic
            .message
            .ends_with("(raised at lib.star:2:5-24)"),
        "{error}"
    );
}

#[test]
fn bind_is_stated_in_a_layout_sheet() {
    let project = Project::new(&[
        ("plant.star", PLANT),
        ("cabinet.star", &format!("{CABINET}bind(x1, x1)\n")),
    ]);
    project.fails(
        "bind is stated in a layout sheet, cabinet.layout.star",
        "cabinet.star:6",
    );
}

/// A plant with a block on the field, a cabinet that exposes X1, and a
/// plain module M1 inside the cabinet; `plant` and `cabinet` are the two
/// layout sheets' statements.
fn nested(plant: &str, cabinet: &str) -> Project {
    Project::new(&[
        (
            "plant.star",
            r#""""A plant."""
load("types.star", "Block")
Cab = Module("cabinet.star")
field = Net()
x9 = Block("X9", p = field)
cab = Cab(name = "CAB-1", field = field)
"#,
        ),
        ("plant.layout.star", &format!("load(\"types.star\", \"Wire\")\n\n{plant}")),
        ("types.star", TYPES),
        (
            "cabinet.star",
            r#""""A cabinet."""
load("types.star", "Block")
Sub = Module("sub.star")
field = io(Net)
supply = Net()
x1 = Block("X1", p1 = field, p2 = supply)
x2 = Block("X2", p = supply)
m1 = Sub(name = "M1", rail = supply)
"#,
        ),
        (
            "cabinet.layout.star",
            &format!("load(\"@pf/layout.star\", \"Panel\", \"Rail\", \"Row\")\nload(\"types.star\", \"Wire\")\nbind(field, x1.p1)\n{cabinet}"),
        ),
        (
            "sub.star",
            "\"\"\"A plain module.\"\"\"\nload(\"types.star\", \"Block\")\nrail = io(Net)\ninner = Net()\nq1 = Block(\"Q1\", p = rail)\nk1 = Block(\"K1\", p = inner)\nk2 = Block(\"K2\", p = inner)\n",
        ),
    ])
}

#[test]
fn a_plain_module_is_transparent_to_the_layout_sheet_above_it() {
    let design = nested(
        "",
        "Panel(Rail(Row(x1, x2, m1.q1)))\nWire(\"W1\", x2.p1, m1.q1.p1)\n",
    )
    .design();
    let cab = design.instance("plant/CAB-1").unwrap();
    assert_eq!(
        cab.aspects["requirements"][0]["at"],
        serde_json::json!(["plant/CAB-1/X1", "plant/CAB-1/X2", "plant/CAB-1/M1/Q1"])
    );
    let w1 = connection(&design, "W1");
    assert_eq!(
        (w1.a.port(), w1.b.port()),
        (Some("plant/CAB-1/X2:1"), Some("plant/CAB-1/M1/Q1:1"))
    );
}

#[test]
fn a_layout_sheet_states_a_wire_between_two_parts_of_a_plain_module_below_it() {
    // The net is M1's own, so the wire is built in M1, as one the policy
    // derives there is; the cabinet's sheet states it and names it.
    let design = nested("", "Wire(\"W7\", m1.k1.p1, m1.k2.p1)\n").design();
    let w7 = (design.connections.iter())
        .find(|c| c.id == "plant/CAB-1/M1/connection:W7")
        .unwrap();
    assert_eq!(w7.net, "plant/CAB-1/M1/net:inner");
    assert_eq!(
        (w7.a.port(), w7.b.port()),
        (Some("plant/CAB-1/M1/K1:1"), Some("plant/CAB-1/M1/K2:1"))
    );
    // One sheet names a wire once, whichever module builds it.
    nested(
        "",
        "Wire(\"W7\", x2.p1, m1.q1.p1)\nWire(\"W7\", m1.k1.p1, m1.k2.p1)\n",
    )
    .fails(
        "plant/CAB-1 already has a connection named W7",
        "cabinet.layout.star:5",
    );
}

#[test]
fn an_assembly_is_one_component_to_the_layout_sheet_above_it() {
    // The plant reaches what CAB-1 exposes, and lands its own wire there.
    let design = nested("Wire(\"W1\", x9.p2, cab.field)\n", "").design();
    let w1 = (design.connections.iter())
        .find(|c| c.id == "plant/connection:W1")
        .unwrap();
    assert_eq!(
        (w1.a.port(), w1.b.port()),
        (Some("plant/X9:2"), Some("plant/CAB-1/X1:1"))
    );
    for private in ["x2.p1", "m1.q1.p1", "x1.p2", "x1.p1"] {
        nested(&format!("Wire(\"W1\", x9.p2, cab.{private})\n"), "")
            .fails("Use its bound io (field)", "plant.layout.star:3");
    }
}

#[test]
fn an_assembly_is_placed_whole() {
    // The plant may land on X1, and places CAB-1, never X1 itself.
    let placed =
        "load(\"@pf/layout.star\", \"Panel\", \"Rail\", \"Row\")\nPanel(Rail(Row(x9, cab)))\n";
    nested(placed, "").design();
    nested(
        "load(\"@pf/layout.star\", \"Panel\", \"Rail\", \"Row\")\nPanel(Rail(\n    Row(x9, cab.x1)))\n",
        "",
    )
    .fails(
        "x1 of CAB-1 is private",
        "plant.layout.star:5",
    );
}

#[test]
fn a_schematic_reads_nothing_off_a_child() {
    let project = nested("", "");
    let plant = fs::read_to_string(project.0.join("plant.star")).unwrap();
    fs::write(project.0.join("plant.star"), format!("{plant}cab.x1\n")).unwrap();
    project.fails("has no attribute `x1`", "plant.star:7");
}

/// A harness whose lead W1 leaves on `far`, and a junction box beside it
/// whose X1 is on the same net; `plant`, `harness` and `junction` are the
/// three layout sheets' statements.
fn siblings(plant: &str, harness: &str, junction: &str) -> Project {
    Project::new(&[
        (
            "plant.star",
            r#""""A plant."""
H = Module("harness.star")
J = Module("junction.star")
field = Net()
aux = Net()
h = H(name = "W-1", far = field)
j = J(name = "JB-1", field = field, aux = aux)
"#,
        ),
        ("plant.layout.star", &format!("\n{plant}")),
        ("types.star", TYPES),
        (
            "harness.star",
            r#""""A harness."""
load("types.star", "Block")
far = io(Net)
x1 = Block("X1", p1 = far)
"#,
        ),
        (
            "harness.layout.star",
            &format!("load(\"types.star\", \"FERRULE_075\", \"Pair\", \"Wire\")\nw1 = Wire(\"W1\", x1.p1)\n{harness}"),
        ),
        (
            "junction.star",
            r#""""A junction box."""
load("types.star", "Block")
field = io(Net)
aux = io(Net)
x1 = Block("X1", p1 = field)
x2 = Block("X2", p1 = aux)
"#,
        ),
        ("junction.layout.star", &format!("bind(field, x1.p1)\nbind(aux, x2.p1)\n{junction}")),
    ])
}

#[test]
fn a_lead_an_assembly_exposes_is_landed_by_the_sheet_above() {
    let design = siblings(
        "land(h.far, j.field)\n",
        "FERRULE_075(w1)\nbind(far, w1)\n",
        "",
    )
    .design();
    // The lead leaves the harness at its io field, crimped where it is
    // built, and lands where the plant says.
    let w1 = (design.connections.iter())
        .find(|c| c.id == "plant/W-1/connection:W1")
        .unwrap();
    assert_eq!(w1.b, pf_ir::End::Io("far".into()));
    assert_eq!(w1.aspects["terminations"]["b"]["form"], "ferrule");
    let plant = design.instance("plant").unwrap();
    assert_eq!(
        plant.aspects["pf.lands"],
        serde_json::json!({"plant/W-1/connection:W1#b": "plant/JB-1/X1:1"})
    );
    let found = pf_aspects::conductors(&design).unwrap();
    let lead = found.iter().find(|c| c.id == w1.id).unwrap();
    assert_eq!(lead.b.lands, ["plant/JB-1/X1:1"]);
    // A cable exposed is exposed by its leads, each landed by its end.
    let design = siblings(
        "land(h.far, j.field)\n",
        "w2 = Pair(\"W2\", a1 = x1.p1)\nbind(far, w2)\n",
        "",
    )
    .design();
    let plant = design.instance("plant").unwrap();
    assert_eq!(
        plant.aspects["pf.lands"],
        serde_json::json!({"plant/W-1/connection:W2.1#b": "plant/JB-1/X1:1"})
    );
}

#[test]
fn a_lead_lands_on_its_own_net_once_and_only_where_it_is_exposed() {
    let exposed = "FERRULE_075(w1)\nbind(far, w1)\n";
    siblings("land(h.far, j.aux)\n", exposed, "").fails(
        "W1 end b leaves plant/W-1 on net field, and JB-1/X2:1 is on net aux: a layout sheet connects nothing",
        "plant.layout.star:2",
    );
    siblings("land(h.far, j.field)\nland(h.far, j.field)\n", exposed, "")
        .fails("W1 end b already lands on JB-1/X1:1", "plant.layout.star:3");
    // A lead its harness does not expose is not reached.
    siblings("land(h.w1, j.field)\n", "bind(far, x1.p1)\n", "")
        .fails("w1 of W-1 is private", "plant.layout.star:2");
    // A free end is finished once, where it is built.
    siblings("", "FERRULE_075(w1)\nFERRULE_075(w1)\nbind(far, w1)\n", "")
        .fails("already has a termination", "harness.layout.star:4");
    let error = siblings("", exposed, "").build("plant.star");
    assert!(
        error.is_ok(),
        "a lead nobody lands lands where its net is reached"
    );
}

#[test]
fn an_assembly_exposes_a_module_inside_it_by_what_it_reaches_on_its_io() {
    let project = |plant: &str, cabinet: &str| {
        Project::new(&[
            (
                "plant.star",
                r#""""A plant."""
load("types.star", "Block")
field = Net()
x9 = Block("X9", p = field)
cab = Module("cabinet.star")(name = "CAB-1", field = field)
"#,
            ),
            ("plant.layout.star", &format!("load(\"types.star\", \"Wire\")\nload(\"@pf/layout.star\", \"Panel\", \"Rail\", \"Row\")\n{plant}")),
            ("types.star", TYPES),
            (
                "cabinet.star",
                "\"\"\"A cabinet.\"\"\"\nfield = io(Net)\nm1 = Module(\"sub.star\")(name = \"M1\", rail = field)\n\
                 m2 = Module(\"sub.star\")(name = \"M2\", rail = Net(\"own\"))\n",
            ),
            ("cabinet.layout.star", cabinet),
            (
                "sub.star",
                "\"\"\"A plain module.\"\"\"\nload(\"types.star\", \"Block\")\nrail = io(Net)\nq1 = Block(\"Q1\", p1 = rail)\nbank = {\"first\": q1}\ninner = Net()\nq2 = Block(\"Q2\", p2 = inner)\n",
            ),
        ])
    };
    for layout in [
        "bind(field, m1.q1.p1)",
        "bind(field, m1.bank[\"first\"].p1)",
    ] {
        let design = project("Wire(\"W1\", x9.p2, cab.field)\n", layout).design();
        let w1 = design
            .connections
            .iter()
            .find(|c| c.id == "plant/connection:W1")
            .unwrap();
        assert_eq!(w1.b.port(), Some("plant/CAB-1/M1/Q1:1"));
        project("Wire(\"W1\", x9.p2, cab.m1.q1.p1)", layout)
            .fails("m1 of CAB-1 is private", "plant.layout.star:3");
        project("Panel(Rail(Row(cab.m1)))", layout)
            .fails("m1 of CAB-1 is private", "plant.layout.star:3");
    }
    project("", "bind(field, m2.q1.p1)").fails("cannot bind io field", "cabinet.layout.star:1");
}

#[test]
fn a_group_of_ports_exposes_those_on_an_io_net() {
    let project = |cabinet: &str| {
        Project::new(&[
            (
                "plant.star",
                "\"\"\"A plant.\"\"\"\nfield = Net()\ncab = Module(\"cabinet.star\")(name = \"CAB-1\", field = field)\n",
            ),
            ("plant.layout.star", "\n"),
            ("types.star", TYPES),
            (
                "cabinet.star",
                "\"\"\"A cabinet.\"\"\"\nload(\"types.star\", \"Plug\")\nfield = io(Net)\nx10 = Plug(\"X10\", pins = {\"face.1\": field})\nx11 = Plug(\"X11\")\n",
            ),
            ("cabinet.layout.star", cabinet),
        ])
    };
    // A wall connector with one cavity used: its face is exposed by it.
    let design = project("bind(field, x10.face)\nCabinet()\n").design();
    let cab = design.instance("plant/CAB-1").unwrap();
    assert_eq!(
        cab.aspects["pf.entries"],
        serde_json::json!({"field": "plant/CAB-1/X10:face.1"})
    );
    project("bind(field, x11.face)\nCabinet()\n")
        .fails("cannot bind io field", "cabinet.layout.star:1");
}

fn distribution(layout: &str) -> Project {
    Project::new(&[
        (
            "plant.star",
            "F = Module(\"function.star\")\na = F(\"A\")\nb = F(\"B\")\n",
        ),
        ("function.star", CABINET),
        ("plant.layout.star", layout),
    ])
}

#[test]
fn a_part_has_one_location_and_one_designation_there() {
    distribution("Location(\"C\", Cabinet, a.x1)\nPlace(a.x1)")
        .fails("already placed in plant/C", "plant.layout.star:2");
    distribution("Location(\"C\", Cabinet, a.x1, b.x1)")
        .fails("plant/C/X1 would name two parts", "plant.layout.star:1");
    distribution("Location(\"C\", Cabinet, a, a.x1)").fails("placed whole", "plant.layout.star:1");
    distribution("Location(\"C\", lambda: Net())").fails("schematic", "plant.layout.star:1");
    distribution("Location(\"C\", lambda: None)")
        .fails("needs an assembly kind", "plant.layout.star:1");
    distribution("Location(\"C\", lambda: bind(a.x1, a.x1))")
        .fails("has no io to bind", "plant.layout.star:1");
}

#[test]
fn a_layout_can_distribute_a_function_without_closing_a_product() {
    let project = Project::new(&[
        ("plant.star", "F = Module(\"function.star\")\nf = F(\"F\")"),
        ("function.star", CABINET),
        ("function.layout.star", "Location(\"JB\", Cabinet, x1)"),
        (
            "plant.layout.star",
            "Location(\"FIELD\", Skid, f.x2)\nSystem()",
        ),
    ]);
    let design = project.design();
    for path in ["plant/F/JB/X1", "plant/FIELD/X2"] {
        assert_eq!(
            design.instance(path).unwrap().aspects["pf.sheet"],
            "plant/F"
        );
    }
}

#[test]
fn moving_a_whole_product_preserves_its_nested_layout_and_public_interface() {
    let project = |layout: &str| {
        Project::new(&[
        ("plant.star","Box = Module(\"box.star\")\nx = Net()\nb = Box(\"B\", input = x)"),
        ("box.star","input = io(Net)\nj = Component(\"J1\", ports = {\"1\": input})\nr = Component(\"R1\", ports = {\"1\": input})"),
        ("box.layout.star","bind(input, j)\nLocation(\"INNER\", Cabinet, r)\nCabinet()"),
        ("plant.layout.star",layout),
    ])
    };
    project("Location(\"BAY\", Skid, b.r)").fails("is private", "plant.layout.star:1");
    project("Location(\"BAY\", Skid, b.j)").fails("is private", "plant.layout.star:1");
    let design = project("Location(\"BAY\", Skid, b)\nSystem()").design();
    assert_eq!(
        design.instance("plant/BAY/B/INNER/R1").unwrap().aspects["pf.sheet"],
        "plant/BAY/B"
    );
    assert_eq!(
        design.instance("plant/BAY/B").unwrap().io["input"],
        "plant/net:x"
    );
    assert!(design.instance("plant/BAY/B/J1").is_some());
}

#[test]
fn an_exposed_interface_keeps_an_untyped_product_closed_when_its_parts_move() {
    let design = Project::new(&[
        (
            "plant.star",
            r#"Box = Module("box.star")
b = Box("B", input = Net("x"))"#,
        ),
        (
            "box.star",
            r#"input = io(Net)
j = Component("J1", ports = {"1": input})
r = Component("R1", ports = {"1": input})"#,
        ),
        (
            "box.layout.star",
            r#"bind(input, j)
Location("INNER", Cabinet, r)"#,
        ),
        (
            "plant.layout.star",
            r#"Location("BAY", Skid, b)
System()"#,
        ),
    ])
    .design();
    let product = design.instance("plant/BAY/B").unwrap();
    assert!(!product.aspects.contains_key("pf.function"));
    assert_eq!(
        product.aspects[pf_aspects::ENTRIES]["input"],
        "plant/BAY/B/J1:1"
    );
}

#[test]
fn a_shared_view_can_only_follow_existing_interface_nets() {
    let project = |bind: &str, layout: &str| {
        Project::new(&[
        ("plant.star",&format!("F = Module(\"function.star\")\nx = Net()\ny = Net()\nk = Component(\"K\", ports = {{\"1\":x}})\nf = F(\"F\", input = y)\n{bind}")),
        ("function.star","input = io(Net)"),
        ("function.layout.star",layout),
    ])
    };
    project("Show(f,k,x)", "").fails("not an io", "plant.star:6");
    project("Show(f,k,y)", "").fails("does not reach", "plant.star:6");
    project("Show(f,k,y)", "Cabinet()").fails("product with its own interface", "plant.star:6");
    project("aspect(\"pf.show\", {})", "").fails("recorded by the evaluator", "plant.star:6");
}

#[test]
fn a_sheet_cannot_invent_a_product_boundary_or_reassign_its_entry_ports() {
    for aspect in ["pf.product", "pf.entries", "pf.lands", "pf.io"] {
        Project::new(&[("plant.star", &format!("aspect('{aspect}', {{}})"))])
            .fails("recorded by the evaluator", "plant.star:1");
    }
}

#[test]
fn placement_rewrites_handles_only_including_inside_custom_aspects() {
    let design = Project::new(&[
        (
            "plant.star",
            r#"x = Component("X", ports = {"1":None})
aspect("example.view", {"caption": "plant/X", "ref": [x, x["1"]]})
"#,
        ),
        ("plant.layout.star", "Location(\"C\", Cabinet, x)"),
    ])
    .design();
    assert_eq!(
        design.instance("plant").unwrap().aspects["example.view"],
        serde_json::json!({"caption":"plant/X","ref":["plant/C/X","plant/C/X:1"]})
    );
}

#[test]
fn a_symbol_unit_maps_every_anchor_to_one_declared_physical_pin() {
    let project = |units: &str| {
        Project::new(&[(
            "plant.star",
            &format!(
                r#"load("@pf/components.star", "ComponentType")
load("@pf/symbols.star", "Coil")
Relay = ComponentType("test.Relay", pins = ["1", "2"], units = {units})
Relay("K1")"#
            ),
        )])
    };
    project(r#"{"coil": Coil(A1 = "1", A2 = "3")}"#)
        .fails("not one of this component's ports", "plant.star:3");
    project(r#"{"coil": Coil(A1 = "1", A2 = "1")}"#)
        .fails("distinct, declared pins", "plant.star:3");
    project(r#"{"coil": Coil(A1 = "1", A2 = "2"), "other": Coil(A1 = "2", A2 = "1")}"#)
        .fails("select the same pins", "plant.star:3");
}

#[test]
fn a_cable_between_parts_in_one_nested_location_stays_with_them() {
    let project = |ends: &str| {
        Project::new(&[
            ("types.star", TYPES),
            ("plant.star", "F = Module(\"function.star\")\nf = F(\"F\")"),
            (
                "function.star",
                &format!(
                    r#"load("types.star", "Block", "Pair")
x = Net()
y = Net()
a = Block("A", p1 = x, p2 = y)
b = Block("B", p1 = x, p2 = y)
lead = Pair("W", {ends})"#
                ),
            ),
            (
                "plant.layout.star",
                r#"def bay():
    Location("CAB", Cabinet, f.a, f.b)
    Skid()
Location("BAY", bay)
System()"#,
            ),
        ])
    };
    project("a1 = a.p1").fails("both ports", "function.star:6");
    let design = project("a1 = a.p1, b1 = b.p1, a2 = a.p2, b2 = b.p2").design();
    assert_eq!(
        design.instance("plant/BAY/CAB").unwrap().aspects["pf.location"],
        "BAY.CAB"
    );
    assert_eq!(
        design.instance("plant/BAY/CAB/W").unwrap().aspects["pf.sheet"],
        "plant/F"
    );
    assert_eq!(design.connections.len(), 2);
    for c in &design.connections {
        assert_eq!(c.owner, "plant/BAY/CAB");
        assert_eq!(c.cable.as_deref(), Some("plant/BAY/CAB/W"));
    }
}

#[test]
fn a_bound_interface_matches_by_net_and_lands_by_field_even_when_the_cores_are_reversed() {
    let project = |layout: &str, pins: &str| {
        Project::new(&[
            (
                "types.star",
                &format!("{TYPES}\nPower = interface(p = Net, n = Net)\n"),
            ),
            (
                "plant.star",
                r#"load("types.star", "Power")
power = Power("supply")
cab = Module("cab.star")("CAB", supply = power)
load_box = Module("box.star")("BOX", feed = power)
"#,
            ),
            ("plant.layout.star", layout),
            (
                "cab.star",
                r#"load("types.star", "Block", "Power")
supply = io(Power)
x = Block("X1", p1 = supply.n, p2 = supply.p)
"#,
            ),
            (
                "cab.layout.star",
                r#"load("types.star", "Pair")
lead = Pair("W", a1 = x.p1, a2 = x.p2)
bind(supply, lead)
Cabinet()"#,
            ),
            (
                "box.star",
                r#"load("types.star", "Block", "Power")
feed = io(Power)
renamed = Block("X2", p1 = feed.p, p2 = feed.n)
"#,
            ),
            ("box.layout.star", pins),
        ])
    };
    let pins = "bind(feed, p = renamed.p1, n = renamed.p2)";
    let group = "land(cab.supply, load_box.feed)";
    let design = project(group, pins).design();
    let expected = serde_json::json!({"plant/CAB/connection:W.1#b":"plant/BOX/X2:2","plant/CAB/connection:W.2#b":"plant/BOX/X2:1"});
    assert_eq!(
        design.instance("plant").unwrap().aspects["pf.lands"],
        expected
    );
    let per_core = project(
        "land(cab.supply.p, load_box.feed.p)\nland(cab.supply.n, load_box.feed.n)",
        "bind(feed, renamed)",
    )
    .design();
    assert_eq!(
        per_core.instance("plant").unwrap().aspects["pf.lands"],
        expected
    );
    project(group, "bind(feed, p = renamed.p2, n = renamed.p1)")
        .fails("cannot bind io feed.p", "box.layout.star:1");
    project(group, "bind(feed, p = renamed.p1)").fails("io feed.n reaches", "box.star:2");
    project("land(cab.supply.p, load_box.feed.n)", pins)
        .fails("a layout sheet connects nothing", "plant.layout.star:1");
    project("attempt = load_box.renamed", pins)
        .fails("Use its bound io (feed)", "plant.layout.star:1");
    project("land(cab.lead.b1, load_box.feed.p)", pins)
        .fails("Use its bound io (supply)", "plant.layout.star:1");
}

#[test]
fn a_schematic_cable_can_use_a_forwarded_pin_or_land_later_on_the_same_net() {
    let project = |pin: &str, ends: &str, layout: &str| {
        Project::new(&[
            ("types.star", TYPES),
            (
                "plant.star",
                &format!(
                    r#"load("types.star", "Block")
n = Net()
j = Block("J", p1 = n, p2 = n)
f = Module("f.star")("F", input = {pin})
"#
                ),
            ),
            (
                "f.star",
                &format!(
                    r#"load("types.star", "Pair", "Block")
input = io(Net)
x = Block("X", p1 = input, p2 = Net("other"))
w = Pair("W1", a1 = x.p1, {ends})
"#
                ),
            ),
            ("f.layout.star", layout),
        ])
    };
    let design = project("j.p2", "b1 = input", "").design();
    assert_eq!(design.connections[0].b.port(), Some("plant/J:2"));
    assert_eq!(design.connections[0].owner, "plant");
    project("n", "b1 = input", "").fails("given a net", "f.star:4");
    project("j.p1", "", "land(w.b1, x.p2)").fails("different nets", "f.layout.star:1");
    project("j.p1", "", "NotConnected(w.b1)").design();
    project("j.p1", "b1 = input", "bind(input, x.p1)\nCabinet()")
        .fails("reaches outside product", "plant/F/connection:W1.1");
}
