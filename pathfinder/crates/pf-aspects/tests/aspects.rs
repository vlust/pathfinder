use pf_aspects::{
    aspect, check, classes, conductors, groups, landings, mates, unverified, Assembly,
    AssemblyKind, Domain, Draw, Gender, Mating, Outcome, Part, Presentation, Requirements,
};
use pf_ir::{Connection, Design, End, Instance, InstanceKind, Net, Port};
use serde_json::{json, Value};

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

/// A housing with `n` contacts, each a net of its own from `face.i` to
/// `back.i`, its face on the nets `<mated>.i` and its back left open.
fn housing(design: &mut Design, name: &str, mated: &str, n: usize, mating: Value) {
    let path = format!("plant/{name}");
    let mut instance = Instance::new(&path, Some("plant"), InstanceKind::Component);
    instance.aspects.insert("mating".into(), mating);
    design.instances.push(instance);
    for i in 1..=n {
        let face = format!("plant/net:{mated}.{i}");
        if !design.nets.iter().any(|net| net.id == face) {
            net(design, "plant", &format!("{mated}.{i}"), &[]);
        }
        let back = net(design, "plant", &format!("{name}.back.{i}"), &[]);
        for (side, on) in [("face", face), ("back", back)] {
            design.ports.push(Port {
                id: format!("{path}:{side}.{i}"),
                instance: path.clone(),
                name: format!("{side}.{i}"),
                domain: "electrical".into(),
                net: on,
            });
        }
        let (face, back) = (format!("face.{i}"), format!("back.{i}"));
        net(design, &path, &i.to_string(), &[&face, &back]);
    }
}

fn face(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("face.{i}")).collect()
}

#[test]
fn the_kernels_words_are_typed_one_layer_above_it() {
    assert_eq!(
        AssemblyKind::try_from("cabinet").unwrap(),
        AssemblyKind::Cabinet
    );
    assert_eq!(Domain::try_from("fluidic").unwrap(), Domain::Fluidic);
    assert_eq!(Domain::try_from("network").unwrap(), Domain::Network);
    assert_eq!(
        serde_json::to_value(AssemblyKind::Skid).unwrap(),
        json!("skid")
    );
    assert_eq!(Domain::Electrical.to_string(), "electrical");
    let error = AssemblyKind::try_from("Cabinet").unwrap_err().to_string();
    assert!(
        error.contains("expected board, cabinet, harness, rack, skid, strip, system"),
        "{error}"
    );
    assert!(Domain::try_from("software").is_err());
    assert_eq!(Domain::ALL.len(), 3);
}

