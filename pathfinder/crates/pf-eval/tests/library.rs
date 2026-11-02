//! The standard library above the builtins: component types, cables and
//! connectors, the drawing helpers, and what a module states about itself.
use std::path::Path;

use pf_assemblies::{
    aspect, landings, mates, unverified, Mating, Outcome, Presentation, Requirements,
};
use pf_eval::{evaluate, evaluate_source, Evaluation, Level};
use pf_ir::Design;
use serde_json::json;

fn build(source: &str) -> Evaluation {
    evaluate_source("plant.star", source).unwrap_or_else(|error| panic!("{error}"))
}

fn fails(source: &str, expected: &str) -> String {
    let error = evaluate_source("plant.star", source).unwrap_err();
    assert!(
        error.diagnostic.message.contains(expected),
        "expected {expected:?} in: {error}"
    );
    error.diagnostic.at
}

fn net_of<'a>(design: &'a Design, port: &str) -> &'a str {
    &design.ports.iter().find(|p| p.id == port).unwrap().net
}

fn node_of(design: &Design, port: &str) -> Vec<String> {
    let nodes = design.nodes().unwrap();
    let node = nodes.iter().find(|n| n.ports.iter().any(|p| p == port));
    node.unwrap_or_else(|| panic!("no node holds {port}"))
        .ports
        .clone()
}

const DEVICE: &str = r#"
load("@pf/components.star", "ComponentType", "Pin", "Attribute")
Device = ComponentType("test.Device", pins = {
    "p": Pin("1", Net, required = True, doc = "Supply contact"),
    "n": Pin("2", Net),
    "spare": Pin("3", Net, optional = True),
    "service": Line,
}, attributes = {"rating": Attribute(int, default = 24)},
    nets = [["1", "2"]], part = Part(kind = "device"), part_attributes = {"rating": "rating"},
    datasheet = "https://example.com/device.pdf",
    doc = """A device.

    With two paragraphs.
    """)
source = Net("supply")
return_net = Net("return")
service = Line("service")
"#;

#[test]
fn a_component_type_is_one_record_and_each_instance_one_component() {
    let graph = build(&format!(
        "{DEVICE}\nDevice(\"D1\", p = source, n = return_net, service = service, tag = \"K-1\", purpose = \"Spare\")\n\
         Device(\"D2\", p = source, rating = 48)"
    ));
    assert_eq!(
        graph.instances.len(),
        3,
        "no wrapper assembly is introduced"
    );
    assert_eq!(
        graph.types["test.Device"],
        json!({
            "pins": {
                "1": {"domain": "electrical", "parameter": "p", "required": true, "doc": "Supply contact"},
                "2": {"domain": "electrical", "parameter": "n"},
                "3": {"domain": "electrical", "parameter": "spare", "optional": true},
                "service": {"domain": "fluidic"},
            },
            "nets": [["1", "2"]],
            "attributes": {"rating": {"type": "int", "default": 24, "required": false, "allowed": null, "doc": ""}},
            "datasheet": "https://example.com/device.pdf",
            "doc": "A device.\n\nWith two paragraphs.",
        })
    );
    let d1 = graph.instance("plant/D1").unwrap();
    assert_eq!(d1.ty.as_deref(), Some("test.Device"));
    assert_eq!(
        d1.attributes,
        serde_json::from_value(json!({"rating": 24, "tag": "K-1"})).unwrap()
    );
    assert_eq!(d1.aspects["part"], json!({"kind": "device", "rating": 24}));
    assert_eq!(d1.aspects["presentation"], json!({"purpose": "Spare"}));
    let d2 = graph.instance("plant/D2").unwrap();
    assert_eq!(d2.aspects["part"]["rating"], 48);
    assert!(!d2.aspects.contains_key("presentation"));
    // Ports carry the physical markings; the type's net joins them.
    let names: Vec<_> = graph
        .ports
        .iter()
        .filter(|p| p.instance == "plant/D1")
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(names, ["1", "2", "3", "service"]);
    assert_eq!(node_of(&graph, "plant/D1:1").len(), 4);
    // An omitted pin gets a net of its own, in its declared domain.
    assert_eq!(net_of(&graph, "plant/D2:service"), "plant/net:D2.service");
    assert_eq!(
        graph
            .ports
            .iter()
            .find(|p| p.id == "plant/D2:service")
            .unwrap()
            .domain,
        "fluidic"
    );
}

#[test]
fn named_parameters_produce_the_same_design_as_pin_maps() {
    let named = build(&format!(
        "{DEVICE}\nDevice(\"D\", p = source, n = return_net, service = service)"
    ));
    let physical = build(&format!(
        "{DEVICE}\nDevice(\"D\", pins = {{\"1\": source, \"2\": return_net, \"service\": service}})"
    ));
    assert_eq!(named, physical);
    let graph = build(&format!(
        r#"{DEVICE}
a = Device("A", p = source, spare = NotConnected())
b = Device("B", pins = {{"1": source}})
_same = None if a.p == a["1"] and a.n == a["2"] else fail("alias created a different net")
_fresh = None if a.n != b.n else fail("implicit nets leaked between instances")
_names = None if "p" in dir(a) and "n" in dir(a) else fail("aliases missing from discovery")
Component("Witness", pins = {{"p": a.p, "n": a.n, "physical": a["2"]}})
"#
    ));
    assert_eq!(graph.instances.len(), 4);
    assert_eq!(
        graph.instance("plant/A").unwrap().aspects["pf.not_connected"],
        json!(["3"])
    );
    assert!(!graph
        .instance("plant/B")
        .unwrap()
        .aspects
        .contains_key("pf.not_connected"));
}

