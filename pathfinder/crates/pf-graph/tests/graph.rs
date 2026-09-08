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

fn size(value: f64, unit: &str) -> Quantity {
    Quantity {
        value,
        unit: unit.into(),
    }
}

fn socket() -> ContactSpec {
    ContactSpec {
        role: ContactRole::Socket,
        termination: "crimp".into(),
        accepts: vec![size(0.5, "mm2"), size(0.75, "mm2")],
        insulation: Some([size(1.3, "mm"), size(2.1, "mm")]),
        source: None,
    }
}

/// The two-core harness with a mating interface on X1, so the contact checks
/// have a housing to talk about. Cavity "0" terminates at port "0".
fn housed(contacts: bool, terminations: bool) -> Design {
    let mut design = harness(2);
    let cavities: Vec<String> = ["0", "1"].map(String::from).to_vec();
    let instance = design
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/W-FIELD-1/X1")
        .unwrap();
    instance.mating = Some(MatingInterface {
        family: "demo".into(),
        role: HousingRole::Plug,
        key: Some("A".into()),
        shell: None,
        cavities: cavities.clone(),
        mates_with: vec!["demo/receptacle/A".into()],
        correspondence: cavities.iter().map(|c| (c.clone(), c.clone())).collect(),
        contacts: if contacts {
            cavities.iter().map(|c| (c.clone(), socket())).collect()
        } else {
            BTreeMap::new()
        },
        terminations: if terminations {
            cavities.iter().map(|c| (c.clone(), c.clone())).collect()
        } else {
            BTreeMap::new()
        },
        source: None,
    });
    // The two housings meet on the harness's own bundle, which is what a face
    // records: these two connectors are plugged into each other.
    let bundle = design.bundles[0].id.clone();
    design.faces.push(Face {
        bundle,
        connectors: [("X1", Gender::Male), ("X2", Gender::Female)]
            .map(|(name, gender)| Connector {
                instance: format!("plant/W-FIELD-1/{name}"),
                gender,
                pinout: BTreeMap::new(),
            })
            .to_vec(),
    });
    design.derive_nodes().unwrap();
    design
}

fn finding<'a>(design: &'a Design, id: &str) -> &'a Finding {
    design
        .findings
        .iter()
        .find(|f| f.id == id)
        .unwrap_or_else(|| panic!("no finding {id} in {:?}", design.findings))
}

#[test]
fn an_unstated_specification_is_reported_rather_than_assumed() {
    // Nothing stated: the check cannot conclude, and says which record is missing.
    let design = housed(false, false);
    let cavity = finding(&design, "contact-wire:plant/W-FIELD-1/X1:0");
    assert_eq!(cavity.outcome, Outcome::Insufficient);
    assert!(cavity.message.contains("no contact is stated"));

    // A contact but no termination: the housing still says nothing about which
    // wire end is in it, so the wire cannot be judged.
    let design = housed(true, false);
    let cavity = finding(&design, "contact-wire:plant/W-FIELD-1/X1:0");
    assert_eq!(cavity.outcome, Outcome::Insufficient);
    assert!(cavity.message.contains("not which wire end"));

    // Everything stated, and the harness's 0.5 mm2 cores have no insulation
    // diameter recorded — the gauge alone does not clear the contact.
    let design = housed(true, true);
    let cavity = finding(&design, "contact-wire:plant/W-FIELD-1/X1:0");
    assert_eq!(cavity.outcome, Outcome::Insufficient);
    assert!(cavity.message.contains("no insulation diameter"));
    // A finding names the hardware it is about, so the reader can go there.
    assert!(cavity.at.contains(&"plant/W-FIELD-1/X1:0".to_string()));

    // An unresolved check is never counted as a passed one.
    assert_eq!(design.tally().get(&Outcome::Pass), None);
}

