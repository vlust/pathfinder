use pf_eval::{evaluate, evaluate_source};
use pf_graph::{Design, EndpointKind};
use std::path::Path;

const BASE: &str = r#"
Field = interface(p = Net, n = Net)
field = io("field", Field, optional = True)
Component("J1", pins = {"1": field.p, "2": field.n, "3": Net("spare")})
endpoint("face", kind = "connector", contacts = {"1": "J1:1", "2": "J1:2", "3": "J1:3"})
"#;

fn build(extra: &str) -> Design {
    evaluate_source("plant.star", &format!("{BASE}\n{extra}")).unwrap()
}

#[test]
fn exposures_preserve_hardware_continuity_and_spares() {
    let plain = build("");
    let graph = build("expose(\"field\", at = \"face\")");
    assert_eq!(plain.ports, graph.ports);
    assert_eq!(plain.nets, graph.nets);
    assert_eq!(plain.nodes, graph.nodes);
    assert_eq!(plain.links, graph.links);
    assert_eq!(plain.instances.len(), graph.instances.len());
    let endpoints = graph.external_interfaces("plant").unwrap();
    assert_eq!(endpoints.len(), 1);
    assert_eq!(endpoints[0].kind, EndpointKind::Connector);
    assert_eq!(
        endpoints[0].contacts["p"].port.as_deref(),
        Some("plant/J1:1")
    );
    assert_eq!(
        endpoints[0].contacts["n"].port.as_deref(),
        Some("plant/J1:2")
    );
    assert_eq!(endpoints[0].contacts.len(), 2);
    assert_eq!(graph.instances[0].endpoints["face"].contacts.len(), 3);
    let decoded: Design = serde_json::from_str(&serde_json::to_string(&graph).unwrap()).unwrap();
    decoded.validate().unwrap();
    assert_eq!(graph, decoded);
    assert_eq!(pf_graph::diff(&plain, &graph).instances.changed, ["plant"]);
}

#[test]
fn unspecified_interfaces_entries_and_leads_need_no_fake_component() {
    for (declaration, kind) in [
        ("expose(\"field\")", EndpointKind::Interface),
        ("expose(\"field\", kind = \"leads\")", EndpointKind::Leads),
        ("expose(\"field\", kind = \"entry\")", EndpointKind::Entry),
    ] {
        let graph = build(declaration);
        let endpoints = graph.external_interfaces("plant").unwrap();
        assert_eq!(endpoints[0].kind, kind);
        assert!(endpoints[0].endpoint.is_none());
        assert!(endpoints[0].contacts.values().all(|c| c.port.is_none()));
        assert_eq!(graph.instances.len(), 2);
    }
    assert!(build("").external_interfaces("plant").unwrap().is_empty());
    let entry = build("expose(\"field\", at = \"face\", kind = \"entry\")");
    assert_eq!(
        entry.external_interfaces("plant").unwrap()[0].contacts["p"]
            .port
            .as_deref(),
        Some("plant/J1:1")
    );
}

#[test]
fn split_interfaces_and_shared_connectors_keep_physical_identity() {
    let graph = build(
        r#"
expose("field", at = "face", pins = {"p": "1"})
expose("field", at = "face", pins = {"n": "2"})
"#,
    );
    let ends = graph.external_interfaces("plant").unwrap();
    assert_eq!(ends.len(), 2);
    assert_eq!(ends[0].endpoint, ends[1].endpoint);
    let split = build(
        r#"
endpoint("other", kind = "pads", contacts = {"N": "J1:2"})
expose("field", at = "face", pins = {"p": "1"})
expose("field", at = "other", pins = {"n": "N"})
"#,
    );
    let ends = split.external_interfaces("plant").unwrap();
    assert_ne!(ends[0].endpoint, ends[1].endpoint);
    assert_eq!(ends[1].kind, EndpointKind::Pads);
}

#[test]
fn shared_nets_require_an_explicit_contact_choice() {
    let source = r#"
signal = io("signal", Net, optional = True)
Component("J", pins = {"1": signal, "2": signal})
endpoint("face", kind = "connector", contacts = {"1": "J:1", "2": "J:2"})
"#;
    let ambiguous = evaluate_source(
        "plant.star",
        &format!("{source}\nexpose(\"signal\", at = \"face\")"),
    );
    assert!(ambiguous.unwrap_err().to_string().contains("found 2"));
    let graph = evaluate_source(
        "plant.star",
        &format!("{source}\nexpose(\"signal\", at = \"face\", pins = {{\"\": \"2\"}})"),
    )
    .unwrap();
    assert_eq!(
        graph.external_interfaces("plant").unwrap()[0].contacts[""]
            .port
            .as_deref(),
        Some("plant/J:2")
    );
}