#[test]
fn pin_parameters_reject_typos_conflicts_missing_connections_and_wrong_domains() {
    for (call, expected) in [
        ("Device(\"D\", pp = source)", "unknown parameter pp"),
        ("Device(\"D\")", "missing required pin p (physical 1)"),
        (
            "Device(\"D\", pins = {\"1\": None})",
            "missing required pin p",
        ),
        ("Device(\"D\", p = None)", "pin parameter p cannot be None"),
        (
            "Device(\"D\", p = source, n = None)",
            "pin parameter n cannot be None",
        ),
        ("Device(\"D\", p = service)", "pin 1 expects electrical"),
        (
            "Device(\"D\", p = source, service = source)",
            "pin service expects fluidic",
        ),
        (
            "Device(\"D\", pins = {\"1\": source}, p = source)",
            "supplied through both pins and p",
        ),
        ("Device(\"D\", pins = {\"p\": source})", "unknown pin p"),
        (
            "Device(\"D\", p = source, rating = \"bad\")",
            "attribute rating expects int",
        ),
        (
            "Device(\"D\", p = source, purpose = \" \")",
            "purpose must be a nonempty string",
        ),
        ("Device(\"D\", p = source, tag = 3)", "tag must be a string"),
    ] {
        let at = fails(&format!("{DEVICE}\n{call}"), expected);
        assert!(at.contains("plant.star:"), "{call}: {at}");
    }
    let load = "load(\"@pf/components.star\", \"ComponentType\", \"Pin\", \"Attribute\")\n";
    for (definition, expected) in [
        ("ComponentType(\"D\", pins = {\"p\": Pin(\"1\", Net), \"n\": Pin(\"1\", Net)})", "duplicate physical pin 1"),
        ("ComponentType(\"D\", pins = {\"p\": Pin(\"1\", Net), \"physical_p\": Pin(\"p\", Net)})", "shadows physical pin p"),
        ("ComponentType(\"D\", pins = {\"name\": Pin(\"1\", Net)})", "conflicting pin parameter name"),
        ("ComponentType(\"D\", pins = {\"a.b\": Pin(\"1\", Net)})", "conflicting pin parameter a.b"),
        ("ComponentType(\"D\", pins = {\"for\": Pin(\"1\", Net)})", "conflicting pin parameter for"),
        ("ComponentType(\"D\", pins = {\"rating\": Pin(\"1\", Net)}, attributes = {\"rating\": Attribute(int)})", "conflicting pin parameter rating"),
        ("Pin(\"\", Net)", "nonempty physical marking"),
        ("Pin(\"1\", int)", "domain must be Net or Line"),
        ("Pin(\"1\", Net, required = 1)", "must be bool"),
        ("Pin(\"1\", Net, required = True, optional = True)", "both required and optional"),
        ("ComponentType(\"D\", pins = {\"a\": Net, \"b\": Line}, nets = [[\"a\", \"b\"]])", "a net cannot cross domains"),
        ("ComponentType(\"D\", pins = {\"a\": Net, \"b\": Net}, nets = [[\"a\", \"z\"]])", "names pin \"z\", which the type does not declare"),
        ("ComponentType(\"D\", pins = {\"a\": Net, \"b\": Net}, nets = [[\"a\"]])", "a net joins at least two pins"),
        ("ComponentType(\"D\", pins = {\"a\": Net, \"b\": Net, \"c\": Net}, nets = [[\"a\", \"b\"], [\"b\", \"c\"]])", "is on two nets"),
        ("ComponentType(\"D\", pins = {\"a\": Net, \"b\": Net}, nets = [{\"ports\": [\"a\", \"b\"], \"when\": 1}])", "a condition is energised(...), state(...)"),
        ("ComponentType(\"D\", pins = {\"a\": Net}, links = [])", "extra named parameter"),
        ("ComponentType(\"D\", pins = {}, attributes = {\"tag\": Attribute(str)})", "reserved component attribute: tag"),
        ("ComponentType(\"D\", pins = {}, attributes = {\"n\": Attribute(int, default = \"x\")})", "attribute default does not match int"),
        ("ComponentType(\"D\", pins = {}, datasheet = \"ftp://x\")", "datasheet must be an HTTP(S) URL"),
        ("ComponentType(\"D\", pins = {}, part_attributes = {\"a\": \"a\"})", "part_attributes requires a part dictionary"),
        ("ComponentType(\"D\", pins = {}, aspects = {\"cooling\": {}})", "needs a namespaced name"),
        ("ComponentType(\" \", pins = {})", "component type needs a name"),
    ] {
        fails(&format!("{load}{definition}"), expected);
    }
}