#[test]
fn aspects_parse_as_their_owners_types_and_fail_loudly() {
    let mut design = Design::new("plant");
    let aspects = &mut design.instances[0].aspects;
    aspects.insert(
        "assembly".into(),
        json!({"kind": "system", "name": "STAND-1", "mass": 12.5}),
    );
    aspects.insert("part".into(), json!({"kind": "stand-frame", "mpn": "F-1"}));
    aspects.insert(
        "presentation".into(),
        json!({"kind": "terminal strip", "lens": "electrical", "draw": "box",
            "symbol": {"default": {"name": "pf.terminal", "anchors": {"a": "1"}}}}),
    );
    let root = &design.instances[0];
    let assembly: Assembly = aspect(root, "assembly").unwrap().unwrap();
    assert_eq!(assembly.kind, AssemblyKind::System);
    assert_eq!(assembly.attrs["name"], "STAND-1");
    assert_eq!(assembly.attrs["mass"], 12.5);
    let part: Part = aspect(root, "part").unwrap().unwrap();
    assert_eq!(part.kind(), Some("stand-frame"));
    let presentation: Presentation = aspect(root, "presentation").unwrap().unwrap();
    assert_eq!(presentation.draw, Some(Draw::Box));
    assert_eq!(presentation.symbol["default"].anchors["a"], "1");
    assert!(aspect::<Mating>(root, "mating").unwrap().is_none());
    check(&design).unwrap();

    for (name, value, expected) in [
        (
            "assembly",
            json!({"kind": "gantry"}),
            "unknown variant `gantry`",
        ),
        (
            "presentation",
            json!({"colour": "red"}),
            "unknown field `colour`",
        ),
        ("presentation", json!({"lens": "thermal"}), "unknown lens"),
        (
            "presentation",
            json!({"symbol": {"thermal": {"name": "x"}}}),
            "unknown symbol view",
        ),
        (
            "requirements",
            json!([{"check": "max-length", "at": []}]),
            "at least one subject",
        ),
        ("part", json!("a string"), "invalid type"),
    ] {
        let mut broken = design.clone();
        broken.instances[0].aspects.insert(name.into(), value);
        let error = check(&broken).unwrap_err().to_string();
        assert!(error.starts_with(&format!("plant: {name}")), "{error}");
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn mates_are_two_faces_on_the_same_nets_whatever_the_products_say() {
    let mut design = Design::new("plant");
    // A pair that fits, and a pair in different keys. Both are
    // pairs as wired; compatibility is a check's business.
    let spec = |role: &str, key: &str| {
        json!({"face": face(4), "family": "demo-4", "role": role, "key": key,
            "cavities": ["1", "2", "3", "4"], "correspondence": {"1": "1"}})
    };
    housing(&mut design, "X1", "M", 4, spec("plug", "A"));
    housing(&mut design, "X2", "M", 4, spec("receptacle", "A"));
    housing(&mut design, "X3", "W", 4, spec("plug", "B"));
    housing(&mut design, "X4", "W", 4, spec("receptacle", "A"));
    // A face nothing else shares, and a face on only some of another's nets.
    housing(
        &mut design,
        "X5",
        "open",
        2,
        json!({"face": face(2), "gender": "male"}),
    );
    housing(
        &mut design,
        "X6",
        "M",
        2,
        json!({"face": face(2), "gender": "female"}),
    );
    design.validate().unwrap();

    let pairs = mates(&design).unwrap();
    let ids: Vec<_> = pairs.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["mate:plant/X1+plant/X2", "mate:plant/X3+plant/X4"]);
    assert_eq!(pairs[0].connectors, ["plant/X1", "plant/X2"]);
    assert_eq!(pairs[0].nets.len(), 4);
    assert_eq!(pairs[0].faces[1][0], "plant/X2:face.1");

    let x1 = design.instance("plant/X1").unwrap();
    let mating: Mating = aspect(x1, "mating").unwrap().unwrap();
    assert_eq!(mating.faces[0].id().as_deref(), Some("demo-4/plug/A"));
    let x5: Mating = aspect(design.instance("plant/X5").unwrap(), "mating")
        .unwrap()
        .unwrap();
    assert_eq!(x5.faces[0].gender, Some(Gender::Male));
    assert_eq!(x5.faces[0].id(), None);
}

#[test]
fn a_bulkhead_connector_mates_on_both_faces_and_three_on_one_face_do_not() {
    let mut design = Design::new("plant");
    let back: Vec<String> = (1..=2).map(|i| format!("back.{i}")).collect();
    housing(
        &mut design,
        "X10",
        "outside",
        2,
        json!({"faces": [{"ports": face(2), "gender": "female"}, {"ports": back, "gender": "female"}]}),
    );
    housing(
        &mut design,
        "FIELD",
        "outside",
        2,
        json!({"face": face(2), "gender": "male"}),
    );
    // The inside plug mates the bulkhead's back face: its face ports sit on
    // the nets the bulkhead's back ports are on.
    housing(
        &mut design,
        "H1",
        "X10.back",
        2,
        json!({"face": face(2), "gender": "male"}),
    );
    let ids: Vec<_> = mates(&design).unwrap().into_iter().map(|m| m.id).collect();
    assert_eq!(
        ids,
        ["mate:plant/FIELD+plant/X10", "mate:plant/H1+plant/X10"]
    );

    housing(&mut design, "EXTRA", "outside", 2, json!({"face": face(2)}));
    let ids: Vec<_> = mates(&design).unwrap().into_iter().map(|m| m.id).collect();
    assert_eq!(ids, ["mate:plant/H1+plant/X10"]);
}

#[test]
fn a_housing_whose_own_net_joins_several_contacts_still_mates() {
    let mut design = Design::new("plant");
    housing(&mut design, "X1", "M", 3, json!({"face": face(3)}));
    housing(&mut design, "X2", "M", 3, json!({"face": face(3)}));
    // A shorting link inside X2: one net of its own through all three contacts.
    design.nets.retain(|net| net.owner != "plant/X2");
    net(
        &mut design,
        "plant/X2",
        "short",
        &["face.1", "back.1", "face.2", "back.2", "face.3", "back.3"],
    );
    design.validate().unwrap();
    assert_eq!(mates(&design).unwrap().len(), 1);
}

#[test]
fn a_mating_aspect_that_does_not_fit_its_component_is_an_error() {
    for (mating, expected) in [
        (
            json!({"face": ["face.1", "face.9"]}),
            "which the component does not have",
        ),
        (json!({"face": []}), "at least one port"),
        (json!({"gender": "male"}), "needs `face`"),
        (
            json!({"face": ["face.1"], "gender": "neutral"}),
            "unknown variant",
        ),
        (
            json!({"face": ["face.1"], "terminations": {}}),
            "unknown field",
        ),
        // What the contact in a cavity takes is the type's landing table,
        // on the pin behind the cavity, and no longer part of the face.
        (
            json!({"face": ["face.1"], "cavities": ["1"], "sockets": {}}),
            "unknown field `sockets`",
        ),
        (
            json!({"face": ["face.1", "face.2"], "cavities": ["1"]}),
            "one cavity per port",
        ),
        (
            json!({"face": ["face.1"], "cavities": ["1"], "correspondence": {"7": "1"}}),
            "does not have it",
        ),
        (json!({"faces": [], "gender": "male"}), "only field"),
    ] {
        let mut design = Design::new("plant");
        housing(&mut design, "X1", "M", 2, mating);
        let error = mates(&design).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
        assert!(error.starts_with("plant/X1: mating"), "{error}");
    }
    let mut design = Design::new("plant");
    design.instances[0]
        .aspects
        .insert("mating".into(), json!({"face": ["a"]}));
    assert!(check(&design)
        .unwrap_err()
        .to_string()
        .contains("belongs to a component"));
}

#[test]
fn a_requirement_nobody_implements_is_insufficient_never_passed() {
    let mut design = Design::new("plant");
    housing(&mut design, "X1", "M", 1, json!({"face": face(1)}));
    design.instances[0].aspects.insert(
        "requirements".into(),
        json!([
            {"check": "max-length", "at": ["plant/X1"], "params": {"limit": {"value": 3, "unit": "mm"}}},
            {"check": "isolated", "at": ["plant/X1:face.1", "plant/net:X1.back.1"]},
        ]),
    );
    let stated: Requirements = aspect(&design.instances[0], "requirements")
        .unwrap()
        .unwrap();
    assert_eq!(stated.0[0].params["limit"]["value"], 3);

    let findings = unverified(&design, |_, check| check == "max-length").unwrap();
    assert_eq!(findings.len(), 1);
    let finding = &findings[0];
    assert_eq!(finding.id, "isolated:plant#1");
    assert_eq!(finding.outcome, Outcome::Insufficient);
    assert_eq!(finding.coverage, ["plant", "plant/X1"]);
    assert_eq!(finding.domains, ["electrical"]);
    assert_eq!(
        serde_json::to_value(finding).unwrap()["outcome"],
        json!("insufficient")
    );
    assert_eq!(unverified(&design, |_, _| false).unwrap().len(), 2);
}

/// A component under `parent` with the named pins, each on the given net.
fn part(design: &mut Design, path: &str, pins: &[(&str, &str)]) {
    let parent = path.rsplit_once('/').unwrap().0;
    design
        .instances
        .push(Instance::new(path, Some(parent), InstanceKind::Component));
    for (name, on) in pins {
        design.ports.push(Port {
            id: format!("{path}:{name}"),
            instance: path.into(),
            name: (*name).into(),
            domain: "electrical".into(),
            net: (*on).into(),
        });
    }
}

/// Two terminals and a conductor between them, and a module with a flying
/// lead to a third terminal outside it. The terminal is two pins and a net
/// of its own as well: only the connection is a conductor.
fn wired() -> Design {
    let mut design = Design::new("plant");
    let n1 = net(&mut design, "plant", "n1", &[]);
    let far = net(&mut design, "plant", "far", &[]);
    part(&mut design, "plant/X1", &[("1", &far), ("2", &n1)]);
    net(&mut design, "plant/X1", "1", &["1", "2"]);
    part(&mut design, "plant/X2", &[("1", &n1)]);
    let mut w1 = Connection::new(
        "plant",
        "W1",
        &n1,
        "conductor",
        End::Port("plant/X1:2".into()),
        End::Port("plant/X2:1".into()),
    );
    w1.attributes.insert("colour".into(), json!("RD"));
    design.connections.push(w1);
    let mut lead = Instance::new("plant/H", Some("plant"), InstanceKind::Module);
    lead.io.insert("x".into(), far.clone());
    design.instances.push(lead);
    part(&mut design, "plant/H/Y", &[("1", &far)]);
    design.connections.push(Connection::new(
        "plant/H",
        "L",
        &far,
        "conductor",
        End::Port("plant/H/Y:1".into()),
        End::Io("x".into()),
    ));
    design
}

#[test]
fn a_conductor_is_a_connection_and_each_end_names_what_it_lands_on() {
    let design = wired();
    design.validate().unwrap();
    let found = conductors(&design).unwrap();
    assert_eq!(found.len(), 2, "a two-port terminal is not a conductor");
    let wire = found
        .iter()
        .find(|c| c.id == "plant/connection:W1")
        .unwrap();
    assert_eq!(wire.designator, "W1");
    assert_eq!(
        (wire.a.name.as_str(), wire.a.net.as_str(), &wire.a.lands),
        ("a", "plant/net:n1", &vec!["plant/X1:2".to_owned()])
    );
    assert_eq!(wire.b.lands, ["plant/X2:1"]);
    assert_eq!(wire.attributes["colour"], "RD");
    assert_eq!(wire.a.key(&wire.id), "plant/connection:W1#a");
    // A flying lead lands where its net is reached outside its owner.
    let lead = found
        .iter()
        .find(|c| c.id == "plant/H/connection:L")
        .unwrap();
    assert_eq!(lead.b.at, End::Io("x".into()));
    assert_eq!(lead.b.lands, ["plant/X1:1"]);
}

#[test]
fn a_free_end_lands_nowhere_and_a_mate_is_not_a_conductor() {
    let mut design = wired();
    design.connections[0].b = End::Free;
    part(&mut design, "plant/X3", &[("1", "plant/net:n1")]);
    design.connections.push(Connection::new(
        "plant",
        "mate.X2",
        "plant/net:n1",
        "mate",
        End::Port("plant/X2:1".into()),
        End::Port("plant/X3:1".into()),
    ));
    design.validate().unwrap();
    let found = conductors(&design).unwrap();
    let wire = found
        .iter()
        .find(|c| c.id == "plant/connection:W1")
        .unwrap();
    assert!(wire.b.lands.is_empty());
    assert!(!found.iter().any(|c| c.by == "mate"));
}

/// A part of `ty` with pins on the given plant nets, and its own net
/// joining all of them.
fn typed(design: &mut Design, name: &str, ty: &str, pins: &[(&str, &str)]) {
    let path = format!("plant/{name}");
    let mut instance = Instance::new(&path, Some("plant"), InstanceKind::Component);
    instance.ty = Some(ty.into());
    design.instances.push(instance);
    for (pin, on) in pins {
        let id = format!("plant/net:{on}");
        if !design.nets.iter().any(|net| net.id == id) {
            net(design, "plant", on, &[]);
        }
        design.ports.push(Port {
            id: format!("{path}:{pin}"),
            instance: path.clone(),
            name: (*pin).into(),
            domain: "electrical".into(),
            net: id,
        });
    }
    let names: Vec<&str> = pins.iter().map(|(pin, _)| *pin).collect();
    net(design, &path, "own", &names);
}

/// A supply through a fuse to a terminal, and two bus terminals whose power
/// contacts touch.
fn fused() -> Design {
    let mut design = Design::new("plant");
    typed(
        &mut design,
        "F1",
        "fuse",
        &[("1", "supply"), ("2", "fused")],
    );
    typed(&mut design, "X1", "block", &[("1", "fused"), ("2", "out")]);
    typed(
        &mut design,
        "K1",
        "bus",
        &[("in", "field"), ("+24 V", "rail")],
    );
    typed(
        &mut design,
        "K2",
        "bus",
        &[("in", "other"), ("+24 V", "rail")],
    );
    // A fuse joins nothing: the ports either side of it are two nodes.
    design.nets.retain(|n| n.owner != "plant/F1");
    design
        .types
        .insert("fuse".into(), json!({"ports": {"1": {}, "2": {}}}));
    design
        .types
        .insert("block".into(), json!({"ports": {"1": {}, "2": {}}}));
    design.types.insert(
        "bus".into(),
        json!({"ports": {"in": {}, "+24 V": {}}, "construction": ["+24 V"]}),
    );
    design.validate().unwrap();
    design
}

#[test]
fn a_fuse_joins_nothing_and_a_node_carries_one_class() {
    let mut design = fused();
    let class = |design: &mut Design, net: &str, class: &str| {
        let net = design
            .nets
            .iter_mut()
            .find(|n| n.id == format!("plant/net:{net}"))
            .unwrap();
        net.class = Some(class.into());
    };
    class(&mut design, "supply", "dc24v");
    class(&mut design, "out", "dc24v");
    let nodes = design.nodes().unwrap();
    let node = |port: &str| {
        nodes
            .iter()
            .find(|n| n.ports.contains(&port.to_owned()))
            .unwrap()
            .id
            .clone()
    };
    // The fuse joins nothing, so its two sides are two nodes; the block
    // joins its two clamps into one.
    assert_ne!(node("plant/F1:1"), node("plant/F1:2"));
    assert_eq!(node("plant/F1:2"), node("plant/X1:2"));
    let (carried, findings) = classes(&design, &nodes);
    assert_eq!(carried[&node("plant/F1:1")], "dc24v");
    assert_eq!(carried[&node("plant/X1:1")], "dc24v");
    assert!(findings.is_empty());
    // Two classes on one node is a finding, and the node carries none.
    class(&mut design, "fused", "dc0v");
    let (carried, findings) = classes(&design, &nodes);
    let [finding] = &findings[..] else {
        panic!("{findings:?}")
    };
    assert_eq!(finding.check, "net-class");
    assert_eq!(finding.outcome, Outcome::Fail);
    assert_eq!(
        finding.message,
        "one node carries dc0v (plant/net:fused) and dc24v (plant/net:out)"
    );
    assert!(!carried.contains_key(&node("plant/X1:2")));
}

#[test]
fn a_group_is_ports_joined_without_a_conductor() {
    let design = fused();
    let groups = groups(&design).unwrap();
    let group = |port: &str| {
        groups
            .iter()
            .find(|g| g.ports.contains(&port.to_owned()))
            .unwrap()
    };
    // A block's two points are one group; the fuse's two sides are not.
    assert_eq!(group("plant/X1:1").ports, ["plant/X1:1", "plant/X1:2"]);
    assert_eq!(group("plant/F1:1").ports, ["plant/F1:1"]);
    // Power contacts touch by mounting, so both terminals are one group
    // through them.
    assert_eq!(group("plant/K1:in").id, group("plant/K2:in").id);
    // A construction port a type does not have is refused by name.
    let mut design = design;
    design.types.insert(
        "bus".into(),
        json!({"ports": {"in": {}}, "construction": ["+24 V"]}),
    );
    let error = check(&design).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("port +24 V is not a port of the type"),
        "{error}"
    );
}

