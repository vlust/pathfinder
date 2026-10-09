use pf_eval::{evaluate, evaluate_source, evaluate_with_options, EvaluateOptions};
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

const TYPE: &str = r#"
load("@pf/components.star", "ComponentType", "Attribute")
Device = ComponentType("test.Device", pins = {"1": Net, "process": Line},
    attributes = {"rating": Attribute(bar, required = True), "mode": Attribute(str, default = "NC", allowed = ["NC", "NO"])},
    datasheet = "https://example.com/device.pdf", doc = "Reusable device.", part = Part(kind = "device"))
"#;

#[test]
fn component_types_preserve_schema_documentation_and_fresh_typed_pins() {
    let graph = evaluate_source("plant.star", &format!("{TYPE}\na = Device(\"A\", rating = bar(30))\nb = Device(\"B\", rating = bar(40), mode = \"NO\")")).unwrap();
    let a = &graph.instances[1];
    let b = &graph.instances[2];
    assert_eq!(a.doc, b.doc);
    let ty = a.component_type.as_ref().unwrap();
    assert_eq!(ty.name, "test.Device");
    assert_eq!(
        ty.datasheet.as_deref(),
        Some("https://example.com/device.pdf")
    );
    assert_eq!(a.attributes["mode"], "NC");
    assert_eq!(b.attributes["mode"], "NO");
    assert_eq!(ty.schema["rating"]["type"], "bar");
    assert_eq!(ty.schema["rating"]["required"], true);
    assert_eq!(graph.ports.len(), 4);
    assert_ne!(graph.ports[0].net, graph.ports[2].net);
    assert_eq!(
        graph
            .ports
            .iter()
            .filter(|p| p.domain == pf_graph::Domain::Fluidic)
            .count(),
        2
    );
}

#[test]
fn component_types_reject_undeclared_fields_wrong_domains_and_invalid_defaults() {
    for (call, message) in [
        ("Device(\"A\")", "missing required attribute rating"),
        ("Device(\"A\", rating = 30)", "expects bar"),
        (
            "Device(\"A\", rating = bar(30), typo = 1)",
            "unknown parameter typo",
        ),
        (
            "Device(\"A\", rating = bar(30), mode = \"BAD\")",
            "not allowed",
        ),
        (
            "Device(\"A\", rating = bar(30), pins = {\"2\": Net()})",
            "unknown pin 2",
        ),
        (
            "Device(\"A\", rating = bar(30), pins = {\"process\": Net()})",
            "expects fluidic",
        ),
        (
            "Device(\"A\", rating = bar(30), pins = {\"1\": Line()})",
            "expects electrical",
        ),
        (
            "Device(\"A\", rating = bar(30), properties = {})",
            "unknown parameter properties",
        ),
        (
            "Device(\"A\", rating = bar(30), datasheet = \"https://example.com/other\")",
            "unknown parameter datasheet",
        ),
        (
            "Attribute(int, default = \"bad\")",
            "default does not match",
        ),
        (
            "Attribute(str, default = \"a\", allowed = [\"b\"])",
            "default is not allowed",
        ),
        (
            "ComponentType(\"Bad\", pins = {}, datasheet = \"javascript:alert(1)\")",
            "HTTP(S)",
        ),
    ] {
        let error = evaluate_source("plant.star", &format!("{TYPE}\n{call}"))
            .unwrap_err()
            .to_string();
        assert!(error.contains(message), "{call}: {error}");
    }
}