#[test]
fn a_type_carries_its_drawings_once_and_an_instance_references_them() {
    let graph = build(
        r#"
load("@pf/components.star", "ComponentType", "Pin")
load("@pf/drawing.star", "symbol", "representation")
load("@pf/symbols.star", "Valve", "Coil")
face = representation("test.face", kind = "mating-face", size = (10, 10),
    draw = [{"d": "M 0 0 L 10 0 L 10 10 L 0 10 Z", "fill": "surface"}, "M 1 1 L 2 2"],
    regions = {"1": {"circle": (3, 5, 2)}, "two": {"contact": "2", "rect": (6, 3, 3, 4), "label": "B"}},
    landmarks = {"key": {"label": "Key", "at": (5, 0)}}, source = "authored")
V = ComponentType("test.Valve", pins = {"a": Line, "b": Line, "1": Net, "2": Net},
    symbol = {"fluidic": Valve, "electrical": Coil(A1 = "1", A2 = "2")}, representations = [face])
V("V1")
V("V2")
Box = symbol("test.box", size = (10, 10), draw = ["M 0 0 L 10 10"], anchors = {"in": (0, 5)}, doc = "A box.")
Presentation(kind = "skid", symbol = Box(**{"in": "feed"}))
"#,
    );
    let record = &graph.types["test.Valve"];
    assert_eq!(
        record["symbols"]["pf.valve"]["anchors"],
        json!({"a": [0, 28], "b": [120, 28]})
    );
    assert_eq!(record["symbols"]["pf.coil"]["id"], "pf.coil");
    let view = &record["representations"]["test.face"];
    assert_eq!(view["kind"], "mating-face");
    assert_eq!(view["label"], "Mating face");
    assert_eq!(
        view["draw"],
        json!([{"d": "M 0 0 L 10 0 L 10 10 L 0 10 Z", "fill": "surface"}, {"d": "M 1 1 L 2 2"}])
    );
    assert_eq!(
        view["regions"],
        json!([{"id": "1", "contact": "1", "shape": "circle", "cx": 3, "cy": 5, "r": 2},
               {"id": "two", "contact": "2", "shape": "rect", "x": 6, "y": 3, "width": 3, "height": 4, "label": "B"}])
    );
    // The instance says which drawings it uses and how anchors are bound;
    // the geometry is the type's, written once.
    for path in ["plant/V1", "plant/V2"] {
        let shown: Presentation = aspect(graph.instance(path).unwrap(), "presentation")
            .unwrap()
            .unwrap();
        assert_eq!(shown.symbol["fluidic"].name, "pf.valve");
        assert!(shown.symbol["fluidic"].definition.is_none());
        assert_eq!(shown.symbol["electrical"].anchors["A1"], "1");
        assert_eq!(shown.representations, ["test.face"]);
    }
    // A module has no type record of its own to hold a drawing, so it
    // carries the definition with the use.
    let root: Presentation = aspect(graph.instance("plant").unwrap(), "presentation")
        .unwrap()
        .unwrap();
    assert_eq!(root.symbol["default"].anchors["in"], "feed");
    assert_eq!(
        root.symbol["default"].definition.as_ref().unwrap()["doc"],
        "A box."
    );

    let load = "load(\"@pf/components.star\", \"ComponentType\")\nload(\"@pf/drawing.star\", \"symbol\", \"representation\")\nload(\"@pf/symbols.star\", \"Valve\")\n";
    for (source, expected) in [
        ("ComponentType(\"T\", pins = {\"x\": Net}, symbol = Valve(a = \"y\"))", "binds anchor a to \"y\", which is not one of this component's pins"),
        ("Valve(c = \"x\")", "pf.valve has no anchor \"c\"; it declares a, b"),
        ("Valve(a = 1)", "must be bound to a contact name"),
        ("ComponentType(\"T\", pins = {\"x\": Net}, symbol = {\"thermal\": Valve})", "unknown symbol view \"thermal\""),
        ("ComponentType(\"T\", pins = {\"x\": Net}, symbol = 3)", "symbol must be a symbol() value"),
        ("symbol(\"a b\", size = (1, 1), draw = [\"M 0 0\"], anchors = {})", "symbol name must be"),
        ("symbol(\"s\", size = (0, 1), draw = [\"M 0 0\"], anchors = {})", "symbol width must be 0 to 2000"),
        ("symbol(\"s\", size = (1, 1), draw = [], anchors = {})", "draw needs 1 to 64 paths"),
        ("symbol(\"s\", size = (1, 1), draw = [{\"d\": \"M 0 0\", \"fill\": \"red\"}], anchors = {})", "unknown fill \"red\""),
        ("symbol(\"s\", size = (1, 1), draw = [\"M 0 0\"], anchors = {\"a\": (2, 0)})", "anchor a lies outside"),
        ("symbol(\"s\", size = (1, 1), draw = [\"M 0 0\"], anchors = {}, doc = \" \")", "symbol doc must not be empty"),
        ("representation(\"r\", kind = \"photo\", size = (1, 1), draw = [\"M 0 0\"])", "unknown view kind \"photo\""),
        ("representation(\"r\", kind = \"footprint\", size = (1, 1), draw = [\"M 0 0\"], regions = {\"1\": {}})", "needs exactly one of circle or rect"),
        ("representation(\"r\", kind = \"footprint\", size = (1, 1), draw = [\"M 0 0\"], regions = {\"1\": {\"circle\": (0, 0, 1), \"side\": 1}})", "undeclared field \"side\""),
        ("representation(\"r\", kind = \"footprint\", size = (1, 1), draw = [\"M 0 0\"], landmarks = {\"k\": {\"label\": \"K\", \"at\": (2, 2)}})", "landmark k lies outside the view"),
        ("v = representation(\"r\", kind = \"footprint\", size = (1, 1), draw = [\"M 0 0\"])\nComponentType(\"T\", pins = {}, representations = [v, v])", "is attached to this component twice"),
    ] {
        fails(&format!("{load}{source}"), expected);
    }
}

