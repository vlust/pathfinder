use pf_ir::{diff, Connection, Design, End, Instance, InstanceKind, Net, Port, Provenance};
use serde_json::json;

fn module(design: &mut Design, path: &str) {
    let parent = path.rsplit_once('/').unwrap().0;
    design
        .instances
        .push(Instance::new(path, Some(parent), InstanceKind::Module));
}

/// A component with one port per `(name, net)`, all electrical.
fn component(design: &mut Design, path: &str, pins: &[(&str, &str)]) {
    let parent = path.rsplit_once('/').unwrap().0;
    design
        .instances
        .push(Instance::new(path, Some(parent), InstanceKind::Component));
    for (name, net) in pins {
        design.ports.push(Port {
            id: format!("{path}:{name}"),
            instance: path.into(),
            name: (*name).into(),
            domain: "electrical".into(),
            net: (*net).into(),
        });
    }
}

fn net(design: &mut Design, owner: &str, name: &str, ports: &[&str]) -> String {
    let id = format!("{owner}/net:{name}");
    design.nets.push(Net {
        id: id.clone(),
        owner: owner.into(),
        domain: "electrical".into(),
        class: None,
        name: name.into(),
        origin: None,
        ports: ports.iter().map(|p| format!("{owner}:{p}")).collect(),
        io: vec![],
    });
    id
}

/// A cabinet with a three-point terminal, a card behind it, and a sensor
/// outside on the cabinet's one io field.
fn cabinet() -> Design {
    let mut d = Design::new("plant");
    module(&mut d, "plant/CAB");
    let field = net(&mut d, "plant", "CAB.field", &[]);
    let card = net(&mut d, "plant/CAB", "card", &[]);
    let spare = net(&mut d, "plant/CAB", "spare", &[]);
    component(
        &mut d,
        "plant/CAB/X1",
        &[("a", &field), ("b", &card), ("c", &spare)],
    );
    net(&mut d, "plant/CAB/X1", "bar", &["a", "b", "c"]);
    component(&mut d, "plant/CAB/K1", &[("in", &card)]);
    component(&mut d, "plant/TT", &[("p", &field)]);
    d.instances[1].io.insert("field".into(), field);
    d
}

fn rejected(design: &Design, expected: &str) {
    let error = design.validate().unwrap_err().to_string();
    assert!(error.contains(expected), "{error}");
}

#[test]
fn a_valid_design_round_trips_and_ignores_what_it_does_not_store() {
    let mut design = cabinet();
    design.instances[2].ty = Some("hardware.Bar3".into());
    design.instances[2]
        .attributes
        .insert("length".into(), json!({"value": 320, "unit": "mm"}));
    design.instances[2].provenance.insert(
        "length".into(),
        Provenance::Derived {
            tool: "pf-cabinet".into(),
        },
    );
    design
        .types
        .insert("hardware.Bar3".into(), json!({"ports": ["a", "b", "c"]}));
    design.validate().unwrap();
    let mut saved = serde_json::to_value(&design).unwrap();
    assert_eq!(saved["version"], 3);
    assert_eq!(
        saved["instances"][2]["provenance"]["length"],
        json!({"origin": "derived", "tool": "pf-cabinet"})
    );
    assert!(saved["nets"][0].get("ports").is_none());
    // A build writes its derivations beside the records; loading drops them.
    saved["derived"] = json!({"nodes": [{"id": "node:invented"}]});
    assert_eq!(serde_json::from_value::<Design>(saved).unwrap(), design);
}

#[test]
fn nodes_follow_every_net_whoever_owns_it() {
    let derived = cabinet().derive().unwrap();
    assert_eq!(derived.nodes.len(), 1);
    let node = &derived.nodes[0];
    // Named by its smallest module-owned net, never by a component's.
    assert_eq!(node.id, "node:plant/CAB/net:card");
    assert_eq!(node.nets.len(), 4);
    assert_eq!(
        node.ports,
        [
            "plant/CAB/K1:in",
            "plant/CAB/X1:a",
            "plant/CAB/X1:b",
            "plant/CAB/X1:c",
            "plant/TT:p"
        ]
    );
}

