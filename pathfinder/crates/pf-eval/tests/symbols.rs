use pf_eval::evaluate_source;
use pf_graph::Design;

const DEFINITION: &str = r#"
S = symbol("project.contact", size = (80, 40),
    draw = ["M 0 20 H 80", {"d": "M 30 10 H 50 V 30 H 30 Z", "fill": "surface"}],
    anchors = {"a": (0, 20), "b": (80, 20)}, doc = "A custom contact.")
"#;

#[test]
fn symbols_are_shared_presentations_with_independent_domain_bindings() {
    let graph = evaluate_source(
        "plant.star",
        &format!(
            r#"{DEFINITION}
Component("V", pins = {{"inlet": Line(), "outlet": Line(), "p": Net(), "n": Net()}},
    symbol = {{"fluidic": S(a = "inlet", b = "outlet"), "electrical": S(a = "p", b = "n")}})
Component("X", pins = ["a", "b"], symbol = S)
Presentation(symbol = S(a = "io.first", b = "io.second"))
"#
        ),
    )
    .unwrap();
    assert_eq!(graph.instances.len(), 3);
    assert_eq!(graph.ports.len(), 6);
    assert!(graph.links.is_empty());
    assert_eq!(graph.nodes.len(), 6, "symbols never join their anchors");
    assert_eq!(graph.symbols.len(), 1, "shared geometry is registered once");
    let valve = graph
        .instances
        .iter()
        .find(|i| i.path == "plant/V")
        .unwrap();
    assert_eq!(valve.symbol["fluidic"].anchors["a"], "inlet");
    assert_eq!(valve.symbol["electrical"].anchors["a"], "p");
    let roundtrip: Design = serde_json::from_str(&serde_json::to_string(&graph).unwrap()).unwrap();
    assert_eq!(graph, roundtrip);
    roundtrip.validate().unwrap();
}

#[test]
fn symbol_errors_identify_bad_geometry_bindings_and_conflicting_names() {
    for (body, message) in [
        ("Component(\"X\", pins = [\"a\"], symbol = S(unknown = \"a\"))", "has no anchor"),
        ("Component(\"X\", pins = [\"a\"], symbol = S(a = \"missing\"))", "not one of this component's pins"),
        ("Component(\"X\", symbol = {\"magic\": S})", "unknown symbol view"),
        ("Component(\"X\", symbol = {})", "at least one drawing"),
        ("Component(\"X\", symbol = \"project.contact\")", "symbol() value"),
        ("symbol(\"bad\", size = (0, 40), draw = [\"M 0 0\"], anchors = {})", "symbol width"),
        ("symbol(\"bad\", size = (40, 40), draw = [\"M 0 0 <script>\"], anchors = {})", "path commands and numbers"),
        ("symbol(\"bad\", size = (40, 40), draw = [\"M 0 0\"], anchors = {\"a\": (41, 20)})", "outside the symbol"),
        ("Presentation(symbol = S)\nPresentation(kind = \"contact\")", "already declares its Presentation"),
        ("Component(\"X\", symbol = S)\nComponent(\"Y\", symbol = symbol(\"project.contact\", size = (10, 10), draw = [\"M 0 0 H 10\"], anchors = {}))", "duplicate symbol"),
    ] {
        let error = evaluate_source("plant.star", &format!("{DEFINITION}\n{body}"))
            .unwrap_err().to_string();
        assert!(error.contains(message), "expected {message:?}: {error}");
    }
}

#[test]
fn unused_symbols_create_no_graph_records_and_older_graphs_load() {
    let graph = evaluate_source("plant.star", DEFINITION).unwrap();
    assert_eq!(graph.instances.len(), 1);
    assert!(graph.symbols.is_empty());
    let json = serde_json::to_value(&graph).unwrap();
    assert!(json.get("symbols").is_none());
    assert!(json["instances"][0].get("symbol").is_none());
    let loaded: Design = serde_json::from_value(json).unwrap();
    assert_eq!(loaded, graph);
}

#[test]
fn saved_graph_validation_rejects_unknown_symbols_and_anchors() {
    let graph = evaluate_source(
        "plant.star",
        &format!("{DEFINITION}\nComponent(\"X\", pins = [\"a\", \"b\"], symbol = S)"),
    )
    .unwrap();
    let mut missing = graph.clone();
    missing.symbols.clear();
    assert!(missing
        .validate()
        .unwrap_err()
        .to_string()
        .contains("unknown symbol"));
    let mut bad = graph;
    bad.instances
        .iter_mut()
        .find(|i| i.path == "plant/X")
        .unwrap()
        .symbol
        .get_mut("default")
        .unwrap()
        .anchors
        .insert("unknown".into(), "a".into());
    assert!(bad
        .validate()
        .unwrap_err()
        .to_string()
        .contains("symbol anchor"));
}