const FIELD: &str = r#"
load("@pf/generics.star", "Cable", "Connector")
Field = interface(loop_p = Net, loop_n = Net, rtd_p = Net)
PINS = {"loop_p": "1", "loop_n": "2", "rtd_p": "3"}
face = Field()
back = Field()
far = Field()
"#;

#[test]
fn a_generic_cable_is_a_module_of_core_components() {
    let graph = build(&format!(
        "{FIELD}\nCable(\"W1\", ITF = Field, A = back, B = far, length = mm(1800), core_map = PINS,\n    core_colours = {{\"1\": \"WH\", \"2\": \"BN\", \"3\": \"GN\"}}, tag = \"W-1\")"
    ));
    let cable = graph.instance("plant/W1").unwrap();
    assert_eq!(cable.ty.as_deref(), Some("@pf/Cable.star"));
    assert_eq!(
        cable.attributes["length"],
        json!({"value": 1800, "unit": "mm"})
    );
    assert_eq!(cable.attributes["tag"], "W-1");
    assert_eq!(cable.aspects["part"]["kind"], "cable");
    assert_eq!(cable.aspects["part"]["spec"]["cores"], 3);
    assert!(cable.aspects["part"]["spec"].get("colour_scheme").is_none());
    assert_eq!(
        cable.aspects["presentation"],
        json!({"kind": "cable", "purpose": "3 cores, PUR jacket"})
    );
    // The cable's io is the caller's nets: nothing of its own is in between.
    assert_eq!(cable.io["A.loop_p"], "plant/net:back.loop_p");
    assert_eq!(cable.io["B.rtd_p"], "plant/net:far.rtd_p");
    // A core is named by its allocation and carries its own identity.
    let core = graph.instance("plant/W1/2").unwrap();
    assert_eq!(core.ty.as_deref(), Some("pf.Core"));
    assert_eq!(
        core.attributes,
        serde_json::from_value(
            json!({"colour": "BN", "gauge": {"value": 0.5, "unit": "mm2"},
            "circuit": "loop_n", "length": {"value": 1800, "unit": "mm"}})
        )
        .unwrap()
    );
    assert_eq!(net_of(&graph, "plant/W1/2:a"), "plant/net:back.loop_n");
    assert_eq!(
        node_of(&graph, "plant/W1/2:a"),
        ["plant/W1/2:a", "plant/W1/2:b"]
    );
    assert_eq!(graph.types["pf.Core"]["nets"], json!([["a", "b"]]));

    // With no allocation a core is named after its circuit, and a cable with
    // no stated colours names the scheme it borrowed.
    let graph = build(&format!("{FIELD}\nCable(\"W1\", ITF = Field, A = back, B = far, shield = \"braid\", aS = Net(\"pe\"))"));
    let cores: Vec<_> = graph
        .instances
        .iter()
        .filter(|i| i.path.starts_with("plant/W1/"))
        .map(|i| i.name())
        .collect();
    assert_eq!(cores, ["S", "loop_n", "loop_p", "rtd_p"]);
    assert_eq!(
        graph.instance("plant/W1").unwrap().aspects["part"]["spec"]["colour_scheme"],
        "DIN 47100"
    );
    assert_eq!(
        graph.instance("plant/W1/loop_p").unwrap().attributes["colour"],
        "WH"
    );
    // The screen is one more conductor, with ends of its own.
    let screen = graph.instance("plant/W1/S").unwrap();
    assert_eq!(screen.ty.as_deref(), Some("pf.Screen"));
    assert_eq!(screen.attributes["layers"], json!(["braid"]));
    assert_eq!(net_of(&graph, "plant/W1/S:a"), "plant/net:pe");
    assert_eq!(net_of(&graph, "plant/W1/S:b"), "plant/net:W1.bS");

    for (call, expected) in [
        (
            "Cable(\"W\", ITF = Field, A = back, B = far, core_map = PINS)",
            "allocated cable needs core_colours for every physical core",
        ),
        (
            "Cable(\"W\", ITF = Field, A = back, B = far, core_colours = {})",
            "core_colours requires core_map",
        ),
        (
            "Cable(\"W\", ITF = Field, A = back, B = far, core_map = {\"loop_p\": \"1\"})",
            "allocation must cover every interface field exactly once",
        ),
        (
            "Cable(\"W\", ITF = Field, A = back, B = far, colours = [\"XX\", \"WH\", \"BN\"])",
            "XX",
        ),
        (
            "Cable(\"W\", ITF = Field, A = back, B = Net(\"x\"))",
            "interface mismatch for B of W",
        ),
        (
            "Cable(\"W\", ITF = Field, A = back, B = far, shield = \"lead\")",
            "shield must be braid, foil, or None",
        ),
        (
            "Cable(\"W\", ITF = Field, A = back, B = far, aS = Net(\"pe\"))",
            "this cable has none",
        ),
    ] {
        fails(&format!("{FIELD}\n{call}"), expected);
    }
}

