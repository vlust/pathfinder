use std::path::Path;

use pf_eval::{evaluate, evaluate_source};
use pf_graph::{diff, Design, Domain, InstanceKind, Level, LinkRole};
use serde_json::json;

const VALVE: &str = include_str!("../../../tests/fixtures/parts/SolenoidValve.star");
const WIRE: &str = include_str!("../../../tests/fixtures/parts/Wire.star");

#[test]
fn valve_has_four_separate_ports_in_two_domains() {
    let graph = evaluate_source("SolenoidValve.star", VALVE).unwrap();
    assert_eq!(graph.instances.len(), 2);
    assert_eq!(graph.ports.len(), 4);
    assert_eq!(graph.nodes.len(), 4);
    assert_eq!(
        graph
            .ports
            .iter()
            .filter(|p| p.domain == Domain::Electrical)
            .count(),
        2
    );
    assert_eq!(
        graph
            .ports
            .iter()
            .filter(|p| p.domain == Domain::Fluidic)
            .count(),
        2
    );
    assert!(graph.links.is_empty());
    assert!(graph.diagnostics.is_empty());
    let valve = graph
        .instances
        .iter()
        .find(|i| i.kind == InstanceKind::Component)
        .unwrap();
    assert_eq!(valve.path, "SolenoidValve/FV-101");
    assert!(!valve.edge);
    assert_eq!(valve.tag.as_deref(), Some("FV-101"));
    assert_eq!(
        valve.part.as_ref().unwrap().attrs["manufacturer"],
        "Bürkert"
    );
    assert_eq!(valve.properties["pn"], json!({"value": 16, "unit": "bar"}));
    assert_eq!(valve.properties["dn"], json!({"value": 2, "unit": "DN"}));
    assert_eq!(
        serde_json::from_str::<Design>(&serde_json::to_string(&graph).unwrap()).unwrap(),
        graph
    );
    assert_eq!(
        evaluate_source("/different/directory/SolenoidValve.star", VALVE).unwrap(),
        graph
    );
}

#[test]
fn cable_retains_component_owned_links_and_connector_topology() {
    let graph = evaluate_source("Wire.star", WIRE).unwrap();
    assert_eq!(graph.instances.len(), 4);
    assert_eq!(graph.ports.len(), 8);
    assert_eq!(graph.nets.len(), 4);
    assert_eq!(graph.links.len(), 2);
    assert_eq!(graph.nodes.len(), 2);
    for (index, node) in graph.nodes.iter().enumerate() {
        let pin = index + 1;
        assert_eq!(
            node.ports,
            [
                format!("Wire/W1:A.{pin}"),
                format!("Wire/W1:B.{pin}"),
                format!("Wire/X1:{pin}"),
                format!("Wire/X2:{pin}")
            ]
        );
        assert_eq!(
            node.nets,
            [format!("Wire/net:X1.{pin}"), format!("Wire/net:X2.{pin}")]
        );
    }
    assert!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "Wire/W1")
            .unwrap()
            .edge
    );
    assert!(graph
        .instances
        .iter()
        .filter(|i| i.path != "Wire/W1")
        .all(|i| !i.edge));
    for (index, link) in graph.links.iter().enumerate() {
        let pin = index + 1;
        assert_eq!(link.component, "Wire/W1");
        assert_eq!(link.role, LinkRole::Conductor);
        assert_eq!(link.kind.as_deref(), Some("core"));
        // Each end is the exact contact, not whatever shares its net.
        assert_eq!(link.a, format!("Wire/W1:A.{pin}"));
        assert_eq!(link.b, format!("Wire/W1:B.{pin}"));
        assert_eq!(link.attrs["gauge"], json!({"value": 0.5, "unit": "mm2"}));
        assert_eq!(link.attrs["length"], json!({"value": 2500, "unit": "mm"}));
    }
}