#[test]
fn a_contact_judges_conductor_size_and_insulation_separately() {
    let mut design = housed(true, true);
    let core = design
        .segments
        .iter_mut()
        .find(|s| s.a == "plant/W-FIELD-1/net:A0")
        .unwrap();
    core.attrs
        .insert("insulation".into(), json!({"value": 1.8, "unit": "mm"}));
    design.derive_nodes().unwrap();
    let cavity = finding(&design, "contact-wire:plant/W-FIELD-1/X1:0");
    assert_eq!(cavity.outcome, Outcome::Pass);

    // Right gauge, insulation too thick: a wire can satisfy one limit and not
    // the other, which is why gauge-only checking is not enough.
    let core = design
        .segments
        .iter_mut()
        .find(|s| s.a == "plant/W-FIELD-1/net:A0")
        .unwrap();
    core.attrs
        .insert("insulation".into(), json!({"value": 2.4, "unit": "mm"}));
    design.derive_nodes().unwrap();
    let cavity = finding(&design, "contact-wire:plant/W-FIELD-1/X1:0");
    assert_eq!(cavity.outcome, Outcome::Fail);
    assert!(cavity.message.contains("outside the accepted 1.3–2.1 mm"));

    // A size in another unit system is not evidence either way: equal areas do
    // not prove a commercial size is approved for this contact.
    let core = design
        .segments
        .iter_mut()
        .find(|s| s.a == "plant/W-FIELD-1/net:A0")
        .unwrap();
    core.attrs
        .insert("gauge".into(), json!({"value": 20, "unit": "AWG"}));
    core.attrs
        .insert("insulation".into(), json!({"value": 1.8, "unit": "mm"}));
    design.derive_nodes().unwrap();
    let cavity = finding(&design, "contact-wire:plant/W-FIELD-1/X1:0");
    assert_eq!(cavity.outcome, Outcome::Insufficient);
    assert!(cavity.message.contains("specified in mm2"));
}

#[test]
fn two_housings_mate_because_a_record_says_so_and_says_how() {
    let mut design = housed(true, true);
    // One side stated, the other not: nothing can be concluded about the pair.
    let face = finding(&design, "mating-interface:bundle:plant/W-FIELD-1:A");
    assert_eq!(face.outcome, Outcome::Insufficient);
    assert!(face.message.contains("no mating interface is stated"));

    let cavities: Vec<String> = ["0", "1"].map(String::from).to_vec();
    let mut other = MatingInterface {
        family: "demo".into(),
        role: HousingRole::Receptacle,
        key: Some("A".into()),
        shell: None,
        cavities: cavities.clone(),
        mates_with: vec!["demo/plug/A".into()],
        correspondence: cavities.iter().map(|c| (c.clone(), c.clone())).collect(),
        contacts: BTreeMap::new(),
        terminations: BTreeMap::new(),
        source: None,
    };
    let attach = |design: &mut Design, mating: MatingInterface| {
        design
            .instances
            .iter_mut()
            .find(|i| i.path == "plant/W-FIELD-1/X2")
            .unwrap()
            .mating = Some(mating);
        design.derive_nodes().unwrap();
    };
    attach(&mut design, other.clone());
    let face = finding(&design, "mating-interface:bundle:plant/W-FIELD-1:A");
    assert_eq!(face.outcome, Outcome::Pass);

    // Same family, same contact count, opposite roles — and a different key.
    other.key = Some("B".into());
    attach(&mut design, other.clone());
    let face = finding(&design, "mating-interface:bundle:plant/W-FIELD-1:A");
    assert_eq!(face.outcome, Outcome::Fail);
    assert!(face.message.contains("does not state that it mates with"));

    // Compatible, but the two sides disagree about which cavity meets which.
    other.key = Some("A".into());
    other.correspondence = BTreeMap::from([("0".into(), "1".into()), ("1".into(), "0".into())]);
    attach(&mut design, other);
    let face = finding(&design, "mating-interface:bundle:plant/W-FIELD-1:A");
    assert_eq!(face.outcome, Outcome::Fail);
    assert!(face.message.contains("does not pair"));
}

#[test]
fn a_termination_must_name_a_port_the_component_has() {
    let mut design = housed(true, true);
    design
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/W-FIELD-1/X1")
        .unwrap()
        .mating
        .as_mut()
        .unwrap()
        .terminations
        .insert("0".into(), "nowhere".into());
    assert!(design
        .derive_nodes()
        .unwrap_err()
        .to_string()
        .contains("which this component does not have"));
}

