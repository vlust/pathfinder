use std::path::Path;

use pf_eval::{evaluate, evaluate_source, Evaluation, Level};
use pf_ir::{diff, Design, End, InstanceKind};
use serde_json::json;

const VALVE: &str = include_str!("../../../tests/fixtures/parts/SolenoidValve.star");

fn build(source: &str) -> Evaluation {
    evaluate_source("plant.star", source).unwrap_or_else(|error| panic!("{error}"))
}

fn fails(source: &str, expected: &str) -> String {
    let error = evaluate_source("plant.star", source).unwrap_err();
    assert!(
        error.diagnostic.message.contains(expected),
        "expected {expected:?} in: {error}"
    );
    assert_eq!(error.diagnostic.level, Level::Error);
    error.diagnostic.at
}

fn net_of<'a>(design: &'a Design, port: &str) -> &'a str {
    &design.ports.iter().find(|p| p.id == port).unwrap().net
}

#[test]
fn valve_has_four_separate_ports_in_two_domains() {
    let graph = evaluate_source("SolenoidValve.star", VALVE).unwrap();
    assert_eq!(graph.instances.len(), 2);
    assert_eq!(graph.ports.len(), 4);
    assert_eq!(graph.nodes().unwrap().len(), 4);
    for (domain, count) in [("electrical", 2), ("fluidic", 2)] {
        assert_eq!(
            graph.ports.iter().filter(|p| p.domain == domain).count(),
            count
        );
    }
    // Nothing inside the valve joins anything: every net is a module's.
    assert!(graph.nets.iter().all(|net| net.owner == "SolenoidValve"));
    assert!(graph.diagnostics.is_empty());
    let valve = graph.instance("SolenoidValve/FV-101").unwrap();
    assert_eq!(valve.kind, InstanceKind::Component);
    assert_eq!(valve.attributes["tag"], "FV-101");
    assert_eq!(valve.aspects["part"]["manufacturer"], "Bürkert");
    assert_eq!(valve.attributes["pn"], json!({"value": 16, "unit": "bar"}));
    assert_eq!(valve.attributes["dn"], json!({"value": 2, "unit": "DN"}));
    // Everything in the sheet is authored, so no provenance is stored.
    assert!(valve.provenance.is_empty());
    assert_eq!(
        serde_json::from_str::<Design>(&serde_json::to_string(&graph.design).unwrap()).unwrap(),
        graph.design
    );
    // Where a sheet lies is not part of the design it describes. It is
    // reported beside it, for a tool that keeps a file of its own there.
    let elsewhere = evaluate_source("/different/directory/SolenoidValve.star", VALVE).unwrap();
    assert_eq!(elsewhere.design, graph.design);
    assert_eq!(
        elsewhere.sheets["SolenoidValve.star"],
        std::path::Path::new("/different/directory/SolenoidValve.star")
    );
}

#[test]
fn a_conductor_between_two_parts_is_a_connection_and_makes_no_component() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/parts");
    let graph = evaluate(&fixtures.join("Wire.star")).unwrap();
    // The root and the two connectors; a conductor has no ports of its own.
    assert_eq!(graph.instances.len(), 3);
    assert_eq!(graph.ports.len(), 4);
    assert_eq!(graph.connections.len(), 2);
    let one = &graph.connections[0];
    assert_eq!(one.id, "Wire/connection:W1.1");
    assert_eq!(one.by, "conductor");
    assert_eq!(one.ty.as_deref(), Some("fixture.Wire"));
    assert_eq!(one.a, End::Port("Wire/X1:1".into()));
    assert_eq!(one.b, End::Port("Wire/X2:1".into()));
    assert_eq!(
        one.attributes["gauge"],
        json!({"value": 0.5, "unit": "mm2"})
    );
    // The schematic put both ports on one net; the conductor is a span of it.
    assert_eq!(net_of(&graph, "Wire/X2:1"), net_of(&graph, "Wire/X1:1"));
    assert_eq!(one.net, net_of(&graph, "Wire/X1:1"));
    let nodes = graph.nodes().unwrap();
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0].ports, ["Wire/X1:1", "Wire/X2:1"]);
}