#[test]
fn endpoint_matching_does_not_follow_transitive_potential() {
    let source = r#"
signal = io("signal", Net, optional = True)
other = Net("other")
Component("T", pins = {"a": signal, "b": other}, links = [link("a", "b", role = "contact", kind = "terminal")])
endpoint("wrong_side", kind = "terminals", contacts = {"b": "T:b"})
expose("signal", at = "wrong_side")
"#;
    let error = evaluate_source("plant.star", source)
        .unwrap_err()
        .to_string();
    assert!(error.contains("found 0"), "{error}");
}

#[test]
fn declarations_reject_bad_references_overlaps_and_mismatches() {
    for (extra, expected) in [
        ("expose(\"missing\")", "unknown exposed IO"),
        (
            "expose(\"field\", at = \"missing\")",
            "unknown endpoint group",
        ),
        (
            "expose(\"field\", at = \"X.face\")",
            "unknown endpoint instance",
        ),
        (
            "expose(\"field\", kind = \"mystery\")",
            "unknown endpoint kind",
        ),
        (
            "expose(\"field\", kind = \"connector\")",
            "requires physical contacts",
        ),
        (
            "expose(\"field\", at = \"face\", kind = \"terminals\")",
            "cannot change the physical endpoint type",
        ),
        (
            "expose(\"field\", at = \"face\", pins = {\"p\": \"2\"})",
            "does not carry IO field",
        ),
        (
            "expose(\"field\", at = \"face\", pins = {\"p\": \"9\"})",
            "found 0",
        ),
        ("expose(\"field\", pins = {\"p\": \"1\"})", "pins requires"),
        (
            "expose(\"field\", at = \"face\", pins = {\"typo\": \"1\"})",
            "unknown exposed IO field",
        ),
        (
            "expose(\"field\")\nexpose(\"field.p\")",
            "exposed more than once",
        ),
        (
            "endpoint(\"face\", contacts = {\"1\": \"J1:1\"})",
            "already declared",
        ),
        (
            "endpoint(\"empty\", contacts = {})",
            "needs physical contacts",
        ),
        (
            "endpoint(\"bad.name\", contacts = {\"1\": \"J1:1\"})",
            "endpoint name",
        ),
        (
            "endpoint(\"bad\", contacts = {\"1\": \"J1:9\"})",
            "unknown endpoint port",
        ),
        (
            "endpoint(\"bad\", contacts = {\"1\": \"J1:1\", \"2\": \"J1:1\"})",
            "repeats a physical port",
        ),
        (
            "endpoint(\"bad\", contacts = {\"1\": field.p})",
            "dictionary of strings",
        ),
    ] {
        let error = evaluate_source("plant.star", &format!("{BASE}\n{extra}"))
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{extra}: {error}");
    }
}

#[test]
fn stand_boundaries_resolve_connectors_terminals_and_ferrules() {
    let graph = evaluate(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/stand-1/plant.star"),
    )
    .unwrap();
    let cabinet = graph.external_interfaces("plant/CAB-1").unwrap();
    assert_eq!(cabinet[0].kind, EndpointKind::Connector);
    assert!(cabinet[0].contacts.values().all(|c| c
        .port
        .as_ref()
        .unwrap()
        .starts_with("plant/CAB-1/X10/X:face.")));
    let harness = graph.external_interfaces("plant/W-FIELD-1").unwrap();
    assert_eq!(harness.len(), 2);
    assert_eq!(harness[0].kind, EndpointKind::Connector);
    assert_eq!(harness[1].kind, EndpointKind::Leads);
    assert!(harness[1]
        .contacts
        .values()
        .all(|c| c.port.as_ref().unwrap().ends_with(":lead")));
    let junction = graph.external_interfaces("plant/JB-1").unwrap();
    assert_eq!(junction[0].kind, EndpointKind::Entry);
    assert!(junction[0].contacts.values().all(|c| c
        .port
        .as_ref()
        .unwrap()
        .starts_with("plant/JB-1/X2/")));
    assert!(
        graph.external_interfaces("plant").unwrap().is_empty(),
        "child access is not automatically promoted"
    );
}