/// The two-core harness with a flattened layout: X1 and X2 placed, a breakout
/// between them, and the cable carried through both runs.
fn routed(sections: Vec<RouteSection>, cut: Option<f64>, branches: &[&str]) -> Design {
    let mut design = harness(2);
    let assembly = design
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/W-FIELD-1")
        .unwrap();
    assembly.layout = Some(Layout {
        units: "mm".into(),
        placements: ["X1", "X2"]
            .iter()
            .enumerate()
            .map(|(i, name)| Placement {
                instance: format!("plant/W-FIELD-1/{name}"),
                at: [i as f64 * 400.0, 0.0],
                rotation: 0.0,
                label: None,
            })
            .collect(),
        branches: std::iter::once("B1")
            .chain(branches.iter().copied())
            .enumerate()
            .map(|(i, id)| Branch {
                id: id.into(),
                at: [200.0 + i as f64 * 50.0, 0.0],
                label: Some("Breakout".into()),
            })
            .collect(),
        sections,
        source: None,
        doc: None,
    });
    if let Some(cut) = cut {
        let cable = design
            .instances
            .iter_mut()
            .find(|i| i.path == "plant/W-FIELD-1/W1")
            .unwrap();
        cable
            .properties
            .insert("length".into(), json!({"value": cut, "unit": "mm"}));
    }
    design.derive_nodes().unwrap();
    design
}

fn run(id: &str, a: &str, b: &str, length: Option<f64>) -> RouteSection {
    RouteSection {
        id: id.into(),
        a: a.into(),
        b: b.into(),
        length: length.map(|value| size(value, "mm")),
        carries: vec!["plant/W-FIELD-1/W1".into()],
        label: None,
    }
}

const X1: &str = "plant/W-FIELD-1/X1";
const X2: &str = "plant/W-FIELD-1/X2";

#[test]
fn a_layout_is_checked_as_a_drawing_and_as_a_route_graph() {
    let design = routed(
        vec![
            run("S1", X1, "B1", Some(250.0)),
            run("S2", "B1", X2, Some(250.0)),
        ],
        Some(600.0),
        &[],
    );
    let roundtrip: Design = serde_json::from_str(&serde_json::to_string(&design).unwrap()).unwrap();
    assert_eq!(design, roundtrip, "a layout survives being saved and read");
    roundtrip.validate().unwrap();

    let refuse = |mutate: &dyn Fn(&mut Layout), expected: &str| {
        let mut design = routed(
            vec![
                run("S1", X1, "B1", Some(250.0)),
                run("S2", "B1", X2, Some(250.0)),
            ],
            Some(600.0),
            &[],
        );
        let layout = design
            .instances
            .iter_mut()
            .find(|i| i.path == "plant/W-FIELD-1")
            .unwrap()
            .layout
            .as_mut()
            .unwrap();
        mutate(layout);
        let error = design.validate().expect_err("expected a rejection");
        assert!(
            error.to_string().contains(expected),
            "{error} should mention {expected}"
        );
    };
    // A route dimension with no stated unit could not be compared with a cut
    // length stated in one, so an unknown unit is refused rather than assumed.
    refuse(
        &|layout| layout.units = "in".into(),
        "unsupported route units",
    );
    refuse(
        &|layout| layout.sections[0].length = Some(size(9.0, "in")),
        "in a layout declared in mm",
    );
    refuse(
        &|layout| layout.sections[0].b = "B2".into(),
        "unknown route point B2",
    );
    refuse(
        &|layout| layout.sections[0].a = layout.sections[0].b.clone(),
        "starts and ends at",
    );
    refuse(
        &|layout| layout.branches[0].id = X1.into(),
        "duplicate route point",
    );
    // A layout places the hardware its own assembly contains: a placement
    // reaching outside it is not a drawing of this harness.
    refuse(
        &|layout| {
            layout.placements.push(Placement {
                instance: "plant/CAB-1".into(),
                at: [0.0, 0.0],
                rotation: 0.0,
                label: None,
            })
        },
        "not hardware inside it",
    );
    refuse(
        &|layout| layout.sections[0].carries = vec!["plant/CAB-1".into()],
        "not hardware inside",
    );
    refuse(
        &|layout| layout.placements[0].rotation = 400.0,
        "a rotation is 0 up to 360",
    );

    // Placement and routing are assembly data. A component sits in a loom; it
    // does not contain one.
    let mut design = routed(vec![], None, &[]);
    let layout = design
        .instances
        .iter()
        .find(|i| i.path == "plant/W-FIELD-1")
        .unwrap()
        .layout
        .clone();
    design
        .instances
        .iter_mut()
        .find(|i| i.path == X1)
        .unwrap()
        .layout = layout;
    assert!(design
        .validate()
        .expect_err("a component cannot carry a layout")
        .to_string()
        .contains("belongs to an assembly"));
}

