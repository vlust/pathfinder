use std::collections::BTreeMap;

use pf_graph::*;
use serde_json::json;

/// Two connector faces, with one physical cable core per pair of nets.
fn harness(cores: usize) -> Design {
    let mut b = Builder::new("plant", "plant.star").unwrap();
    b.begin_instance("W-FIELD-1", "harness.star", InstanceKind::Module)
        .unwrap();
    b.current_instance_mut().assembly = Some(Assembly {
        kind: AssemblyKind::Harness,
        attrs: Attributes::new(),
    });
    let mut a = vec![];
    let mut z = vec![];
    for i in 0..cores {
        a.push(b.net(Domain::Electrical, Some(&format!("A{i}"))).unwrap());
        z.push(b.net(Domain::Electrical, Some(&format!("B{i}"))).unwrap());
    }
    let fields: BTreeMap<_, _> = a
        .iter()
        .enumerate()
        .map(|(i, n)| (format!("c{i}"), Binding::Ref(n.clone())))
        .collect();
    let bundle = b.bundle("A", "Conductors", fields).unwrap();
    b.current_instance_mut()
        .io
        .insert("A".into(), Binding::Ref(bundle));
    for (connector, nets) in [("X1", &a), ("X2", &z)] {
        b.begin_instance(connector, "Connector.star", InstanceKind::Component)
            .unwrap();
        for (i, net) in nets.iter().enumerate() {
            b.port(&i.to_string(), net).unwrap();
        }
        b.end_instance().unwrap();
    }
    b.begin_instance("W1", "Cable.star", InstanceKind::Component)
        .unwrap();
    b.current_instance_mut().part = Some(Part {
        attrs: BTreeMap::from([("kind".into(), json!("cable"))]),
    });
    for i in 0..cores {
        b.port(&format!("A.{i}"), &a[i]).unwrap();
        b.port(&format!("B.{i}"), &z[i]).unwrap();
        b.segment(
            &a[i],
            &z[i],
            "core",
            BTreeMap::from([
                ("gauge".into(), json!({"value": 0.5, "unit": "mm2"})),
                ("colour".into(), json!("WH")),
            ]),
        )
        .unwrap();
    }
    b.end_instance().unwrap();
    b.end_instance().unwrap();
    b.finish().unwrap()
}

#[test]
fn graphs_saved_without_documentation_still_load() {
    let design = harness(2);
    let mut saved = serde_json::to_value(&design).unwrap();
    for instance in saved["instances"].as_array_mut().unwrap() {
        assert!(
            instance.get("doc").is_none(),
            "undocumented instances stay out of the saved graph"
        );
        instance["doc"] = serde_json::Value::Null;
    }
    let reloaded: Design = serde_json::from_value(saved).unwrap();
    assert_eq!(reloaded, design);
    reloaded.validate().unwrap();
}

#[test]
fn cable_preserves_topology_and_round_trips() {
    let design = harness(2);
    assert_eq!(design.instances.len(), 5);
    assert_eq!(design.nets.len(), 4);
    assert_eq!(design.ports.len(), 8);
    assert_eq!(design.segments.len(), 2);
    assert_eq!(
        design.nodes,
        vec![
            Node {
                id: "node:plant/W-FIELD-1/net:A0".into(),
                domain: Domain::Electrical,
                nets: vec![
                    "plant/W-FIELD-1/net:A0".into(),
                    "plant/W-FIELD-1/net:B0".into()
                ],
                ports: vec![
                    "plant/W-FIELD-1/W1:A.0".into(),
                    "plant/W-FIELD-1/W1:B.0".into(),
                    "plant/W-FIELD-1/X1:0".into(),
                    "plant/W-FIELD-1/X2:0".into()
                ],
            },
            Node {
                id: "node:plant/W-FIELD-1/net:A1".into(),
                domain: Domain::Electrical,
                nets: vec![
                    "plant/W-FIELD-1/net:A1".into(),
                    "plant/W-FIELD-1/net:B1".into()
                ],
                ports: vec![
                    "plant/W-FIELD-1/W1:A.1".into(),
                    "plant/W-FIELD-1/W1:B.1".into(),
                    "plant/W-FIELD-1/X1:1".into(),
                    "plant/W-FIELD-1/X2:1".into()
                ],
            },
        ]
    );
    assert!(
        design
            .instances
            .iter()
            .find(|i| i.path.ends_with("/W1"))
            .unwrap()
            .edge
    );
    assert!(
        !design
            .instances
            .iter()
            .find(|i| i.path.ends_with("/X1"))
            .unwrap()
            .edge
    );
    let json = serde_json::to_string_pretty(&design).unwrap();
    let mut restored: Design = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, design);
    restored.derive_nodes().unwrap();
    assert_eq!(restored, design);
    assert_eq!(serde_json::to_string_pretty(&harness(2)).unwrap(), json);
}