#[test]
fn a_component_without_a_net_of_its_own_joins_nothing() {
    let mut design = cabinet();
    design.nets.retain(|n| n.owner != "plant/CAB/X1");
    net(&mut design, "plant", "unused", &[]);
    let nodes = design.nodes().unwrap();
    let members: Vec<_> = nodes.iter().map(|n| n.ports.len()).collect();
    // card with K1 and X1:b, spare with X1:c, field with X1:a and TT, and an
    // isolated net that is still a node.
    assert_eq!(nodes.len(), 4);
    assert_eq!(members, [2, 1, 2, 0]);
}

#[test]
fn a_boundary_is_the_set_of_ports_on_the_io_net_inside_and_outside() {
    let mut design = cabinet();
    let field = design.instances[1].io["field"].clone();
    // A second pad on the same trace: the inside of a boundary is a set.
    component(&mut design, "plant/CAB/J1", &[("1", &field)]);
    let boundaries = design.boundaries().unwrap();
    assert_eq!(boundaries.len(), 1);
    assert_eq!(boundaries[0].module, "plant/CAB");
    assert_eq!(boundaries[0].field, "field");
    assert_eq!(boundaries[0].inside, ["plant/CAB/J1:1", "plant/CAB/X1:a"]);
    assert_eq!(boundaries[0].outside, ["plant/TT:p"]);
}

#[test]
fn invariant_1_paths_form_a_tree_rooted_at_a_module() {
    let mut design = cabinet();
    design.instances[0].kind = InstanceKind::Component;
    rejected(&design, "the root is a module");

    let mut design = cabinet();
    design.instances.push(Instance::new(
        "plant/CAB/X1/inner",
        Some("plant/CAB/X1"),
        InstanceKind::Component,
    ));
    rejected(&design, "a component has no children");

    let mut design = cabinet();
    design.instances.push(Instance::new(
        "plant/elsewhere/K2",
        Some("plant/CAB"),
        InstanceKind::Component,
    ));
    rejected(&design, "a path is its parent's path");

    let mut design = cabinet();
    design.ports[0].instance = "plant/CAB".into();
    rejected(&design, "a module has no ports");

    let mut design = cabinet();
    design.instances.push(design.instances[1].clone());
    rejected(&design, "duplicate instance");
}

#[test]
fn invariant_2_a_nets_ports_lie_within_its_owner_in_one_domain() {
    let mut design = cabinet();
    // A net owned by the cabinet cannot be reached from outside it.
    design.ports.last_mut().unwrap().net = "plant/CAB/net:card".into();
    rejected(&design, "not owned by a module this port lies within");

    let mut design = cabinet();
    let bar = design.nets.iter_mut().find(|n| n.name == "bar").unwrap();
    bar.ports.push("plant/CAB/K1:in".into());
    rejected(&design, "is not a port of plant/CAB/X1");

    let mut design = cabinet();
    design.ports[0].domain = "fluidic".into();
    rejected(&design, "a fluidic port cannot sit on electrical net");

    let mut design = cabinet();
    let bar = design.nets.iter_mut().find(|n| n.name == "bar").unwrap();
    bar.domain = "fluidic".into();
    rejected(&design, "a fluidic net cannot join electrical port");

    let mut design = cabinet();
    design.nets[0].ports.push("plant/TT:p".into());
    rejected(&design, "a module's net is named by the ports on it");
}

#[test]
fn invariant_3_a_port_names_one_module_net_and_is_named_by_at_most_one_of_its_own() {
    let mut design = cabinet();
    design.ports[0].net = "plant/CAB/X1/net:bar".into();
    rejected(&design, "not owned by a module");

    let mut design = cabinet();
    design.ports[0].net = "plant/net:missing".into();
    rejected(&design, "unknown net");

    let mut design = cabinet();
    net(&mut design, "plant/CAB/X1", "second", &["a", "b"]);
    rejected(&design, "at most one net of its own component");

    let mut design = cabinet();
    net(&mut design, "plant/CAB/K1", "alone", &["in"]);
    rejected(&design, "joins at least two of its ports");
}

