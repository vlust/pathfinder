//! The derived read model the viewer reads. These tests are about what the
//! browser is told: original identities, whole contact groups, and honest
//! absence where no hardware was declared.
use pf_eval::{evaluate, evaluate_source};
use pf_graph::{Design, EndpointKind, BOUNDARY_MODEL_VERSION};
use std::collections::BTreeSet;
use std::path::Path;

fn build(source: &str) -> Design {
    let mut design = evaluate_source("plant.star", source).unwrap();
    design.derive_boundaries().unwrap();
    design
}

/// One connector, three contacts, two of them carrying the exposed interface
/// through to a device inside. The third goes nowhere: it is a spare.
const CONNECTOR: &str = r#"
Field = interface(p = Net, n = Net)
field = io("field", Field, optional = True)
Component("J1", pins = {"1": field.p, "2": field.n, "3": Net("spare")})
Component("K1", pins = {"A": field.p, "B": field.n})
endpoint("face", kind = "connector", contacts = {"1": "J1:1", "2": "J1:2", "3": "J1:3"})
expose("field", at = "face")
"#;

#[test]
fn a_boundary_offers_the_whole_group_and_says_which_contacts_it_exposes() {
    let design = build(CONNECTOR);
    assert_eq!(design.boundaries.version, BOUNDARY_MODEL_VERSION);
    let access = &design.boundaries.access;
    assert_eq!(access.len(), 1, "one declaration is one boundary access");
    let access = &access[0];
    assert_eq!(access.scope, "plant");
    assert_eq!(access.io, "field");
    assert_eq!(access.kind, EndpointKind::Connector);
    assert_eq!(access.termination, Some(EndpointKind::Connector));
    assert_eq!(access.owners, ["plant/J1"]);
    assert_eq!(
        access.endpoint.as_ref().map(|at| at.name.as_str()),
        Some("face")
    );

    // The contact the interface does not reach is still part of the connector.
    // Leaving it out would describe a three-way connector as a two-way one.
    let labels: Vec<_> = access.contacts.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["1", "2", "3"]);
    let exposed: Vec<_> = access
        .contacts
        .iter()
        .filter_map(|c| Some((c.label.as_str(), c.field.as_deref()?)))
        .collect();
    assert_eq!(exposed, [("1", "p"), ("2", "n")]);
    let spare = &access.contacts[2];
    assert_eq!(spare.field, None, "a spare contact is exposed by nothing");
    assert!(!spare.wired, "and nothing is on its net but itself");
    assert!(
        access.contacts[..2].iter().all(|c| c.wired),
        "the contacts that reach the device inside are wired"
    );

    // Every contact points back at hardware the design already has.
    for contact in &access.contacts {
        let port = contact.port.as_ref().expect("a declared group has ports");
        let record = design
            .ports
            .iter()
            .find(|p| &p.id == port)
            .expect("the read model names an existing port");
        assert_eq!(contact.net.as_deref(), Some(record.net.as_str()));
        assert_eq!(contact.instance.as_deref(), Some(record.instance.as_str()));
    }
}

#[test]
fn an_entry_keeps_its_own_kind_while_the_contacts_behind_it_stay_terminals() {
    let design = build(
        r#"
Field = interface(p = Net, n = Net)
field = io("field", Field, optional = True)
Component("T1", pins = {"a": field.p})
Component("T2", pins = {"a": field.n})
endpoint("strip", kind = "terminals", contacts = {"1": "T1:a", "2": "T2:a"})
expose("field", at = "strip", kind = "entry")
"#,
    );
    let access = &design.boundaries.access[0];
    assert_eq!(access.kind, EndpointKind::Entry, "reached as an entry");
    assert_eq!(
        access.termination,
        Some(EndpointKind::Terminals),
        "terminating on terminals, which is a different fact"
    );
    // A strip is several components. The access names all of them rather than
    // pretending one piece of hardware is mounted on the wall.
    assert_eq!(access.owners, ["plant/T1", "plant/T2"]);
}

#[test]
fn a_boundary_with_no_declared_hardware_has_its_own_identity_and_invents_no_port() {
    let design = build(
        r#"
Field = interface(p = Net, n = Net)
a = io("a", Field, optional = True)
b = io("b", Field, optional = True)
Component("J", pins = {"1": a.p, "2": a.n, "3": b.p, "4": b.n})
expose("a", kind = "leads")
expose("b", kind = "entry")
"#,
    );
    let access = &design.boundaries.access;
    assert_eq!(access.len(), 2, "no endpoint is not one merged endpoint");
    let ids: BTreeSet<_> = access.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids.len(), 2, "each generic access has its own stable id");
    for one in access {
        assert_eq!(one.endpoint, None);
        assert_eq!(one.termination, None);
        assert!(one.owners.is_empty());
        assert!(
            one.contacts.iter().all(|c| c.port.is_none()),
            "no physical termination is recorded, so none is fabricated"
        );
        assert!(
            one.contacts
                .iter()
                .all(|c| c.net.is_some() && c.field.is_some()),
            "what is known is the IO and the nets it names"
        );
    }
    assert_eq!(access[0].kind, EndpointKind::Leads);
    assert_eq!(access[1].kind, EndpointKind::Entry);
}