#[test]
fn a_pin_given_nothing_gets_a_net_of_its_own_and_not_connected_says_so() {
    let graph = build(
        r#"
shared = Net()
Component("K1", ports = {"used": shared, "spare": None, "port": Line,
    "open": NotConnected(), "vent": NotConnected(Line)})
Component("K2", ports = {"a": shared})
"#,
    );
    assert_eq!(net_of(&graph, "plant/K1:used"), "plant/net:shared");
    assert_eq!(net_of(&graph, "plant/K1:spare"), "plant/net:K1.spare");
    let domain = |pin: &str| {
        let port = graph.ports.iter().find(|p| p.name == pin).unwrap();
        port.domain.as_str()
    };
    assert_eq!(
        ["spare", "port", "open", "vent"].map(domain),
        ["electrical", "fluidic", "electrical", "fluidic"]
    );
    // Open on purpose is recorded on the component; open and unmarked is not
    // an error, and saying so is a check's job.
    let k1 = graph.instance("plant/K1").unwrap();
    assert_eq!(k1.aspects["pf.not_connected"], json!(["open", "vent"]));
    assert!(graph.instance("plant/K2").unwrap().aspects.is_empty());
    fails(
        "Component('K', ports = {'a': NotConnected()}, aspects = {'pf.not_connected': ['a']})",
        "written by NotConnected()",
    );
    fails("NotConnected('fluidic')", "takes a net type");
}

#[test]
fn a_net_takes_its_name_from_the_variable_it_is_assigned_to() {
    let graph = build(
        r#"
pe = Net()
rail = Net("PE-RAIL")
supply = Line()
composed = Net(["X1.3", "a"])
Component("X", ports = {"1": pe, "2": rail, "3": composed, "4": supply})
"#,
    );
    let named: Vec<_> = graph
        .nets
        .iter()
        .map(|net| (net.id.as_str(), net.name.as_str(), net.domain.as_str()))
        .collect();
    assert_eq!(
        named,
        [
            // An explicit name wins over the variable's.
            ("plant/net:PE-RAIL", "PE-RAIL", "electrical"),
            // A composed name escapes its parts in the id and reads as written.
            ("plant/net:X1%2E3.a", "X1.3.a", "electrical"),
            ("plant/net:pe", "pe", "electrical"),
            ("plant/net:supply", "supply", "fluidic"),
        ]
    );

    let at = fails(
        "def make():\n    return Net()\nx = make()",
        "a net needs a name",
    );
    assert!(at.contains("plant.star:2:"), "{at}");
    fails("nets = [Net() for _ in range(2)]", "takes an explicit name");
    fails("a, b = Net(), Net()", "a net needs a name");
    fails("Component('X', ports = {'1': Net()})", "a net needs a name");
    fails(
        "a = Net('PE')\nb = Net('PE')",
        "duplicate net name \"PE\" in plant",
    );
    fails("a = Net()\na = Net()", "duplicate net name \"a\"");
    fails(
        "a = Net(['X.1', 'a'])\nb = Net(['X.1', 'a'])",
        "duplicate net name \"X.1.a\"",
    );
    fails("x = Net('a/b')", "must be nonempty and contain no");
    fails("x = Net([])", "at least one part");
    fails("x = net('thermal')", "unknown domain \"thermal\"");
    // Assigning a net that already has a name names nothing.
    let graph = build("a = Net()\nb = a\nComponent('X', ports = {'1': b})");
    assert_eq!(net_of(&graph, "plant/X:1"), "plant/net:a");
}