#[test]
fn a_connector_is_one_component_with_a_net_per_contact_and_mates_by_wiring() {
    let graph = build(&format!(
        "{FIELD}\nx10 = Connector(\"X10\", ITF = Field, face = face, back = back, gender = \"female\", pinout = PINS)\n\
         Connector(\"X1\", ITF = Field, face = face, back = far, gender = \"male\", pinout = PINS, tag = \"P1\")\n\
         Component(\"K\", pins = {{\"a\": x10.back[\"3\"], \"b\": x10[\"face.1\"]}})"
    ));
    let x10 = graph.instance("plant/X10").unwrap();
    assert_eq!(x10.ty.as_deref(), Some("pf.Connector"));
    assert_eq!(x10.attributes["gender"], "female");
    assert_eq!(
        x10.aspects["part"],
        json!({"kind": "connector", "gender": "female"})
    );
    assert_eq!(graph.instance("plant/X1").unwrap().attributes["tag"], "P1");
    let mating: Mating = aspect(x10, "mating").unwrap().unwrap();
    assert_eq!(mating.faces[0].ports, ["face.1", "face.2", "face.3"]);
    assert_eq!(mating.faces[0].pinout["rtd_p"], "3");
    let own: Vec<_> = graph
        .nets
        .iter()
        .filter(|n| n.owner == "plant/X10")
        .collect();
    assert_eq!(own.len(), 3);
    assert_eq!(own[2].id, "plant/X10/net:3");
    assert_eq!(own[2].ports, ["plant/X10:face.3", "plant/X10:back.3"]);
    assert_eq!(net_of(&graph, "plant/K:a"), "plant/net:back.rtd_p");
    // The symbol was drawn for this instance, so it travels with it.
    let shown: Presentation = aspect(x10, "presentation").unwrap().unwrap();
    assert_eq!(shown.symbol["default"].name, "pf.connector.female.3");
    assert_eq!(shown.symbol["default"].anchors["back3"], "back.3");
    assert!(shown.symbol["default"].definition.is_some());
    // No mate() call: two faces on the same nets are a pair.
    let pairs = mates(&graph).unwrap();
    assert_eq!(pairs.len(), 1);
    assert_eq!(pairs[0].connectors, ["plant/X1", "plant/X10"]);
    assert_eq!(pairs[0].nets.len(), 3);
    // One circuit through the pair: both contacts and what is behind them.
    assert_eq!(node_of(&graph, "plant/X10:face.3").len(), 5);

    for (call, expected) in [
        ("Connector(\"X\", ITF = Field, face = face, back = back, gender = \"plug\")", "connector gender must be male or female"),
        ("Connector(\"X\", ITF = Field, face = Net(\"n\"), back = back, gender = \"male\")", "interface mismatch for face of X"),
        ("Connector(\"X\", ITF = Field, face = face, back = back, gender = \"male\", pinout = {\"loop_p\": \"1\", \"loop_n\": \"1\", \"rtd_p\": \"2\"})", "duplicate physical designation: 1"),
    ] {
        fails(&format!("{FIELD}\n{call}"), expected);
    }
}

const CABLES: &str = r#"
load("@pf/harness.star", "CableType", "Core")
Pair = CableType("test.Pair", pin_names = {"a1": "A.1", "a2": "A.2", "b1": "B.1", "b2": "B.2", "aS": "A.S", "bS": "B.S"},
    cores = {"1": Core("WHBU", awg(24)), "2": Core("BUWH", awg(24), insulation = mm(1.2))},
    pairs = {"P1": ["1", "2"]},
    screens = {"S": {"cores": ["1", "2"], "layers": ["foil"], "drain": "D", "drain_gauge": awg(24)}},
    jacket = "PVC", part = {"manufacturer": "Acme", "mpn": "P-2"}, datasheet = "https://example.com/p2.pdf")
Wire = CableType("test.Wire", cores = {"1": Core("RD", mm2(0.5), insulation = mm(1.6))}, part = {"kind": "wire"})
x = Component("X", pins = {"1": None, "2": None, "pe": None})
"#;