#[test]
fn two_interfaces_on_one_connector_stay_two_accesses_over_one_piece_of_hardware() {
    let design = build(
        r#"
Field = interface(p = Net, n = Net)
a = io("a", Field, optional = True)
b = io("b", Field, optional = True)
Component("J1", pins = {"1": a.p, "2": a.n, "3": b.p, "4": b.n})
endpoint("face", kind = "connector",
    contacts = {"1": "J1:1", "2": "J1:2", "3": "J1:3", "4": "J1:4"})
expose("a", at = "face", pins = {"p": "1", "n": "2"})
expose("b", at = "face", pins = {"p": "3", "n": "4"})
"#,
    );
    let access = &design.boundaries.access;
    assert_eq!(access.len(), 2);
    assert_ne!(access[0].id, access[1].id);
    // Grouping by physical identity is the consumer's business, so both name
    // the same endpoint. Neither one duplicates the connector's contacts.
    assert_eq!(access[0].endpoint, access[1].endpoint);
    for one in access {
        assert_eq!(one.contacts.len(), 4, "each sees the whole connector");
        assert_eq!(
            one.contacts.iter().filter(|c| c.field.is_some()).count(),
            2,
            "and exposes only its own half"
        );
    }
    let exposed: Vec<_> = access
        .iter()
        .flat_map(|a| a.contacts.iter().filter(|c| c.field.is_some()))
        .map(|c| c.port.as_deref().unwrap())
        .collect();
    assert_eq!(
        exposed.iter().collect::<BTreeSet<_>>().len(),
        exposed.len(),
        "no physical contact is claimed twice"
    );
}

#[test]
fn one_interface_split_across_two_connectors_keeps_both_endpoints() {
    let design = build(
        r#"
Field = interface(p = Net, n = Net)
field = io("field", Field, optional = True)
Component("J1", pins = {"1": field.p})
Component("J2", pins = {"7": field.n})
endpoint("one", kind = "connector", contacts = {"1": "J1:1"})
endpoint("two", kind = "connector", contacts = {"7": "J2:7"})
expose("field", at = "one", pins = {"p": "1"})
expose("field", at = "two", pins = {"n": "7"})
"#,
    );
    let access = &design.boundaries.access;
    assert_eq!(access.len(), 2, "one interface, two places to reach it");
    assert!(access.iter().all(|a| a.io == "field"));
    assert_ne!(access[0].endpoint, access[1].endpoint);
    assert_ne!(access[0].id, access[1].id);
}

#[test]
fn the_read_model_is_derived_and_never_read_back_out_of_a_saved_graph() {
    let design = build(CONNECTOR);
    assert!(!design.boundaries.is_empty());
    let saved = serde_json::to_string(&design).unwrap();
    assert!(saved.contains("\"boundaries\""), "exports carry the model");
    let mut reloaded: Design = serde_json::from_str(&saved).unwrap();
    assert!(
        reloaded.boundaries.is_empty(),
        "a saved graph never supplies its own resolved answer"
    );
    reloaded.derive_boundaries().unwrap();
    assert_eq!(reloaded.boundaries, design.boundaries, "it is recomputed");

    // A design that declares nothing has no boundaries, rather than generic
    // ones invented from whatever nets happen to be nearby.
    let bare = build("Component(\"J1\", pins = {\"1\": Net(\"a\")})");
    assert!(bare.boundaries.is_empty());
}

#[test]
fn the_stand_resolves_its_cabinet_connector_and_junction_entry_to_original_ports() {
    let mut design = evaluate(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/stand-1/plant.star"),
    )
    .unwrap();
    design.derive_boundaries().unwrap();
    let at = |scope: &str, io: &str| {
        design
            .boundaries
            .access
            .iter()
            .find(|a| a.scope == scope && a.io == io)
            .unwrap_or_else(|| panic!("{scope} exposes {io}"))
            .clone()
    };

    // The cabinet connector is one component; clicking it from the stand root
    // needs its face contacts without entering the cabinet.
    let cabinet = at("plant/CAB-1", "x10");
    assert_eq!(cabinet.kind, EndpointKind::Connector);
    assert_eq!(cabinet.owners, ["plant/CAB-1/X10/X"]);
    assert!(cabinet.contacts.iter().all(|c| c
        .port
        .as_deref()
        .unwrap()
        .starts_with("plant/CAB-1/X10/X:face.")));

    // The junction box is reached through an entry, and the contacts behind it
    // are terminals owned by eight separate blocks.
    let junction = at("plant/JB-1", "field");
    assert_eq!(junction.kind, EndpointKind::Entry);
    assert_eq!(junction.termination, Some(EndpointKind::Terminals));
    assert_eq!(junction.owners.len(), 8);
    assert!(junction
        .owners
        .iter()
        .all(|o| o.starts_with("plant/JB-1/X2/")));

    // The harness reaches the cabinet with a connector and the box with leads.
    assert_eq!(at("plant/W-FIELD-1", "cab").kind, EndpointKind::Connector);
    assert_eq!(at("plant/W-FIELD-1", "jb").kind, EndpointKind::Leads);

    // Two halves on one net are not a declared mating pair, and the read model
    // says nothing about mating: the cabinet and harness connectors are
    // separate accesses owned by their own components.
    let harness = at("plant/W-FIELD-1", "cab");
    assert_ne!(cabinet.owners, harness.owners);
    assert_ne!(cabinet.id, harness.id);

    // Nothing here duplicates hardware: every contact is a port of the design.
    let ports: BTreeSet<_> = design.ports.iter().map(|p| p.id.as_str()).collect();
    for access in &design.boundaries.access {
        for contact in &access.contacts {
            let port = contact.port.as_deref().unwrap();
            assert!(ports.contains(port), "{port} is one of the design's ports");
        }
    }
}