#[test]
fn extra_core_adds_one_segment_and_preserves_existing_nodes() {
    let before = harness(1);
    let after = harness(2);
    let delta = diff(&before, &after);
    assert_eq!(delta.segments.added, ["plant/W-FIELD-1/W1/seg#1"]);
    assert!(delta.segments.changed.is_empty());
    assert!(delta.segments.removed.is_empty());
    assert_eq!(delta.nodes.added, ["node:plant/W-FIELD-1/net:A1"]);
    assert!(delta.nodes.changed.is_empty());
    assert!(delta.nodes.removed.is_empty());
    assert_eq!(diff(&after, &before).segments.removed, delta.segments.added);
    let mut modified = after.clone();
    modified.segments[0]
        .attrs
        .insert("colour".into(), json!("BU"));
    assert_eq!(
        diff(&after, &modified).segments.changed,
        ["plant/W-FIELD-1/W1/seg#0"]
    );
    assert_eq!(diff(&after, &after), DesignDiff::default());
}

#[test]
fn unrelated_earlier_net_does_not_renumber_existing_nodes() {
    let before = harness(2);
    let mut after = before.clone();
    after.nets.push(Net {
        id: "plant/W-FIELD-1/net:A-UNRELATED".into(),
        owner: "plant/W-FIELD-1".into(),
        domain: Domain::Electrical,
        name: Some("A-UNRELATED".into()),
        ports: vec![],
    });
    after.derive_nodes().unwrap();
    let delta = diff(&before, &after);
    assert_eq!(delta.nodes.added, ["node:plant/W-FIELD-1/net:A-UNRELATED"]);
    assert!(delta.nodes.changed.is_empty());
    assert!(delta.nodes.removed.is_empty());
}

#[test]
fn anonymous_ids_are_owner_local_and_bundle_ids_are_unambiguous() {
    let mut b = Builder::new("plant", "plant.star").unwrap();
    assert_eq!(b.net(Domain::Electrical, None).unwrap(), "plant/net#0");
    b.net(Domain::Electrical, Some("named")).unwrap();
    assert_eq!(b.net(Domain::Electrical, None).unwrap(), "plant/net#1");
    b.begin_instance("a", "a.star", InstanceKind::Module)
        .unwrap();
    assert_eq!(b.net(Domain::Electrical, None).unwrap(), "plant/a/net#0");
    let first = b.bundle("b.c", "Empty", BTreeMap::new()).unwrap();
    b.end_instance().unwrap();
    b.begin_instance("a.b", "a.star", InstanceKind::Module)
        .unwrap();
    let second = b.bundle("c", "Empty", BTreeMap::new()).unwrap();
    assert_ne!(first, second);
    b.end_instance().unwrap();
    b.finish().unwrap();
}

#[test]
fn closure_is_transitive_across_assemblies_and_includes_isolated_nets() {
    let mut b = Builder::new("plant", "plant.star").unwrap();
    let a = b.net(Domain::Electrical, Some("a")).unwrap();
    b.begin_instance("CAB", "cab.star", InstanceKind::Module)
        .unwrap();
    let mid = b.net(Domain::Electrical, Some("mid")).unwrap();
    b.begin_instance("W1", "Wire.star", InstanceKind::Component)
        .unwrap();
    let z = b.net(Domain::Electrical, Some("z")).unwrap();
    b.port("a", &a).unwrap();
    b.port("z", &z).unwrap();
    b.segment(&a, &mid, "wire", Attributes::new()).unwrap();
    b.segment(&mid, &z, "wire", Attributes::new()).unwrap();
    // A cycle and a self-loop must not duplicate node members.
    b.segment(&z, &a, "wire", Attributes::new()).unwrap();
    b.segment(&a, &a, "wire", Attributes::new()).unwrap();
    b.end_instance().unwrap();
    b.end_instance().unwrap();
    let isolated = b.net(Domain::Fluidic, Some("inlet")).unwrap();
    let graph = b.finish().unwrap();
    assert_eq!(graph.nodes.len(), 2);
    let connected = graph
        .nodes
        .iter()
        .find(|n| n.domain == Domain::Electrical)
        .unwrap();
    assert_eq!(connected.nets.len(), 3);
    assert_eq!(connected.ports.len(), 2);
    assert_eq!(
        graph
            .nodes
            .iter()
            .find(|n| n.domain == Domain::Fluidic)
            .unwrap()
            .nets,
        [isolated]
    );
    assert_eq!(
        graph.nets.iter().find(|n| n.id == z).unwrap().owner,
        "plant/CAB"
    );
}

