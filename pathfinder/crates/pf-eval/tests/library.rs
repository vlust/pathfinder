//! The standard library above the builtins: component types, cables and
//! connectors, the drawing helpers, and what a module states about itself.
use std::path::Path;

use pf_aspects::{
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

static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A plant of two sheets: `schematic`, and its layout sheet `layout`,
/// which is in the schematic's scope.
fn sheets(schematic: &str, layout: &str) -> Result<Evaluation, pf_eval::EvalError> {
    // Under the workspace, where the libraries `@hardware` names are found.
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "pf-library-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("plant.star"), schematic).unwrap();
    std::fs::write(root.join("plant.layout.star"), layout).unwrap();
    let built = evaluate(&root.join("plant.star"));
    std::fs::remove_dir_all(&root).unwrap();
    built
}

fn built(schematic: &str, layout: &str) -> Evaluation {
    sheets(schematic, layout).unwrap_or_else(|error| panic!("{error}"))
}

/// The error the layout sheet stops at, checked to say `expected`; where.
fn layout_fails(schematic: &str, layout: &str, expected: &str) -> String {
    let error = sheets(schematic, layout).unwrap_err();
    assert!(
        error.diagnostic.message.contains(expected),
        "expected {expected:?} in: {error}"
    );
    error.diagnostic.at
}

fn net_of<'a>(design: &'a Design, port: &str) -> &'a str {
    &design.ports.iter().find(|p| p.id == port).unwrap().net
}

fn connection<'a>(design: &'a Design, id: &str) -> &'a pf_ir::Connection {
    (design.connections.iter())
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("no connection {id}"))
}

fn node_of(design: &Design, port: &str) -> Vec<String> {
    let nodes = design.nodes().unwrap();
    let node = nodes.iter().find(|n| n.ports.iter().any(|p| p == port));
    node.unwrap_or_else(|| panic!("no node holds {port}"))
        .ports
        .clone()
}