#[test]
fn repeated_port_access_reuses_the_net_and_unbound_pins_remain_in_ir() {
    let graph = evaluate_source(
        "plant.star",
        r#"
x = Component("X", pins = ["p", "unused"])
y = Component("Y", pins = {"p": x.p, "q": x["p"]})
Component("Checks", properties = {"same_port": x.p == x["p"], "same_connection": x.p.net == y.q.net,
    "distinct_contacts": x.p != y.q, "port": x.p.name, "owner": x.p.component, "type": type(x.p)})
"#,
    )
    .unwrap();
    assert_eq!(graph.nets.len(), 2);
    assert_eq!(graph.ports.len(), 4);
    assert_eq!(
        graph
            .nodes
            .iter()
            .map(|n| n.ports.len())
            .collect::<Vec<_>>(),
        [3, 1]
    );
    let checks = graph
        .instances
        .iter()
        .find(|i| i.path == "plant/Checks")
        .unwrap();
    assert_eq!(checks.properties["same_port"], true);
    assert_eq!(checks.properties["same_connection"], true);
    assert_eq!(checks.properties["distinct_contacts"], true);
    assert_eq!(checks.properties["port"], "p");
    assert_eq!(checks.properties["owner"], "plant/X");
    assert_eq!(checks.properties["type"], "port");
}

#[test]
fn a_tube_is_a_component_whose_link_joins_its_own_ports() {
    let graph = evaluate_source(
        "plant.star",
        r#"
a = Line("a")
b = Line("b")
Component("T1", pins = {"a": a, "b": b},
    links = [link("a", "b", kind = "tube", length = mm(100), dn = DN(8))])
"#,
    )
    .unwrap();
    assert_eq!(graph.links[0].component, "plant/T1");
    assert_eq!(graph.links[0].id, "plant/T1/link#0");
    assert_eq!(graph.links[0].role, LinkRole::Conductor);
    assert_eq!(graph.nodes.len(), 1);
    assert_eq!(graph.nodes[0].domain, Domain::Fluidic);
}

#[test]
fn port_groups_collect_pins_by_their_prefix() {
    let graph = evaluate_source(
        "plant.star",
        r#"
x = Component("X", pins = ["face.1", "face.2", "back.1"])
Component("Checks", properties = {
    "contacts": sorted(dir(x.face)), "count": len(x.face),
    "first": x.face["1"] == x["face.1"], "type": type(x.face),
})
"#,
    )
    .unwrap();
    let checks = &graph
        .instances
        .iter()
        .find(|i| i.path == "plant/Checks")
        .unwrap()
        .properties;
    assert_eq!(checks["contacts"], json!(["1", "2"]));
    assert_eq!(checks["count"], 2);
    assert_eq!(checks["first"], true);
    assert_eq!(checks["type"], "port_group");
}

#[test]
fn quantities_preserve_values_and_compare_by_number_and_unit() {
    let graph = evaluate_source(
        "plant.star",
        r#"
Component("Q", properties = {
    "zero": mm(0), "negative": mm(-2), "fraction": mm2(0.5),
    "equal": mm(2) == mm(2.0), "different": mm(2) == bar(2),
    "value": mm(2).value, "unit": mm(2).unit,
})
"#,
    )
    .unwrap();
    let props = &graph.instances[1].properties;
    assert_eq!(props["equal"], true);
    assert_eq!(props["different"], false);
    assert_eq!(props["zero"], json!({"value": 0, "unit": "mm"}));
    assert_eq!(props["negative"], json!({"value": -2, "unit": "mm"}));
    assert_eq!(props["fraction"], json!({"value": 0.5, "unit": "mm2"}));
    assert_eq!(props["value"], 2);
    assert_eq!(props["unit"], "mm");
}

#[test]
fn part_and_properties_capture_json_at_declaration_time() {
    let graph = evaluate_source(
        "plant.star",
        r#"
spec = {"ratings": [1, 2], "length": mm(10), "enabled": True, "extra": None}
part = Part(mpn = "P1", spec = spec)
Component("C", part = part, properties = spec)
spec["ratings"].append(3)
"#,
    )
    .unwrap();
    let component = &graph.instances[1];
    assert_eq!(component.properties["ratings"], json!([1, 2]));
    assert_eq!(
        component.part.as_ref().unwrap().attrs["spec"]["ratings"],
        json!([1, 2])
    );
}

#[test]
fn adding_an_earlier_component_keeps_existing_implicit_net_ids() {
    let before = evaluate_source("plant.star", "Component('Z', pins=['p'])").unwrap();
    let after = evaluate_source(
        "plant.star",
        "Component('A', pins=['p'])\nComponent('Z', pins=['p'])",
    )
    .unwrap();
    let delta = diff(&before, &after);
    assert_eq!(delta.nets.added, ["plant/net:A.p"]);
    assert!(delta.nets.changed.is_empty());
    assert!(delta.nets.removed.is_empty());
    assert!(delta.nodes.changed.is_empty());
    assert!(delta.nodes.removed.is_empty());
}

