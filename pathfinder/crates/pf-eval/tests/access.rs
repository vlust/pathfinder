use pf_eval::{evaluate, evaluate_source};
use pf_graph::{Access, AccessRef, Design};
use std::{collections::BTreeMap, path::Path};

const BASE: &str = r#"
Field = interface(p = Net, n = Net)
field = io("field", Field, optional = True)
J1 = Component("J1", pins = {"1": field.p, "2": field.n, "3": Net("spare")})
"#;

fn build(extra: &str) -> Design {
    evaluate_source("plant.star", &format!("{BASE}\n{extra}")).unwrap()
}

fn access<'a>(graph: &'a Design, path: &str) -> &'a [Access] {
    &graph
        .instances
        .iter()
        .find(|i| i.path == path)
        .unwrap()
        .access
}

/// io field -> the port (or, for a generic access, the net) exposing it.
fn exposed(access: &Access) -> BTreeMap<String, String> {
    access
        .contacts
        .iter()
        .filter_map(|c| {
            Some((
                c.field.clone()?,
                c.port.clone().or_else(|| c.net.clone()).unwrap(),
            ))
        })
        .collect()
}

#[test]
fn access_preserves_hardware_continuity_and_spares() {
    let plain = build("");
    let graph = build("expose(field, at = J1, kind = \"connector\")");
    assert_eq!(plain.ports, graph.ports);
    assert_eq!(plain.nets, graph.nets);
    assert_eq!(plain.nodes, graph.nodes);
    assert_eq!(plain.links, graph.links);
    assert_eq!(plain.instances.len(), graph.instances.len());
    let found = access(&graph, "plant");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, "connector");
    assert_eq!(
        found[0].origin,
        Some(AccessRef {
            instance: "plant".into(),
            name: "field".into()
        })
    );
    assert_eq!(
        exposed(&found[0]),
        BTreeMap::from([
            ("p".into(), "plant/J1:1".into()),
            ("n".into(), "plant/J1:2".into())
        ])
    );
    // The spare contact stays part of the group without being exposed.
    assert_eq!(found[0].contacts.len(), 3);
    let decoded: Design = serde_json::from_str(&serde_json::to_string(&graph).unwrap()).unwrap();
    decoded.validate().unwrap();
    assert_eq!(graph, decoded);
    assert_eq!(pf_graph::diff(&plain, &graph).instances.changed, ["plant"]);
}

#[test]
fn every_way_of_naming_contacts_reaches_the_same_ports() {
    let expected = BTreeMap::from([
        ("p".to_string(), "plant/J1:1".to_string()),
        ("n".to_string(), "plant/J1:2".to_string()),
    ]);
    for at in [
        "J1",
        "[J1[\"1\"], J1[\"2\"]]",
        "{\"A\": J1[\"1\"], \"B\": J1[\"2\"]}",
    ] {
        let graph = build(&format!("expose(\"field\", at = {at})"));
        assert_eq!(exposed(&access(&graph, "plant")[0]), expected, "{at}");
    }
    let grouped = evaluate_source(
        "plant.star",
        r#"
Field = interface(p = Net, n = Net)
field = io("field", Field, optional = True)
X = Component("X", pins = {"face.1": field.p, "face.2": field.n})
Component("Y", pins = {"1": Net("other")})
expose(field, at = X.face, kind = "connector")
"#,
    )
    .unwrap();
    let found = &access(&grouped, "plant")[0];
    assert_eq!(found.contacts[0].label, "1");
    assert_eq!(found.contacts[0].port.as_deref(), Some("plant/X:face.1"));
    // A component's own port group keeps the hardware's identity.
    assert_eq!(
        found.origin,
        Some(AccessRef {
            instance: "plant/X".into(),
            name: "face".into()
        })
    );
    // A saved access cannot claim a component owns contacts it does not.
    let mut invalid = grouped.clone();
    let other = invalid
        .ports
        .iter()
        .find(|p| p.instance == "plant/Y")
        .unwrap()
        .id
        .clone();
    invalid.instances[0].access[0]
        .contacts
        .push(pf_graph::AccessContact {
            label: "9".into(),
            field: None,
            port: Some(other),
            net: None,
        });
    assert!(invalid
        .validate()
        .unwrap_err()
        .to_string()
        .contains("access origin"));
}

