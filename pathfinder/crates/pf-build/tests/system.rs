//! What `pf-system` derives for a system's top level, read through a build.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use pf_build::Built;
use pf_system::{Run, RunKind, System};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples")
        .join(name)
}

fn build(root: &Path) -> Built {
    pf_build::load(root, Default::default(), &[]).unwrap_or_else(|e| panic!("{e}"))
}

fn system(built: &Built) -> &System {
    assert_eq!(built.derived.systems.len(), 1);
    &built.derived.systems[0]
}

/// The system at `path`, in a design with several.
fn system_at<'a>(built: &'a Built, path: &str) -> &'a System {
    (built.derived.systems.iter())
        .find(|s| s.assembly == path)
        .unwrap_or_else(|| panic!("no system {path}"))
}

fn run<'a>(system: &'a System, id: &str) -> &'a Run {
    (system.runs.iter())
        .find(|r| r.id == id)
        .unwrap_or_else(|| panic!("no run {id}"))
}

/// Where a run lands, as `on`, `on connector` or `on port`.
fn lands(run: &Run) -> BTreeSet<String> {
    (run.lands.iter())
        .map(|l| match (&l.connector, &l.port) {
            (Some(c), _) => format!("{} {c}", l.on),
            (_, Some(p)) => format!("{} {p}", l.on),
            _ => l.on.clone(),
        })
        .collect()
}

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A project of sheets written to a directory of its own; `plant.star` is
/// its root.
pub fn project(files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "pf-system-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    for (path, source) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    root.join("plant.star")
}

