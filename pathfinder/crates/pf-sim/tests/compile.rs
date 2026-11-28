//! The compiler on a tiny design written for it: a card with two outputs
//! and a shared return, two valves on a line, a terminal between card and
//! valve, a part with no model, and a valve no channel reaches.

use pf_build::Built;
use pf_sim::{compile, mangle, units, Compiled, Electrical, Options};

const PARTS: &str = r#"
load("@pf/components.star", "Attribute", "ComponentType", "ConductorType", "Pins")
load("@pf/specs.star", "Landing")
load("@pf/sim.star", "A", "Behaviour", "Channel", "Device", "Drive", "Medium", "Model", "ohm")

DigitalOut24V = interface(out = Net, ret = Net)
WATER = Medium("water", rho = 1000, R_gas = 461.5, T_boil = 373.15, h_vap = 2.26e6)

Valve = ComponentType("t.Valve", pins = {"A1": "A1", "A2": "A2",
        "coil": Pins(DigitalOut24V, out = "A1", ret = "A2")}, ports = ["a", "b"],
    model = Model(
        fluidic = Behaviour("PF.Fluid.SolenoidValve", ports = {"a": "a", "b": "b"},
            params = {"Kv": 1}, inputs = ["drive"], show = {"position": "pos"}),
        electrical = Behaviour("PF.Electrical.Coil", ports = {"p": "A1", "n": "A2"},
            params = {"R": ohm(60), "pull_in": A(0.3), "drop_out": A(0.05)}, outputs = ["drive"]),
        circuits = {"coil": Drive("drive")}))
POINT = Landing(source = "a test point")
Card = ComponentType("t.Card", pins = ["O1", "O2", "R"], landing = {"O1": POINT},
    device = Device(channels = {"out1": Channel(DigitalOut24V, out = "O1", ret = "R"),
                                "out2": Channel(DigitalOut24V, out = "O2", ret = "R")}),
    model = Model(electrical = Behaviour("PF.Devices.EP2028",
        ports = {"out1": "O1", "out2": "O2", "gndp": "R"})))
Terminal = ComponentType("t.Terminal", pins = {"a": "1", "b": "2"}, nets = [["1", "2"]],
    landing = {"a": POINT})
Box = ComponentType("t.Box", pins = ["p", "n"])
Supply = ComponentType("t.Supply", ports = ["port"],
    model = Model(fluidic = Behaviour("PF.Fluid.Supply", ports = {"port": "port"},
        params = {"p_set": bar(3)}), medium = WATER))
Vent = ComponentType("t.Vent", ports = ["port"],
    model = Model(fluidic = Behaviour("PF.Fluid.Vent", ports = {"port": "port"})))
Pipe = ConductorType("t.Pipe", domain = Line,
    attributes = {"length": Attribute(mm, required = True), "dn": Attribute(DN, default = DN(10))})
Wire = ConductorType("t.Wire", attributes = {"length": Attribute(mm), "gauge": Attribute(mm2)})
"#;

const SHEET: &str = r#"
ret = Net("RET")
w1 = Wire("W1", length = mm(2000), gauge = mm2(0.5))
k1 = Card("K1", O1 = w1, O2 = Net("O2"), R = ret)
x1 = Terminal("X1", a = w1)
p1 = Pipe("P1", length = mm(500))
p2 = Pipe("P2", length = mm(500))
v1 = Valve("V-1", A1 = x1.b, A2 = ret, tag = "FV-1", a = p1, b = p2)
v2 = Valve("V_1", A1 = k1.O2, A2 = ret)
v3 = Valve("V-3")
Box("B1", p = k1.O2)
Supply("S", port = p1)
Vent("E", port = p2)
"#;

fn built(sheet: &str) -> Built {
    let source = format!("{PARTS}\n{sheet}");
    let design = pf_eval::evaluate_source("plant.star", &source)
        .unwrap_or_else(|e| panic!("{e}"))
        .design;
    pf_build::derive(design, vec![]).unwrap()
}