#[test]
fn invariant_4_io_fields_name_nets_of_the_module_or_an_ancestor() {
    // Two fields may name one net: a field is a name, not a place to land.
    let mut design = cabinet();
    let field = design.instances[1].io["field"].clone();
    design.instances[1].io.insert("alias".into(), field);
    design.validate().unwrap();

    let mut design = cabinet();
    module(&mut design, "plant/JB");
    let inner = net(&mut design, "plant/JB", "inner", &[]);
    design.instances[1].io.insert("stolen".into(), inner);
    rejected(&design, "neither the module nor an ancestor owns");

    // The root has no parent to pass a net, so its io is its own.
    let mut design = cabinet();
    let own = net(&mut design, "plant", "supply", &[]);
    design.instances[0].io.insert("supply".into(), own);
    design.validate().unwrap();

    let mut design = cabinet();
    design.instances[2]
        .io
        .insert("field".into(), "plant/net:CAB.field".into());
    rejected(&design, "only a module declares io");
}

#[test]
fn aspects_are_stored_unread_under_a_known_or_namespaced_name() {
    let mut design = cabinet();
    let aspects = &mut design.instances[2].aspects;
    aspects.insert("part".into(), json!({"anything": [1, 2, 3]}));
    aspects.insert("acme.cooling".into(), json!("stored as it is"));
    design.validate().unwrap();
    design.instances[2]
        .aspects
        .insert("cooling".into(), json!({}));
    rejected(&design, "needs a namespaced name");
}

#[test]
fn reserved_and_foreign_shapes_are_refused() {
    let mut design = cabinet();
    design.version = 1;
    rejected(&design, "rebuild the design from its source");

    let mut design = cabinet();
    design.instances[2].provenance.insert(
        "length".into(),
        Provenance::Input {
            source: "as-built.json".into(),
        },
    );
    rejected(&design, "not an attribute of the instance");
}

#[test]
fn diff_reports_each_record_kind_separately() {
    let before = cabinet();
    let mut after = cabinet();
    after.instances[2]
        .attributes
        .insert("gauge".into(), json!(0.5));
    after.ports.retain(|p| p.id != "plant/TT:p");
    after.instances.retain(|i| i.path != "plant/TT");
    net(&mut after, "plant/CAB", "added", &[]);
    let delta = diff(&before, &after);
    assert_eq!(delta.instances.changed, ["plant/CAB/X1"]);
    assert_eq!(delta.instances.removed, ["plant/TT"]);
    assert_eq!(delta.ports.removed, ["plant/TT:p"]);
    assert_eq!(delta.nets.added, ["plant/CAB/net:added"]);
    assert!(delta.nets.changed.is_empty() && delta.ports.added.is_empty());
}

#[test]
fn composed_names_escape_their_parts_and_read_back_as_written() {
    for name in ["X1.3", "50%", "a%2Eb", "plain"] {
        assert_eq!(pf_ir::unescape(&pf_ir::escape(name)), name);
    }
    assert_ne!(
        format!("{}.{}", pf_ir::escape("a.b"), pf_ir::escape("c")),
        format!("{}.{}", pf_ir::escape("a"), pf_ir::escape("b.c"))
    );
    assert!(pf_ir::within("plant/CAB/X1", "plant/CAB"));
    assert!(!pf_ir::within("plant/CAB-2", "plant/CAB"));
}

#[test]
fn an_index_answers_what_a_scan_answers_and_is_a_view_of_the_design_as_it_was() {
    let mut design = cabinet();
    let index = design.index();
    assert!(std::ptr::eq(index.design(), &design));
    for instance in &design.instances {
        let found = index.instance(&instance.path).unwrap();
        assert!(std::ptr::eq(
            found,
            design.instance(&instance.path).unwrap()
        ));
    }
    assert!(index.instance("plant/missing").is_none());
    assert!(index.is("plant/CAB", InstanceKind::Module));
    assert!(index.is("plant/CAB/X1", InstanceKind::Component));
    assert!(!index.is("plant/CAB/X1", InstanceKind::Module));
    assert!(!index.is("plant/missing", InstanceKind::Module));

    // Two instances under one path is a design validation refuses. Until it
    // is asked, the index names the first, as the scan does.
    let mut twice = cabinet();
    let mut second = twice.instances[2].clone();
    second.kind = InstanceKind::Module;
    twice.instances.push(second);
    assert!(twice.index().is("plant/CAB/X1", InstanceKind::Component));
    assert_eq!(
        twice.instance("plant/CAB/X1").unwrap().kind,
        InstanceKind::Component
    );

    // The index is made when it is wanted. A design edited afterwards is
    // indexed again; nothing inside the design can go stale.
    module(&mut design, "plant/JB");
    assert!(design.index().is("plant/JB", InstanceKind::Module));
}