#[test]
fn the_net_builtin_is_a_domains_type_and_its_constructor() {
    let graph = build(
        r#"
Signal = net("electrical")
direct = net("fluidic", "vent")
made = Signal()
Component("X", ports = {"1": made, "2": direct, "3": Signal})
same = Signal == Net and net("fluidic") == Line and Signal != Line
Component("T", attributes = {"same": same, "domain": Signal.domain, "of": made.domain, "id": made.id})
"#,
    );
    assert_eq!(net_of(&graph, "plant/X:1"), "plant/net:made");
    assert_eq!(net_of(&graph, "plant/X:2"), "plant/net:vent");
    assert_eq!(
        graph.instance("plant/T").unwrap().attributes,
        serde_json::from_value(json!({"same": true, "domain": "electrical",
            "of": "electrical", "id": "plant/net:made"}))
        .unwrap()
    );
}

#[test]
fn a_typed_net_carries_its_class_into_every_net_it_fills() {
    let graph = build(
        r#"
Dc24 = net(Net, netclass = "dc24v")
Dc0 = net(Net, netclass = "dc0v")
Supply = interface(p = Dc24, n = Dc0, sense = Net)
fused = Dc24()
plain = Net()
direct = net("electrical", "PE", netclass = "pe")
supply = Supply("supply")
given = Supply(p = plain, n = Net("ret"), sense = Net("s"))
Component("F1", ports = {"in": supply.p, "out": fused, "aux": Dc0})
Component("T", attributes = {"class": Dc24.netclass, "none": Net.netclass == None})
"#,
    );
    let class = |id: &str| {
        graph
            .nets
            .iter()
            .find(|n| n.id == id)
            .unwrap()
            .class
            .clone()
    };
    // Made from a typed net, made for a typed field, or passed into one: the
    // net is what the type says it carries.
    assert_eq!(class("plant/net:fused").as_deref(), Some("dc24v"));
    assert_eq!(class("plant/net:PE").as_deref(), Some("pe"));
    assert_eq!(class("plant/net:supply.p").as_deref(), Some("dc24v"));
    assert_eq!(class("plant/net:supply.n").as_deref(), Some("dc0v"));
    assert_eq!(class("plant/net:plain").as_deref(), Some("dc24v"));
    assert_eq!(class("plant/net:ret").as_deref(), Some("dc0v"));
    assert_eq!(class("plant/net:F1.aux").as_deref(), Some("dc0v"));
    // An untyped field leaves its net untyped.
    assert_eq!(class("plant/net:supply.sense"), None);
    assert_eq!(class("plant/net:s"), None);
    assert_eq!(
        graph.instance("plant/T").unwrap().attributes,
        serde_json::from_value(json!({"class": "dc24v", "none": true})).unwrap()
    );
    assert!(graph.diagnostics.is_empty(), "{:?}", graph.diagnostics);
}

#[test]
fn a_net_keeps_its_first_class_and_a_second_is_a_warning_on_its_line() {
    let graph = build(
        r#"
Dc24 = net(Net, netclass = "dc24v")
Dc0 = net(Net, netclass = "dc0v")
Supply = interface(p = Dc24, n = Dc0)
rail = Dc24()
wrong = Supply(p = rail, n = rail)
"#,
    );
    let rail = graph
        .nets
        .iter()
        .find(|n| n.id == "plant/net:rail")
        .unwrap();
    assert_eq!(rail.class.as_deref(), Some("dc24v"));
    let [warning] = &graph.diagnostics[..] else {
        panic!("{:?}", graph.diagnostics)
    };
    assert_eq!(warning.level, Level::Warning);
    assert_eq!(
        warning.message,
        "plant/net:rail is dc24v and is used here as dc0v; it stays dc24v"
    );
    assert!(warning.at.starts_with("plant.star:6"), "{}", warning.at);
    fails(
        "Bad = net('electrical', netclass = 'DC 24')",
        "a net class is one lowercase word",
    );
}