fn compiled(mode: Electrical) -> Compiled {
    compile(
        &built(SHEET),
        &Options {
            electrical: mode,
            ..Options::default()
        },
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn a_channel_reaches_the_circuit_on_its_nodes() {
    let report = compiled(Electrical::Off).report;
    let reach: Vec<(String, Option<String>, Option<String>)> = (report.channels.iter())
        .map(|l| (l.channel.clone(), l.component.clone(), l.circuit.clone()))
        .collect();
    assert_eq!(
        reach,
        [
            ("out1".into(), Some("plant/V-1".into()), Some("coil".into())),
            ("out2".into(), Some("plant/V_1".into()), Some("coil".into())),
        ],
        "out1 through the terminal's own net, out2 directly; the shared return matches both"
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.check == "sim.unreached-circuit" && f.subjects == ["plant/V-3"]),
        "the valve no channel reaches is a finding: {:?}",
        report.findings
    );
}

#[test]
fn off_turns_a_signal_into_the_valve_drive() {
    let compiled = compiled(Electrical::Off);
    let rows: Vec<(&str, &str)> = (compiled.signals.iter())
        .map(|r| (r.from.as_str(), r.to.as_str()))
        .collect();
    assert!(
        rows.contains(&("sig/FV-1.set", "ch/plant/K1.out1.set")),
        "{rows:?}"
    );
    assert!(rows.contains(&("ch/plant/K1.out1.actual", "sig/FV-1.actual")));
    let io: Vec<(&str, &str)> = (compiled.io.iter())
        .map(|r| (r.from.as_str(), r.to.as_str()))
        .collect();
    assert!(
        io.contains(&("ch/plant/K1.out1.set", "model/plant/V-1.drive")),
        "{io:?}"
    );
    assert!(
        compiled
            .plant
            .inputs
            .iter()
            .any(|i| i.slot == "model/plant/V-1.drive" && i.input == "V_1__drive"),
        "the drive is an input of Plant: {:?}",
        compiled.plant.inputs
    );
    assert!(
        !compiled.model.contains("PF.Electrical"),
        "Off has no electrical model"
    );
}

#[test]
fn each_island_has_one_ground_and_an_island_without_a_device_is_left_out() {
    let compiled = compiled(Electrical::Ideal);
    let report = &compiled.report;
    assert_eq!(report.islands.len(), 1, "{:?}", report.islands);
    assert_eq!(compiled.model.matches("PF.Electrical.Ground ").count(), 1);
    assert_eq!(
        report.islands[0].ground, "plant/K1:O1",
        "the first pin by id"
    );
    assert!(
        report
            .left_out
            .iter()
            .any(|l| l.instance == "plant/V-3" && l.domain == "electrical"),
        "V-3's coil is on an island of its own: {:?}",
        report.left_out
    );
    assert!(
        report.open.iter().any(|o| o.instance == "plant/B1"),
        "the part with no model is open: {:?}",
        report.open
    );
    assert!(
        !report.open.iter().any(|o| o.instance == "plant/X1"),
        "the terminal passes through by its own net"
    );
}

#[test]
fn a_terminal_passes_through_and_an_unbuilt_net_conducts() {
    // Resistive: W1 is a wire from K1's O1 to X1's a; from X1's b to V-1's
    // A1 nothing is built, and the net conducts.
    let compiled = compiled(Electrical::Resistive);
    let model = &compiled.model;
    let wire = model
        .lines()
        .find(|l| l.contains("PF.Electrical.Wire"))
        .expect("W1 is a wire");
    let r: f64 = wire
        .split("R = ")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .and_then(|r| r.parse().ok())
        .unwrap();
    assert!((r - units::copper(2.0, 0.5e-6)).abs() < 1e-12, "{wire}");
    assert!(model.contains("connect(K1_el.out1, W1_wire.a);"), "{model}");
    assert!(model.contains("connect(V_1_el.p, W1_wire.b);"), "{model}");
    assert!(
        model.contains("PF.Fluid.Tube P1_tube("),
        "a pipe is a tube in every mode"
    );
}

#[test]
fn gauge_and_length_make_a_copper_resistance() {
    assert!((units::copper(1.0, 1e-6) - 0.017241).abs() < 1e-6);
    let awg22 = units::awg_area(22.0);
    assert!(
        (awg22 * 1e6 - 0.3255).abs() < 0.001,
        "22 AWG is 0.326 mm2: {awg22}"
    );
    // 22 AWG is 53 milliohm per metre.
    assert!((units::copper(1.0, awg22) - 0.0530).abs() < 0.001);
}

#[test]
fn names_are_readable_stable_and_distinct() {
    assert_eq!(mangle("plant/VEHICLE/FV-101", "plant"), "VEHICLE__FV_101");
    assert_eq!(mangle("plant/AV-1/A1", "plant"), "AV_1__A1");
    assert_eq!(mangle("plant/3X", "plant"), "x3X");
    let first = compiled(Electrical::Ideal);
    let second = compiled(Electrical::Ideal);
    assert_eq!(first.model, second.model, "a compile is deterministic");
    // V-1 and V_1 make one name; the second in path order is told apart.
    assert!(first.model.contains(" V_1_fluid(") && first.model.contains(" V_1_fluid_2("));
    assert!(first.model.contains("\"plant/V-1\"") && first.model.contains("\"plant/V_1\""));
}

#[test]
fn a_binding_that_does_not_fit_its_class_names_the_type() {
    let wrong = SHEET.replace("Box(\"B1\"", "Bad(\"B2\")\nBox(\"B1\"");
    let parts = r#"
Bad = ComponentType("t.Bad", ports = ["port"],
    model = Model(fluidic = Behaviour("PF.Fluid.Vent", ports = {"inlet": "port"})))
"#;
    let built = built(&format!("{parts}\n{wrong}"));
    let error = compile(&built, &Options::default())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("plant/B2 (t.Bad)") && error.contains("no connector inlet"),
        "{error}"
    );
}