#[test]
fn component_schema_is_copied_and_implicit_names_do_not_alias() {
    let graph = evaluate_source(
        "plant.star",
        r#"
load("@pf/components.star", "ComponentType", "Attribute")
fields = {"mode": Attribute(str, default = "a", allowed = ["a", "b"])}
A = ComponentType("A", pins = {"c": Net}, attributes = fields)
fields["mode"]["default"] = "b"
A("a.b")
B = ComponentType("B", pins = {"b.c": Net})
B("a")
"#,
    )
    .unwrap();
    assert_eq!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "plant/a.b")
            .unwrap()
            .attributes["mode"],
        "a"
    );
    assert_ne!(graph.ports[0].net, graph.ports[1].net);
}

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Project(PathBuf);
impl Project {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "pf-types-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn independent_projects_import_one_shared_library_and_reject_root_escape() {
    let project = Project::new();
    project.write("pathfinder.json", r#"{"libraries":{"parts":"shared"}}"#);
    project.write("shared/device.star", TYPE);
    for folder in ["one", "two"] {
        project.write(
            &format!("{folder}/plant.star"),
            "load(\"@parts/device.star\", \"Device\")\nDevice(\"D\", rating = bar(40))",
        );
        assert_eq!(
            evaluate(&project.0.join(format!("{folder}/plant.star")))
                .unwrap()
                .instances
                .len(),
            2
        );
    }
    project.write("secret.star", "answer = 42");
    project.write(
        "one/plant.star",
        "load(\"@parts/../secret.star\", \"answer\")",
    );
    assert!(evaluate(&project.0.join("one/plant.star"))
        .unwrap_err()
        .to_string()
        .contains("escapes"));
    project.write(
        "one/plant.star",
        "load(\"@missing/device.star\", \"Device\")",
    );
    assert!(evaluate(&project.0.join("one/plant.star"))
        .unwrap_err()
        .to_string()
        .contains("unknown shared library"));
    project.write("pathfinder.json", r#"{"libraries":{"pf":"shared"}}"#);
    assert!(evaluate(&project.0.join("two/plant.star"))
        .unwrap_err()
        .to_string()
        .contains("reserved library"));
    project.write("pathfinder.json", r#"{"libraries":{}}"#);
    let graph = evaluate_with_options(
        &project.0.join("two/plant.star"),
        &EvaluateOptions {
            libraries: [("parts".into(), project.0.join("shared"))].into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(graph.instances.len(), 2);
}

#[test]
fn harness_pairs_remain_insulated_and_screen_drain_are_traceable() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/harnessing/plant.star");
    let graph = evaluate(&source).unwrap();
    let core_nodes: Vec<_> = ["1", "2", "3", "4"]
        .iter()
        .map(|pin| {
            graph
                .nodes
                .iter()
                .find(|node| node.ports.contains(&format!("plant/DATA-LINK/W1:A.{pin}")))
                .unwrap()
        })
        .collect();
    for (i, node) in core_nodes.iter().enumerate() {
        for other in &core_nodes[i + 1..] {
            assert_ne!(node.id, other.id);
        }
    }
    let screen = graph
        .nodes
        .iter()
        .find(|node| node.ports.contains(&"plant/DATA-LINK/W1:A.S".into()))
        .unwrap();
    for pin in ["B.S", "A.D", "B.D"] {
        assert!(screen.ports.contains(&format!("plant/DATA-LINK/W1:{pin}")));
    }
    assert!(screen.ports.contains(&"plant/DATA-LINK/PE1:PE".into()));
    assert_eq!(screen.ports.len(), 5);
    let cores: Vec<_> = graph
        .links
        .iter()
        .filter(|l| l.component == "plant/DATA-LINK/W1" && l.kind.as_deref() == Some("core"))
        .collect();
    assert!(cores
        .iter()
        .all(|l| l.role == pf_graph::LinkRole::Conductor));
    assert_eq!(cores.len(), 4);
    assert_eq!(cores.iter().filter(|s| s.attrs["pair"] == "P1").count(), 2);
    assert!(cores
        .iter()
        .all(|s| s.attrs["gauge"] == json!({"value":24,"unit":"AWG"})));
}

#[test]
fn cable_types_reject_invalid_pair_and_shield_membership() {
    let prefix = r#"
load("@pf/harness.star", "Core", "CableType")
cores = {"1": Core("WH", mm2(0.5)), "2": Core("BN", mm2(0.5))}
"#;
    for (config, message) in [
        ("pairs = {\"P1\": [\"1\", \"1\"]}", "two distinct"),
        ("pairs = {\"P1\": [\"1\", \"3\"]}", "unknown or multiply"),
        (
            "pairs = {\"P1\": [\"1\", \"2\"], \"P2\": [\"1\", \"2\"]}",
            "unknown or multiply",
        ),
        (
            "shields = {\"S\": {\"cores\": [\"9\"], \"layers\": [\"foil\"]}}",
            "identify the cores",
        ),
        (
            "shields = {\"S\": {\"cores\": [\"1\"], \"layers\": [\"foil\"], \"drain\": \"1\"}}",
            "duplicate cable conductor",
        ),
    ] {
        let error = evaluate_source(
            "plant.star",
            &format!("{prefix}\nC = CableType(\"Test\", cores = cores, {config})"),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains(message), "{error}");
    }
}