#[test]
fn a_components_own_nets_join_its_pins_and_are_named() {
    let graph = build(
        r#"
Component("K3", ports = {"+24 V": None, "2": None, "4": None, "in": None, "a": Line, "b": Line},
    nets = [{"name": "supply", "ports": ["+24 V", "2", "4"]}, ["a", "b"]])
"#,
    );
    let own: Vec<_> = graph
        .nets
        .iter()
        .filter(|n| n.owner == "plant/K3")
        .collect();
    assert_eq!(own.len(), 2);
    // A bare list is named after its first pin.
    assert_eq!(
        (own[0].id.as_str(), own[0].domain.as_str()),
        ("plant/K3/net:a", "fluidic")
    );
    assert_eq!(own[1].id, "plant/K3/net:supply");
    assert_eq!(own[1].ports, ["plant/K3:+24 V", "plant/K3:2", "plant/K3:4"]);
    // One net of three points is one node; the pin on no net stays alone.
    let nodes = graph.nodes().unwrap();
    assert_eq!(nodes.iter().filter(|n| n.ports.len() == 3).count(), 1);
    assert_eq!(nodes.len(), 3);

    let pins = "ports = {'a': None, 'b': None, 'c': None, 'f': Line}";
    for (nets, expected) in [
        ("[['a']]", "joins at least two of its ports"),
        (
            "[['a', 'z']]",
            "names port \"z\", which is not one of this component's ports",
        ),
        ("[['a', 'f']]", "cannot join fluidic port"),
        (
            "[['a', 'b'], ['b', 'c']]",
            "is on two of the component's own nets",
        ),
        (
            "[['a', 'b'], {'name': 'a', 'ports': ['c', 'a']}]",
            "on two of the component's",
        ),
        (
            "[{'ports': ['a', 'b'], 'when': {'state': 'closed'}}]",
            "a record with ports and a name",
        ),
        (
            "[{'ports': ['a', 'b'], 'role': 'port'}]",
            "a record with ports and a name",
        ),
        ("'a-b'", "nets must be a list"),
        ("[[1, 2]]", "a list of port names"),
    ] {
        fails(&format!("Component('X', {pins}, nets = {nets})"), expected);
    }
}

#[test]
fn a_part_of_construction_legs_on_one_net_is_drawn_as_the_joint_it_makes() {
    let graph = build(
        r#"
load("@pf/components.star", "ComponentType")
Bar = ComponentType("t.Bar", pins = {"p1": "1", "p2": "2", "p3": "3"},
    nets = [["1", "2", "3"]], construction = ["1", "2", "3"])
Busbar = ComponentType("t.Busbar", pins = {"p1": "1", "p2": "2", "p3": "3", "p4": "4"},
    nets = [["1", "3"], ["2", "4"]], construction = ["1", "2", "3", "4"])
Block = ComponentType("t.Block", pins = {"p1": "1", "p2": "2", "bridge": "b"},
    nets = [["1", "2", "b"]], construction = ["b"])
Boxed = ComponentType("t.Boxed", pins = {"p1": "1", "p2": "2"}, nets = [["1", "2"]],
    construction = ["1", "2"], draw = BOX)
Bar("X1")
Busbar("X2")
Block("X3")
Boxed("X4")
"#,
    );
    let drawn = |path: &str| {
        let instance = graph.instances.iter().find(|i| i.path == path).unwrap();
        (instance.aspects.get("presentation")).and_then(|p| p.get("draw").cloned())
    };
    // A jumper bar: every pin a leg pushed into a block, all one node.
    assert_eq!(drawn("plant/X1"), Some("connection".into()));
    // Legs on two nodes are two joints, which a sheet's own drawing says.
    assert_eq!(drawn("plant/X2"), None);
    // A block a bar is pushed into is wired at its other points.
    assert_eq!(drawn("plant/X3"), None);
    // What the type states wins.
    assert_eq!(drawn("plant/X4"), Some("box".into()));
}

