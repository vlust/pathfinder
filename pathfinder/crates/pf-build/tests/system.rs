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
fn the_showcase_derives_its_bodies_parts_and_where_every_run_lands() {
    let built = build(&example("stand-showcase/plant.star"));
    let system = system(&built);
    assert_eq!(system.assembly, "plant");

    let bodies: Vec<(&str, Vec<&str>)> = (system.bodies.iter())
        .map(|b| {
            let connectors = b.connectors.iter().map(String::as_str).collect();
            (b.path.as_str(), connectors)
        })
        .collect();
    assert_eq!(
        bodies,
        [
            (
                "plant/CAB-1",
                vec!["plant/CAB-1/X10", "plant/CAB-1/X11", "plant/CAB-1/X12"]
            ),
            ("plant/JB-1", vec![]),
        ]
    );
    let parts: Vec<&str> = system.parts.iter().map(String::as_str).collect();
    assert_eq!(
        parts,
        [
            "plant/FRAME",
            "plant/FV-201",
            "plant/GN2-SUPPLY",
            "plant/HV-001",
            "plant/PR-100",
            "plant/PS-1",
            "plant/PT-101",
            "plant/TK-100",
            "plant/TT-101",
            "plant/VENT",
            "plant/VV-202",
            "plant/ZS-201"
        ]
    );

    // The harness lands on CAB-1 at its three connectors and with its two
    // earth leads, and on every terminal of JB-1 and its earth stud.
    let harness = run(system, "plant/W-FIELD-1");
    assert_eq!(harness.kind, RunKind::Harness);
    assert_eq!(harness.connections.len(), 15);
    let mut expected = set(&[
        "plant/CAB-1 plant/CAB-1/X10",
        "plant/CAB-1 plant/CAB-1/X11",
        "plant/CAB-1 plant/CAB-1/X12",
        "plant/CAB-1 plant/CAB-1/HOUSING/PE1:PE",
        "plant/CAB-1 plant/CAB-1/X1.S3:1",
        "plant/JB-1 plant/JB-1/PE1:PE",
    ]);
    for n in 1..=12 {
        expected.insert(format!("plant/JB-1 plant/JB-1/X2.{n}:1"));
    }
    assert_eq!(lands(harness), expected);
    // Each plug of it is named where it lands.
    let plugs: Vec<(&str, &str)> = (harness.legs.iter())
        .filter_map(|leg| Some((leg.connector.as_deref()?, leg.plug.as_deref()?)))
        .collect();
    assert_eq!(
        plugs,
        [
            ("plant/CAB-1/X10", "plant/W-FIELD-1/X1"),
            ("plant/CAB-1/X11", "plant/W-FIELD-1/X2"),
            ("plant/CAB-1/X12", "plant/W-FIELD-1/X3")
        ]
    );
    // It leaves where it is plugged in.
    assert_eq!(harness.from.as_deref(), Some("plant/CAB-1"));
    // Each mated connector carries the four conductors of one cable.
    let x10 = (harness.lands.iter())
        .find(|l| l.connector.as_deref() == Some("plant/CAB-1/X10"))
        .unwrap();
    assert_eq!(
        x10.ends,
        (1..=4)
            .map(|n| format!("plant/W-FIELD-1/connection:W1.{n}#a"))
            .collect::<Vec<_>>()
    );

    // Each field cable runs between a terminal pair of JB-1 and its instrument.
    for (cable, part, a, b, terminals) in [
        ("W101", "TT-101", "1", "2", [1, 2]),
        ("W102", "PT-101", "1", "2", [3, 4]),
        ("W103", "FV-201", "A1", "A2", [5, 6]),
        ("W104", "VV-202", "A1", "A2", [7, 8]),
        ("W106", "ZS-201", "1", "2", [11, 12]),
    ] {
        let found = run(system, &format!("plant/{cable}"));
        assert_eq!(
            found.from,
            Some(format!("plant/{part}")),
            "{cable} starts at its end A"
        );
        assert_eq!(
            (found.kind, found.designator.as_str()),
            (RunKind::Cable, cable)
        );
        assert_eq!(
            lands(found),
            set(&[
                &format!("plant/{part} plant/{part}:{a}"),
                &format!("plant/{part} plant/{part}:{b}"),
                &format!("plant/JB-1 plant/JB-1/X2.{}:2", terminals[0]),
                &format!("plant/JB-1 plant/JB-1/X2.{}:2", terminals[1]),
            ]),
            "{cable}"
        );
    }

    // Each pipe runs between its two ports.
    for (pipe, a, b) in [
        ("L-001", "GN2-SUPPLY:port", "HV-001:a"),
        ("L-002", "HV-001:b", "PR-100:inlet"),
        ("L-003", "PR-100:outlet", "FV-201:a"),
        ("L-004", "FV-201:b", "TK-100:N1"),
        ("L-005", "TK-100:N4", "VV-202:a"),
        ("L-006", "VV-202:b", "VENT:port"),
    ] {
        let found = run(system, &format!("plant/connection:{pipe}"));
        assert_eq!(
            (found.kind, found.designator.as_str()),
            (RunKind::Pipe, pipe)
        );
        let on = |port: &str| format!("plant/{} plant/{port}", port.split(':').next().unwrap());
        assert_eq!(lands(found), set(&[&on(a), &on(b)]), "{pipe}");
    }
    // Nothing else runs at the top level, and everything lands.
    assert_eq!(system.runs.len(), 1 + 5 + 6);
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

/// A box with one terminal on each of its two io nets.
const BOX: &str = "x = io(Net)\ny = io(Net)\nComponent('T', ports = {'1': x, '2': y})\n";
/// A conductor type with a length.
const TYPES: &str = r#"
load("@pf/components.star", "ConductorType", "Attribute")
Lead = ConductorType("test.Lead", attributes = {"length": Attribute(mm, required = True)})
# A part a lead lands on, saying nothing of how it ends there.
OPEN = {"name": "test.Open", "landing": {"1": {"conductors": 1}}}
"#;

#[test]
fn a_run_end_that_lands_on_no_body_is_a_finding_naming_the_run_and_the_end() {
    // A harness lead whose far side is passed nothing.
    let root = project(&[
        ("types.star", TYPES),
        ("box.star", BOX),
        (
            "h.star",
            "load('types.star', 'Lead', 'OPEN')\n\
             v = Lead('V', length = mm(100))\nw = Lead('W', length = mm(100))\n\
             z = Component('Z', type = OPEN, ports = {'1': v})\ny = Component('Y', type = OPEN, ports = {'1': w})\n\
             l = io(v)\nr = io(w, optional = True)\nHarness(name = 'H')\n",
        ),
        (
            "plant.star",
            "Box = Module('box.star')\nH = Module('h.star')\nx = Net('x')\n\
             Box('L', x = x, y = Net('y'))\nH('H', l = x)\nSystem(name = 'S')\n",
        ),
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
fn the_showcase_cable_list_has_a_row_per_harness_and_cable_with_where_it_runs() {
    let built = build(&example("stand-showcase/plant.star"));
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
    assert_eq!(names, ["W-FIELD-1", "W101", "W102", "W103", "W104", "W106"]);

    let harness = row("W-FIELD-1");
    assert_eq!(harness["type"], "field harness");
    assert_eq!(harness["conductors"], 15);
    assert_eq!(harness["from"]["on"], "plant/CAB-1");
    assert_eq!(
        harness["from"]["connectors"],
        serde_json::json!(["plant/CAB-1/X10", "plant/CAB-1/X11", "plant/CAB-1/X12"])
    );
    assert_eq!(
        harness["from"]["ports"],
        serde_json::json!(["plant/CAB-1/HOUSING/PE1:PE", "plant/CAB-1/X1.S3:1"])
    );
    assert_eq!(harness["to"].as_array().unwrap().len(), 1);
    assert_eq!(harness["to"][0]["on"], "plant/JB-1");
    assert_eq!(harness["to"][0]["ports"].as_array().unwrap().len(), 13);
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
        serde_json::json!([{"on": "plant/JB-1", "ports": ["plant/JB-1/X2.1:2", "plant/JB-1/X2.2:2"]}])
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
fn the_field_harness_is_one_bundle_and_each_field_cable_and_pipe_one_line() {
    let built = build(&example("stand-showcase/plant.star"));
    let system = system(&built);
    assert_eq!(
        legs(run(system, "plant/W-FIELD-1")),
        [
            "plant/CAB-1",
            "plant/CAB-1 plant/CAB-1/X10",
            "plant/CAB-1 plant/CAB-1/X11",
            "plant/CAB-1 plant/CAB-1/X12",
            "plant/JB-1"
        ]
    );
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
            "load('types.star', 'Pair')\nBox = Module('box.star')\n\
             w1 = Pair('W1', length = mm(1000))\nw2 = Pair('W2', length = mm(1000))\n\
             left = Box('L', x = w1.a1, y = w2.a1)\nright = Box('R', x = w1.b1, y = w2.b1)\n\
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
    let built = build(&example("stand-showcase/plant.star"));
    let attached: Vec<(&str, &str, &str, &str)> = (system(&built).attached.iter())
        .map(|a| {
            (
                a.part.as_str(),
                a.port.as_str(),
                a.to.as_str(),
                a.at.as_str(),
            )
        })
        .collect();
    assert_eq!(
        attached,
        [
            (
                "plant/PT-101",
                "plant/PT-101:process",
                "plant/TK-100",
                "plant/TK-100:N2"
            ),
            (
                "plant/TT-101",
                "plant/TT-101:well",
                "plant/TK-100",
                "plant/TK-100:well1"
            ),
        ]
    );
    // The rule is general: two parts on one net with nothing built on it,
    // the one with fewer ports on the other; a pipe between two is a run.
    let root = project(&[(
        "plant.star",
        "load('@pf/components.star', 'ComponentType')\n\
             Body = ComponentType('test.Body', ports = ['n1', 'n2', 'n3'])\n\
             Probe = ComponentType('test.Probe', ports = ['p'])\n\
             nozzle = Line('nozzle')\n\
             Body('B', n1 = nozzle)\nProbe('P', p = nozzle)\n\
             System(name = 'S')\n",
    )]);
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
             Valve('A')\nValve('B')\nValve('C')\nSwitch('S')\n\
             System(name = 'S')\n",
        ),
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
        (
            "box.star",
            "Presentation(kind = 'box', draw = 'frame')\nCabinet(name = 'B')\n",
        ),
        (
            "plant.star",
            "Box = Module('box.star')\nBox('B')\nSystem(name = 'S')\n",
        ),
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
            "Presentation(kind = 'group', draw = 'frame')\nComponent('T')\n",
        ),
        (
            "plant.star",
            "Group = Module('group.star')\nGroup('G')\nSystem(name = 'S')\n",
        ),
    ]);
    build(&root);
}