#[test]
fn deriving_a_large_design_looks_each_owner_up_once() {
    // Four thousand components on one bus, each with a net of its own. With
    // a scan per net owner this was sixteen million comparisons; it is here
    // so that a return to scanning shows up as a slow test.
    let mut design = Design::new("plant");
    let bus = net(&mut design, "plant", "bus", &[]);
    for i in 0..4000 {
        let path = format!("plant/K{i}");
        let spare = net(&mut design, "plant", &format!("K{i}.spare"), &[]);
        component(&mut design, &path, &[("a", &bus), ("b", &spare)]);
        net(&mut design, &path, "a", &["a", "b"]);
    }
    let derived = design.derive().unwrap();
    assert_eq!(derived.nodes.len(), 1);
    assert_eq!(derived.nodes[0].ports.len(), 8000);
    assert_eq!(derived.nodes[0].id, "node:plant/net:K0.spare");
}

#[test]
fn a_tool_writes_what_nobody_authored_and_forgets_it_before_writing_again() {
    let mut design = cabinet();
    let derived = |tool: &str| Provenance::Derived { tool: tool.into() };
    let wire = &mut design.instances[2];
    wire.attributes.insert("colour".into(), json!("RD"));
    // An authored value stands. One nobody stated is written, with its source.
    assert!(!wire.derive("colour", json!("BU"), "layout"));
    assert!(wire.derive("length", json!(120), "layout"));
    assert_eq!(wire.attributes["colour"], "RD");
    assert_eq!(wire.provenance["length"], derived("layout"));
    // The tool may revise its own value, and another tool's stands.
    assert!(wire.derive("length", json!(130), "layout"));
    assert!(!wire.derive("length", json!(1), "other"));
    assert_eq!(wire.attributes["length"], 130);
    design.validate().unwrap();

    design.clear_derived("other");
    assert_eq!(design.instances[2].attributes["length"], 130);
    design.clear_derived("layout");
    let wire = &design.instances[2];
    assert_eq!(wire.attributes.get("length"), None);
    assert!(wire.provenance.is_empty());
    assert_eq!(wire.attributes["colour"], "RD");
}

/// The cabinet, with a second terminal on the card net and a conductor
/// between the two terminals' pins, stated in the cabinet.
fn wired() -> Design {
    let mut design = cabinet();
    let card = "plant/CAB/net:card".to_owned();
    component(&mut design, "plant/CAB/X2", &[("a", &card)]);
    let mut w1 = Connection::new(
        "plant/CAB",
        "W1",
        &card,
        "conductor",
        End::Port("plant/CAB/X1:b".into()),
        End::Port("plant/CAB/X2:a".into()),
    );
    w1.designator = Some("W1".into());
    w1.attributes.insert("colour".into(), json!("RD"));
    design.connections.push(w1);
    design
}

#[test]
fn a_connection_round_trips_and_changes_no_node() {
    let design = wired();
    design.validate().unwrap();
    let saved = serde_json::to_value(&design).unwrap();
    let w1 = &saved["connections"][0];
    assert_eq!(w1["id"], "plant/CAB/connection:W1");
    assert_eq!(w1["a"], json!({"port": "plant/CAB/X1:b"}));
    assert_eq!(serde_json::from_value::<Design>(saved).unwrap(), design);
    // Both ends are already on one net, so the nodes are those of the nets.
    let mut bare = design.clone();
    bare.connections.clear();
    assert_eq!(design.derive().unwrap(), bare.derive().unwrap());
}