#[test]
fn port_groups_and_aliases_are_views_of_the_same_ports() {
    let graph = build(
        r#"
x = Component("X1", ports = {"face.1": None, "face.2": None, "back.1": None, "1": None},
    parameters = {"first": "1"})
Component("Y", ports = {"a": x.face["2"], "b": x.first, "c": x["back.1"], "d": x.face["1"].net})
Component("T", attributes = {"n": len(x.face), "names": dir(x.face), "port": x.first.name,
    "of": x.first.component, "id": x.first.id, "same": x.first == x["1"]})
"#,
    );
    assert_eq!(net_of(&graph, "plant/Y:a"), "plant/net:X1.face%2E2");
    assert_eq!(net_of(&graph, "plant/Y:b"), "plant/net:X1.1");
    assert_eq!(net_of(&graph, "plant/Y:c"), "plant/net:X1.back%2E1");
    assert_eq!(net_of(&graph, "plant/Y:d"), "plant/net:X1.face%2E1");
    assert_eq!(
        graph.instance("plant/T").unwrap().attributes,
        serde_json::from_value(json!({"n": 2, "names": ["1", "2"], "port": "1",
            "of": "plant/X1", "id": "plant/X1:1", "same": true}))
        .unwrap()
    );
    for (aliases, expected) in [
        ("{'p': '9'}", "refers to unknown port 9"),
        ("{'a': 'b'}", "parameter shadows port a"),
        ("{'9p': 'a'}", "invalid parameter"),
    ] {
        fails(
            &format!("Component('X', ports = {{'a': None, 'b': None}}, parameters = {aliases})"),
            expected,
        );
    }
}

#[test]
fn dots_in_component_and_parameters_do_not_alias_implicit_nets() {
    let graph =
        build("Component('a.b', ports = {'c': None})\nComponent('a', ports = {'b.c': None})");
    let ids: Vec<_> = graph.nets.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(ids, ["plant/net:a%2Eb.c", "plant/net:a.b%2Ec"]);
    // The escaping is identity, not language: both read as they were written.
    assert!(graph.nets.iter().all(|n| n.name == "a.b.c"));
}

#[test]
fn quantities_preserve_values_and_compare_by_number_and_unit() {
    let graph = build(
        r#"
Component("Q", attributes = {
    "equal": mm(5) == mm(5), "units": mm(5) == mm2(5), "awg": awg(24),
    "bar": bar(2.5), "dn": DN(6), "value": mm(1500).value, "unit": mm2(0.5).unit,
})
"#,
    );
    let q = &graph.instance("plant/Q").unwrap().attributes;
    assert_eq!(q["equal"], true);
    assert_eq!(q["units"], false);
    assert_eq!(q["awg"], json!({"value": 24, "unit": "AWG"}));
    assert_eq!(q["bar"], json!({"value": 2.5, "unit": "bar"}));
    assert_eq!((&q["value"], &q["unit"]), (&json!(1500), &json!("mm2")));
    fails("x = awg(41)", "awg expects an integer from 0 to 40");
    fails("x = mm('5')", "mm expects a finite number");
    fails("x = mm(float('inf'))", "finite number");
}

#[test]
fn dark_and_light_blue_are_codes_of_their_own_beside_blue() {
    // IEC 60204-1 gives dark blue to DC control circuits and light blue to
    // the neutral; each is a value a sheet loads, and reads by its name.
    let graph = build(
        r#"
load("@pf/colours.star", "BU", "DB", "LB", "WH", "colour_name", "striped")
Component("Q", attributes = {
    "codes": [BU["code"], DB["code"], LB["code"]],
    "dark": colour_name("WHDB"), "light": colour_name(striped(LB, WH)["code"]),
})
"#,
    );
    let q = &graph.instance("plant/Q").unwrap().attributes;
    assert_eq!(q["codes"], json!(["BU", "DB", "LB"]));
    assert_eq!(q["dark"], "dark blue on white");
    assert_eq!(q["light"], "white on light blue");
}