#[test]
fn dots_in_component_and_pin_names_do_not_alias_implicit_nets() {
    let graph = evaluate_source(
        "plant.star",
        "Component('a.b', pins=['c'])\nComponent('a', pins=['b.c'])",
    )
    .unwrap();
    assert_eq!(graph.nets.len(), 2);
    assert_ne!(graph.nets[0].id, graph.nets[1].id);
}

#[test]
fn errors_include_source_locations_and_a_failed_build_does_not_leak_state() {
    let error =
        evaluate_source(
            "broken.star",
            "a = Net()\nb = Line()\nComponent('X', pins = {'a': a, 'b': b}, links = [link('a', 'b')])\n",
        )
        .unwrap_err();
    assert!(
        error.diagnostic.at.starts_with("broken.star:3:"),
        "{}",
        error.diagnostic.at
    );
    assert!(error.diagnostic.message.contains("different domains"));
    assert_eq!(error.diagnostic.level, Level::Error);
    assert_eq!(
        evaluate_source("broken.star", "Net()").unwrap().nets[0].id,
        "broken/net#0"
    );
    let error = evaluate_source("broken.star", "Component(\n").unwrap_err();
    assert!(error.diagnostic.at.starts_with("broken.star:"));
}

#[test]
fn invalid_declarations_fail_instead_of_silently_disappearing() {
    for (source, expected) in [
        ("Component('X')\nComponent('X')", "duplicate instance"),
        ("Component('X', pins=['p', 'p'])", "duplicate pin"),
        ("Component('X', pins={'p': 'fake-net'})", "expected a Net"),
        (
            "Component('X', pins={1: Net()})",
            "pin names must be strings",
        ),
        ("Component('X', pins=['bad:pin'])", "name must be"),
        ("Component('X', pins=['p']).q", "q"),
        ("Component('X', pins=['p'])['q']", "unknown pin q"),
        ("Component('X', pins=['p'])[1]", "pin name must be a string"),
        ("Component('X', part={})", "part must be a Part"),
        (
            "Component('X', properties=[])",
            "properties must be a dictionary",
        ),
        (
            "Component('X', properties={'bad': Net()})",
            "must be JSON data",
        ),
        (
            "Component('X', links=[None])",
            "links must contain link() declarations",
        ),
        (
            "Component('X', pins=['a'], links=[link('a', 'b')])",
            "not one of this component's pins",
        ),
        ("link('a', 'a')", "cannot be both of its ends"),
        ("link('a', 'b', role='wire')", "unknown link role"),
        ("link('a', 'b', kind=' ')", "must not be blank"),
        ("segment(Net(), Net())", "segment"),
        ("mm('5')", "finite number"),
        ("mm(True)", "finite number"),
        ("mm(float('inf'))", "finite number"),
        ("mm(float('nan'))", "finite number"),
        ("mm(2) + mm(3)", "+"),
        ("Component('X', typo=True)", "typo"),
        ("Component('X', tag=42)", "tag must be a string"),
        ("Net(42)", "net name must be a string"),
        (
            "Component('X', properties={'bad': float('nan')})",
            "must be JSON data",
        ),
        ("Part(spec={1: 'ambiguous'})", "must be JSON data"),
        (
            "items = []\nitems.append(items)\nPart(spec=items)",
            "must be JSON data",
        ),
        ("load('other.star', 'part')", "cannot resolve"),
        ("Module('other.star')", "cannot resolve"),
    ] {
        let error = evaluate_source("invalid.star", source).expect_err(source);
        assert!(
            error.diagnostic.message.contains(expected),
            "{source}: expected {expected:?}, got {error}"
        );
        assert!(
            error.diagnostic.at.starts_with("invalid.star:"),
            "{source}: {error}"
        );
    }
}

#[test]
fn optional_metadata_accepts_explicit_none() {
    let graph = evaluate_source(
        "plant.star",
        "Component('X', pins=None, part=None, links=None, properties=None, tag=None)",
    )
    .unwrap();
    assert!(graph.instances[1].tag.is_none());
    assert!(graph.ports.is_empty());
}

#[test]
fn file_evaluation_and_missing_file_errors_are_supported() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/parts/SolenoidValve.star");
    assert_eq!(
        evaluate(&path).unwrap(),
        evaluate_source("SolenoidValve.star", VALVE).unwrap()
    );
    let error = evaluate(&path.join("missing.star")).unwrap_err();
    assert!(error.diagnostic.message.contains("cannot read source"));
}