#[test]
fn invariant_5_a_connection_names_one_net_of_its_owner_or_an_ancestor() {
    let mut design = wired();
    design.connections[0].net = "plant/CAB/net:nowhere".into();
    rejected(&design, "unknown net plant/CAB/net:nowhere");

    // The cabinet's io net is owned by its parent, which is an ancestor.
    let mut design = wired();
    let field = "plant/net:CAB.field".to_owned();
    design.connections[0].net = field.clone();
    design.connections[0].a = End::Port("plant/CAB/X1:a".into());
    design.connections[0].b = End::Io("field".into());
    design.validate().unwrap();

    // A net of a child is not one its parent can build.
    let mut design = wired();
    design.connections[0].owner = "plant".into();
    design.connections[0].id = "plant/connection:W1".into();
    rejected(&design, "owned neither by plant nor by an ancestor of it");
    let mut design = cabinet();
    module(&mut design, "plant/CAB/SUB");
    let inner = net(&mut design, "plant/CAB/SUB", "inner", &[]);
    component(&mut design, "plant/CAB/SUB/Y1", &[("a", &inner)]);
    component(&mut design, "plant/CAB/SUB/Y2", &[("a", &inner)]);
    design.connections.push(Connection::new(
        "plant/CAB",
        "W9",
        &inner,
        "conductor",
        End::Port("plant/CAB/SUB/Y1:a".into()),
        End::Port("plant/CAB/SUB/Y2:a".into()),
    ));
    rejected(
        &design,
        "owned neither by plant/CAB nor by an ancestor of it",
    );

    // A connection belongs to a module and is named in it.
    let mut design = wired();
    design.connections[0].owner = "plant/CAB/X1".into();
    design.connections[0].id = "plant/CAB/X1/connection:W1".into();
    rejected(&design, "a connection belongs to a module");
    let mut design = wired();
    design.connections[0].id = "plant/CAB/connection:W/1".into();
    rejected(
        &design,
        "identified by its owner's path, '/connection:', and a name",
    );
}

#[test]
fn invariant_5_each_end_is_a_pin_on_the_net_an_io_field_naming_it_or_free() {
    // A pin on another net.
    let mut design = wired();
    design.connections[0].b = End::Port("plant/CAB/X1:c".into());
    rejected(
        &design,
        "which is on plant/CAB/net:spare, not on plant/CAB/net:card",
    );
    // A pin that does not exist.
    let mut design = wired();
    design.connections[0].b = End::Port("plant/CAB/X9:a".into());
    rejected(&design, "end b names unknown port plant/CAB/X9:a");
    // A pin outside the owner, though on the net.
    let mut design = wired();
    design.connections[0].net = "plant/net:CAB.field".into();
    design.connections[0].a = End::Port("plant/CAB/X1:a".into());
    design.connections[0].b = End::Port("plant/TT:p".into());
    rejected(
        &design,
        "end b is port plant/TT:p, which is not within plant/CAB",
    );
    // An io field the owner does not have on this net.
    let mut design = wired();
    design.connections[0].b = End::Io("field".into());
    rejected(
        &design,
        "end b is io field, which plant/CAB neither has on plant/CAB/net:card nor joins to it",
    );
    // A free end lands nowhere and needs nothing.
    let mut design = wired();
    design.connections[0].b = End::Free;
    design.validate().unwrap();
}

#[test]
fn invariant_5_at_most_one_end_is_free() {
    let mut design = wired();
    design.connections[0].a = End::Free;
    design.connections[0].b = End::Free;
    rejected(&design, "both ends are free");
}

#[test]
fn invariant_5_the_two_ends_differ() {
    let mut design = wired();
    design.connections[0].b = End::Port("plant/CAB/X1:b".into());
    rejected(&design, "both ends are the same");
}

#[test]
fn a_connections_attributes_are_one_flat_map_with_sources() {
    let mut design = wired();
    let w1 = &mut design.connections[0];
    // An authored value stands; a tool writes what nobody stated.
    assert!(!w1.derive("colour", json!("BU"), "pf-wiring"));
    assert!(w1.derive("length", json!({"value": 320, "unit": "mm"}), "pf-cabinet"));
    assert_eq!(
        w1.provenance["length"],
        Provenance::Derived {
            tool: "pf-cabinet".into()
        }
    );
    design.validate().unwrap();
    design.connections[0]
        .provenance
        .insert("gauge".into(), Provenance::Derived { tool: "x".into() });
    rejected(
        &design,
        "provenance names \"gauge\", which is not an attribute of the connection",
    );

    // A tool forgets its values, and the connections it made.
    let mut design = wired();
    design.connections[0].derive("length", json!(320), "pf-cabinet");
    let mut made = design.connections[0].clone();
    made.id = "plant/CAB/connection:W2".into();
    made.origin = Some(Provenance::Derived {
        tool: "pf-wiring".into(),
    });
    design.connections.push(made);
    design.validate().unwrap();
    design.clear_derived("pf-cabinet");
    assert!(!design.connections[0].attributes.contains_key("length"));
    design.clear_derived("pf-wiring");
    assert_eq!(design.connections.len(), 1);
    assert_eq!(design.connections[0].attributes["colour"], "RD");
}