const DEVICE: &str = r#"
load("@pf/components.star", "ComponentType", "Pin", "Attribute"); load("@pf/generics.star", "PART")
Device = ComponentType("test.Device", parent = PART, pins = {
    "p": Pin("1", required = True, doc = "Supply pin"),
    "n": "2",
    "spare": Pin("3", optional = True),
}, ports = ["service"], attributes = {"rating": Attribute(int, default = 24)},
    nets = [["1", "2"]],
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
    assert_eq!(graph.instances.len(), 3, "no wrapper module is introduced");
    let device = &graph.types["test.Device"];
    assert_eq!(
        device["ports"],
        json!({
            "1": {"domain": "electrical", "parameter": "p", "required": true, "doc": "Supply pin"},
            "2": {"domain": "electrical", "parameter": "n"},
            "3": {"domain": "electrical", "parameter": "spare", "optional": true},
            "service": {"domain": "fluidic"},
        })
    );
    // The order the type declares its pins in, which a map keyed by name
    // does not keep.
    assert_eq!(device["port_order"], json!(["1", "2", "3", "service"]));
    assert_eq!(device["nets"], json!([["1", "2"]]));
    // Where it stands in the tree, and each attribute it declares itself:
    // what the types it is under declare is theirs, in the library's
    // database, not in every design.
    assert_eq!(device["parent"], "pf.Part");
    assert_eq!(device["lineage"], json!(["pf.Part", "test.Device"]));
    assert_eq!(device["attributes"]["rating"]["default"], 24);
    assert_eq!(device["attributes"]["rating"]["declared"], "test.Device");
    assert_eq!(device["attributes"]["rating"]["sort"], "value");
    assert!(device["attributes"].get("manufacturer").is_none());
    assert_eq!(device["datasheet"], "https://example.com/device.pdf");
    assert_eq!(device["doc"], "A device.\n\nWith two paragraphs.");
    let d1 = graph.instance("plant/D1").unwrap();
    assert_eq!(d1.ty.as_deref(), Some("test.Device"));
    assert_eq!(
        d1.attributes,
        serde_json::from_value(json!({"rating": 24, "tag": "K-1"})).unwrap()
    );
    assert_eq!(
        d1.aspects["part"],
        json!({"kind": "part", "kinds": ["part"], "rating": 24})
    );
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
        "{DEVICE}\nDevice(\"D\", pins = {{\"1\": source, \"2\": return_net}}, ports = {{\"service\": service}})"
    ));
    assert_eq!(named, physical);
    let graph = build(&format!(
        r#"{DEVICE}
a = Device("A", p = source, spare = NotConnected())
b = Device("B", pins = {{"1": source}})
_same = None if a.p == a["1"] and a.n == a["2"] else fail("alias created a different net")
_fresh = None if a.n != b.n else fail("implicit nets leaked between instances")
_names = None if "p" in dir(a) and "n" in dir(a) else fail("aliases missing from discovery")
Component("Witness", ports = {{"p": a.p, "n": a.n, "physical": a["2"]}})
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
fn parameters_reject_typos_conflicts_missing_connections_and_wrong_domains() {
    for (call, expected) in [
        // What the type takes is in the error, so its names are learnt
        // there and not from its library's source.
        (
            "Device(\"D\", pp = source, nn = source)",
            "test.Device: unknown parameters pp, nn; it takes pins p (marked 1, required), n (marked \
             2), spare (marked 3, optional); ports service; values it leaves open rating, what every part has (pf library show pf.Part); and name, tag, purpose \
             and fitted",
        ),
        (
            "Device(\"D\")",
            "test.Device: missing required pin p (marked 1); it takes pins p (marked 1, required), n \
             (marked 2), spare (marked 3, optional); ports service; values it leaves open rating, what every part has (pf library show pf.Part); and name, tag, \
             purpose and fitted",
        ),
        (
            "Device(\"D\", pins = {\"1\": None})",
            "missing required pin p",
        ),
        ("Device(\"D\", p = None)", "parameter p cannot be None"),
        (
            "Device(\"D\", p = source, n = None)",
            "parameter n cannot be None",
        ),
        (
            "Device(\"D\", p = service)",
            "pin 1 is given a fluidic net; it takes a net, pin, conductor, an end of one, or a termination on one, in the electrical domain",
        ),
        (
            "Device(\"D\", p = source, service = source)",
            "port service is given an electrical net; it takes a line, port, pipe, an end of one, or a termination on one, in the fluidic domain",
        ),
        (
            "Device(\"D\", pins = {\"1\": source}, p = source)",
            "pin 1 is given through both pins and p",
        ),
        (
            "Device(\"D\", pins = {\"p\": source})",
            "\"p\" is not one of its pins",
        ),
        (
            "Device(\"D\", pins = {\"service\": service})",
            "\"service\" is not one of its pins",
        ),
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
    let load =
        "load(\"@pf/components.star\", \"ComponentType\", \"Pin\", \"Port\", \"Attribute\", \"Setting\")\nload(\"@pf/generics.star\", \"PART\")\n";
    for (definition, expected) in [
        ("ComponentType(\"D\", pins = {\"p\": \"1\", \"1\": \"1\"})", "D: pins p and 1 are both marked \"1\", and a marking names one pin"),
        ("ComponentType(\"D\", pins = {\"p\": \"1\", \"physical_p\": \"p\"})", "parameter p shadows the pin p"),
        ("ComponentType(\"D\", pins = {\"name\": \"1\"})", "conflicting parameter name"),
        ("ComponentType(\"D\", pins = {\"a.b\": \"1\"})", "conflicting parameter a.b"),
        ("ComponentType(\"D\", pins = {\"for\": \"1\"})", "conflicting parameter for"),
        // A setting is the call's, so a port cannot take its name; a value
        // the part states can, as a coil port takes the coil's.
        ("ComponentType(\"D\", parent = PART, pins = {\"rating\": \"1\"}, settings = {\"rating\": Setting(int)})", "conflicting parameter rating"),
        ("ComponentType(\"D\", pins = {\"a\": Port(\"1\")})", "pins holds electrical places; \"a\" is declared for another domain"),
        ("ComponentType(\"D\", pins = {\"a\": 1})", "pin \"a\" is a marking, a list of markings, Pin(...) or a circuit"),
        ("ComponentType(\"D\", pins = \"1\")", "pins is a list of markings or a dictionary of parameters"),
        ("Pin(\"\")", "a pin needs a marking, the text on the part"),
        ("Port(\"\")", "a port needs a marking, the text on the part"),
        ("Pin(\"1\", required = 1)", "must be bool"),
        ("Pin(\"1\", required = True, optional = True)", "both required and optional"),
        ("ComponentType(\"D\", pins = [\"a\"], ports = [\"b\"], nets = [[\"a\", \"b\"]])", "a net cannot cross domains"),
        ("ComponentType(\"D\", pins = [\"a\", \"b\"], nets = [[\"a\", \"z\"]])", "names \"z\", which the type does not declare"),
        ("ComponentType(\"D\", pins = [\"a\", \"b\"], nets = [[\"a\"]])", "a net joins at least two ports"),
        ("ComponentType(\"D\", pins = [\"a\", \"b\", \"c\"], nets = [[\"a\", \"b\"], [\"b\", \"c\"]])", "pin \"b\" is on two nets"),
        ("ComponentType(\"D\", pins = [\"a\", \"b\"], nets = [{\"ports\": [\"a\", \"b\"], \"when\": 1}])", "a record with ports and a name"),
        ("ComponentType(\"D\", ports = [\"a\", \"b\"], states = {\"open\": True})", "extra named parameter"),
        ("ComponentType(\"D\", pins = [\"a\"], links = [])", "extra named parameter"),
        ("ComponentType(\"D\", parent = PART, attributes = {\"tag\": Attribute(str)})", "D: \"tag\" cannot be the name of an attribute or a setting"),
        ("ComponentType(\"D\", parent = PART, attributes = {\"n\": Attribute(int, default = \"x\")})", "attribute default does not match int"),
        ("ComponentType(\"D\", datasheet = \"ftp://x\")", "datasheet must be an HTTP(S) URL"),
        ("ComponentType(\"D\", aspects = {\"cooling\": {}})", "needs a namespaced name"),
        ("ComponentType(\" \")", "component type needs a name"),
    ] {
        fails(&format!("{load}{definition}"), expected);
    }
}

#[test]
fn a_type_carries_its_drawings_once_and_an_instance_references_them() {
    let graph = build(
        r#"
load("@pf/components.star", "ComponentType", "Port")
load("@pf/drawing.star", "symbol", "representation")
load("@pf/symbols.star", "Valve", "Coil")
face = representation("test.face", kind = "mating-face", size = (10, 10),
    draw = [{"d": "M 0 0 L 10 0 L 10 10 L 0 10 Z", "fill": "surface"}, "M 1 1 L 2 2"],
    regions = {"1": {"circle": (3, 5, 2)}, "two": {"port": "2", "rect": (6, 3, 3, 4), "label": "B"}},
    landmarks = {"key": {"label": "Key", "at": (5, 0)}}, source = "authored")
V = ComponentType("test.Valve", pins = ["1", "2"], ports = ["a", "b"],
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
        json!([{"id": "1", "port": "1", "shape": "circle", "cx": 3, "cy": 5, "r": 2},
               {"id": "two", "port": "2", "shape": "rect", "x": 6, "y": 3, "width": 3, "height": 4, "label": "B"}])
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
        ("ComponentType(\"T\", pins = [\"x\"], symbol = Valve(a = \"y\"))", "binds anchor a to \"y\", which is not one of this component's ports"),
        ("Valve(c = \"x\")", "pf.valve has no anchor \"c\"; it declares a, b"),
        ("Valve(a = 1)", "must be bound to a port name"),
        ("ComponentType(\"T\", pins = [\"x\"], symbol = {\"thermal\": Valve})", "unknown symbol view \"thermal\""),
        ("ComponentType(\"T\", pins = [\"x\"], symbol = 3)", "symbol must be a symbol() value"),
        ("symbol(\"a b\", size = (1, 1), draw = [\"M 0 0\"], anchors = {})", "symbol name must be"),
        ("symbol(\"s\", size = (0, 1), draw = [\"M 0 0\"], anchors = {})", "symbol width must be 0 to 2000"),
        ("symbol(\"s\", size = (1, 1), draw = [], anchors = {})", "draw needs 1 to 256 paths"),
        ("symbol(\"s\", size = (1, 1), draw = [{\"d\": \"M 0 0\", \"fill\": \"red\"}], anchors = {})", "unknown fill \"red\""),
        ("symbol(\"s\", size = (1, 1), draw = [{\"d\": \"M 0 0\", \"fill\": \"#FF0000\"}], anchors = {})", "a colour #rrggbb"),
        ("symbol(\"s\", size = (4, 4), draw = [\"M 0 0\"], anchors = {}, text = [{\"text\": \"A\", \"at\": (5, 0)}])", "text A lies outside the symbol's own 4 by 4 area"),
        ("symbol(\"s\", size = (4, 4), draw = [\"M 0 0\"], anchors = {}, text = [{\"text\": \"\", \"at\": (0, 0)}])", "a text's text is 1 to 64 characters"),
        ("symbol(\"s\", size = (4, 4), draw = [\"M 0 0\"], anchors = {}, text = [{\"text\": \"A\", \"at\": (0, 0), \"angle\": 45}])", "text A: angle is 0 or 90"),
        ("symbol(\"s\", size = (4, 4), draw = [\"M 0 0\"], anchors = {}, text = [{\"text\": \"A\", \"at\": (0, 0), \"bars\": [[0, 2]]}])", "text A: bars are ranges of its characters"),
        ("symbol(\"s\", size = (4, 4), draw = [\"M 0 0\"], anchors = {}, text = [{\"text\": \"A\", \"at\": (0, 0), \"font\": 3}])", "each text is a dictionary of text, at, size"),
        ("symbol(\"s\", size = (4, 4), draw = [\"M 0 0\"], anchors = {}, kicad = \"R.kicad_sym\")", "kicad is the file and the symbol a drawing was read from"),
        ("symbol(\"s\", size = (4, 4), draw = [\"M 0 0\"], anchors = {}, labels = 1)", "labels is True or False"),
        ("symbol(\"s\", size = (1, 1), draw = [\"M 0 0\"], anchors = {\"a\": (2, 0)})", "anchor a lies outside"),
        ("symbol(\"s\", size = (1, 1), draw = [\"M 0 0\"], anchors = {}, doc = \" \")", "symbol doc must not be empty"),
        ("symbol(\"s\", size = (4, 4), draw = [\"M 0 0\"], anchors = {}, cables = {\"c\": (2, 2)})", "cable anchor c must lie on the symbol's border"),
        ("symbol(\"s\", size = (4, 4), draw = [\"M 0 0\"], anchors = {}, cables = [(2, 0)])", "cables must be a dictionary of at most 8 points"),
        ("representation(\"r\", kind = \"photo\", size = (1, 1), draw = [\"M 0 0\"])", "unknown view kind \"photo\""),
        ("representation(\"r\", kind = \"footprint\", size = (1, 1), draw = [\"M 0 0\"], regions = {\"1\": {}})", "needs exactly one of circle or rect"),
        ("representation(\"r\", kind = \"footprint\", size = (1, 1), draw = [\"M 0 0\"], regions = {\"1\": {\"circle\": (0, 0, 1), \"side\": 1}})", "undeclared field \"side\""),
        ("representation(\"r\", kind = \"footprint\", size = (1, 1), draw = [\"M 0 0\"], landmarks = {\"k\": {\"label\": \"K\", \"at\": (2, 2)}})", "landmark k lies outside the view"),
        ("v = representation(\"r\", kind = \"footprint\", size = (1, 1), draw = [\"M 0 0\"])\nComponentType(\"T\", representations = [v, v])", "is attached to this component twice"),
    ] {
        fails(&format!("{load}{source}"), expected);
    }
}

#[test]
fn an_insert_draws_each_cavity_as_one_circle_where_its_region_is() {
    // MIL-STD-1560C 9-35: its contact circles have a radius, 0.8664 mm,
    // that rounds up, so ends rounded on their own sit nearer than a
    // diameter and each contact was drawn as two crossing rings.
    let graph = build(
        r#"
load("@pf/components.star", "ComponentType")
load("@pf/representations.star", "insert_faces")
faces = insert_faces("test.insert", [("1", 1.14, 1.98), ("2", 1.98, -1.14), ("3", 0.0, -2.29),
    ("4", -1.98, -1.14), ("5", -1.14, 1.98), ("6", 0.0, 0.0)])
Insert = ComponentType("test.Insert", pins = ["1", "2", "3", "4", "5", "6"], representations = faces)
Insert("X1")
"#,
    );
    let views = &graph.types["test.Insert"]["representations"];
    // A face is named by which face it is, and by nothing else.
    assert_eq!(views["test.insert.mating-face"]["label"], "Mating face");
    assert_eq!(views["test.insert.wire-entry"]["label"], "Wire entry");
    let view = &views["test.insert.mating-face"];
    let regions = view["regions"].as_array().unwrap();
    let draw = view["draw"].as_array().unwrap();
    assert_eq!(draw.len(), 1 + regions.len());
    for (stroke, region) in draw[1..].iter().zip(regions) {
        let d = stroke["d"].as_str().unwrap();
        let numbers: Vec<f64> = (d.split_whitespace())
            .filter_map(|word| word.parse().ok())
            .collect();
        // M x0 y A r r 0 1 0 x1 y A r r 0 1 0 x0 y
        let (x0, y, r, x1) = (numbers[0], numbers[1], numbers[2], numbers[7]);
        assert!(
            (x1 - x0 - 2.0 * r).abs() < 1e-9,
            "{d}: its ends are not a diameter apart"
        );
        let near = |a: f64, b: &serde_json::Value| (a - b.as_f64().unwrap()).abs() < 0.01;
        assert!(
            near((x0 + x1) / 2.0, &region["cx"]) && near(y, &region["cy"]) && near(r, &region["r"]),
            "{d} is not where region {} is",
            region["id"]
        );
    }
}

#[test]
fn a_terminal_face_puts_each_point_where_it_was_measured() {
    // A block whose two openings were read off its maker's model: each
    // point's region and its drawn opening stand there, not spread over the
    // outline, and no release is drawn, its place being unmeasured.
    let graph = build(
        r#"
load("@pf/components.star", "ComponentType")
load("@pf/representations.star", "terminal_face")
face = terminal_face("test.block", ["1", "2"], (5.2, 48.6), columns = 1, radius = 2.4,
    at = {"1": (2.75, 5.7), "2": (2.75, 42.9, 1.5)}, source = "the maker's model")
Block = ComponentType("test.Block", pins = ["1", "2"], representations = [face])
Block("X1")
"#,
    );
    let view = &graph.types["test.Block"]["representations"]["test.block.connection"];
    let regions = view["regions"].as_array().unwrap();
    let at: Vec<_> = regions
        .iter()
        .map(|r| {
            (
                r["id"].as_str().unwrap(),
                r["cx"].as_f64().unwrap(),
                r["cy"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(at, [("1", 2.75, 5.7), ("2", 2.75, 42.9)]);
    // Each opening its own size where it states one, `radius` where not.
    let sizes: Vec<_> = regions.iter().map(|r| r["r"].as_f64().unwrap()).collect();
    assert_eq!(sizes, [2.4, 1.5]);
    // The outline, and one opening per point.
    assert_eq!(view["draw"].as_array().unwrap().len(), 3);
    let load = "load(\"@pf/representations.star\", \"terminal_face\")\n";
    for (source, expected) in [
        (
            "terminal_face(\"t\", [\"1\", \"2\"], (5, 50), at = {\"1\": (2, 5)})",
            "`at` gives no place for point 2",
        ),
        (
            "terminal_face(\"t\", [\"1\"], (5, 50), at = {\"1\": (2, 5), \"3\": (2, 9)})",
            "`at` places 3, which is not one of its points",
        ),
        (
            "terminal_face(\"t\", [\"1\"], (5, 50), at = {\"1\": (6, 5)})",
            "outside its 5 x 50 mm outline",
        ),
        (
            "terminal_face(\"t\", [\"1\"], (5, 50), span = (0.2, 0.9), at = {\"1\": (2, 5)})",
            "from `at` or spreads them over `span`, not both",
        ),
    ] {
        fails(&format!("{load}{source}"), expected);
    }
}

const FIELD: &str = r#"
load("@pf/generics.star", "Connector")
Field = interface(loop_p = Net, loop_n = Net, rtd_p = Net)
PINS = {"loop_p": "1", "loop_n": "2", "rtd_p": "3"}
face = Field()
back = Field()
far = Field()
load("@pf/specs.star", "Landing")
def Open(name, ports, **given):
    return Component(name, type = {"name": "test.Open(%s)" % ", ".join(sorted(ports)), "landing": {p: Landing() for p in ports}}, ports = ports, **given)
"#;

#[test]
fn a_generic_cable_is_a_cable_type_whose_ends_name_the_ports_they_land_on() {
    // A generic cable is a cable type too: numbered and coloured by its
    // library, never by the sheet.
    let schematic = format!(
        "{FIELD}\nleft = Open(\"B1\", ports = {{\"1\": back.loop_p, \"2\": back.loop_n, \"3\": back.rtd_p}})\n\
         right = Open(\"F1\", ports = {{\"1\": back.loop_p, \"2\": back.loop_n, \"3\": back.rtd_p}})\n"
    );
    let graph = built(
        &schematic,
        "load(\"@hardware/cables.star\", \"din_cable\")\nCable3 = din_cable(3)\n\
         Cable3(\"W1\", length = mm(1800), tag = \"W-1\", a1 = left[\"1\"], a2 = left[\"2\"], a3 = left[\"3\"],\n\
             b1 = right[\"1\"], b2 = right[\"2\"], b3 = right[\"3\"])\n",
    )
    .design;
    let cable = graph.instance("plant/W1").unwrap();
    assert_eq!(cable.kind, pf_ir::InstanceKind::Component);
    assert_eq!(cable.ty.as_deref(), Some("hardware.DinCable3x05"));
    assert!(!graph.ports.iter().any(|p| p.instance == "plant/W1"));
    assert_eq!(cable.attributes["tag"], "W-1");
    assert_eq!(cable.aspects["part"]["kind"], "cable");
    assert_eq!(cable.aspects["part"]["colour_scheme"], "DIN 47100");
    // Each conductor is a span of the net its ports are on: end a on side
    // A, end b on B.
    let two = connection(&graph, "plant/connection:W1.2");
    assert_eq!(two.designator.as_deref(), Some("W1/2"));
    assert_eq!(two.attributes["colour"], "BN");
    assert_eq!(two.net, "plant/net:back.loop_n");
    assert_eq!(two.a.port(), Some("plant/B1:2"));
    assert_eq!(two.b.port(), Some("plant/F1:2"));

    layout_fails(
        &schematic,
        "load(\"@hardware/cables.star\", \"TwoCore05\")\nTwoCore05(\"W\", length = mm(1), c1 = left[\"1\"])",
        "unknown parameter c1; it takes each conductor's end by side, a1, a2 on side A and b1, b2 on \
         side B; and length and tag",
    );
    // A product of one conductor takes its two ports in order, and a
    // cable's ends by name are refused with what it takes instead.
    layout_fails(
        &schematic,
        "load(\"@hardware/cables.star\", \"RedWire\")\nRedWire(\"W\", a1 = left[\"1\"], b1 = right[\"1\"])",
        "unknown parameters a1, b1; it takes its name and the two ports it joins, in that order, then \
         length and tag",
    );
}
#[test]
fn a_part_and_a_conductor_of_one_sheet_are_named_apart() {
    let schematic = format!(
        "{FIELD}\nleft = Open(\"B1\", ports = {{\"1\": back.loop_p, \"2\": back.loop_n}})\n\
         right = Open(\"F1\", ports = {{\"1\": back.loop_p, \"2\": back.loop_n}})\n"
    );
    let cable = "TwoCore05(\"W1\", length = mm(1), a1 = left[\"1\"], b1 = right[\"1\"])";
    let wire = "HookupWire(\"W1\", left[\"2\"], right[\"2\"], gauge = mm2(0.5), colour = \"BK\")";
    let loads = "load(\"@hardware/cables.star\", \"HookupWire\", \"TwoCore05\")\n";
    // Whichever the sheet states second stops at its line.
    let at = layout_fails(
        &schematic,
        &format!("{loads}{cable}\n{wire}\n"),
        "plant already has a part named W1; a conductor and a part of one sheet are named apart",
    );
    assert!(at.contains("plant.layout.star:3:"), "{at}");
    let at = layout_fails(
        &schematic,
        &format!("{loads}{wire}\n{cable}\n"),
        "plant already has a conductor named W1; a part and a conductor of one sheet are named apart",
    );
    assert!(at.contains("plant.layout.star:3:"), "{at}");
    // A part of the schematic too.
    let at = layout_fails(
        &schematic,
        &format!("{loads}HookupWire(\"B1\", left[\"2\"], right[\"2\"], gauge = mm2(0.5), colour = \"BK\")\n"),
        "plant already has a part named B1",
    );
    assert!(at.contains("plant.layout.star:2:"), "{at}");
}

#[test]
fn a_cables_side_gives_a_conductors_end_by_the_name_its_cable_type_states() {
    // A sheet that has a conductor's name from its configuration takes the
    // end from the side, `w1.b[number]`; one that knows it writes `w1.b1`.
    let schematic = format!("{FIELD}\nx = Open(\"X\", ports = {{\"1\": face.loop_p, \"2\": face.loop_n, \"3\": face.rtd_p}})\n");
    let head = "load(\"@hardware/cables.star\", \"din_cable\")\n\
         load(\"@pf/terminations.star\", \"Bare\")\n\
         w1 = din_cable(3)(\"W1\", length = mm(1800), a1 = x[\"1\"], a2 = x[\"2\"], a3 = x[\"3\"])\n\
         MAP = {\"loop_p\": \"2\", \"loop_n\": \"1\", \"rtd_p\": \"3\"}\n";
    let graph = built(
        &schematic,
        &format!(
            "{head}\
             def ensure(ok, what):\n    if not ok:\n        fail(what)\n\
             ensure(w1.a[\"2\"] == w1.a2, \"by name\")\n\
             ensure(len(w1.b) == 3, \"len\")\n\
             ensure(\"3\" in w1.a and not (\"S\" in w1.a), \"in\")\n\
             Bare(w1.b[MAP[\"loop_p\"]])\n"
        ),
    )
    .design;
    let two = connection(&graph, "plant/connection:W1.2");
    assert_eq!(two.aspects["terminations"]["b"]["form"], "bare");

    // A name the cable type does not have stops at its line, listing the
    // names it has.
    for (call, expected) in [
        (
            "w1.a[\"4\"]",
            "W1 has no conductor \"4\"; its conductors are 1, 2, 3",
        ),
        (
            "w1.b[2]",
            "W1.b[2]: a conductor is named by a string, as its cable type states it; its conductors are 1, 2, 3",
        ),
    ] {
        let layout = format!("{head}{call}\n");
        let at = layout_fails(&schematic, &layout, expected);
        let line = layout.lines().count();
        assert!(at.contains(&format!("plant.layout.star:{line}:")), "{call}: {at}");
    }
}
#[test]
fn a_connector_is_one_component_with_a_net_per_contact_and_mates_by_wiring() {
    let graph = build(&format!(
        "{FIELD}\nx10 = Connector(\"X10\", ITF = Field, face = face, back = back, gender = \"female\", pins = PINS)\n\
         Connector(\"X1\", ITF = Field, face = face, back = far, gender = \"male\", pins = PINS, tag = \"P1\")\n\
         Open(\"K\", ports = {{\"a\": x10.back[\"3\"], \"b\": x10[\"face.1\"]}})"
    ));
    let x10 = graph.instance("plant/X10").unwrap();
    // A type for its set of pins, which lists each back port a conductor
    // lands on; its faces take a net only.
    assert_eq!(x10.ty.as_deref(), Some("pf.Connector3"));
    let landing = graph.types["pf.Connector3"]["landing"].as_object().unwrap();
    assert_eq!(
        landing.keys().collect::<Vec<_>>(),
        ["back.1", "back.2", "back.3"]
    );
    // Pins that are not 1 to n name the type.
    let other = build(&format!(
        "{FIELD}\nConnector(\"X2\", ITF = Field, face = face, gender = \"male\", \
         pins = {{\"loop_p\": \"A\", \"loop_n\": \"B\", \"rtd_p\": \"C\"}})"
    ))
    .design;
    assert_eq!(
        other.instance("plant/X2").unwrap().ty.as_deref(),
        Some("pf.Connector(A, B, C)")
    );
    assert_eq!(x10.attributes["gender"], "female");
    assert_eq!(
        x10.aspects["part"],
        json!({"kind": "connector", "kinds": ["part", "connector"], "gender": "female"})
    );
    assert_eq!(graph.instance("plant/X1").unwrap().attributes["tag"], "P1");
    let mating: Mating = aspect(x10, "mating").unwrap().unwrap();
    assert_eq!(mating.faces[0].ports, ["face.1", "face.2", "face.3"]);
    assert_eq!(mating.faces[0].allocation["rtd_p"], "3");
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
    // One circuit through the pair: both pins and what is behind them.
    assert_eq!(node_of(&graph, "plant/X10:face.3").len(), 5);

    for (call, expected) in [
        ("Connector(\"X\", ITF = Field, face = face, back = back, gender = \"plug\")", "connector gender must be male or female"),
        ("Connector(\"X\", ITF = Field, face = Net(\"n\"), back = back, gender = \"male\")", "interface mismatch for face of X"),
        ("Connector(\"X\", ITF = Field, face = face, back = back, gender = \"male\", pins = {\"loop_p\": \"1\", \"loop_n\": \"1\", \"rtd_p\": \"2\"})", "duplicate physical designation: 1"),
    ] {
        fails(&format!("{FIELD}\n{call}"), expected);
    }
}

const CABLES: &str = r#"
load("@pf/harness.star", "CableType", "Conductor"); load("@pf/generics.star", "CONDUCTOR")
Pair = CableType("test.Pair",
    conductors = {"1": Conductor("WHBU", awg(24)), "2": Conductor("BUWH", awg(24), insulation = mm(1.2))},
    pairs = {"P1": ["1", "2"]},
    screens = {"S": {"encloses": ["1", "2"], "layers": ["foil"], "drain": "D", "drain_gauge": awg(24)}},
    jacket = "PVC", part = Part(manufacturer = "Acme", mpn = "P-2"), datasheet = "https://example.com/p2.pdf")
Wire = CableType("test.Wire", parent = CONDUCTOR, conductors = {"1": Conductor("RD", mm2(0.5), insulation = mm(1.6))})
load("@pf/specs.star", "Landing")
def Open(name, ports, **given):
    return Component(name, type = {"name": "test.Open(%s)" % ", ".join(sorted(ports)), "landing": {p: Landing() for p in ports}}, ports = ports, **given)
"#;

#[test]
fn a_cable_product_is_a_part_and_its_screen_lands_by_its_drain() {
    let schematic = format!(
        "{CABLES}\nfar = Net(\"far\")\nscreen = Net(\"screen\")\n\
         x = Open(\"X\", ports = {{\"1\": far, \"2\": None, \"pe\": screen}})\n\
         y = Open(\"Y\", ports = {{\"far\": far, \"screen\": screen}})"
    );
    let graph = built(
        &schematic,
        "w = Pair(\"W1\", length = mm(2500), a1 = x[\"1\"], b1 = y.far, b2 = x[\"2\"], aS = x.pe, bS = y.screen)\n",
    )
    .design;
    let cable = graph.instance("plant/W1").unwrap();
    assert_eq!(cable.aspects["part"]["type"], "test.Pair");
    assert_eq!(cable.aspects["part"]["mpn"], "P-2");
    assert_eq!(
        cable.aspects["part"]["datasheet"],
        "https://example.com/p2.pdf"
    );
    assert_eq!(
        cable.aspects["presentation"]["purpose"],
        "2 conductors, screened, PVC jacket"
    );
    // One connection per conductor that lands; the drain is no connection
    // of its own: it is landed as its screen.
    let names: Vec<_> = graph.connections.iter().map(|c| c.name()).collect();
    assert_eq!(names, ["W1.1", "W1.2", "W1.S"]);
    let two = connection(&graph, "plant/connection:W1.2");
    assert_eq!(two.attributes["pair"], "P1");
    assert_eq!(
        two.attributes["insulation"],
        json!({"value": 1.2, "unit": "mm"})
    );
    assert_eq!(two.attributes["gauge"], json!({"value": 24, "unit": "AWG"}));
    // End A of conductor 2 lands nowhere: a free end.
    assert_eq!(two.a, pf_ir::End::Free);
    assert_eq!(two.b.port(), Some("plant/X:2"));
    let screen = connection(&graph, "plant/connection:W1.S");
    assert_eq!(screen.attributes["drain"], "D");
    assert_eq!(
        screen.attributes["gauge"],
        json!({"value": 24, "unit": "AWG"})
    );
    assert_eq!(screen.net, "plant/net:screen");
    assert_eq!(
        node_of(&graph, "plant/X:pe"),
        ["plant/X:pe", "plant/Y:screen"]
    );
    // The pairs are insulated from each other.
    assert_eq!(node_of(&graph, "plant/X:1"), ["plant/X:1", "plant/Y:far"]);

    // A conductor neither of whose ends lands is a spare: no connection.
    let graph = built(
        &schematic,
        "w = Pair(\"W1\", length = mm(10), a1 = x[\"1\"])\n",
    );
    let names: Vec<_> = graph.connections.iter().map(|c| c.name()).collect();
    assert_eq!(names, ["W1.1"]);

    for (call, expected) in [
        (
            "Pair(\"W\", length = mm(0))",
            "length must be positive mm, or left out for the harness to derive",
        ),
        (
            "NotConnected(Pair(\"W\", length = mm(1)).aD)",
            "has no attribute `aD`",
        ),
    ] {
        layout_fails(&schematic, call, expected);
    }
    for (call, expected) in [
        ("CableType(\"T\", conductors = {})", "a cable needs at least one conductor"),
        ("CableType(\"T\", conductors = {\"1\": Conductor(\"RD\", mm2(1))}, pairs = {\"P\": [\"1\", \"1\"]})", "two distinct conductors"),
        ("CableType(\"T\", conductors = {\"1\": Conductor(\"RD\", mm2(1)), \"2\": Conductor(\"BK\", mm2(1))}, screens = {\"S\": {\"encloses\": [\"9\"], \"layers\": [\"foil\"]}})", "must identify the conductors it encloses"),
        ("CableType(\"T\", conductors = {\"1\": Conductor(\"RD\", mm2(1)), \"2\": Conductor(\"BK\", mm2(1))}, screens = {\"S\": {\"encloses\": [\"1\"], \"layers\": [\"paper\"]}})", "screen layers must be foil or braid"),
        ("CableType(\"T\", conductors = {\"1-a\": Conductor(\"RD\", mm2(1)), \"2\": Conductor(\"BK\", mm2(1))})", "ids are letters, digits and underscores"),
        ("CableType(\"T\", conductors = {\"1\": Conductor(\"RD\", mm2(1)), \"S\": Conductor(\"BK\", mm2(1))}, screens = {\"S\": {\"encloses\": [\"1\"], \"layers\": [\"foil\"]}})", "duplicate cable conductor: S"),
        ("Conductor(\"RD\", mm(1))", "conductor gauge must be positive mm2 or a valid AWG size"),
        ("Conductor(\"??\", mm2(1))", "??"),
    ] {
        fails(&format!("{CABLES}\n{call}"), expected);
    }
}
#[test]
fn a_single_conductor_is_one_connection_and_no_part() {
    let schematic = format!(
        "{CABLES}\nn = Net(\"n\")\nx = Open(\"X\", ports = {{\"1\": n, \"2\": n, \"pe\": None}})"
    );
    let graph = built(
        &schematic,
        "w = Wire(\"W5\", x[\"1\"], x[\"2\"], length = mm(900), tag = \"5\")\nw6 = Wire(\"W6\", x.pe, length = mm(100))\n",
    );
    assert!(graph.instance("plant/W5").is_none());
    let wire = connection(&graph, "plant/connection:W5");
    assert_eq!(wire.ty.as_deref(), Some("test.Wire"));
    assert_eq!(
        wire.attributes,
        serde_json::from_value(json!({"colour": "RD", "gauge": {"value": 0.5, "unit": "mm2"},
            "insulation": {"value": 1.6, "unit": "mm"}, "length": {"value": 900, "unit": "mm"}, "tag": "5"}))
        .unwrap()
    );
    assert_eq!(wire.aspects["part"]["kind"], "conductor");
    assert_eq!(node_of(&graph, "plant/X:1"), ["plant/X:1", "plant/X:2"]);
    assert_eq!(
        connection(&graph, "plant/connection:W6").b,
        pf_ir::End::Free
    );
    layout_fails(
        &schematic,
        "Wire(\"W\", x.pe, length = mm(1), colour = \"BK\")",
        "test.Wire: unknown parameter colour; it takes its name and the two ports it joins, in that \
         order, then length and tag",
    );
    fails(&format!("{CABLES}\nCableType(\"T\", conductors = {{\"1\": Conductor(\"RD\", mm2(1))}}, parameters = {{\"x\": \"A.1\"}})"), "Found `parameters` extra named parameter");
}
#[test]
fn a_module_states_requirements_and_nobody_passes_one_unchecked() {
    let graph = built(
        &format!("{CABLES}\nx = Open(\"X\", ports = {{\"1\": None, \"2\": None}})\n"),
        "w = Wire(\"W1\", x[\"1\"], length = mm(10))\n\
         require(\"max-length\", at = [w, [x]], limit = mm(5000))\nrequire(\"isolated\", at = [x[\"1\"], x[\"2\"].net])\n\
         require(\"voltage-drop\", at = w, max_percent = 3)\n",
    );
    let stated: Requirements = aspect(graph.instance("plant").unwrap(), "requirements")
        .unwrap()
        .unwrap();
    assert_eq!(stated.0.len(), 3);
    assert_eq!(stated.0[0].at, ["plant/connection:W1", "plant/X"]);
    assert_eq!(
        stated.0[0].params["limit"],
        json!({"value": 5000, "unit": "mm"})
    );
    assert_eq!(stated.0[1].at, ["plant/X:1", "plant/net:X.2"]);
    assert!(stated.0[1].params.is_empty());
    // No check engine is part of the evaluator, so every one is open.
    let findings = unverified(&graph, |_, _| false).unwrap();
    assert_eq!(findings.len(), 3);
    assert!(findings.iter().all(|f| f.outcome == Outcome::Insufficient));
    for (call, expected) in [
        (
            "require(\" \", at = Net(\"n\"))",
            "require needs a check name",
        ),
        (
            "require(\"c\", at = [])",
            "require needs at least one subject",
        ),
        (
            "require(\"c\", at = \"plant/X\")",
            "takes components, modules, ports, port groups, nets, conductors or cables; got string",
        ),
    ] {
        fails(&format!("{CABLES}\n{call}"), expected);
    }
}
#[test]
fn the_mating_helpers_write_the_aspect_and_drop_what_the_contact_net_already_says() {
    let graph = build(
        r#"
load("@pf/components.star", "ComponentType"); load("@pf/generics.star", "CONTACT"); load("@pf/components.star", "part_with")
load("@pf/specs.star", "Form", "Landing", "Mating", "UNLIMITED", "face_id")
load("@pf/terminations.star", "Crimp")
CONTACT = Crimp(part_with(CONTACT), gauge = [mm2(0.5), (awg(24), awg(20))])
def housing(role, key):
    return ComponentType("test.H.%s.%s" % (role, key),
        pins = {"face1": "face.1", "back1": "back.1"},
        nets = [{"name": "1", "ports": ["face.1", "back.1"]}],
        mating = Mating(face = ["face.1"], family = "demo", role = role, key = key, cavities = ["1"],
            mates_with = [face_id("demo", "receptacle" if role == "plug" else "plug", key)],
            correspondence = {"1": "1"}),
        landing = {"back1": Landing(contact = CONTACT, insulation = (mm(1.3), mm(2.1)))})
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
    // What the crimp contact takes is the type's, on the pin behind the cavity,
    // under its physical name: the contact the housing brings, and its sizes.
    let tables = landings(&graph).unwrap();
    let landing = &tables["test.H.plug.B"]["back.1"];
    assert_eq!(landing.gauge.len(), 2);
    assert_eq!(landing.gauge[1].to_string(), "24–20 AWG");
    assert!(landing.forms.is_empty());
    assert_eq!(landing.contact.as_ref().unwrap().termination, "crimp");

    // Different keys, and still a pair as wired: fit is a finding, not a rule.
    assert_eq!(mates(&graph).unwrap().len(), 1);
    let load = "load(\"@pf/specs.star\", \"Form\", \"Landing\", \"Mating\", \"face_id\")\nload(\"@pf/components.star\", \"ComponentType\")\nload(\"@pf/terminations.star\", \"Bare\", \"Crimp\", \"Ferrule\")\n";
    for (source, expected) in [
        ("Mating(face = [])", "needs the list of ports that mate"),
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
            "one cavity per port",
        ),
        (
            "Mating(face = [\"a\"], cavities = [\"1\"], ports = {})",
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
        (
            "Form(\"ferrule\")",
            "a form names termination types, as values: Bare, FERRULE_05, FERRULES; never a form's name in a string",
        ),
        (
            "Form([Bare, Ferrule(size = mm2(0.5), length = mm(8))])",
            "its termination types are of one form",
        ),
        (
            "Landing(contact = Crimp(), forms = [Form(Bare)])",
            "a landing states the contact its connector brings or the forms a sheet may state, never both",
        ),
        (
            "ComponentType(\"t\", pins = [\"a\"], landing = {\"b\": Landing()})",
            "landing names port b, which the type does not have",
        ),
        (
            "face_id(\"demo\", \"socket\")",
            "housing role must be one of",
        ),
        (
            "ComponentType(\"t\", pins = {\"r\": \"R+/UDC+\"})",
            "a pin's marking cannot hold /, which a port's name keeps for its path: write \"R+/UDC+\" as \"R+-UDC+\"",
        ),
        (
            "ComponentType(\"t\", pins = {\"r\": \"1:2\"})",
            "a pin's marking cannot hold :",
        ),
        (
            "ComponentType(\"t.Drive\", pins = {\"pe\": \"PE\", \"motor_pe\": \"PE\"})",
            "t.Drive: pins pe and motor_pe are both marked \"PE\", and a marking names one pin. Where the part \
             prints it twice, mark them apart, \"PE.1\" and \"PE.2\", and say which is which in each doc; where \
             they are one node, give them one parameter over both, \"pe\": [\"PE.1\", \"PE.2\"], and one of the type's nets",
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
            "cannot join fluidic port",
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
            "representation-port.star",
            "not one of this component's ports",
            "representation-port.star:8:",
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
fn a_symbol_states_where_a_cable_lands_on_it() {
    let graph = build(
        r#"
load("@pf/components.star", "ComponentType")
load("@pf/symbols.star", "SolenoidValve", "Transmitter", "Valve", "Coil")
V = ComponentType("test.Valve", pins = ["A1", "A2"], ports = ["a", "b"],
    symbol = {"fluidic": SolenoidValve, "electrical": Coil})
V("V1")
"#,
    );
    let record = &graph.types["test.Valve"];
    assert_eq!(
        record["symbols"]["pf.valve.solenoid"]["cables"],
        json!({"coil": [60, 0]})
    );
    let graph = build(
        r#"
load("@pf/components.star", "ComponentType")
load("@pf/symbols.star", "Transmitter", "Valve")
T = ComponentType("test.T", ports = ["process"], symbol = Transmitter)
P = ComponentType("test.P", ports = ["a", "b"], symbol = Valve)
T("T1")
P("P1")
"#,
    );
    assert_eq!(
        graph.types["test.T"]["symbols"]["pf.transmitter"]["cables"],
        json!({"signal": [52, 0]})
    );
    // A symbol that states none says nothing about cables: the drawing takes
    // them on its outline.
    assert!(graph.types["test.P"]["symbols"]["pf.valve"]
        .get("cables")
        .is_none());
}

#[test]
fn switchgear_is_drawn_pole_by_pole_with_every_anchor_on_its_border() {
    // Each device of a cabinet's power and control circuits: its anchors
    // are where a wire reaches it, on the drawing's edge, line on the left
    // and load on the right, and a neutral pole is `aN` and `bN`.
    let graph = build(
        r#"
load("@pf/components.star", "ComponentType")
load("@pf/symbols.star", "DistributionTerminalBlock", "MotorProtectionSwitch", "Relay", "breaker",
     "contactor", "electronic_breaker", "residual_current_device", "switch_disconnector")
def T(name, drawn):
    return ComponentType("t." + name, pins = list(drawn()["definition"]["anchors"].keys()), symbol = drawn)
T("B1", breaker(1))("B1")
T("B1N", breaker(1, neutral = True))("B1N")
T("B3", breaker(3))("B3")
T("RCD", residual_current_device(2))("RCD")
T("Q3", switch_disconnector(3))("Q3")
T("Q4", switch_disconnector(4))("Q4")
T("MPS", MotorProtectionSwitch)("MPS")
T("K", contactor(3, ["no", "nc"]))("K")
T("KF", Relay)("KF")
T("ECB", electronic_breaker(4, 3))("ECB")
T("X", DistributionTerminalBlock)("X")
"#,
    );
    let drawn = |ty: &str, id: &str| graph.types[ty]["symbols"][id].clone();
    let names = |symbol: &serde_json::Value| {
        let mut names: Vec<String> = symbol["anchors"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        names.sort();
        names
    };
    for (ty, id, anchors) in [
        ("t.B1", "pf.breaker.1", vec!["a1", "b1"]),
        ("t.B1N", "pf.breaker.1n", vec!["a1", "aN", "b1", "bN"]),
        (
            "t.B3",
            "pf.breaker.3",
            vec!["a1", "a2", "a3", "b1", "b2", "b3"],
        ),
        ("t.RCD", "pf.rcd.2", vec!["a1", "aN", "b1", "bN"]),
        (
            "t.Q3",
            "pf.switch-disconnector.3",
            vec!["a1", "a2", "a3", "b1", "b2", "b3"],
        ),
        (
            "t.Q4",
            "pf.switch-disconnector.4",
            vec!["a1", "a2", "a3", "aN", "b1", "b2", "b3", "bN"],
        ),
        (
            "t.MPS",
            "pf.motor-protection-switch",
            vec!["a1", "a2", "a3", "b1", "b2", "b3"],
        ),
        (
            "t.K",
            "pf.contactor.3.no.nc",
            vec![
                "A1", "A2", "a1", "a2", "a3", "aux1a", "aux1b", "aux2a", "aux2b", "b1", "b2", "b3",
            ],
        ),
        ("t.KF", "pf.relay.co", vec!["A1", "A2", "com", "nc", "no"]),
        (
            "t.ECB",
            "pf.electronic-breaker.4x3",
            vec![
                "out1", "out2", "out3", "out4", "ref", "s1", "s2", "s3", "supply",
            ],
        ),
        (
            "t.X",
            "pf.terminal-block.4",
            vec!["a1", "a2", "b1", "b2", "bridge"],
        ),
    ] {
        let symbol = drawn(ty, id);
        assert_eq!(names(&symbol), anchors, "{id}");
        let (width, height) = (
            symbol["width"].as_f64().unwrap(),
            symbol["height"].as_f64().unwrap(),
        );
        for (anchor, at) in symbol["anchors"].as_object().unwrap() {
            let (x, y) = (at[0].as_f64().unwrap(), at[1].as_f64().unwrap());
            assert!(
                x == 0.0 || x == width || y == 0.0 || y == height,
                "{id}: anchor {anchor} at ({x}, {y}) is inside the drawing"
            );
            // A line side enters at the left and a load side leaves at the right.
            if anchor.starts_with('a') && anchor != "aux1b" && anchor != "aux2b" {
                assert_eq!(x, 0.0, "{id}: {anchor}");
            }
            if anchor.starts_with('b') && anchor != "bridge" {
                assert_eq!(x, width, "{id}: {anchor}");
            }
        }
    }
    // The poles of one device stand one pitch apart, so the poles of the
    // devices a circuit runs through line up.
    let q = drawn("t.Q3", "pf.switch-disconnector.3");
    assert_eq!(
        q["anchors"]["a2"][1].as_f64().unwrap() - q["anchors"]["a1"][1].as_f64().unwrap(),
        28.0
    );

    let load = "load(\"@pf/symbols.star\", \"breaker\", \"contactor\", \"electronic_breaker\", \"residual_current_device\", \"switch_disconnector\")\n";
    for (source, expected) in [
        (
            "breaker(5)",
            "a breaker takes 1 or 2 or 3 or 4 poles; got 5",
        ),
        (
            "residual_current_device(3)",
            "a residual current device takes 2 or 4 poles; got 3",
        ),
        (
            "switch_disconnector(2)",
            "a switch disconnector takes 3 or 4 poles; got 2",
        ),
        (
            "contactor(3, [\"co\"])",
            "a contactor's aux lists its auxiliary contacts as \"no\" or \"nc\"",
        ),
        (
            "electronic_breaker(0)",
            "an electronic breaker has 1 or more channels",
        ),
    ] {
        fails(&format!("{load}{source}"), expected);
    }
}

#[test]
fn the_combicon_plug_and_socket_state_the_wire_forms_their_pages_give() {
    // MSTB 2,5/4-ST-5,08 and IC 2,5/4-ST-5,08 give the same connection
    // data: one conductor bare or in a ferrule, two of one size bare or in
    // a twin ferrule, stripped 7 mm.
    let graph = build(
        "load(\"@hardware/phoenix.star\", \"MSTB4\", \"IC4\")\n\
         MSTB4(\"X1\")\nIC4(\"X2\")",
    )
    .design;
    let mstb = &graph.types["phoenix.1757035"]["landing"]["back.1"];
    let ic = &graph.types["phoenix.1786190"]["landing"]["back.1"];
    let unsourced = |landing: &serde_json::Value| {
        let mut landing = landing.clone();
        landing.as_object_mut().unwrap().remove("source");
        landing
    };
    assert_eq!(unsourced(mstb), unsourced(ic), "the same, but for the page");
    // Sizes are never converted: a one-conductor form states the page's AWG
    // range beside its mm2 one.
    assert_eq!(mstb["forms"][0]["gauge"][1]["range"][0]["unit"], "AWG");
    assert_eq!(
        mstb["strip"],
        json!([{"unit": "mm", "value": 7}, {"unit": "mm", "value": 7}])
    );
    let forms: Vec<(String, u64, f64, f64)> = (mstb["forms"].as_array().unwrap().iter())
        .map(|form| {
            let range = &form["gauge"][0]["range"];
            (
                format!(
                    "{} {}",
                    form["termination"].as_str().unwrap(),
                    form["stranding"].as_str().unwrap()
                ),
                form["conductors"].as_u64().unwrap_or(1),
                range[0]["value"].as_f64().unwrap(),
                range[1]["value"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        forms,
        [
            ("bare solid".into(), 1, 0.2, 2.5),
            ("ferrule fine".into(), 1, 0.25, 2.5),
            ("bare fine".into(), 1, 0.2, 2.5),
            ("bare solid".into(), 2, 0.2, 1.0),
            ("twin-ferrule fine".into(), 2, 0.5, 1.5),
            ("bare fine".into(), 2, 0.2, 1.5),
        ]
    );
}

#[test]
fn a_connector_for_a_count_is_the_one_for_pins_one_to_n_written_out() {
    // The same connector as Connector(pins 1 to n), with a parameter for
    // each contact's mating end and its back.
    let explicit = build(&format!(
        "{FIELD}\nload(\"@pf/generics.star\", \"connector\")\nMale3 = connector(3, \"male\")\n\
         Male3(\"X1\", face1 = face.loop_p, face2 = face.loop_n, face3 = face.rtd_p, back1 = back.loop_p)"
    ))
    .design;
    let x1 = explicit.instance("plant/X1").unwrap();
    assert_eq!(x1.ty.as_deref(), Some("pf.Connector3"));
    assert_eq!(x1.attributes["gender"], "male");
    assert_eq!(
        net_of(&explicit, "plant/X1:back.1"),
        "plant/net:back.loop_p"
    );
    assert_eq!(net_of(&explicit, "plant/X1:face.3"), "plant/net:face.rtd_p");
    let generic = build(&format!(
        "{FIELD}\nConnector(\"X1\", ITF = Field, face = face, gender = \"male\", pins = PINS)"
    ))
    .design;
    assert_eq!(
        generic.types["pf.Connector3"], explicit.types["pf.Connector3"],
        "one type for one set of pins"
    );
    let at = fails(
        &format!("{FIELD}\nload(\"@pf/generics.star\", \"connector\")\nconnector(3, \"male\")(\"X1\", back4 = back.loop_p)"),
        "X1: a 3-contact connector has no back4; it takes face1 to face3 and back1 to back3",
    );
    assert!(at.contains("plant.star:"), "{at}");
}

#[test]
fn a_field_device_takes_its_circuit_in_one_argument() {
    let head = "load(\"@hardware/process.star\", \"NormallyClosedSolenoid\", \"PressureTransmitter\")\n\
                load(\"@hardware/interfaces.star\", \"DigitalOut24V\", \"Loop420\", \"DigitalIn24V\")\n";
    // The circuit itself: each field lands on its pin.
    let design = build(&format!(
        "{head}fill = DigitalOut24V(\"fill\")\nNormallyClosedSolenoid(\"FV-1\", coil = fill)\n\
         Component(\"K\", ports = {{\"o\": fill.out, \"r\": fill.ret}})"
    ))
    .design;
    assert_eq!(
        net_of(&design, "plant/FV-1:A1"),
        net_of(&design, "plant/K:o")
    );
    assert_eq!(
        net_of(&design, "plant/FV-1:A2"),
        net_of(&design, "plant/K:r")
    );
    let record = &design.types["hardware.NormallyClosedSolenoid"];
    assert_eq!(
        record["circuits"]["coil"]["fields"],
        json!([["out", "A1"], ["ret", "A2"]])
    );
    assert_eq!(record["circuits"]["coil"]["role"], "signal");
    assert_eq!(record["circuits"]["coil"]["interface"], "DigitalOut24V");
    // Another interface, even one with the same fields, stops at the line.
    let at = fails(
        &format!(
            "{head}loop = Loop420(\"pressure\")\n\
             NormallyClosedSolenoid(\"FV-1\", coil = DigitalIn24V(\"position\"))"
        ),
        "coil takes one DigitalOut24V, fields out, ret; it is given an instance of another interface with fields feed, sig",
    );
    assert!(at.starts_with("plant.star:4:"), "{at}");
    // A net is not a circuit; a pin given twice is refused.
    fails(
        &format!("{head}NormallyClosedSolenoid(\"FV-1\", coil = Net(\"x\"))"),
        "coil takes one DigitalOut24V, fields out, ret; it is given a net",
    );
    fails(
        &format!(
            "{head}fill = DigitalOut24V(\"fill\")\nNormallyClosedSolenoid(\"FV-1\", coil = fill, A1 = Net(\"x\"))"
        ),
        "pin A1 is given through both",
    );
}

#[test]
fn a_library_type_knows_the_functions_that_made_it() {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "pf-family-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(root.join("parts")).unwrap();
    std::fs::write(
        root.join("pathfinder.json"),
        r#"{"libraries": {"parts": "parts"}}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("parts/relays.star"),
        r#"load("@pf/components.star", "ComponentType"); load("@pf/generics.star", "RELAY")
load("@pf/harness.star", "CableType", "Conductor")

def _relay(coil, poles):
    return ComponentType("acme.R" + coil, parent = RELAY, pins = ["A1", "A2"],
        part = Part(manufacturer = "Acme", contacts = "%d CO" % poles))

def _dc(volts):
    return _relay("%d V DC" % volts, 2)

R230 = _relay("230 V AC", 1)
R24 = _dc(24)
Single = ComponentType("acme.Single", parent = RELAY, pins = ["1", "2"])

def _cable(cores):
    return CableType("acme.Cable%d" % cores,
        conductors = {str(n + 1): Conductor("BK", mm2(1)) for n in range(cores)})

ONE = _cable(1)
TWO = _cable(2)
"#,
    )
    .unwrap();
    let libraries = pf_eval::catalogue::libraries(&root).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    let parts = libraries.iter().find(|l| l.name == "@parts").unwrap();
    let family = |name: &str| -> Vec<(String, String, Option<u32>)> {
        let defined = (parts.files[0].defines.iter())
            .find(|d| d.name == name)
            .unwrap_or_else(|| panic!("{name} is listed"));
        assert!(defined.record.as_ref().unwrap().get("made_by").is_none());
        (defined.made_by.iter())
            .map(|g| (g.name.clone(), g.file.clone(), g.line))
            .collect()
    };
    let generic = |name: &str, line| (name.to_owned(), "@parts/relays.star".to_owned(), Some(line));
    // Made by a helper: that helper is its family.
    assert_eq!(family("R230"), [generic("_relay", 4)]);
    // A helper that calls another makes a family within the other's: the
    // most general first.
    assert_eq!(family("R24"), [generic("_relay", 4), generic("_dc", 8)]);
    // A type stated at the top level is made by no function of the library.
    assert_eq!(family("Single"), []);
    // Through the standard library's own helpers, a cable of one conductor
    // or of two: the standard library is no family.
    assert_eq!(family("ONE"), [generic("_cable", 15)]);
    assert_eq!(family("TWO"), [generic("_cable", 15)]);
}

#[test]
fn the_libraries_are_read_again_once_a_file_they_read_changes() {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "pf-kept-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(root.join("parts")).unwrap();
    std::fs::write(
        root.join("pathfinder.json"),
        r#"{"libraries": {"parts": "parts"}}"#,
    )
    .unwrap();
    let relay = |name: &str, doc: &str| {
        format!(
            "load(\"@pf/components.star\", \"ComponentType\"); load(\"@pf/generics.star\", \"RELAY\")\n\
             {name} = ComponentType(\"acme.{name}\", parent = RELAY, pins = [\"A1\", \"A2\"], doc = {doc:?})\n"
        )
    };
    let listed = || -> Vec<(String, String, Option<String>)> {
        let libraries = pf_eval::catalogue::libraries(&root).unwrap();
        let parts = libraries.iter().find(|l| l.name == "@parts").unwrap();
        assert_eq!(parts.root, root.join("parts"));
        (parts.files.iter())
            .flat_map(|f| {
                f.defines
                    .iter()
                    .map(move |d| (f.path.clone(), d.name.clone(), d.doc.clone()))
            })
            .collect()
    };
    let one = |file: &str, name: &str, doc: &str| {
        (file.to_owned(), name.to_owned(), Some(doc.to_owned()))
    };
    std::fs::write(root.join("parts/relays.star"), relay("R1", "A relay.")).unwrap();
    assert_eq!(listed(), [one("relays.star", "R1", "A relay.")]);
    // Asked again with nothing changed, the same answer, read back.
    assert_eq!(listed(), [one("relays.star", "R1", "A relay.")]);
    // A file edited: its new text.
    std::fs::write(
        root.join("parts/relays.star"),
        relay("R1", "A relay, mended."),
    )
    .unwrap();
    assert_eq!(listed(), [one("relays.star", "R1", "A relay, mended.")]);
    // A file added, in a new folder.
    std::fs::create_dir_all(root.join("parts/more")).unwrap();
    std::fs::write(root.join("parts/more/coils.star"), relay("R2", "Another.")).unwrap();
    assert_eq!(
        listed(),
        [
            one("more/coils.star", "R2", "Another."),
            one("relays.star", "R1", "A relay, mended.")
        ]
    );
    // A file a library file loads, edited: what loads it reads it again.
    std::fs::write(
        root.join("parts/relays.star"),
        "load(\"more/coils.star\", \"R2\")\nR3 = R2\n",
    )
    .unwrap();
    std::fs::write(root.join("parts/more/coils.star"), relay("R2", "Changed.")).unwrap();
    let docs: Vec<Option<String>> = listed().into_iter().map(|(_, _, doc)| doc).collect();
    assert_eq!(
        docs,
        [Some("Changed.".to_owned()), Some("Changed.".to_owned())]
    );
    // A file gone.
    std::fs::remove_dir_all(root.join("parts/more")).unwrap();
    let files: Vec<String> = (pf_eval::catalogue::libraries(&root).unwrap().into_iter())
        .find(|l| l.name == "@parts")
        .unwrap()
        .files
        .into_iter()
        .map(|f| format!("{} {}", f.path, f.error.is_some()))
        .collect();
    assert_eq!(files, ["relays.star true"]);
    // The manifest names the library elsewhere: read from there.
    std::fs::create_dir_all(root.join("other")).unwrap();
    std::fs::write(root.join("other/r.star"), relay("R9", "Elsewhere.")).unwrap();
    std::fs::write(
        root.join("pathfinder.json"),
        r#"{"libraries": {"parts": "other"}}"#,
    )
    .unwrap();
    let libraries = pf_eval::catalogue::libraries(&root).unwrap();
    let parts = libraries.iter().find(|l| l.name == "@parts").unwrap();
    assert_eq!(parts.files[0].defines[0].name, "R9");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_module_picks_a_part_by_its_ratings() {
    let graph = build(
        r#"
load("@pf/components.star", "ComponentType"); load("@pf/generics.star", "MOTOR_PROTECTION_SWITCH")
load("@pf/ratings.star", "AC", "DC", "at_least", "first_fitting", "rated", "stated", "within")
def _starter(code, low, high):
    return ComponentType("t." + code, parent = MOTOR_PROTECTION_SWITCH, pins = ["1L1", "2T1"],
        part = Part(mpn = code, setting = (A(low), A(high)),
            icu = [AC(current = kA(100), voltage = V(400)), AC(current = kA(10), voltage = V(690))],
            utilisation = [AC(category = "AC-3", power = kW(0.75), voltage = V(400)),
                           DC(category = "DC-13", current = A(1), voltage = V(24))]))
SMALL = _starter("SMALL", 1.0, 1.6)
LARGE = _starter("LARGE", 1600, 2500)
MIDDLE = ComponentType("t.MIDDLE", parent = MOTOR_PROTECTION_SWITCH, pins = ["1L1", "2T1"],
    part = Part(mpn = "MIDDLE", setting = (mA(1600), mA(2500))))
picked = first_fitting([SMALL, MIDDLE], lambda part: within(A(1.9), stated(part, "setting")))
Component("Q", attributes = {
    "picked": stated(picked, "mpn"),
    "none": first_fitting([SMALL], lambda part: within(A(1.9), stated(part, "setting"))) == None,
    "mixed": within(A(1.9), (mA(1600), A(2.5))),
    "icu": len(rated(SMALL, "icu", voltage = V(400))),
    "icu_enough": at_least(rated(SMALL, "icu", voltage = V(400))[0]["current"], A(6000)),
    "ac3": rated(SMALL, "utilisation", category = "AC-3", type = "AC")[0]["power"],
    "dc": len(rated(SMALL, "utilisation", type = "DC")),
})
"#,
    );
    let q = &graph.instance("plant/Q").unwrap().attributes;
    assert_eq!(q["picked"], "MIDDLE");
    assert_eq!(q["none"], true);
    assert_eq!(q["mixed"], true);
    assert_eq!(q["icu"], 1);
    assert_eq!(q["icu_enough"], true);
    assert_eq!(q["ac3"], json!({"value": 0.75, "unit": "kW"}));
    assert_eq!(q["dc"], 1);
    let rating =
        |body: &str| format!("load(\"@pf/ratings.star\", \"AC\", \"part_of\")\nx = {body}\n");
    let at = fails(
        &rating("AC(current = V(24))"),
        "Rating: current takes a current, µA or mA or A or kA; got 24 V",
    );
    assert!(at.contains("plant.star:2"), "{at}");
    fails(&rating("AC(current = (A(2), A(1)))"), "the larger first");
    fails(&rating("part_of(\"MS132\")"), "part takes a part's type");
}

/// A query reads a value a type in the tree declares: a key none declares
/// fails, naming the closest; one declared and not stated, or left unread,
/// is no answer, named with the part.
#[test]
fn a_query_reads_a_declared_value_and_names_one_not_stated() {
    let sheet = |query: &str| {
        format!(
            r#"
load("@pf/components.star", "ComponentType", "Datasheet"); load("@pf/generics.star", "MOTOR_PROTECTION_SWITCH")
load("@pf/ratings.star", "rated", "stated")
SMALL = ComponentType("t.SMALL", parent = MOTOR_PROTECTION_SWITCH, pins = ["1"],
    part = Part(mpn = "S-1", setting = (A(1), A(1.6))),
    datasheet = Datasheet("https://example.com/s1", unread = {{"icu": "the page states none"}}))
x = {query}
"#
        )
    };
    fails(
        &sheet("stated(SMALL, \"settting\")"),
        "declares settting, did you mean setting?",
    );
    fails(&sheet("rated(SMALL, \"icu\")"), "t.SMALL states no icu");
    fails(
        &sheet("rated(SMALL, \"icu\")"),
        "its datasheet leaves it unread, the page states none",
    );
    fails(
        &sheet("stated(SMALL, \"trip_class\")"),
        "t.SMALL states no trip_class",
    );
}

#[test]
fn a_module_keeps_the_part_a_sheet_chose_where_it_serves_and_says_what_is_needed() {
    let sheet = |given: &str, current: &str| {
        format!(
            r#"
load("@pf/components.star", "ComponentType"); load("@pf/generics.star", "MOTOR_PROTECTION_SWITCH")
load("@pf/ratings.star", "choose", "stated", "within")
SMALL = ComponentType("t.SMALL", parent = MOTOR_PROTECTION_SWITCH, pins = ["1"], part = Part(mpn = "S-1", designation = "S-1", setting = (A(1), A(1.6))))
LARGE = ComponentType("t.LARGE", parent = MOTOR_PROTECTION_SWITCH, pins = ["1"], part = Part(mpn = "L-1", designation = "L-1", setting = (A(1.6), A(2.5))))
chosen = choose("Q1, the starter", {given}, [SMALL, LARGE], lambda part: within(A({current}), stated(part, "setting")),
    "a setting range that holds {current} A")
Component("Q", attributes = {{"chosen": stated(chosen, "designation")}})
"#
        )
    };
    let picked = |given: &str, current: &str| {
        build(&sheet(given, current))
            .instance("plant/Q")
            .unwrap()
            .attributes["chosen"]
            .clone()
    };
    assert_eq!(picked("None", "1.2"), "S-1");
    assert_eq!(picked("None", "2"), "L-1");
    assert_eq!(picked("LARGE", "1.6"), "L-1");
    fails(
        &sheet("SMALL", "2"),
        "Q1, the starter: S-1 was chosen and does not serve: it needs a setting range that holds 2 A",
    );
    fails(
        &sheet("None", "40"),
        "Q1, the starter: none of S-1, L-1 serves; it needs a setting range that holds 40 A",
    );
}

#[test]
fn a_quantity_a_range_and_a_rating_are_shown_in_words() {
    let shown = |value: &str| {
        let sheet = format!(
            "load(\"@pf/ratings.star\", \"AC\", \"DC\", \"shown\")\nComponent(\"Q\", attributes = {{\"words\": shown({value})}})\n"
        );
        build(&sheet).instance("plant/Q").unwrap().attributes["words"].clone()
    };
    assert_eq!(shown("A(1.9)"), "1.9 A");
    assert_eq!(shown("(A(1.6), A(2.5))"), "1.6 to 2.5 A");
    assert_eq!(shown("DC(voltage = V(24))"), "24 V DC");
    assert_eq!(
        shown("AC(category = \"AC-3\", current = A(9), voltage = V(400))"),
        "9 A 400 V AC AC-3"
    );
}

/// A call takes its ports, the values its type leaves open and its
/// settings: a value the part states is no parameter, even stated as it
/// is, and the error says so at the line.
#[test]
fn a_value_the_part_states_is_no_parameter_of_a_call() {
    let at = fails(
        "load(\"@pf/generics.star\", \"Contactor3\")\nContactor3(\"K1\", poles = 3)\n",
        "pf.Contactor3 has no parameter poles: the part states it itself (3). Remove it from this line.",
    );
    assert!(at.contains("plant.star:2"), "{at}");
    // A library's part: its own values, and what its datasheet leaves open.
    let part = "load(\"@pf/generics.star\", \"Contactor3\")\nload(\"@pf/components.star\", \"ComponentType\")\n\
                K = ComponentType(\"t.K\", parent = Contactor3, part = Part(mpn = \"K-1\", rated_current = A(9)))\n";
    fails(
        &format!("{part}K(\"K1\", rated_current = A(9))\n"),
        "t.K has no parameter rated_current: the part states it itself (9 A). Remove it from this line.",
    );
    fails(
        &format!("{part}K(\"K1\", thermal_current = A(20))\n"),
        "t.K has no parameter thermal_current: it is one part, K-1, and a value its part leaves open is its datasheet's",
    );
    fails(
        &format!("{part}K(\"K1\", mpn = \"K-2\")\n"),
        "t.K has no parameter mpn: the part states it itself (\"K-1\"). Remove it from this line.",
    );
    // A generic takes what it leaves open, and its settings.
    let graph = build(
        "load(\"@pf/generics.star\", \"MotorProtectionSwitch3\")\n\
         MotorProtectionSwitch3(\"Q1\", set = A(1.9), setting = (A(1.6), A(2.5)))\n",
    );
    let q1 = graph.instance("plant/Q1").unwrap();
    assert_eq!(q1.attributes["set"], json!({"value": 1.9, "unit": "A"}));
    assert_eq!(q1.aspects["part"]["poles"], 3);
}

/// A child's value wins over its parent's: a part under a three-pole
/// generic may state what the generic states otherwise.
#[test]
fn a_childs_value_wins_over_its_parents() {
    let graph = build(
        "load(\"@pf/generics.star\", \"Relay1CO\")\nload(\"@pf/components.star\", \"ComponentType\")\n\
         R = ComponentType(\"t.R\", parent = Relay1CO, part = Part(mpn = \"R-2\", contacts = \"1 CO, gold-plated\"))\n\
         R(\"K1\")\nRelay1CO(\"K2\")\n",
    );
    assert_eq!(
        graph.instance("plant/K1").unwrap().aspects["part"]["contacts"],
        "1 CO, gold-plated"
    );
    assert_eq!(
        graph.instance("plant/K2").unwrap().aspects["part"]["contacts"],
        "1 CO"
    );
    assert_eq!(
        graph.types["t.R"]["lineage"],
        json!(["pf.Part", "pf.Switchgear", "pf.Relay", "pf.Relay1CO", "t.R"])
    );
}

/// A line written for a generic builds with a library's part under it in
/// its place, as far as its ports and settings go; the values the part
/// states are taken off the line, and the error names each.
#[test]
fn a_line_written_for_a_parent_builds_with_its_child() {
    let types = "load(\"@pf/generics.star\", \"MotorProtectionSwitch3\")\nload(\"@pf/components.star\", \"ComponentType\")\n\
                 Q = ComponentType(\"t.Q\", parent = MotorProtectionSwitch3, part = Part(mpn = \"Q-1\", setting = (A(1.6), A(2.5))))\n\
                 l1, t1 = Net(\"L1\"), Net(\"T1\")\n";
    let line = |ty: &str, more: &str| {
        format!("{types}q1 = {ty}(\"Q1\", l1 = l1, t1 = t1, set = A(1.9){more})\n")
    };
    for ty in ["MotorProtectionSwitch3", "Q"] {
        let graph = build(&line(ty, ""));
        let q1 = graph.instance("plant/Q1").unwrap();
        assert_eq!(q1.attributes["set"], json!({"value": 1.9, "unit": "A"}));
        let marked: Vec<&str> = (graph.ports.iter())
            .filter(|p| p.instance == "plant/Q1")
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(marked, ["1L1", "2T1", "3L2", "4T2", "5L3", "6T3"]);
    }
    build(&line(
        "MotorProtectionSwitch3",
        ", setting = (A(1.6), A(2.5))",
    ));
    fails(
        &line("Q", ", setting = (A(1.6), A(2.5))"),
        "t.Q has no parameter setting: the part states it itself ((1.6 A, 2.5 A)). Remove it from this line.",
    );
}