#[test]
fn unspecified_interfaces_entries_and_leads_need_no_fake_component() {
    for (declaration, kind) in [
        ("expose(field)", "interface"),
        ("expose(field, kind = \"leads\")", "leads"),
        ("expose(\"field\", kind = \"entry\")", "entry"),
    ] {
        let graph = build(declaration);
        let found = access(&graph, "plant");
        assert_eq!(found[0].kind, kind);
        assert!(found[0].origin.is_none());
        assert!(found[0].contacts.iter().all(|c| c.port.is_none()));
        assert_eq!(graph.instances.len(), 2);
    }
    assert!(access(&build(""), "plant").is_empty());
}

#[test]
fn split_interfaces_and_shared_connectors_keep_physical_identity() {
    let graph = build(
        r#"
expose(field, at = J1, name = "face", pins = {"p": "1"})
expose(field, at = J1, name = "face", pins = {"n": "2"})
"#,
    );
    let found = access(&graph, "plant");
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].origin, found[1].origin);
    let split = build(
        r#"
expose(field, at = J1, name = "face", pins = {"p": "1"})
expose(field, at = {"N": J1["2"]}, name = "other", kind = "pads", pins = {"n": "N"})
"#,
    );
    let found = access(&split, "plant");
    assert_ne!(found[0].origin, found[1].origin);
    assert_eq!(found[1].kind, "pads");
}

#[test]
fn shared_nets_require_an_explicit_contact_choice() {
    let source = r#"
signal = io("signal", Net, optional = True)
J = Component("J", pins = {"1": signal, "2": signal})
"#;
    let ambiguous = evaluate_source("plant.star", &format!("{source}\nexpose(signal, at = J)"));
    assert!(ambiguous.unwrap_err().to_string().contains("found 2"));
    let graph = evaluate_source(
        "plant.star",
        &format!("{source}\nexpose(signal, at = J, pins = {{\"\": \"2\"}})"),
    )
    .unwrap();
    assert_eq!(exposed(&access(&graph, "plant")[0])[""], "plant/J:2");
}