#[test]
fn a_cable_a_connection_names_is_a_component_within_its_owner() {
    let mut design = wired();
    component(&mut design, "plant/CAB/W", &[]);
    design.connections[0].cable = Some("plant/CAB/W".into());
    design.validate().unwrap();
    design.connections[0].cable = Some("plant/CAB".into());
    rejected(
        &design,
        "cable plant/CAB is not a component within plant/CAB",
    );
}

#[test]
fn diff_reports_connections_apart_from_nets() {
    let before = cabinet();
    let after = wired();
    let changes = diff(&before, &after);
    assert_eq!(changes.connections.added, ["plant/CAB/connection:W1"]);
    assert!(changes.nets.added.is_empty());
}

/// A harness whose cable runs between two boxes outside it: each side leaves
/// at an io field of its own, and the harness's net joins the two inside.
/// `N1` and `N2` are the parent's nets the two fields name.
fn two_sided() -> Design {
    let mut d = Design::new("plant");
    module(&mut d, "plant/H");
    let n1 = net(&mut d, "plant", "H.left", &[]);
    let n2 = net(&mut d, "plant", "H.right", &[]);
    component(&mut d, "plant/A", &[("1", &n1)]);
    component(&mut d, "plant/B", &[("1", &n2)]);
    d.instances[1].io.insert("left".into(), n1);
    d.instances[1].io.insert("right".into(), n2);
    let inside = net(&mut d, "plant/H", "W1", &[]);
    d.nets.last_mut().unwrap().io = vec!["left".into(), "right".into()];
    component(&mut d, "plant/H/W", &[]);
    let mut w1 = Connection::new(
        "plant/H",
        "W1.1",
        &inside,
        "conductor",
        End::Io("left".into()),
        End::Io("right".into()),
    );
    w1.cable = Some("plant/H/W".into());
    d.connections.push(w1);
    d
}

#[test]
fn a_modules_net_may_name_io_fields_of_its_owner_and_joins_them_inside() {
    let design = two_sided();
    design.validate().unwrap();
    // Each field still names a net of its own outside: the rule on distinct
    // io nets is unchanged.
    let h = design.instance("plant/H").unwrap();
    assert_ne!(h.io["left"], h.io["right"]);

    // Only fields the module has, and only a module's net.
    let mut design = two_sided();
    design.nets.last_mut().unwrap().io.push("middle".into());
    rejected(&design, "names io middle, which plant/H does not have");
    let mut design = two_sided();
    let own = net(&mut design, "plant/A", "own", &["1"]);
    let _ = own;
    design
        .nets
        .last_mut()
        .unwrap()
        .ports
        .push("plant/A:1".into());
    design.nets.last_mut().unwrap().io = vec!["left".into()];
    rejected(&design, "only a module's net names io fields");
}

#[test]
fn invariant_5_an_end_at_an_io_field_is_valid_where_the_net_names_the_field() {
    two_sided().validate().unwrap();
    // A net that does not name the field is no way to it.
    let mut design = two_sided();
    let nets = design.nets.len();
    design.nets[nets - 1].io = vec!["left".into()];
    rejected(
        &design,
        "end b is io right, which plant/H neither has on plant/H/net:W1 nor joins to it",
    );
}

#[test]
fn two_outside_nets_joined_through_a_harness_net_are_one_node_and_three_nets() {
    let derived = two_sided().derive().unwrap();
    let node = (derived.nodes.iter())
        .find(|n| n.ports.contains(&"plant/A:1".to_owned()))
        .unwrap();
    assert_eq!(node.ports, ["plant/A:1", "plant/B:1"]);
    assert_eq!(
        node.nets,
        ["plant/H/net:W1", "plant/net:H.left", "plant/net:H.right"]
    );
    // Each field reaches outside on its own net: A on the left, B on the right.
    let border = |field: &str| {
        (derived.boundaries.iter())
            .find(|b| b.module == "plant/H" && b.field == field)
            .unwrap()
            .outside
            .clone()
    };
    assert_eq!(border("left"), ["plant/A:1"]);
    assert_eq!(border("right"), ["plant/B:1"]);
}