#[test]
fn options_set_start_values_and_parameters_by_tag() {
    let mut options = Options::default();
    options
        .start
        .entry("FV-1".into())
        .or_default()
        .insert("pos".into(), 1.0);
    options
        .params
        .entry("plant/S".into())
        .or_default()
        .insert("p_set".into(), 5e5);
    let compiled = compile(&built(SHEET), &options).unwrap();
    assert!(
        compiled.model.contains("pos(start = 1.0)"),
        "{}",
        compiled.model
    );
    assert!(compiled.model.contains("p_set = 500000.0"));
    options
        .start
        .entry("FV-1".into())
        .or_default()
        .insert("nothing".into(), 1.0);
    let error = compile(&built(SHEET), &options).unwrap_err().to_string();
    assert!(
        error.contains("plant/V-1 (t.Valve)") && error.contains("nothing"),
        "{error}"
    );
}

/// A line's pressure level: a supply and a vent on one junction state it
/// twice, two valves with nothing between them and no boundary state it not
/// at all. Each is a finding, not a plant Rumoca refuses without a word.
#[test]
fn a_line_with_two_pressure_boundaries_or_none_is_a_finding() {
    let report = |sheet: &str| {
        compile(&built(sheet), &Options::default())
            .unwrap_or_else(|e| panic!("{e}"))
            .report
    };
    let twice = report("line = Line()\nSupply(\"S\", port = line)\nVent(\"E\", port = line)\n");
    let found: Vec<&str> = (twice.findings.iter())
        .filter(|f| f.check == "sim.line-overdetermined")
        .map(|f| f.message.as_str())
        .collect();
    assert_eq!(found.len(), 1, "{:?}", twice.findings);
    assert!(
        found[0].contains("plant/E (PF.Fluid.Vent).port and plant/S (PF.Fluid.Supply).port"),
        "{}",
        found[0]
    );
    let none = report(
        "a = Line()\nb = Line()\nValve(\"V-1\", a = a, b = b)\nValve(\"V-2\", a = a, b = b)\n",
    );
    assert!(
        none.findings
            .iter()
            .any(|f| f.check == "sim.line-no-level" && f.message.contains("plant/V-1, plant/V-2")),
        "{:?}",
        none.findings
    );
    // The test plant's line, a supply and a vent each behind a pipe, is
    // neither; its two valves on no line at all have no level.
    let fine = compiled(Electrical::Off).report;
    let lines: Vec<&str> = (fine.findings.iter())
        .filter(|f| f.check.starts_with("sim.line-"))
        .map(|f| f.message.as_str())
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines
            .iter()
            .all(|l| l.contains("plant/V-3") || l.contains("plant/V_1")),
        "{lines:?}"
    );
}

/// A port on a pipe's net that the pipe reaches at neither end is joined to
/// one of its ends, and which one is a guess: a finding says so, naming
/// both ends. A tee on the pipe's end says where it is, and the finding
/// goes.
#[test]
fn a_port_a_pipe_reaches_at_neither_end_is_a_finding() {
    let report = |sheet: &str| {
        compile(&built(sheet), &Options::default())
            .unwrap_or_else(|e| panic!("{e}"))
            .report
    };
    let guessed = report(
        "line = Line(\"L\")\np1 = Pipe(\"P1\", line, length = mm(500))\nSupply(\"S\", port = p1)\nVent(\"E\", port = p1)\nVent(\"E2\", port = line)\n",
    );
    let found: Vec<&str> = (guessed.findings.iter())
        .filter(|f| f.check == "sim.ambiguous-join")
        .map(|f| f.message.as_str())
        .collect();
    assert_eq!(found.len(), 1, "{:?}", guessed.findings);
    assert!(
        found[0].contains("plant/E2:port")
            && found[0].contains("plant/E:port")
            && found[0].contains("plant/S:port"),
        "{}",
        found[0]
    );
    let fine = compiled(Electrical::Off).report;
    assert!(!fine
        .findings
        .iter()
        .any(|f| f.check == "sim.ambiguous-join"));
}