#[test]
fn a_breakout_divides_a_bundle_and_a_splice_divides_a_conductor() {
    // One conductor leaving a breakout in three directions is not a breakout at
    // all: it is a joint, and a joint is a component with ports of its own.
    let design = routed(
        vec![
            run("S1", X1, "B1", Some(200.0)),
            run("S2", "B1", X2, Some(200.0)),
            run("S3", "B1", "plant/W-FIELD-1/X1", Some(200.0)),
        ],
        None,
        &[],
    );
    let split = finding(&design, "route-continuity:plant/W-FIELD-1/W1");
    assert_eq!(split.outcome, Outcome::Fail);
    assert!(
        split
            .message
            .contains("a breakout divides a bundle, not a conductor"),
        "{}",
        split.message
    );

    // Two runs that never meet are two pieces of harness, however many
    // sections name the same cable.
    let design = routed(
        vec![
            run("S1", X1, "B1", Some(200.0)),
            run("S2", "B2", X2, Some(200.0)),
        ],
        None,
        &["B2"],
    );
    let apart = finding(&design, "route-continuity:plant/W-FIELD-1/W1");
    assert_eq!(apart.outcome, Outcome::Fail);
    assert!(apart.message.contains("do not meet"), "{}", apart.message);
}

#[test]
fn a_route_reaches_what_its_conductor_is_terminated_at() {
    // Everything the cable lands on has to be somewhere the route goes.
    let design = routed(vec![run("S1", X1, "B1", Some(200.0))], None, &[]);
    let stops = finding(&design, "route-continuity:plant/W-FIELD-1/W1");
    assert_eq!(stops.outcome, Outcome::Fail);
    assert!(stops.message.contains("X2"), "{}", stops.message);

    // A component the layout does not place cannot be reported as unreached:
    // nobody has said where it is, which is a different answer.
    let mut design = routed(vec![run("S1", X1, "B1", Some(200.0))], None, &[]);
    let layout = design
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/W-FIELD-1")
        .unwrap()
        .layout
        .as_mut()
        .unwrap();
    layout.placements.retain(|p| p.instance != X2);
    design.derive_nodes().unwrap();
    let unplaced = finding(&design, "route-continuity:plant/W-FIELD-1/W1");
    assert_eq!(unplaced.outcome, Outcome::Insufficient);
    assert!(
        unplaced.message.contains("does not place"),
        "{}",
        unplaced.message
    );

    // Hardware nobody routed is reported as unrouted, not as routed nowhere.
    let design = routed(vec![], None, &[]);
    let membership = finding(&design, "route-membership:plant/W-FIELD-1/W1");
    assert_eq!(membership.outcome, Outcome::Insufficient);
    assert_eq!(
        finding(&design, "route-length:plant/W-FIELD-1/W1").outcome,
        Outcome::NotApplicable
    );
}

#[test]
fn a_cut_length_and_a_route_dimension_stay_separate_quantities() {
    let both = |cut: Option<f64>, lengths: [Option<f64>; 2]| {
        let design = routed(
            vec![
                run("S1", X1, "B1", lengths[0]),
                run("S2", "B1", X2, lengths[1]),
            ],
            cut,
            &[],
        );
        let finding = finding(&design, "route-length:plant/W-FIELD-1/W1");
        (finding.outcome, finding.message.clone())
    };
    // A cut that covers the run passes, and says the difference is spare
    // material rather than an allowance nobody authored.
    let (outcome, message) = both(Some(600.0), [Some(250.0), Some(250.0)]);
    assert_eq!(outcome, Outcome::Pass);
    assert!(message.contains("not an authored"), "{message}");
    // A cut shorter than the run it has to make is wrong.
    let (outcome, message) = both(Some(400.0), [Some(250.0), Some(250.0)]);
    assert_eq!(outcome, Outcome::Fail);
    assert!(message.contains("has to run 500 mm"), "{message}");
    // A section nobody measured leaves the question open; the route sum is
    // never completed from the drawing.
    assert_eq!(
        both(Some(600.0), [Some(250.0), None]).0,
        Outcome::Insufficient
    );
    assert_eq!(
        both(None, [Some(250.0), Some(250.0)]).0,
        Outcome::Insufficient
    );
}