#[test]
fn aspects_are_stored_under_a_known_or_namespaced_name_and_name_what_they_are_about() {
    let graph = build(
        r#"load("@pf/generics.star", "CONNECTOR"); load("@pf/components.star", "part_with")
a = Net()
x = Component("X", ports = {"face.1": a, "face.2": None},
    aspects = {"part": part_with(CONNECTOR, mpn = "P-1"), "acme.cooling": {"fan": True}})
aspect("acme.review", {"net": a, "port": x["face.1"], "group": x.face, "component": x, "depth": [{"n": a}]})
aspect("acme.log", "first", append = True)
aspect("acme.log", {"second": 2}, append = True)
"#,
    );
    let x = graph.instance("plant/X").unwrap();
    assert_eq!(
        x.aspects["part"],
        json!({"kind": "connector", "kinds": ["part", "connector"], "mpn": "P-1"})
    );
    assert_eq!(x.aspects["acme.cooling"]["fan"], true);
    let root = graph.instance("plant").unwrap();
    assert_eq!(
        root.aspects["acme.review"],
        json!({"net": "plant/net:a", "port": "plant/X:face.1",
            "group": ["plant/X:face.1", "plant/X:face.2"], "component": "plant/X",
            "depth": [{"n": "plant/net:a"}]})
    );
    assert_eq!(root.aspects["acme.log"], json!(["first", {"second": 2}]));

    fails("aspect('cooling', {})", "unknown aspect \"cooling\"");
    fails(
        "Component('X', aspects = {'cooling': {}})",
        "needs a namespaced name",
    );
    fails(
        "aspect('acme.x', 1)\naspect('acme.x', 2)",
        "already states its \"acme.x\" aspect",
    );
    fails(
        "aspect('acme.x', 1)\naspect('acme.x', 2, append = True)",
        "cannot be appended to",
    );
    fails("aspect('acme.x', lambda: 1)", "must be JSON data");
    // Attributes are values: a handle in one is a mistake, not a reference.
    fails(
        "a = Net()\nComponent('X', attributes = {'n': a})",
        "must be JSON data or a quantity",
    );
    // An aspect the crate that owns it cannot read is refused when the
    // design is finished, by that crate and not by the kernel.
    // How a module is built is its layout sheet's to state.
    fails(
        "aspect('assembly', {'kind': 'rack'})",
        "aspect \"assembly\" says how the module is built: it is stated in its layout sheet, plant.layout.star",
    );
    fails(
        "Component('X', aspects = {'assembly': {'kind': 'board'}})",
        "an assembly is a module",
    );
}

#[test]
fn a_type_record_is_written_once_to_the_design_and_referenced_by_name() {
    let graph = build(
        r#"
record = {"name": "hw.Terminal", "ports": {"a": {"domain": "electrical"}}, "doc": "A terminal."}
Component("X1", ports = {"a": None}, type = record)
Component("X2", ports = {"a": None}, type = dict(record))
Component("X3", ports = {"a": None}, type = "hw.Terminal")
Component("X4", ports = {"a": None})
"#,
    );
    assert_eq!(
        graph.types["hw.Terminal"],
        json!({"ports": {"a": {"domain": "electrical"}}, "doc": "A terminal."})
    );
    for (path, ty) in [
        ("X1", Some("hw.Terminal")),
        ("X3", Some("hw.Terminal")),
        ("X4", None),
    ] {
        assert_eq!(
            graph
                .instance(&format!("plant/{path}"))
                .unwrap()
                .ty
                .as_deref(),
            ty
        );
    }
    // The module's own type is the file it was made from.
    assert_eq!(
        graph.instance("plant").unwrap().ty.as_deref(),
        Some("plant.star")
    );
    assert_eq!(graph.types["plant.star"], json!({}));
    fails(
        "Component('A', type = {'name': 'hw.T', 'doc': 'one'})\nComponent('B', type = {'name': 'hw.T', 'doc': 'two'})",
        "type \"hw.T\" is defined twice, with different records",
    );
    fails(
        "Component('A', type = {'doc': 'nameless'})",
        "a type record needs a name",
    );
    fails(
        "Component('A', type = 3)",
        "type must be a name, or a record with a name",
    );
}

#[test]
fn check_warn_and_error_are_the_in_source_assertions() {
    let graph = build("n = 3\ncheck(n == 3, 'three')\nwarn('look at this')\nwarn('and this')");
    assert_eq!(graph.diagnostics.len(), 2);
    assert_eq!(graph.diagnostics[0].level, Level::Warning);
    assert_eq!(graph.diagnostics[0].message, "look at this");
    assert!(graph.diagnostics[1].at.contains("plant.star:4:"));
    let at = fails(
        "n = 2\ncheck(n == 3, 'expected three terminals')",
        "expected three terminals",
    );
    assert!(at.contains("plant.star:2:"), "{at}");
    let at = fails(
        "error('this sheet is not finished')",
        "this sheet is not finished",
    );
    assert!(at.contains("plant.star:1:"), "{at}");
}