#[test]
fn a_cable_product_is_a_module_of_cores_with_its_screen_and_drain_on_one_junction() {
    let graph = build(&format!(
        "{CABLES}\nw = Pair(\"W1\", length = mm(2500), a1 = x[\"1\"], b2 = x[\"2\"], aS = x.pe)\n\
         Component(\"Y\", pins = {{\"far\": w.B[\"1\"], \"screen\": w.B.S}})"
    ));
    let cable = graph.instance("plant/W1").unwrap();
    assert_eq!(cable.aspects["part"]["type"], "test.Pair");
    assert_eq!(cable.aspects["part"]["mpn"], "P-2");
    assert_eq!(
        cable.aspects["part"]["datasheet"],
        "https://example.com/p2.pdf"
    );
    assert_eq!(
        cable.aspects["presentation"]["purpose"],
        "2 cores, screened, PVC jacket"
    );
    let children: Vec<_> = graph
        .instances
        .iter()
        .filter(|i| i.path.starts_with("plant/W1/"))
        .map(|i| i.name())
        .collect();
    assert_eq!(children, ["1", "2", "D", "S"]);
    let core = graph.instance("plant/W1/2").unwrap();
    assert_eq!(core.attributes["pair"], "P1");
    assert_eq!(
        core.attributes["insulation"],
        json!({"value": 1.2, "unit": "mm"})
    );
    assert_eq!(
        core.attributes["gauge"],
        json!({"value": 24, "unit": "AWG"})
    );
    let drain = graph.instance("plant/W1/D").unwrap();
    assert_eq!(drain.ty.as_deref(), Some("pf.Core"));
    assert_eq!(
        (&drain.attributes["colour"], &drain.attributes["shield"]),
        (&json!("SN"), &json!("S"))
    );
    // Landing the drain is landing the screen end: both are on that net.
    assert_eq!(net_of(&graph, "plant/W1/S:a"), "plant/net:X.pe");
    assert_eq!(net_of(&graph, "plant/W1/D:a"), "plant/net:X.pe");
    // The far end of the screen is at earth potential and landed on nothing
    // but what the sheet put there.
    let earth = node_of(&graph, "plant/X:pe");
    assert_eq!(
        earth,
        [
            "plant/W1/D:a",
            "plant/W1/D:b",
            "plant/W1/S:a",
            "plant/W1/S:b",
            "plant/X:pe",
            "plant/Y:screen"
        ]
    );
    // An end nobody landed still has a net, named after the cable and the end.
    assert_eq!(net_of(&graph, "plant/W1/2:a"), "plant/net:W1.A.2");
    assert_eq!(net_of(&graph, "plant/Y:far"), "plant/net:W1.B.1");
    // The pairs are insulated from each other.
    assert_eq!(
        node_of(&graph, "plant/X:1"),
        ["plant/W1/1:a", "plant/W1/1:b", "plant/X:1", "plant/Y:far"]
    );

    // A conductor end with no parameter is reached by its physical name.
    let graph = build(&format!(
        "{CABLES}\nPair(\"W1\", length = mm(10), pins = {{\"A.1\": x[\"1\"]}})"
    ));
    assert_eq!(net_of(&graph, "plant/W1/1:a"), "plant/net:X.1");

    for (call, expected) in [
        ("Pair(\"W\", a1 = x[\"1\"])", "length must be positive mm"),
        ("Pair(\"W\", length = mm(0))", "length must be positive mm"),
        ("Pair(\"W\", length = mm(1), aD = x.pe)", "unknown parameter aD; expected a1, a2, aS, b1, b2, bS"),
        ("Pair(\"W\", length = mm(1), pins = {\"A.D\": x.pe})", "unknown conductor end A.D"),
        ("Pair(\"W\", length = mm(1), pins = {\"A.1\": x.pe}, a1 = x.pe)", "supplied through both pins and a1"),
        ("CableType(\"T\", cores = {})", "a cable needs at least one core"),
        ("CableType(\"T\", cores = {\"1\": Core(\"RD\", mm2(1))}, pairs = {\"P\": [\"1\", \"1\"]})", "two distinct cores"),
        ("CableType(\"T\", cores = {\"1\": Core(\"RD\", mm2(1)), \"2\": Core(\"BK\", mm2(1))}, screens = {\"S\": {\"cores\": [\"9\"], \"layers\": [\"foil\"]}})", "must identify the cores it encloses"),
        ("CableType(\"T\", cores = {\"1\": Core(\"RD\", mm2(1)), \"2\": Core(\"BK\", mm2(1))}, screens = {\"S\": {\"cores\": [\"1\"], \"layers\": [\"paper\"]}})", "screen layers must be foil or braid"),
        ("CableType(\"T\", cores = {\"1\": Core(\"RD\", mm2(1)), \"2\": Core(\"BK\", mm2(1))}, pin_names = {\"x\": \"A.9\"})", "unknown conductor end"),
        ("CableType(\"T\", cores = {\"1\": Core(\"RD\", mm2(1)), \"S\": Core(\"BK\", mm2(1))}, screens = {\"S\": {\"cores\": [\"1\"], \"layers\": [\"foil\"]}})", "duplicate cable conductor: S"),
        ("Core(\"RD\", mm(1))", "core gauge must be positive mm2 or a valid AWG size"),
        ("Core(\"??\", mm2(1))", "??"),
    ] {
        fails(&format!("{CABLES}\n{call}"), expected);
    }
}

#[test]
fn a_single_wire_is_one_component_with_one_net() {
    let graph = build(&format!("{CABLES}\nw = Wire(\"W5\", a = x[\"1\"], b = x[\"2\"], length = mm(900), tag = \"5\")\nWire(\"W6\", length = mm(100))"));
    let wire = graph.instance("plant/W5").unwrap();
    assert_eq!(wire.kind, pf_ir::InstanceKind::Component);
    assert_eq!(wire.ty.as_deref(), Some("test.Wire"));
    assert_eq!(
        wire.attributes,
        serde_json::from_value(json!({"colour": "RD", "gauge": {"value": 0.5, "unit": "mm2"},
            "insulation": {"value": 1.6, "unit": "mm"}, "length": {"value": 900, "unit": "mm"}, "tag": "5"}))
        .unwrap()
    );
    assert_eq!(wire.aspects["part"]["kind"], "wire");
    assert_eq!(
        node_of(&graph, "plant/W5:a"),
        ["plant/W5:a", "plant/W5:b", "plant/X:1", "plant/X:2"]
    );
    assert_eq!(net_of(&graph, "plant/W6:b"), "plant/net:W6.b");
    fails(
        &format!("{CABLES}\nWire(\"W\", length = mm(1), colour = \"BK\")"),
        "extra named parameter",
    );
    fails(&format!("{CABLES}\nCableType(\"T\", cores = {{\"1\": Core(\"RD\", mm2(1))}}, pin_names = {{\"x\": \"A.1\"}})"), "it takes no pin_names");
}

