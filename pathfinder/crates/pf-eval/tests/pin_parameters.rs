use pf_eval::evaluate_source;

const DEVICE: &str = r#"
load("@pf/components.star", "ComponentType", "Pin", "Attribute", "Contact")
Device = ComponentType("test.Device", pins = {
    "p": Pin("1", Net, required = True, doc = "Supply contact"),
    "n": Pin("2", Net),
    "service": Line,
}, attributes = {"rating": Attribute(int, default = 24)},
    links = [Contact("1", "2", kind = "terminal")])
source = Net("supply")
return_net = Net("return")
service = Line("service")
"#;

#[test]
fn named_parameters_produce_the_same_physical_graph_as_pin_maps() {
    let named = evaluate_source(
        "plant.star",
        &format!("{DEVICE}\nDevice(\"D\", p = source, n = return_net, service = service)"),
    )
    .unwrap();
    let physical = evaluate_source(
        "plant.star",
        &format!(
        "{DEVICE}\nDevice(\"D\", pins = {{\"1\": source, \"2\": return_net, \"service\": service}})"
    ),
    )
    .unwrap();
    assert_eq!(named, physical);
    assert_eq!(
        named.instances.len(),
        2,
        "no wrapper assembly is introduced"
    );
    assert_eq!(
        named
            .ports
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["1", "2", "service"]
    );
    assert_eq!(named.links.len(), 1);
}

#[test]
fn aliases_access_the_original_nets_and_omitted_pins_stay_fresh() {
    let graph = evaluate_source(
        "plant.star",
        &format!(
            r#"{DEVICE}
a = Device("A", p = source)
b = Device("B", pins = {{"1": source}})
_same = None if a.p == a["1"] and a.n == a["2"] else fail("alias created a different net")
_fresh = None if a.n != b.n else fail("implicit nets leaked between instances")
_names = None if "p" in dir(a) and "n" in dir(a) else fail("aliases missing from discovery")
Component("Witness", pins = {{"p": a.p, "n": a.n, "physical": a["2"]}})
"#
        ),
    )
    .unwrap();
    assert_eq!(graph.instances.len(), 4);
    assert_eq!(graph.ports.len(), 9);
    assert!(graph
        .ports
        .iter()
        .filter(|p| p.instance == "plant/A")
        .all(|p| p.name != "p" && p.name != "n"));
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
        (
            "Device(\"D\", pins = {\"1\": None}, p = source)",
            "supplied through both pins and p",
        ),
        ("Device(\"D\", pins = {\"p\": source})", "unknown pin p"),
        (
            "Device(\"D\", p = source, rating = \"bad\")",
            "attribute rating expects int",
        ),
    ] {
        let error = evaluate_source("plant.star", &format!("{DEVICE}\n{call}"))
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{call}: {error}");
    }
}

#[test]
fn pin_declarations_reject_ambiguous_or_unusable_parameters() {
    let prelude = "load(\"@pf/components.star\", \"ComponentType\", \"Pin\", \"Attribute\")\n";
    for (definition, expected) in [
        ("ComponentType(\"D\", pins = {\"p\": Pin(\"1\", Net), \"n\": Pin(\"1\", Net)})", "duplicate physical pin 1"),
        ("ComponentType(\"D\", pins = {\"p\": Pin(\"1\", Net), \"physical_p\": Pin(\"p\", Net)})", "shadows physical pin p"),
        ("ComponentType(\"D\", pins = {\"name\": Pin(\"1\", Net)})", "conflicting pin parameter name"),
        ("ComponentType(\"D\", pins = {\"a.b\": Pin(\"1\", Net)})", "conflicting pin parameter a.b"),
        ("ComponentType(\"D\", pins = {\"1\": Pin(\"1\", Net)})", "conflicting pin parameter 1"),
        ("ComponentType(\"D\", pins = {\"for\": Pin(\"1\", Net)})", "conflicting pin parameter for"),
        ("ComponentType(\"D\", pins = {\"rating\": Pin(\"1\", Net)}, attributes = {\"rating\": Attribute(int)})", "conflicting pin parameter rating"),
        ("Pin(\"\", Net)", "nonempty physical marking"),
        ("Pin(\"1\", int)", "domain must be Net or Line"),
        ("Pin(\"1\", Net, required = 1)", "required must be bool"),
    ] {
        let error = evaluate_source("plant.star", &format!("{prelude}{definition}")).unwrap_err().to_string();
        assert!(error.contains(expected), "{definition}: {error}");
    }
}

#[test]
fn declarations_are_copied_and_reserved_physical_markings_remain_usable() {
    let graph = evaluate_source(
        "plant.star",
        r#"
load("@pf/components.star", "ComponentType", "Pin")
pins = {"p": Pin("1", Net), "name": Net}
D = ComponentType("D", pins = pins)
pins["p"]["physical"] = "9"
D("D", p = Net("supply"), pins = {"name": Net("named_contact")})
"#,
    )
    .unwrap();
    assert_eq!(
        graph
            .ports
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["1", "name"]
    );
}

#[test]
fn native_component_aliases_cannot_target_missing_or_shadowed_contacts() {
    for aliases in [r#"{"p":"missing"}"#, r#"{"1":"2"}"#, r#"{"bad.name":"1"}"#] {
        assert!(evaluate_source(
            "plant.star",
            &format!("Component(\"X\", pins = [\"1\", \"2\"], pin_aliases = {aliases})")
        )
        .is_err());
    }
}

#[test]
fn cable_end_parameters_preserve_conductor_identity_and_validate_their_mapping() {
    let prefix = r#"
load("@pf/harness.star", "CableType", "Core")
Wire = CableType("Wire", cores = {"1": Core("RD", mm2(0.5))},
    pin_names = {"a": "A.1", "b": "B.1"})
a = Net("source")
b = Net("sink")
"#;
    let named = evaluate_source("plant.star", &format!("{prefix}\nw = Wire(\"W\", a = a, b = b, length = mm(100))\nComponent(\"X\", pins = {{\"1\": w.a}})")).unwrap();
    let physical = evaluate_source("plant.star", &format!("{prefix}\nw = Wire(\"W\", pins = {{\"A.1\": a, \"B.1\": b}}, length = mm(100))\nComponent(\"X\", pins = {{\"1\": w[\"A.1\"]}})")).unwrap();
    assert_eq!(named, physical);
    for (mapping, expected) in [
        (r#"{"a":"A.9"}"#, "unknown physical pin"),
        (r#"{"a":"A.1", "b":"A.1"}"#, "more than once"),
        (r#"{"length":"A.1"}"#, "conflicting pin parameter length"),
    ] {
        let source = format!(
            r#"load("@pf/harness.star", "CableType", "Core")
CableType("Bad", cores = {{"1": Core("RD", mm2(0.5))}}, pin_names = {mapping})"#
        );
        let error = evaluate_source("plant.star", &source)
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{error}");
    }
}