#[test]
fn the_pilot_derives_each_systems_bodies_parts_and_where_every_run_lands() {
    let built = build(&example("methalox/plant.star"));
    // Three systems: the whole, and the vehicle and the station within it.
    let systems: Vec<&str> = (built.derived.systems.iter())
        .map(|s| s.assembly.as_str())
        .collect();
    assert_eq!(systems, ["plant", "plant/STATION", "plant/VEHICLE"]);

    // The top level: the station and the vehicle are bodies, reached by the
    // umbilical at a connector of each, and the two hoses run between them.
    let top = system_at(&built, "plant");
    let bodies: Vec<(&str, Vec<&str>)> = (top.bodies.iter())
        .map(|b| {
            (
                b.path.as_str(),
                b.connectors.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        bodies,
        [
            ("plant/STATION", vec!["plant/STATION/CAB-1/X11"]),
            ("plant/VEHICLE", vec!["plant/VEHICLE/W-VEH-1/J-UMB"]),
        ]
    );
    let umbilical = run(top, "plant/W-UMB-1");
    assert_eq!(umbilical.kind, RunKind::Harness);
    assert_eq!(
        lands(umbilical),
        set(&[
            "plant/STATION plant/STATION/CAB-1/X11",
            "plant/VEHICLE plant/VEHICLE/W-VEH-1/J-UMB"
        ])
    );
    assert_eq!(
        lands(run(top, "plant/connection:H-1")),
        set(&[
            "plant/STATION plant/STATION/SKID-1/T-301:2",
            "plant/VEHICLE plant/VEHICLE/QD-101:umbilical"
        ])
    );

    // The vehicle: its boxes are bodies, its process parts parts.
    let vehicle = system_at(&built, "plant/VEHICLE");
    let bodies: Vec<(&str, Vec<&str>)> = (vehicle.bodies.iter())
        .map(|b| {
            (
                b.path.as_str(),
                b.connectors.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        bodies,
        [
            (
                "plant/VEHICLE/AV-1",
                vec![
                    "plant/VEHICLE/AV-1/J1",
                    "plant/VEHICLE/AV-1/J2",
                    "plant/VEHICLE/AV-1/J3"
                ]
            ),
            ("plant/VEHICLE/BAT-1", vec!["plant/VEHICLE/BAT-1/J1"]),
        ]
    );
    let parts: Vec<&str> = (vehicle.parts.iter())
        .map(|p| p.strip_prefix("plant/VEHICLE/").unwrap())
        .collect();
    assert_eq!(
        parts,
        [
            "FV-101",
            "FV-201",
            "GND-1",
            "LCH4-VENT",
            "LOX-VENT",
            "PT-101",
            "PT-201",
            "QD-101",
            "QD-201",
            "TK-101",
            "TK-201",
            "TT-101",
            "TT-201",
            "VV-102",
            "VV-202"
        ]
    );
    // The harness lands on each box at its receptacle, on each device at its
    // own, and on the structure's ground stud with the screen's lead.
    let harness = run(vehicle, "plant/VEHICLE/W-VEH-1");
    assert_eq!(harness.kind, RunKind::Harness);
    let mut expected = set(&[
        "plant/VEHICLE/AV-1 plant/VEHICLE/AV-1/J1",
        "plant/VEHICLE/AV-1 plant/VEHICLE/AV-1/J2",
        "plant/VEHICLE/AV-1 plant/VEHICLE/AV-1/J3",
        "plant/VEHICLE/BAT-1 plant/VEHICLE/BAT-1/J1",
        "plant/VEHICLE/GND-1 plant/VEHICLE/GND-1:PE",
    ]);
    for device in [
        "FV-101", "FV-201", "PT-101", "PT-201", "TT-101", "TT-201", "VV-102", "VV-202",
    ] {
        expected.insert(format!("plant/VEHICLE/{device} plant/VEHICLE/{device}"));
    }
    assert_eq!(lands(harness), expected);
    // Each plug of it is named where it lands.
    let plugs: Vec<(&str, &str)> = (harness.legs.iter())
        .filter_map(|leg| Some((leg.connector.as_deref()?, leg.plug.as_deref()?)))
        .filter(|(connector, _)| connector.contains("AV-1"))
        .collect();
    assert_eq!(
        plugs,
        [
            ("plant/VEHICLE/AV-1/J1", "plant/VEHICLE/W-VEH-1/P1"),
            ("plant/VEHICLE/AV-1/J2", "plant/VEHICLE/W-VEH-1/P2"),
            ("plant/VEHICLE/AV-1/J3", "plant/VEHICLE/W-VEH-1/P3")
        ]
    );
    // Each pipe runs between its two ports.
    for (pipe, a, b) in [
        ("L-101", "QD-101:vehicle", "FV-101:a"),
        ("L-102", "FV-101:b", "TK-101:N1"),
        ("L-103", "TK-101:N4", "VV-102:a"),
        ("L-104", "VV-102:b", "LOX-VENT:port"),
    ] {
        let found = run(vehicle, &format!("plant/VEHICLE/connection:{pipe}"));
        assert_eq!(
            (found.kind, found.designator.as_str()),
            (RunKind::Pipe, pipe)
        );
        let on = |port: &str| {
            format!(
                "plant/VEHICLE/{} plant/VEHICLE/{port}",
                port.split(':').next().unwrap()
            )
        };
        assert_eq!(lands(found), set(&[&on(a), &on(b)]), "{pipe}");
    }
    // Nothing else runs on the vehicle, and everything lands.
    assert_eq!(vehicle.runs.len(), 1 + 8);

    // The station: the cabinet and the skid, and the field harness from the
    // cabinet's X10 to the skid's junction box.
    let station = system_at(&built, "plant/STATION");
    let field = run(station, "plant/STATION/W-FLD-1");
    assert_eq!(field.from.as_deref(), Some("plant/STATION/CAB-1"));
    assert!(lands(field).contains("plant/STATION/CAB-1 plant/STATION/CAB-1/X10"));
    assert!(lands(field).contains("plant/STATION/SKID-1 plant/STATION/SKID-1/JB-1/X1.1:1"));
    let power = run(station, "plant/STATION/CAB-1/W304");
    assert_eq!(power.kind, RunKind::Cable);
    assert_eq!(power.connections.len(), 5);
    assert!(lands(power).contains("plant/STATION/CAB-1 plant/STATION/CAB-1/X4.1:2"));
    assert!(lands(power).contains("plant/STATION/SKID-1 plant/STATION/SKID-1/W304.S:back.1"));
    assert!(!(built.derived.findings.iter()).any(|f| f.check == pf_system::CHECK));
}

#[test]
fn relay_cabinet_and_explicit_panel_build_and_a_system_with_no_harness_has_bodies_and_no_run() {
    let explicit = build(&example("explicit-panel/plant.star"));
    let one = system(&explicit);
    let bodies: Vec<&str> = one.bodies.iter().map(|b| b.path.as_str()).collect();
    assert_eq!(bodies, ["plant/CAB-EX"]);
    assert!(one.runs.is_empty());

    let relay = build(&example("relay-cabinet/plant.star"));
    let other = system(&relay);
    let bodies: Vec<&str> = other.bodies.iter().map(|b| b.path.as_str()).collect();
    assert_eq!(bodies, ["plant/CAB-RL"]);
    assert!(other.runs.iter().all(|r| r.kind == RunKind::Cable));
    assert!(!(relay.derived.findings.iter()).any(|f| f.check == pf_system::CHECK));
}

/// A box with one terminal on each of its two io nets, a conductor landing
/// on each.
const BOX: &str = "x = io(Net)\ny = io(Net)\n\
    TERMINAL = {'name': 'test.Terminal', 'landing': {'1': {'conductors': 1}, '2': {'conductors': 1}}}\n\
    t = Component('T', type = TERMINAL, ports = {'1': x, '2': y})\n";
/// A conductor type with a length.
const TYPES: &str = r#"
load("@pf/components.star", "ConductorType", "Attribute"); load("@pf/components.star", "Setting")
Lead = ConductorType("test.Lead", settings = {"length": Setting(mm, required = True)})
# A part a lead lands on, saying nothing of how it ends there.
OPEN = {"name": "test.Open", "landing": {"1": {"conductors": 1}}}
"#;

#[test]
fn a_run_end_that_lands_on_no_body_is_a_finding_naming_the_run_and_the_end() {
    // A harness of two leads, the far side of one passed nothing.
    let root = project(&[
        ("types.star", TYPES),
        ("box.star", BOX),
        (
            "h.star",
            "load('types.star', 'OPEN')\nl = io(Net)\nr = io(Net, optional = True)\n\
             z = Component('Z', type = OPEN, ports = {'1': l})\ny = Component('Y', type = OPEN, ports = {'1': r})\n",
        ),
        (
            "h.layout.star",
            "load('types.star', 'Lead')\n\
             v = Lead('V', z['1'], length = mm(100))\nw = Lead('W', y['1'], length = mm(100))\n\
             bind(l, v)\nbind(r, w)\nHarness(name = 'H')\n",
        ),
        (
            "plant.star",
            "Box = Module('box.star')\nH = Module('h.star')\nx = Net('x')\n\
             Box('L', x = x, y = Net('y'))\nH('H', l = x)\n",
        ),
        ("plant.layout.star", "System(name = 'S')\n"),
    ]);
    let built = build(&root);
    let found = system(&built);
    let harness = run(found, "plant/H");
    assert_eq!(lands(harness), set(&["plant/L plant/L/T:1"]));
    let lost: Vec<_> = (built.derived.findings.iter())
        .filter(|f| f.check == pf_system::CHECK)
        .collect();
    assert_eq!(lost.len(), 1, "{lost:?}");
    assert_eq!(lost[0].outcome, pf_build::Outcome::Insufficient);
    assert_eq!(
        lost[0].subjects,
        ["plant/H", "plant/H/connection:W"],
        "it names the run and the connection"
    );
    assert_eq!(lost[0].id, "system-landing:plant/H/connection:W#b");
    assert!(
        lost[0].message.contains("W, end b"),
        "and the end: {}",
        lost[0].message
    );
}

#[test]
fn the_stand_cable_list_has_a_row_per_harness_and_cable_with_where_it_runs() {
    let built = build(&example("stand-1/plant.star"));
    let lists = pf_build::cables(&built);
    assert_eq!(lists[0]["system"], "plant");
    let rows = lists[0]["rows"].as_array().unwrap();
    let row = |designator: &str| {
        (rows.iter())
            .find(|r| r["designator"] == designator)
            .unwrap_or_else(|| panic!("no row {designator}"))
    };
    // One row per harness and per cable; the pipes are not on it.
    let names: Vec<&str> = rows
        .iter()
        .map(|r| r["designator"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["W-FIELD-1", "W101", "W102", "W103", "W104"]);

    let harness = row("W-FIELD-1");
    assert_eq!(harness["type"], "harness");
    assert_eq!(harness["conductors"], 8);
    assert_eq!(harness["from"]["on"], "plant/CAB-1");
    assert_eq!(
        harness["from"]["connectors"],
        serde_json::json!(["plant/CAB-1/X10"])
    );
    assert_eq!(harness["to"].as_array().unwrap().len(), 1);
    assert_eq!(harness["to"][0]["on"], "plant/JB-1");
    assert_eq!(harness["to"][0]["ports"].as_array().unwrap().len(), 8);
    assert!(
        harness.get("length").is_none(),
        "a harness states no length of its own"
    );

    let w101 = row("W101");
    assert_eq!(w101["type"], "cable 2 × 0.5 mm2");
    assert_eq!(w101["conductors"], 2);
    assert_eq!(
        w101["from"],
        serde_json::json!({"on": "plant/TT-101", "ports": ["plant/TT-101:1", "plant/TT-101:2"]})
    );
    assert_eq!(
        w101["to"],
        serde_json::json!([{"on": "plant/JB-1", "ports": ["plant/JB-1/X2/7:b", "plant/JB-1/X2/8:b"]}])
    );
    assert_eq!(
        w101["length"],
        serde_json::json!({"unit": "mm", "value": 2500})
    );
    assert_eq!(row("W104")["length"]["value"], 3000);
}

/// Each leg of a run as where it is: `on`, `on connector` or `open io`.
fn legs(run: &Run) -> Vec<String> {
    (run.legs.iter())
        .map(|leg| match (&leg.on, &leg.connector, &leg.io) {
            (Some(on), Some(c), _) => format!("{on} {c}"),
            (Some(on), None, _) => on.clone(),
            (None, _, Some(io)) => format!("open {io}"),
            _ => unreachable!(),
        })
        .collect()
}

#[test]
fn the_vehicle_harness_is_one_bundle_and_each_pipe_one_line() {
    let built = build(&example("methalox/plant.star"));
    let system = system_at(&built, "plant/VEHICLE");
    let v = |one: &str| format!("plant/VEHICLE/{one}");
    // It leaves the vehicle at its umbilical io, where it plugs into the
    // umbilical at the plate.
    let mut expected: Vec<String> = vec!["open umbilical".into()];
    expected.extend(
        ["AV-1/J1", "AV-1/J2", "AV-1/J3"]
            .iter()
            .map(|j| format!("{} {}", v("AV-1"), v(j))),
    );
    expected.push(format!("{} {}", v("BAT-1"), v("BAT-1/J1")));
    for device in ["FV-101", "FV-201"] {
        expected.push(format!("{} {}", v(device), v(device)));
    }
    expected.push(v("GND-1"));
    for device in ["PT-101", "PT-201", "TT-101", "TT-201", "VV-102", "VV-202"] {
        expected.push(format!("{} {}", v(device), v(device)));
    }
    let harness = run(system, "plant/VEHICLE/W-VEH-1");
    assert_eq!(legs(harness), expected);
    // The open leg carries what its housing J-UMB carries out of the
    // vehicle: the six conductors the umbilical meets.
    let open = harness.legs.iter().find(|leg| leg.io.is_some()).unwrap();
    assert_eq!(open.plug.as_deref(), Some("plant/VEHICLE/W-VEH-1/J-UMB"));
    assert_eq!(open.ends.len(), 6, "{:?}", open.ends);
    for run in system.runs.iter().filter(|r| r.kind != RunKind::Harness) {
        assert_eq!(run.legs.len(), 2, "{} is one line", run.id);
    }
}

#[test]
fn the_branched_harness_is_one_bundle_with_a_leg_per_branch() {
    let built = build(&example("branched-harness/plant.star"));
    let system = system(&built);
    assert_eq!(system.runs.len(), 1);
    assert_eq!(
        legs(&system.runs[0]),
        [
            "open spare",
            "plant/CTRL-1 plant/CTRL-1/X1",
            "plant/NODE-A plant/NODE-A/X1",
            "plant/NODE-B plant/NODE-B/X1"
        ]
    );
}

#[test]
fn two_cables_between_the_same_bodies_are_two_lines() {
    let root = project(&[
        (
            "types.star",
            r#"
load("@pf/components.star", "ConductorType", "Attribute")
load("@pf/harness.star", "CableType", "Conductor")
Pair = CableType("test.Pair",
    conductors = {"1": Conductor("WH", mm2(0.5)), "2": Conductor("BN", mm2(0.5))})
"#,
        ),
        ("box.star", BOX),
        (
            "plant.star",
            "Box = Module('box.star')\nx = Net('x')\ny = Net('y')\n\
             left = Box('L', x = x, y = y)\nright = Box('R', x = x, y = y)\n",
        ),
        (
            "plant.layout.star",
            "load('types.star', 'Pair')\n\
             Pair('W1', length = mm(1000), a1 = left.t['1'], b1 = right.t['1'])\n\
             Pair('W2', length = mm(1000), a1 = left.t['2'], b1 = right.t['2'])\n\
             System(name = 'S')\n",
        ),
    ]);
    let built = build(&root);
    let system = system(&built);
    let ids: Vec<&str> = system.runs.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["plant/W1", "plant/W2"]);
    for run in &system.runs {
        assert_eq!(run.kind, RunKind::Cable);
        assert_eq!(legs(run), ["plant/L", "plant/R"]);
    }
}

#[test]
fn a_part_joined_to_another_at_a_port_without_a_pipe_is_attached_to_it() {
    let built = build(&example("methalox/plant.star"));
    let attached: Vec<(&str, &str, &str, &str)> =
        (system_at(&built, "plant/VEHICLE").attached.iter())
            .map(|a| {
                (
                    a.part.as_str(),
                    a.port.as_str(),
                    a.to.as_str(),
                    a.at.as_str(),
                )
            })
            .collect();
    // A transmitter on its tank's nozzle and a probe in its well: each has
    // one process port, the tank four, so each stands on the tank, however
    // many pins its connector has.
    let v = |one: &str| format!("plant/VEHICLE/{one}");
    let expected: Vec<(String, String, String, String)> = [
        ("PT-101", "process", "TK-101", "N2"),
        ("PT-201", "process", "TK-201", "N2"),
        ("TT-101", "well", "TK-101", "well1"),
        ("TT-201", "well", "TK-201", "well1"),
    ]
    .iter()
    .map(|(part, port, to, at)| {
        (
            v(part),
            format!("{}:{port}", v(part)),
            v(to),
            format!("{}:{at}", v(to)),
        )
    })
    .collect();
    let attached: Vec<(String, String, String, String)> = (attached.iter())
        .map(|(a, b, c, d)| (a.to_string(), b.to_string(), c.to_string(), d.to_string()))
        .collect();
    assert_eq!(attached, expected);
    // The rule is general: two parts on one net with nothing built on it,
    // the one with fewer ports on the other; a pipe between two is a run.
    let root = project(&[
        (
            "plant.star",
            "load('@pf/components.star', 'ComponentType')\n\
             Body = ComponentType('test.Body', ports = ['n1', 'n2', 'n3'])\n\
             Probe = ComponentType('test.Probe', ports = ['p'])\n\
             nozzle = Line('nozzle')\n\
             Body('B', n1 = nozzle)\nProbe('P', p = nozzle)\n",
        ),
        ("plant.layout.star", "System(name = 'S')\n"),
    ]);
    let built = build(&root);
    let found = system(&built);
    assert_eq!(found.attached.len(), 1);
    assert_eq!(
        (
            found.attached[0].part.as_str(),
            found.attached[0].to.as_str(),
            found.attached[0].at.as_str()
        ),
        ("plant/P", "plant/B", "plant/B:n1")
    );
    assert!(found.runs.is_empty());
}

/// A sheet of four parts, two of them with fluidic ports and one with only a
/// pin, and its hint file.
fn hinted(hints: &str) -> Result<Built, String> {
    let root = project(&[
        (
            "plant.star",
            "load('@pf/components.star', 'ComponentType')\n\
             Valve = ComponentType('test.Valve', ports = ['a', 'b'])\n\
             Switch = ComponentType('test.Switch', pins = ['1'])\n\
             Valve('A')\nValve('B')\nValve('C')\nSwitch('S')\n",
        ),
        ("plant.layout.star", "System(name = 'S')\n"),
        ("plant.flow.json", hints),
    ]);
    pf_build::load(&root, Default::default(), &[]).map_err(|e| e.to_string())
}

#[test]
fn a_hint_that_names_what_is_not_on_the_sheet_stops_the_build_at_its_line() {
    let error =
        hinted("{\n  \"fluidic\": {\n    \"chains\": [[\"A\", \"Q\"]]\n  }\n}\n").unwrap_err();
    assert!(
        error.contains("plant.flow.json:3: Q is not on plant.star"),
        "{error}"
    );
    let error = hinted("{\"thermal\": {}}").unwrap_err();
    assert!(
        error.contains("plant.flow.json:1: unknown domain \"thermal\""),
        "{error}"
    );
    let error = hinted("{\"fluidic\": {\"order\": []}}").unwrap_err();
    assert!(error.contains("unknown field `order`"), "{error}");
}

#[test]
fn a_hint_the_arranger_cannot_keep_is_a_finding_that_says_which() {
    let built = hinted(
        r#"{"fluidic": {"chains": [["A", "B", "C"], ["C", "A"], ["S", "A"]],
            "columns": [["A", "B"], ["B", "C"]]}}"#,
    )
    .unwrap();
    let mut messages: Vec<&str> = (built.derived.findings.iter())
        .filter(|f| f.check == pf_build::flow::CHECK)
        .map(|f| f.message.as_str())
        .collect();
    messages.sort();
    assert_eq!(
        messages,
        [
            "plant.flow.json: B is in 2 groups across the flow, and it can stand in one",
            "plant.flow.json: S has no fluidic port, so the fluidic Schematic does not draw it and cannot place it",
            "plant.flow.json: the chains put A both before and after itself, so their orders contradict",
            "plant.flow.json: the chains put B both before and after itself, so their orders contradict",
            "plant.flow.json: the chains put C both before and after itself, so their orders contradict",
        ]
    );
    // Hints that can be kept say nothing.
    let built = hinted(
        r#"{"fluidic": {"direction": "down", "chains": [["A", "B"]], "rows": [["B", "C"]]}}"#,
    )
    .unwrap();
    assert!(!(built.derived.findings.iter()).any(|f| f.check == pf_build::flow::CHECK));
    assert_eq!(
        built.layouts.flows["plant.star"].0["fluidic"].chains,
        [["A", "B"]]
    );
}

#[test]
fn an_assembly_is_never_drawn_open_and_says_so_at_the_sheet_line() {
    let root = project(&[
        ("box.star", "Presentation(kind = 'box', draw = FRAME)\n"),
        ("box.layout.star", "Cabinet(name = 'B')\n"),
        ("plant.star", "Box = Module('box.star')\nBox('B')\n"),
        ("plant.layout.star", "System(name = 'S')\n"),
    ]);
    let error = pf_build::load(&root, Default::default(), &[])
        .unwrap_err()
        .to_string();
    assert!(error.contains("box.star:1:"), "{error}");
    assert!(
        error.contains("only a module that is not an assembly is drawn open"),
        "{error}"
    );
    // A module that is not one may be.
    let root = project(&[
        (
            "group.star",
            "Presentation(kind = 'group', draw = FRAME)\nComponent('T')\n",
        ),
        ("plant.star", "Group = Module('group.star')\nGroup('G')\n"),
        ("plant.layout.star", "System(name = 'S')\n"),
    ]);
    build(&root);
}

/// One-contact housings that mate, a plug and a receptacle, each its face
/// and its back joined, and a lead.
const HOUSINGS: &str = r#"
load("@pf/components.star", "ComponentType", "ConductorType", "Pin", "Setting")
load("@pf/specs.star", "Landing", "Mating", "face_id")
Lead = ConductorType("test.Lead", settings = {"length": Setting(mm, required = True)})
def housing(name, role, gender):
    other = "receptacle" if role == "plug" else "plug"
    return ComponentType(name, pins = {"face": Pin("1"), "back": Pin("1b")}, nets = [["1", "1b"]],
        landing = {"back": Landing(source = "test")},
        mating = Mating(face = ["1"], family = "T", role = role, gender = gender, cavities = ["1"],
            mates_with = [face_id("T", other)], correspondence = {"1": "1"}))
Plug = housing("test.Plug", "plug", "male")
Socket = housing("test.Socket", "receptacle", "female")
"#;

#[test]
fn a_harness_plugged_into_another_lands_on_the_joint_between_them() {
    // A body with two receptacles, J and K, and a plug and a receptacle
    // mated inside it; harness A from J to harness B, B on to K.
    let harness = |a: &str, b: &str, la: &str, lb: &str| {
        format!(
            "load('types.star', '{a}', '{b}')\nl = io(Net)\nr = io(Net)\nw = Net('w')\n\
             one = {a}('{la}', face = l, back = w)\ntwo = {b}('{lb}', face = r, back = w)\n"
        )
    };
    let wire = |la: &str, lb: &str, name: &str| {
        format!(
            "load('types.star', 'Lead')\nLead('W', {la}.back, {lb}.back, length = mm(100))\n\
             bind(l, {la}.face)\nbind(r, {lb}.face)\nHarness(name = '{name}')\n"
        )
    };
    let root = project(&[
        ("types.star", HOUSINGS),
        (
            "box.star",
            "load('types.star', 'Plug', 'Socket')\nx = io(Net)\nz = io(Net)\nm = Net('m')\n\
             j = Socket('J', face = x, back = z)\nk = Socket('K', face = z, back = x)\n\
             p = Plug('P', face = m, back = x)\nq = Socket('Q', face = m, back = z)\n",
        ),
        ("a.star", &harness("Plug", "Plug", "X1", "X2")),
        ("a.layout.star", &wire("one", "two", "A")),
        ("b.star", &harness("Socket", "Plug", "Y1", "Y2")),
        ("b.layout.star", &wire("one", "two", "B")),
        (
            "plant.star",
            "Box = Module('box.star')\nA = Module('a.star')\nB = Module('b.star')\n\
             x, j, z = Net('x'), Net('j'), Net('z')\n\
             Box('L', x = x, z = z)\nA('A', l = x, r = j)\nB('B', l = j, r = z)\n",
        ),
        ("plant.layout.star", "System(name = 'S')\n"),
    ]);
    let built = build(&root);
    let found = system(&built);
    // The plug and the receptacle mated inside the body are no connector it
    // is reached at.
    let body = found.bodies.iter().find(|b| b.path == "plant/L").unwrap();
    assert_eq!(body.connectors, ["plant/L/J", "plant/L/K"]);
    assert_eq!(found.joints.len(), 1, "{:?}", found.joints);
    let joint = &found.joints[0];
    assert_eq!(joint.id, "plant/A/X2+plant/B/Y1");
    assert_eq!(joint.housings, ["plant/A/X2", "plant/B/Y1"]);
    assert_eq!(joint.runs, ["plant/A", "plant/B"]);
    // Each harness lands on the joint at the other's housing, and on the
    // body at its connector.
    assert_eq!(
        lands(run(found, "plant/A")),
        set(&["plant/L plant/L/J", "plant/A/X2+plant/B/Y1 plant/B/Y1"])
    );
    assert_eq!(
        lands(run(found, "plant/B")),
        set(&["plant/L plant/L/K", "plant/A/X2+plant/B/Y1 plant/A/X2"])
    );
    let plugs: Vec<_> = (run(found, "plant/A").lands.iter())
        .map(|l| l.plug.clone())
        .collect();
    assert_eq!(
        plugs,
        [Some("plant/A/X2".into()), Some("plant/A/X1".into())]
    );
    assert!(
        !(built.derived.findings.iter()).any(|f| f.check == pf_system::CHECK),
        "nothing is lost"
    );
}