#[test]
fn a_module_states_requirements_and_nobody_passes_one_unchecked() {
    let graph = build(&format!(
        "{CABLES}\nw = Wire(\"W1\", a = x[\"1\"], length = mm(10))\n\
         require(\"max-length\", at = [w, [x]], limit = mm(5000))\nrequire(\"isolated\", at = [x[\"1\"], x[\"2\"].net])\n\
         require(\"voltage-drop\", at = w, max_percent = 3)"
    ));
    let stated: Requirements = aspect(graph.instance("plant").unwrap(), "requirements")
        .unwrap()
        .unwrap();
    assert_eq!(stated.0.len(), 3);
    assert_eq!(stated.0[0].at, ["plant/W1", "plant/X"]);
    assert_eq!(
        stated.0[0].params["limit"],
        json!({"value": 5000, "unit": "mm"})
    );
    assert_eq!(stated.0[1].at, ["plant/X:1", "plant/net:X.2"]);
    assert!(stated.0[1].params.is_empty());
    // No check engine is part of the evaluator, so every one is open.
    let findings = unverified(&graph, &[]).unwrap();
    assert_eq!(findings.len(), 3);
    assert!(findings.iter().all(|f| f.outcome == Outcome::Insufficient));
    for (call, expected) in [
        ("require(\" \", at = x)", "require needs a check name"),
        (
            "require(\"c\", at = [])",
            "require needs at least one subject",
        ),
        (
            "require(\"c\", at = \"plant/X\")",
            "takes components, modules, ports, port groups, or nets; got string",
        ),
    ] {
        fails(&format!("{CABLES}\n{call}"), expected);
    }
}

#[test]
fn the_mating_helpers_write_the_aspect_and_drop_what_the_contact_net_already_says() {
    let graph = build(
        r#"
load("@pf/components.star", "ComponentType", "Pin")
load("@pf/specs.star", "Form", "Landing", "Mating", "UNLIMITED", "face_id")
def housing(role, key):
    return ComponentType("test.H.%s.%s" % (role, key),
        pins = {"face1": Pin("face.1", Net), "back1": Pin("back.1", Net)},
        nets = [{"name": "1", "ports": ["face.1", "back.1"]}],
        mating = Mating(face = ["face.1"], family = "demo", role = role, key = key, cavities = ["1"],
            mates_with = [face_id("demo", "receptacle" if role == "plug" else "plug", key)],
            correspondence = {"1": "1"}),
        landing = {"back1": Landing(gauge = [mm2(0.5), (awg(24), awg(20))], insulation = (mm(1.3), mm(2.1)),
            forms = [Form("crimp")])})
m = Net()
housing("plug", "B")("X3", face1 = m)
housing("receptacle", "A")("X4", face1 = m)
"#,
    );
    let mating: Mating = aspect(graph.instance("plant/X3").unwrap(), "mating")
        .unwrap()
        .unwrap();
    let face = &mating.faces[0];
    assert_eq!(face.id().as_deref(), Some("demo/plug/B"));
    assert_eq!(face.mates_with, ["demo/receptacle/B"]);
    // What the contact takes is the type's, on the pin behind the cavity,
    // under its physical name.
    let tables = landings(&graph).unwrap();
    let landing = &tables["test.H.plug.B"]["back.1"];
    assert_eq!(landing.gauge.len(), 2);
    assert_eq!(landing.gauge[1].to_string(), "24–20 AWG");
    assert_eq!(landing.forms[0].termination, "crimp");

    // Different keys, and still a pair as wired: fit is a finding, not a rule.
    assert_eq!(mates(&graph).unwrap().len(), 1);
    let load = "load(\"@pf/specs.star\", \"Form\", \"Landing\", \"Mating\", \"face_id\")\nload(\"@pf/components.star\", \"ComponentType\")\n";
    for (source, expected) in [
        ("Mating(face = [])", "needs the list of pins that mate"),
        ("Mating(face = [\"a\", \"a\"])", "on the mating face twice"),
        (
            "Mating(face = [\"a\"], role = \"socket\")",
            "housing role must be one of",
        ),
        (
            "Mating(face = [\"a\"], gender = \"plug\")",
            "connector gender must be male or female",
        ),
        (
            "Mating(face = [\"a\", \"b\"], cavities = [\"1\"])",
            "one cavity per pin",
        ),
        (
            "Mating(face = [\"a\"], cavities = [\"1\"], contacts = {})",
            "extra named parameter",
        ),
        (
            "Mating(face = [\"a\"], terminations = {})",
            "extra named parameter",
        ),
        ("Landing(insulation = (mm(2), mm(1)))", "smallest first"),
        (
            "Landing(gauge = [(mm2(1), awg(20))])",
            "a range is in one unit",
        ),
        ("Form(\"glue\")", "termination must be one of"),
        (
            "ComponentType(\"t\", pins = {\"a\": Net}, landing = {\"b\": Landing()})",
            "landing names pin b, which the type does not have",
        ),
        (
            "face_id(\"demo\", \"socket\")",
            "housing role must be one of",
        ),
    ] {
        fails(&format!("{load}{source}"), expected);
    }
}