#[test]
fn a_landing_table_says_what_each_pin_takes_and_names_a_pin_it_lacks() {
    let mut design = fused();
    let mm2 = |value: f64| json!({"value": value, "unit": "mm2"});
    design.types.insert(
        "block".into(),
        json!({"ports": {"1": {}, "2": {}}, "landing": {"1": {
            "conductors": 1,
            "gauge": [{"range": [mm2(0.25), mm2(4.0)]}, {"size": {"value": 20, "unit": "AWG"}}],
            "insulation": "unlimited",
            "forms": [{"termination": "twin-ferrule", "conductors": 2}]}}}),
    );
    let tables = landings(&design).unwrap();
    let point = &tables["block"]["1"];
    // A twin ferrule puts two conductors where the clamp takes one.
    assert_eq!((point.conductors, point.capacity()), (1, 2));
    let size = |value: f64, unit: &str| {
        serde_json::from_value(json!({"value": value, "unit": unit})).unwrap()
    };
    assert!(point.gauge[0].accepts(&size(2.5, "mm2")));
    assert!(!point.gauge[0].accepts(&size(6.0, "mm2")));
    assert!(point.gauge[1].accepts(&size(20.0, "AWG")));
    // A size in the other unit is the one IEC 60947-1 pairs with it: 20
    // AWG is 0.5 mm2, and 24 AWG, which the range holds, 0.2 mm2.
    assert!(!point.gauge[1].accepts(&size(0.5, "mm2")));
    assert!(point.gauge[1].accepts_equivalent(&size(0.5, "mm2")));
    assert!(!point.gauge[1].accepts_equivalent(&size(0.75, "mm2")));
    assert!(point.gauge[0].accepts_equivalent(&size(22.0, "AWG")));
    assert!(!point.gauge[0].accepts_equivalent(&size(24.0, "AWG")));
    assert!(!point.gauge[0].accepts_equivalent(&size(2.5, "mm2")));
    assert_eq!(point.gauge[0].to_string(), "0.25–4 mm2");
    design.types.insert(
        "block".into(),
        json!({"ports": {"1": {}}, "landing": {"9": {}}}),
    );
    let error = check(&design).unwrap_err().to_string();
    assert!(
        error.contains("type block: landing") && error.contains("port 9 is not a port of the type"),
        "{error}"
    );
}