#[test]
fn cross_domain_segment_is_rejected_without_mutating_builder() {
    let mut b = Builder::new("plant", "plant.star").unwrap();
    let e = b.net(Domain::Electrical, None).unwrap();
    let f = b.net(Domain::Fluidic, None).unwrap();
    assert!(matches!(
        b.segment(&e, &f, "wire", Attributes::new()),
        Err(GraphError::DomainMismatch { .. })
    ));
    assert!(matches!(
        b.segment(&e, "missing", "wire", Attributes::new()),
        Err(GraphError::Unknown { .. })
    ));
    assert_eq!(
        b.segment(&e, &e, "wire", Attributes::new()).unwrap(),
        "plant/seg#0"
    );
    let graph = b.finish().unwrap();
    assert_eq!(graph.segments.len(), 1);
    assert_eq!(graph.nodes.len(), 2);
}

#[test]
fn invalid_ir_references_and_domains_are_rejected() {
    let graph = harness(1);
    let mut broken = graph.clone();
    broken.segments[0].b = "missing".into();
    assert!(matches!(
        broken.derive_nodes(),
        Err(GraphError::Unknown { .. })
    ));
    let mut broken = graph.clone();
    broken.ports[0].net = "missing".into();
    assert!(matches!(
        broken.derive_nodes(),
        Err(GraphError::Unknown { .. })
    ));
    let mut broken = graph.clone();
    broken.nets[1].domain = Domain::Fluidic;
    for port in &mut broken.ports {
        if port.net == broken.nets[1].id {
            port.domain = Domain::Fluidic;
        }
    }
    assert!(matches!(
        broken.derive_nodes(),
        Err(GraphError::DomainMismatch { .. })
    ));
    let mut broken = graph.clone();
    broken.instances[1].parent = Some("missing".into());
    assert!(matches!(
        broken.derive_nodes(),
        Err(GraphError::Unknown { .. })
    ));
    let mut broken = graph.clone();
    broken.nets.push(broken.nets[0].clone());
    assert!(matches!(
        broken.derive_nodes(),
        Err(GraphError::Duplicate { .. })
    ));
    let mut broken = graph;
    broken.bundles[0]
        .fields
        .insert("bad".into(), Binding::Ref("missing".into()));
    assert!(matches!(
        broken.derive_nodes(),
        Err(GraphError::Unknown { .. })
    ));
}

#[test]
fn scopes_duplicates_and_path_delimiters_are_checked() {
    assert!(Builder::new("plant/other", "plant.star").is_err());
    let mut b = Builder::new("plant", "plant.star").unwrap();
    assert!(b.end_instance().is_err());
    let net = b.net(Domain::Electrical, Some("power")).unwrap();
    assert!(b.net(Domain::Electrical, Some("power")).is_err());
    assert!(b.port("pin", &net).is_err());
    b.begin_instance("K1", "relay.star", InstanceKind::Component)
        .unwrap();
    assert!(b
        .begin_instance("child", "child.star", InstanceKind::Module)
        .is_err());
    b.port("pin", &net).unwrap();
    assert!(b.port("pin", &net).is_err());
    b.end_instance().unwrap();
    assert!(b
        .begin_instance("K1", "relay.star", InstanceKind::Component)
        .is_err());
    assert_eq!(b.finish().unwrap().ports.len(), 1);
    let mut b = Builder::new("plant", "plant.star").unwrap();
    b.begin_instance("open", "open.star", InstanceKind::Module)
        .unwrap();
    assert!(b.finish().is_err());
}

#[test]
fn canonicalization_ignores_input_order_and_rebuilds_derived_records() {
    let graph = harness(2);
    let mut reordered = graph.clone();
    reordered.instances.reverse();
    reordered.nets.reverse();
    reordered.ports.reverse();
    reordered.segments.reverse();
    reordered.nodes.clear();
    for net in &mut reordered.nets {
        net.ports = vec!["stale".into()];
    }
    reordered.derive_nodes().unwrap();
    assert_eq!(reordered, graph);
}