#[test]
fn rejection_fixtures_keep_diagnostics_and_source_locations() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/reject");
    for (file, message, site) in [
        (
            "interface-mismatch.star",
            "interface mismatch",
            "interface-mismatch.star:3:",
        ),
        (
            "cross-domain.star",
            "cannot join fluidic pin",
            "cross-domain.star:3:",
        ),
        (
            "connector-interface.star",
            "interface mismatch",
            "connector-interface.star:3:",
        ),
        (
            "unknown-argument.star",
            "unknown io/config argument",
            "unknown-argument.star:3:",
        ),
        (
            "missing-config.star",
            "missing required config",
            "missing-config.star:1:",
        ),
        (
            "representation-contact.star",
            "not one of this component's pins",
            "representation-contact.star:8:",
        ),
        (
            "representation-geometry.star",
            "inside the view's own",
            "representation-geometry.star:4:",
        ),
        (
            "representation-units.star",
            "unsupported view units",
            "representation-units.star:4:",
        ),
    ] {
        let error = evaluate(&root.join(file)).unwrap_err();
        assert!(
            error.diagnostic.message.contains(message),
            "{file}: {error}"
        );
        assert!(error.diagnostic.at.contains(site), "{file}: {error}");
        assert_eq!(error.diagnostic.level, Level::Error);
    }
}

#[test]
fn a_boundary_with_several_ports_inside_is_a_set_and_the_plug_is_the_one_that_mates() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/endpoints/plant.star");
    let graph = evaluate(&path).unwrap();
    let boundaries = graph.boundaries().unwrap();
    let board: Vec<_> = boundaries
        .iter()
        .filter(|b| b.module == "plant/CAB/PCB")
        .collect();
    assert_eq!(board.len(), 2);
    assert_eq!(board[1].field, "field.p");
    assert_eq!(board[1].net, "plant/net:external.p");
    assert_eq!(board[1].inside, ["plant/CAB/PCB/J1:1"]);
    // The cabinet re-declares the same io: its boundary is the same ports,
    // with no declaration and no re-export rule.
    let cabinet = boundaries
        .iter()
        .find(|b| b.module == "plant/CAB" && b.field == "field.p")
        .unwrap();
    assert_eq!(cabinet.inside, board[1].inside);
    assert!(cabinet.outside.is_empty());
}

#[test]
fn a_relay_contact_and_a_valve_seat_are_nets_with_a_condition() {
    let graph = build(
        r#"
load("@pf/components.star", "ComponentType")
load("@pf/conditions.star", "Not", "energised", "state")
Relay = ComponentType("test.Relay", pins = {"A1": Net, "A2": Net, "11": Net, "12": Net, "14": Net},
    nets = [{"name": "nc", "ports": ["11", "12"], "when": Not(energised("A1", "A2"))},
            {"name": "no", "ports": ["11", "14"], "when": energised("A1", "A2")}])
Valve = ComponentType("test.Valve", pins = {"a": Line, "b": Line}, states = {"open": True},
    nets = [{"name": "seat", "ports": ["a", "b"], "when": state("open")}])
Relay("K12")
Valve("HV-1")
Valve("HV-2", open = False)
"#,
    );
    let net = |id: &str| graph.nets.iter().find(|n| n.id == id).unwrap();
    // The common contact is on both contacts' nets, each with a condition.
    assert_eq!(
        net("plant/K12/net:nc").when,
        Some(json!({"not": {"energised": ["A1", "A2"]}}))
    );
    assert_eq!(
        net("plant/K12/net:no").ports,
        ["plant/K12:11", "plant/K12:14"]
    );
    // A declared state is an attribute an instance sets, as fitted.
    assert_eq!(
        graph.instance("plant/HV-1").unwrap().attributes["open"],
        json!(true)
    );
    assert_eq!(
        graph.instance("plant/HV-2").unwrap().attributes["open"],
        json!(false)
    );
    assert_eq!(graph.types["test.Valve"]["states"], json!(["open"]));
    let load = "load(\"@pf/components.star\", \"ComponentType\")\nload(\"@pf/conditions.star\", \"energised\", \"state\")\n";
    for (source, expected) in [
        (
            "ComponentType(\"t\", pins = {\"a\": Net, \"b\": Net, \"c\": Net}, nets = [[\"a\", \"b\"], [\"a\", \"c\"]])",
            "pin \"a\" is on two nets without a condition",
        ),
        (
            "ComponentType(\"t\", pins = {\"a\": Net, \"b\": Net}, nets = [{\"ports\": [\"a\", \"b\"], \"when\": energised(\"a\", \"x\")}])",
            "energised names the two pins of a coil the type declares",
        ),
        (
            "ComponentType(\"t\", pins = {\"a\": Net, \"b\": Net}, nets = [{\"ports\": [\"a\", \"b\"], \"when\": state(\"open\")}])",
            "state \"open\" is not one of the type's states",
        ),
        (
            "ComponentType(\"t\", pins = {\"a\": Net}, states = {\"open\": \"yes\"})",
            "states maps a state's name to its as-shipped value",
        ),
    ] {
        fails(&format!("{load}{source}"), expected);
    }
}