/// A relay: coil A1-A2, common 11 on `common`, NC 12 on `nc`, NO 14 on `no`.
#[test]
fn a_relay_contact_joins_nothing_and_a_trace_stops_there() {
    let mut design = Design::new("plant");
    typed(
        &mut design,
        "K12",
        "relay",
        &[
            ("A1", "drive"),
            ("A2", "zero"),
            ("11", "common"),
            ("12", "nc"),
            ("14", "no"),
        ],
    );
    // A relay has no net of its own: whether a contact is closed is a state,
    // and the design knows none.
    design.nets.retain(|n| n.owner != "plant/K12");
    let nodes = design.nodes().unwrap();
    let joined = |a: &str, b: &str| {
        nodes
            .iter()
            .any(|n| n.ports.contains(&a.to_owned()) && n.ports.contains(&b.to_owned()))
    };
    assert!(!joined("plant/K12:11", "plant/K12:12"));
    assert!(!joined("plant/K12:11", "plant/K12:14"));
    check(&design).unwrap();
}

#[test]
fn a_function_frames_its_modules_own_parts_each_in_one_frame() {
    let mut design = Design::new("plant");
    let mut cabinet = Instance::new("plant/CAB", Some("plant"), InstanceKind::Module);
    let frame = |name: &str, parts: &[&str]| json!({"name": name, "parts": parts});
    cabinet.aspects.insert(
        "functions".into(),
        json!([
            frame("Supply", &["plant/CAB/G1", "plant/CAB/F1"]),
            frame("Door", &["plant/CAB/S1"])
        ]),
    );
    design.instances.push(cabinet);
    for part in ["G1", "F1", "S1"] {
        design.instances.push(Instance::new(
            format!("plant/CAB/{part}"),
            Some("plant/CAB"),
            InstanceKind::Component,
        ));
    }
    check(&design).unwrap();
    let pf_aspects::Functions(list) = aspect(design.instance("plant/CAB").unwrap(), "functions")
        .unwrap()
        .unwrap();
    assert_eq!(list[0].parts, ["plant/CAB/G1", "plant/CAB/F1"]);

    // Each error names the one function, so the sheet line it came from.
    for (functions, expected) in [
        (
            json!([frame("Supply", &["plant/CAB/G1"]), frame("Door", &["plant/CAB/G1"])]),
            "plant/CAB: functions#1: plant/CAB/G1 is in function \"Supply\" already",
        ),
        (
            json!([frame("Supply", &["plant/CAB/G1"]), frame("Supply", &["plant/CAB/S1"])]),
            "plant/CAB: functions#1: two functions are called \"Supply\"",
        ),
        (
            json!([frame("Supply", &["plant/CAB"])]),
            "plant/CAB: functions#0: function \"Supply\" frames plant/CAB, which is not one of this module's parts",
        ),
        (json!([{"name": "Supply"}]), "missing field `parts`"),
    ] {
        let mut broken = design.clone();
        let cabinet = broken.instances.iter_mut().find(|one| one.path == "plant/CAB").unwrap();
        cabinet.aspects.insert("functions".into(), functions);
        let error = check(&broken).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }
}