#[test]
fn extra_unconnected_port_or_declaration_prevents_edge_marker() {
    let mut graph = harness(1);
    let cable = graph
        .instances
        .iter_mut()
        .find(|i| i.path.ends_with("/W1"))
        .unwrap();
    cable
        .declarations
        .insert("behaviours".into(), json!(["future"]));
    graph.derive_nodes().unwrap();
    assert!(
        !graph
            .instances
            .iter()
            .find(|i| i.path.ends_with("/W1"))
            .unwrap()
            .edge
    );
    let mut graph = harness(1);
    graph.nets.push(Net {
        id: "plant/net:extra".into(),
        owner: "plant".into(),
        domain: Domain::Electrical,
        name: Some("extra".into()),
        ports: vec![],
    });
    graph.ports.push(Port {
        id: "plant/W-FIELD-1/W1:extra".into(),
        instance: "plant/W-FIELD-1/W1".into(),
        name: "extra".into(),
        domain: Domain::Electrical,
        net: "plant/net:extra".into(),
    });
    graph.derive_nodes().unwrap();
    assert!(
        !graph
            .instances
            .iter()
            .find(|i| i.path.ends_with("/W1"))
            .unwrap()
            .edge
    );
}

fn face(id: &str, contact: &str) -> Representation {
    Representation {
        id: id.into(),
        kind: ViewKind::MatingFace,
        label: "Mating face".into(),
        units: "mm".into(),
        width: 10.0,
        height: 10.0,
        draw: vec![Stroke {
            d: "M 0 0 L 10 0 L 10 10 L 0 10 Z".into(),
            fill: Fill::None,
        }],
        landmarks: vec![],
        regions: vec![PinRegion {
            id: "r1".into(),
            contact: contact.into(),
            shape: Shape::Circle {
                cx: 5.0,
                cy: 5.0,
                r: 2.0,
            },
            label: None,
        }],
        source: None,
        doc: None,
    }
}

#[test]
fn saved_physical_views_are_checked_as_geometry_and_as_contact_bindings() {
    let attach = |design: &mut Design, view: Representation| {
        design.representations = vec![view.clone()];
        let instance = design
            .instances
            .iter_mut()
            .find(|i| i.path == "plant/W-FIELD-1/X1")
            .unwrap();
        instance.representations = vec![view.id];
    };
    // A saved graph reaches the viewer without passing the evaluator, so the
    // same rules apply here as at the source.
    let mut design = harness(2);
    attach(&mut design, face("hardware.X1.face", "0"));
    design.validate().unwrap();

    let mut wrong = harness(2);
    attach(&mut wrong, face("hardware.X1.face", "9"));
    assert!(wrong
        .validate()
        .unwrap_err()
        .to_string()
        .contains("contact \"9\", which this component does not have"));

    let mut outside = harness(2);
    let mut view = face("hardware.X1.face", "0");
    view.regions[0].shape = Shape::Circle {
        cx: 9.5,
        cy: 5.0,
        r: 2.0,
    };
    attach(&mut outside, view);
    assert!(outside
        .validate()
        .unwrap_err()
        .to_string()
        .contains("inside the view's own"));

    let mut units = harness(2);
    let mut view = face("hardware.X1.face", "0");
    view.units = "in".into();
    attach(&mut units, view);
    assert!(units
        .validate()
        .unwrap_err()
        .to_string()
        .contains("unsupported view units"));

    // A view an instance names but the graph does not carry is a dangling
    // reference, not a blank panel to discover at render time.
    let mut dangling = harness(2);
    attach(&mut dangling, face("hardware.X1.face", "0"));
    dangling.representations.clear();
    assert!(dangling
        .validate()
        .unwrap_err()
        .to_string()
        .contains("unknown representation"));

    // Two regions may name one contact, and a view need not show every one.
    let mut several = harness(2);
    let mut view = face("hardware.X1.face", "0");
    view.regions.push(PinRegion {
        id: "r2".into(),
        contact: "0".into(),
        shape: Shape::Rect {
            x: 1.0,
            y: 1.0,
            width: 2.0,
            height: 2.0,
        },
        label: Some("Rear".into()),
    });
    attach(&mut several, view);
    several.validate().unwrap();

    let mut duplicate = harness(2);
    let mut view = face("hardware.X1.face", "0");
    view.regions.push(view.regions[0].clone());
    attach(&mut duplicate, view);
    assert!(duplicate
        .validate()
        .unwrap_err()
        .to_string()
        .contains("duplicate pin region"));
}

#[test]
fn a_module_cannot_carry_a_physical_view() {
    let mut design = harness(1);
    let view = face("hardware.X1.face", "0");
    design.representations = vec![view.clone()];
    design
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/W-FIELD-1")
        .unwrap()
        .representations = vec![view.id];
    assert!(design
        .validate()
        .unwrap_err()
        .to_string()
        .contains("physical views belong to components"));
}