#[test]
fn old_graphs_still_load_and_saved_metadata_is_validated() {
    let mut saved: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/stand-1.json")).unwrap();
    for instance in saved["instances"].as_array_mut().unwrap() {
        instance.as_object_mut().unwrap().remove("endpoints");
        instance.as_object_mut().unwrap().remove("exposures");
    }
    let legacy: Design = serde_json::from_value(saved).unwrap();
    legacy.validate().unwrap();
    assert!(legacy
        .instances
        .iter()
        .all(|i| i.endpoints.is_empty() && i.exposures.is_empty()));
    let graph = build("expose(\"field\", at = \"face\")");
    let mut invalid = graph.clone();
    invalid.instances[0]
        .endpoints
        .get_mut("face")
        .unwrap()
        .contacts
        .insert("1".into(), "elsewhere/J:1".into());
    assert!(invalid.validate().is_err());
    let mut invalid = graph.clone();
    invalid.instances[0].exposures[0]
        .at
        .as_mut()
        .unwrap()
        .instance = "elsewhere".into();
    assert!(invalid
        .validate()
        .unwrap_err()
        .to_string()
        .contains("must belong to this module"));
    let mut invalid = graph.clone();
    invalid.instances[0].exposures[0]
        .pins
        .insert("p".into(), "2".into());
    assert!(invalid
        .validate()
        .unwrap_err()
        .to_string()
        .contains("does not carry IO field"));
    let mut invalid = graph.clone();
    let duplicate = invalid.instances[0].exposures[0].clone();
    invalid.instances[0].exposures.push(duplicate);
    assert!(invalid.validate().is_err());
    let mut invalid = graph.clone();
    invalid.instances[1].endpoints = invalid.instances[0].endpoints.clone();
    assert!(invalid
        .validate()
        .unwrap_err()
        .to_string()
        .contains("belong to modules"));
}

#[test]
fn nested_reexports_preserve_split_endpoint_ownership_and_entry_kind() {
    let graph = evaluate(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/endpoints/plant.star"),
    )
    .unwrap();
    let board = graph.external_interfaces("plant/CAB/PCB").unwrap();
    let cabinet = graph.external_interfaces("plant/CAB").unwrap();
    let parent = graph.external_interfaces("plant").unwrap();
    assert_eq!(board.len(), 2);
    assert_eq!(cabinet.len(), 2);
    assert_eq!(parent.len(), 2);
    assert_eq!(board[0].kind, EndpointKind::Connector);
    assert_eq!(board[1].kind, EndpointKind::Pads);
    for i in 0..2 {
        assert_eq!(cabinet[i].kind, EndpointKind::Entry);
        assert_eq!(parent[i].kind, EndpointKind::Entry);
        assert_eq!(parent[i].endpoint, board[i].endpoint);
        assert_eq!(parent[i].contacts, board[i].contacts);
        assert_eq!(parent[i].io, "external");
    }
    assert_eq!(
        parent[0].contacts["p"].port.as_deref(),
        Some("plant/CAB/PCB/J1:1")
    );
    let mut invalid = graph.clone();
    invalid
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/CAB/PCB")
        .unwrap()
        .endpoints
        .get_mut("power")
        .unwrap()
        .contacts
        .insert("foreign".into(), "plant/CAB/PCB/J2:1".into());
    // Same module is allowed; an ancestor's port is not.
    invalid.validate().unwrap();
    let mut invalid = graph.clone();
    invalid
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/CAB/PCB")
        .unwrap()
        .exposures[0]
        .at
        .as_mut()
        .unwrap()
        .instance = "plant/CAB".into();
    assert!(invalid
        .validate()
        .unwrap_err()
        .to_string()
        .contains("must belong to this module"));
}

#[test]
fn selectors_support_nested_interfaces_arrays_and_fluidic_ports() {
    let source = r#"
Pair = interface(p = Net, n = Net)
Mixed = interface(power = Pair, service = Line, channels = array(Pair, 2))
mixed = io("mixed", Mixed, optional = True)
Component("F", pins = {"in": mixed.service})
endpoint("inlet", kind = "port", contacts = {"in": "F:in"})
expose("mixed.service", at = "inlet")
expose("mixed.power", kind = "leads")
expose("mixed.channels.0.p")
"#;
    let graph = evaluate_source("plant.star", source).unwrap();
    let ends = graph.external_interfaces("plant").unwrap();
    assert_eq!(ends.len(), 3);
    assert_eq!(ends[0].kind, EndpointKind::Port);
    assert_eq!(ends[0].contacts[""].port.as_deref(), Some("plant/F:in"));
    assert_eq!(ends[1].contacts.len(), 2);
    assert_eq!(ends[2].contacts.len(), 1);
}