#[test]
fn access_matching_does_not_follow_transitive_potential() {
    let source = r#"
signal = io("signal", Net, optional = True)
other = Net("other")
T = Component("T", pins = {"a": signal, "b": other}, links = [link("a", "b", role = "contact", kind = "terminal")])
expose(signal, at = T.b, kind = "terminals")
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
        ("expose(Net(\"loose\"))", "not exactly one io"),
        ("expose(field, at = \"face\")", "at must be a port"),
        ("expose(field, kind = \" \")", "must not be blank"),
        (
            "expose(field, at = J1, pins = {\"p\": \"2\"})",
            "does not carry IO field",
        ),
        ("expose(field, at = J1, pins = {\"p\": \"9\"})", "found 0"),
        ("expose(field, pins = {\"p\": \"1\"})", "pins requires"),
        (
            "expose(field, at = J1, pins = {\"typo\": \"1\"})",
            "unknown exposed IO field",
        ),
        (
            "expose(field)\nexpose(\"field.p\")",
            "exposed more than once",
        ),
        ("expose(field, at = {})", "needs physical contacts"),
        ("expose(field, at = J1, name = \"bad.name\")", "access name"),
        (
            "expose(field, at = {\"a\": J1[\"1\"], \"b\": J1[\"1\"]})",
            "repeats a physical port",
        ),
        (
            "J2 = Component(\"J2\", pins = {\"1\": field.p})\nexpose(field, at = [J1[\"1\"], J1[\"2\"], J2[\"1\"]])",
            "repeats contact designation",
        ),
        (
            "expose(field, at = {\"1\": field.p})",
            "access contacts must be ports",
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
    let cabinet = access(&graph, "plant/CAB-1");
    assert_eq!(cabinet.len(), 1);
    assert_eq!(cabinet[0].kind, "connector");
    assert_eq!(
        cabinet[0].origin,
        Some(AccessRef {
            instance: "plant/CAB-1/X10".into(),
            name: "face".into()
        })
    );
    assert!(exposed(&cabinet[0])
        .values()
        .all(|port| port.starts_with("plant/CAB-1/X10:face.")));
    let harness = access(&graph, "plant/W-FIELD-1");
    assert_eq!(harness.len(), 2);
    assert_eq!(harness[0].kind, "connector");
    assert_eq!(harness[1].kind, "leads");
    assert!(exposed(&harness[1])
        .values()
        .all(|port| port.ends_with(":lead")));
    let junction = access(&graph, "plant/JB-1");
    assert_eq!(junction[0].kind, "entry");
    // Reached through the strip's own access, so the strip stays its identity.
    assert_eq!(
        junction[0].origin.as_ref().map(|o| o.instance.as_str()),
        Some("plant/JB-1/X2")
    );
    assert!(exposed(&junction[0])
        .values()
        .all(|port| port.starts_with("plant/JB-1/X2/")));
    assert!(
        access(&graph, "plant").is_empty(),
        "child access is not automatically promoted"
    );
}

#[test]
fn saved_access_is_validated() {
    let graph = build("expose(field, at = J1, kind = \"connector\")");
    let tamper = |change: &dyn Fn(&mut Design)| {
        let mut invalid = graph.clone();
        change(&mut invalid);
        invalid.validate().unwrap_err().to_string()
    };
    assert!(
        tamper(&|d| d.instances[0].access[0].contacts[0].port = Some("elsewhere/J:1".into()))
            .contains("access port")
    );
    assert!(
        tamper(&|d| d.instances[0].access[0].contacts[0].field = Some("n".into()))
            .contains("does not carry IO field")
    );
    assert!(tamper(&|d| {
        let duplicate = d.instances[0].access[0].clone();
        d.instances[0].access.push(duplicate);
    })
    .contains("exposed more than once"));
    assert!(
        tamper(&|d| d.instances[1].access = d.instances[0].access.clone())
            .contains("belongs to modules")
    );
    assert!(
        tamper(&|d| d.instances[0].access[0].contacts[0].net = Some("x".into()))
            .contains("names a port")
    );
    assert!(tamper(
        &|d| d.instances[0].access[0].origin.as_mut().unwrap().instance = "elsewhere".into()
    )
    .contains("inside this module"));
}

#[test]
fn nested_reexports_preserve_split_ownership_and_entry_kind() {
    let graph = evaluate(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/endpoints/plant.star"),
    )
    .unwrap();
    let board = access(&graph, "plant/CAB/PCB");
    let cabinet = access(&graph, "plant/CAB");
    let parent = access(&graph, "plant");
    assert_eq!(board.len(), 2);
    assert_eq!(cabinet.len(), 2);
    assert_eq!(parent.len(), 2);
    assert_eq!(board[0].kind, "connector");
    assert_eq!(board[1].kind, "pads");
    for i in 0..2 {
        assert_eq!(cabinet[i].kind, "entry");
        assert_eq!(parent[i].kind, "entry");
        assert_eq!(parent[i].origin, board[i].origin);
        assert_eq!(exposed(&parent[i]), exposed(&board[i]));
        assert_eq!(parent[i].io, "external");
    }
    assert_eq!(exposed(&parent[0])["p"], "plant/CAB/PCB/J1:1");
    // A re-export must name an access its child really declared.
    let mut invalid = graph.clone();
    invalid.instances[0].access[0].origin.as_mut().unwrap().name = "invented".into();
    assert!(invalid
        .validate()
        .unwrap_err()
        .to_string()
        .contains("access origin"));
}

#[test]
fn selectors_support_nested_interfaces_arrays_and_fluidic_ports() {
    let source = r#"
Pair = interface(p = Net, n = Net)
Mixed = interface(power = Pair, service = Line, channels = array(Pair, 2))
mixed = io("mixed", Mixed, optional = True)
F = Component("F", pins = {"in": mixed.service})
expose("mixed.service", at = F["in"], kind = "port")
expose("mixed.power", kind = "leads")
expose("mixed.channels.0.p")
"#;
    let graph = evaluate_source("plant.star", source).unwrap();
    let found = access(&graph, "plant");
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].kind, "port");
    assert_eq!(exposed(&found[0])[""], "plant/F:in");
    assert_eq!(found[1].contacts.len(), 2);
    assert_eq!(found[2].contacts.len(), 1);
}