#[test]
fn adding_an_earlier_component_keeps_existing_ids() {
    let before = build("Component('B', ports = {'1': None})");
    let after = build("Component('A', ports = {'1': None})\nComponent('B', ports = {'1': None})");
    let delta = diff(&before, &after);
    assert_eq!(delta.instances.added, ["plant/A"]);
    assert_eq!(delta.nets.added, ["plant/net:A.1"]);
    assert!(delta.instances.changed.is_empty() && delta.nets.changed.is_empty());
    assert!(delta.ports.removed.is_empty() && delta.ports.changed.is_empty());
}

#[test]
fn errors_include_source_locations_and_a_failed_build_does_not_leak_state() {
    let at = fails(
        "Component('A')\nComponent('A')",
        "plant already has an instance named A",
    );
    assert!(at.contains("plant.star:2:"), "{at}");
    let at = fails("x = undefined_name", "undefined_name");
    assert!(at.contains("plant.star:1:"), "{at}");
    assert_eq!(build("Component('A')").instances.len(), 2);
}

#[test]
fn invalid_declarations_fail_instead_of_silently_disappearing() {
    for (source, expected) in [
        ("Component('')", "must be nonempty"),
        ("Component('a/b')", "must be nonempty and contain no"),
        (
            "Component('X', ports = ['a', 'b'])",
            "ports must be a dictionary",
        ),
        (
            "Component('X', ports = {1: None})",
            "port names must be strings",
        ),
        ("Component('X', ports = {'a:b': None})", "port name"),
        (
            "Component('X', ports = {'a': 'net'})",
            "X port a: expected a net or a port; got string",
        ),
        (
            "Component('X', attributes = [1])",
            "attributes must be a dictionary",
        ),
        (
            "Component('X', attributes = {'f': float('nan')})",
            "must be JSON data or a quantity",
        ),
        (
            "Component('X', attributes = {'f': {1: 2}})",
            "must be JSON data",
        ),
        ("Component('X', part = {})", "extra named parameter"),
        ("Component('X', links = [])", "extra named parameter"),
        ("link('a', 'b')", "not found"),
        ("expose('x')", "expose is stated in a layout sheet"),
        ("mate(None, 'male')", "not found"),
        ("Layout()", "not found"),
        (
            "symbol('x', size = (1, 1), draw = [], anchors = {})",
            "not found",
        ),
    ] {
        fails(source, expected);
    }
}

#[test]
fn file_evaluation_and_missing_file_errors_are_supported() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/parts");
    let graph = evaluate(&fixtures.join("SolenoidValve.star")).unwrap();
    assert_eq!(graph.root, "SolenoidValve");
    assert_eq!(graph.ports.len(), 4);
    let error = evaluate(&fixtures.join("missing.star")).unwrap_err();
    assert!(error.diagnostic.message.contains("cannot read source"));
}

#[test]
fn a_quantity_is_recorded_in_the_unit_it_was_written_in() {
    let graph = build(
        r#"
Component("Q", attributes = {
    "r": kohm(14.7), "m": Mohm(1), "c": uF(2.2), "l": uH(4.7), "v": V(3.3), "i": mA(20),
    "p": W(600), "f": MHz(16), "t": percent(0.1), "same": kohm(1) == ohm(1000), "kind": ohm.kind,
})
"#,
    );
    let q = &graph.instance("plant/Q").unwrap().attributes;
    for (key, value, unit) in [
        ("r", json!(14.7), "kΩ"),
        ("m", json!(1), "MΩ"),
        ("c", json!(2.2), "µF"),
        ("l", json!(4.7), "µH"),
        ("v", json!(3.3), "V"),
        ("i", json!(20), "mA"),
        ("p", json!(600), "W"),
        ("f", json!(16), "MHz"),
        ("t", json!(0.1), "%"),
    ] {
        assert_eq!(q[key], json!({"value": value, "unit": unit}), "{key}");
    }
    // Never converted: a kilohm is not a thousand ohms here.
    assert_eq!(q["same"], false);
    assert_eq!(q["kind"], "resistance");
    fails("x = kohm('1')", "kohm expects a finite number");
    fails("x = nF(1, 2)", "nF takes one number");
}

#[test]
fn a_cabinet_rating_is_written_in_its_own_unit() {
    let graph = build(
        r#"
Component("Q", attributes = {
    "icu": kA(10), "power": kW(5.5), "transformer": VA(63), "big": kVA(1.6), "withstand": s(1),
    "pulse": ms(50), "ambient": degC(40), "torque": Nm(1.2), "let_through": A2s(1500),
})
"#,
    );
    let q = &graph.instance("plant/Q").unwrap().attributes;
    for (key, value, unit) in [
        ("icu", json!(10), "kA"),
        ("power", json!(5.5), "kW"),
        ("transformer", json!(63), "VA"),
        ("big", json!(1.6), "kVA"),
        ("withstand", json!(1), "s"),
        ("pulse", json!(50), "ms"),
        ("ambient", json!(40), "°C"),
        ("torque", json!(1.2), "N·m"),
        ("let_through", json!(1500), "A²s"),
    ] {
        assert_eq!(q[key], json!({"value": value, "unit": unit}), "{key}");
    }
}

#[test]
fn a_unit_reads_a_quantity_of_its_kind_as_a_number_of_it() {
    let graph = build(
        r#"
Component("Q", attributes = {
    "half": A.of(mA(500)), "ten": kA.of(A(10000)), "same": A.of(A(2.5)), "kw": kW.of(W(750)),
    "ms": ms.of(s(2)), "kept": mA(500),
})
"#,
    );
    let q = &graph.instance("plant/Q").unwrap().attributes;
    assert_eq!(q["half"], json!(0.5));
    assert_eq!(q["ten"], json!(10.0));
    assert_eq!(q["same"], json!(2.5));
    assert_eq!(q["kw"], json!(0.75));
    assert_eq!(q["ms"], json!(2000.0));
    // What it read is recorded as it was written.
    assert_eq!(q["kept"], json!({"value": 500, "unit": "mA"}));
    let at = fails(
        "x = A.of(V(24))",
        "A.of takes a current, such as A(1); 24 V is a voltage",
    );
    assert!(at.contains("plant.star:1"), "{at}");
    fails("x = A.of(3)", "A.of takes a quantity");
}

#[test]
fn a_unit_as_a_type_takes_every_quantity_of_its_kind_and_nothing_else() {
    let sheet = |value: &str| {
        format!(
            "load(\"@pf/components.star\", \"Attribute\", \"ComponentType\"); load(\"@pf/generics.star\", \"PART\")\n\
             R = ComponentType(\"t.R\", parent = PART, pins = [\"1\"], attributes = {{\"value\": Attribute(ohm, required = True)}})\n\
             R(\"R1\", value = {value})\n"
        )
    };
    let graph = build(&sheet("Mohm(1)"));
    assert_eq!(
        graph.instance("plant/R1").unwrap().attributes["value"],
        json!({"value": 1, "unit": "MΩ"})
    );
    let at = fails(
        &sheet("nF(100)"),
        "attribute value expects a quantity in mΩ or Ω or kΩ or MΩ; got 100 nF",
    );
    assert!(at.contains("plant.star:3"), "{at}");
    fails(&sheet("\"1k\""), "attribute value expects a quantity in");
    // A config takes the kind too.
    let config = |value: &str| {
        format!("\"\"\"A cell.\"\"\"\nv = config(\"v\", V, default = {value})\nComponent(\"X\", attributes = {{\"v\": v}})\n")
    };
    build(&config("mV(3300)"));
    fails(&config("mA(20)"), "config \"v\" expects voltage");
}
