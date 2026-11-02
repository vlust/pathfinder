use pf_assemblies::{
    aspect, check, conductors, groups, landings, mates, potentials, unverified, Assembly,
    AssemblyKind, Domain, Draw, Gender, Mating, Outcome, Part, Presentation, Requirements,
};
use pf_ir::{Design, Instance, InstanceKind, Net, Port};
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
        when: None,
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
    assert_eq!(
        serde_json::to_value(AssemblyKind::Skid).unwrap(),
        json!("skid")
    );
    assert_eq!(Domain::Electrical.to_string(), "electrical");
    let error = AssemblyKind::try_from("Cabinet").unwrap_err().to_string();
    assert!(
        error.contains("expected board, cabinet, harness, skid"),
        "{error}"
    );
    assert!(Domain::try_from("software").is_err());
    assert_eq!(Domain::ALL.len(), 2);
}

#[test]
fn aspects_parse_as_their_owners_types_and_fail_loudly() {
    let mut design = Design::new("plant");
    let aspects = &mut design.instances[0].aspects;
    aspects.insert(
        "assembly".into(),
        json!({"kind": "skid", "name": "STAND-1", "mass": 12.5}),
    );
    aspects.insert("part".into(), json!({"kind": "stand-frame", "mpn": "F-1"}));
    aspects.insert(
        "presentation".into(),
        json!({"kind": "terminal strip", "lens": "electrical", "draw": "box",
            "symbol": {"default": {"name": "pf.terminal", "anchors": {"a": "1"}}}}),
    );
    let root = &design.instances[0];
    let assembly: Assembly = aspect(root, "assembly").unwrap().unwrap();
    assert_eq!(assembly.kind, AssemblyKind::Skid);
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
            json!({"kind": "rack"}),
            "unknown variant `rack`",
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
    // Design 06: a pair that fits, and a pair in different keys. Both are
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
        (json!({"face": []}), "at least one pin"),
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
            json!({"face": ["face.1"], "cavities": ["1"], "contacts": {}}),
            "unknown field `contacts`",
        ),
        (
            json!({"face": ["face.1", "face.2"], "cavities": ["1"]}),
            "one cavity per pin",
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

    let findings = unverified(&design, &["max-length"]).unwrap();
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
    assert_eq!(unverified(&design, &[]).unwrap().len(), 2);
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

fn says(design: &mut Design, path: &str, aspect: &str, value: Value) {
    let instance = design.instances.iter_mut().find(|i| i.path == path);
    instance.unwrap().aspects.insert(aspect.into(), value);
}

fn instance<'a>(design: &'a mut Design, path: &str) -> &'a mut Instance {
    design
        .instances
        .iter_mut()
        .find(|i| i.path == path)
        .unwrap()
}

fn ends() -> Value {
    json!({"a": "a", "b": "b"})
}

/// Two terminals and a wire between them. The terminal is two pins and a net
/// of its own as well: only the wire says it is a conductor.
fn wired() -> Design {
    let mut design = Design::new("plant");
    let n1 = net(&mut design, "plant", "n1", &[]);
    let n2 = net(&mut design, "plant", "n2", &[]);
    let far = net(&mut design, "plant", "far", &[]);
    part(&mut design, "plant/X1", &[("1", &far), ("2", &n1)]);
    net(&mut design, "plant/X1", "1", &["1", "2"]);
    part(&mut design, "plant/X2", &[("1", &n2)]);
    part(&mut design, "plant/W1", &[("a", &n1), ("b", &n2)]);
    net(&mut design, "plant/W1", "a", &["a", "b"]);
    says(&mut design, "plant/W1", "conductor", ends());
    design
}

#[test]
fn a_conductor_is_what_says_so_and_each_end_names_what_it_lands_on() {
    let mut design = wired();
    design.instances[3]
        .attributes
        .insert("colour".into(), json!("RD"));
    design.validate().unwrap();
    let found = conductors(&design).unwrap();
    assert_eq!(found.len(), 1, "a two-pin terminal is not a conductor");
    let wire = &found[0];
    assert_eq!(wire.instance, "plant/W1");
    assert_eq!(
        (wire.a.name.as_str(), wire.a.net.as_str(), &wire.a.lands),
        ("a", "plant/net:n1", &vec!["plant/X1:2".to_owned()])
    );
    assert_eq!(wire.b.lands, ["plant/X2:1"]);
    assert_eq!(wire.attributes["colour"], "RD");
    assert_eq!(
        serde_json::to_value(wire).unwrap(),
        json!({"instance": "plant/W1",
            "a": {"name": "a", "net": "plant/net:n1", "lands": ["plant/X1:2"]},
            "b": {"name": "b", "net": "plant/net:n2", "lands": ["plant/X2:1"]},
            "attributes": {"colour": "RD"}})
    );

    // An end nobody landed is an open end, and an end on a shared net lists
    // everything there: neither is the conductor's to refuse.
    design.ports.retain(|port| port.instance != "plant/X2");
    part(&mut design, "plant/X3", &[("1", "plant/net:n1")]);
    let wire = &conductors(&design).unwrap()[0];
    assert_eq!(wire.a.lands, ["plant/X1:2", "plant/X3:1"]);
    assert!(wire.b.lands.is_empty());
}

#[test]
fn a_component_that_does_not_conduct_between_two_ends_is_not_a_conductor() {
    let refused = |edit: &dyn Fn(&mut Design)| {
        let mut design = wired();
        edit(&mut design);
        let error = check(&design).unwrap_err();
        assert!(error.at.starts_with("plant/W1: conductor"), "{error}");
        error.message
    };
    assert!(
        refused(&|d| says(d, "plant/W1", "conductor", json!({"a": "a"})))
            .contains("missing field `b`")
    );
    assert!(refused(&|d| says(
        d,
        "plant/W1",
        "conductor",
        json!({"a": "a", "b": "b", "c": "c"})
    ))
    .contains("unknown field"));
    assert!(
        refused(&|d| says(d, "plant/W1", "conductor", json!({"a": "a", "b": "a"})))
            .contains("both ends are pin \"a\"")
    );
    assert!(
        refused(&|d| says(d, "plant/W1", "conductor", json!({"a": "a", "b": "z"})))
            .contains("end b names pin \"z\", which the component does not have")
    );
    // Three ends is a splice or a tee, however its pins are joined.
    assert!(refused(&|d| {
        let n3 = net(d, "plant", "n3", &[]);
        d.ports.push(Port {
            id: "plant/W1:c".into(),
            instance: "plant/W1".into(),
            name: "c".into(),
            domain: "electrical".into(),
            net: n3,
        });
    })
    .contains("this component has 3 pins"));
    // Two pins and nothing between them conducts nothing.
    assert!(refused(&|d| d.nets.retain(|net| net.owner != "plant/W1"))
        .contains("no net of its own joins a to b"));
}

/// A wire with a ferrule crimped on each end, as one module with io A and B.
fn ferruled() -> Design {
    let mut design = Design::new("plant");
    let n1 = net(&mut design, "plant", "n1", &[]);
    let n2 = net(&mut design, "plant", "n2", &[]);
    part(&mut design, "plant/X1", &[("1", &n1)]);
    part(&mut design, "plant/X2", &[("1", &n2)]);
    let mut module = Instance::new("plant/W1", Some("plant"), InstanceKind::Module);
    module.io = [("A".to_owned(), n1.clone()), ("B".to_owned(), n2.clone())].into();
    module.attributes.insert("tag".into(), json!("-W1"));
    module.attributes.insert("length".into(), json!(300));
    design.instances.push(module);
    says(
        &mut design,
        "plant/W1",
        "conductor",
        json!({"a": n1, "b": n2}),
    );
    let crimp_a = net(&mut design, "plant/W1", "crimp_a", &[]);
    let crimp_b = net(&mut design, "plant/W1", "crimp_b", &[]);
    for (name, tip, crimp) in [("FA", &n1, &crimp_a), ("FB", &n2, &crimp_b)] {
        let path = format!("plant/W1/{name}");
        part(&mut design, &path, &[("tip", tip), ("crimp", crimp)]);
        net(&mut design, &path, "sleeve", &["tip", "crimp"]);
    }
    part(
        &mut design,
        "plant/W1/W",
        &[("a", &crimp_a), ("b", &crimp_b)],
    );
    net(&mut design, "plant/W1/W", "a", &["a", "b"]);
    says(&mut design, "plant/W1/W", "conductor", ends());
    let wire = design.instances.last_mut().unwrap();
    wire.attributes.insert("colour".into(), json!("BU"));
    wire.attributes.insert("length".into(), json!(280));
    design
}

#[test]
fn a_module_is_never_a_conductor() {
    // A wire with a ferrule crimped on each end, claiming to be one conductor
    // as a module. How a wire's ends are finished is a termination, so the
    // claim is refused.
    let error = check(&ferruled()).unwrap_err();
    assert!(error.at.starts_with("plant/W1: conductor"), "{error}");
    assert!(error
        .message
        .contains("a conductor is a component with two pins; a module is not one"));
    // Without it, the wire inside is the conductor, landing on the ferrules.
    let mut design = ferruled();
    instance(&mut design, "plant/W1")
        .aspects
        .remove("conductor");
    let found = conductors(&design).unwrap();
    let paths: Vec<_> = found.iter().map(|c| c.instance.as_str()).collect();
    assert_eq!(paths, ["plant/W1/W"]);
    assert_eq!(found[0].a.lands, ["plant/W1/FA:crimp"]);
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
    design.types.insert(
        "fuse".into(),
        json!({"pins": {"1": {}, "2": {}}, "separates": true}),
    );
    design
        .types
        .insert("block".into(), json!({"pins": {"1": {}, "2": {}}}));
    design.types.insert(
        "bus".into(),
        json!({"pins": {"in": {}, "+24 V": {}}, "construction": ["+24 V"]}),
    );
    design.validate().unwrap();
    design
}

#[test]
fn a_fuse_splits_a_node_into_two_potentials_and_a_class_belongs_to_one() {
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
    let (found, findings) = potentials(&design, &nodes).unwrap();
    let of = |port: &str| {
        found
            .iter()
            .find(|p| p.ports.contains(&port.to_owned()))
            .unwrap()
    };
    // The fuse conducts, so one node runs through it; its two sides are two
    // potentials of that node.
    assert_eq!(of("plant/F1:1").node, of("plant/X1:2").node);
    assert_ne!(of("plant/F1:1").id, of("plant/F1:2").id);
    assert_eq!(of("plant/F1:2").id, of("plant/X1:2").id);
    assert!(
        !found
            .iter()
            .any(|p| p.nets.contains(&"plant/F1/net:own".to_owned())),
        "the fuse's own net belongs to neither side"
    );
    assert_eq!(of("plant/F1:1").class.as_deref(), Some("dc24v"));
    assert_eq!(of("plant/X1:1").class.as_deref(), Some("dc24v"));
    assert!(findings.is_empty());
    // Two classes on one potential is a finding, and the potential has none.
    class(&mut design, "fused", "dc0v");
    let (found, findings) = potentials(&design, &nodes).unwrap();
    let [finding] = &findings[..] else {
        panic!("{findings:?}")
    };
    assert_eq!(finding.check, "net-class");
    assert_eq!(finding.outcome, Outcome::Fail);
    assert_eq!(
        finding.message,
        "one potential carries dc0v (plant/net:fused) and dc24v (plant/net:out)"
    );
    assert!(found
        .iter()
        .find(|p| p.ports.contains(&"plant/X1:2".to_owned()))
        .unwrap()
        .class
        .is_none());
}

#[test]
fn a_group_is_ports_joined_without_a_wire() {
    let mut design = fused();
    // A wire from the strip to K1: its own net joins its ends, but a wire is
    // the thing that joins groups, never a group itself.
    let mut wire = Instance::new("plant/W1", Some("plant"), InstanceKind::Component);
    wire.aspects
        .insert("conductor".into(), json!({"a": "a", "b": "b"}));
    design.instances.push(wire);
    for (pin, on) in [("a", "plant/net:out"), ("b", "plant/net:field")] {
        design.ports.push(Port {
            id: format!("plant/W1:{pin}"),
            instance: "plant/W1".into(),
            name: pin.into(),
            domain: "electrical".into(),
            net: on.into(),
        });
    }
    net(&mut design, "plant/W1", "a", &["a", "b"]);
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
    // through them; the wire joins nothing.
    assert_eq!(group("plant/K1:in").id, group("plant/K2:in").id);
    assert_eq!(group("plant/W1:a").ports, ["plant/W1:a"]);
    // A construction pin a type does not have is refused by name.
    design.types.insert(
        "bus".into(),
        json!({"pins": {"in": {}}, "construction": ["+24 V"]}),
    );
    let error = check(&design).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("pin +24 V is not a pin of the type"),
        "{error}"
    );
}

#[test]
fn a_landing_table_says_what_each_pin_takes_and_names_a_pin_it_lacks() {
    let mut design = fused();
    let mm2 = |value: f64| json!({"value": value, "unit": "mm2"});
    design.types.insert(
        "block".into(),
        json!({"pins": {"1": {}, "2": {}}, "landing": {"1": {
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
    assert_eq!(point.gauge[0].to_string(), "0.25–4 mm2");
    design.types.insert(
        "block".into(),
        json!({"pins": {"1": {}}, "landing": {"9": {}}}),
    );
    let error = check(&design).unwrap_err().to_string();
    assert!(
        error.contains("type block: landing") && error.contains("pin 9 is not a pin of the type"),
        "{error}"
    );
}

/// A relay: coil A1-A2, common 11 on `common`, NC 12 on `nc`, NO 14 on `no`.
fn relay() -> Design {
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
    // `typed` gives the part one net of all its pins; a relay has none of
    // those, only its two contacts, each with a condition.
    design.nets.retain(|n| n.owner != "plant/K12");
    let mut contact = |name: &str, pins: &[&str], when: Value| {
        net(&mut design, "plant/K12", name, pins);
        design.nets.last_mut().unwrap().when = Some(when);
    };
    contact(
        "nc",
        &["11", "12"],
        json!({"not": {"energised": ["A1", "A2"]}}),
    );
    contact("no", &["11", "14"], json!({"energised": ["A1", "A2"]}));
    design.types.insert(
        "relay".into(),
        json!({"pins": {"A1": {}, "A2": {}, "11": {}, "12": {}, "14": {}}}),
    );
    design.validate().unwrap();
    design
}

#[test]
fn a_contact_is_joined_in_a_state_and_never_in_a_node() {
    use pf_assemblies::{actuations, nodes_under, Assumptions};
    let design = relay();
    let joined = |nodes: &[pf_ir::Node], a: &str, b: &str| {
        nodes
            .iter()
            .any(|n| n.ports.contains(&a.to_owned()) && n.ports.contains(&b.to_owned()))
    };
    // A node is what is always joined: neither contact.
    let always = design.nodes().unwrap();
    assert!(!joined(&always, "plant/K12:11", "plant/K12:12"));
    assert!(!joined(&always, "plant/K12:11", "plant/K12:14"));
    // As shipped the coil is off, so the closed contact joins.
    let shipped = nodes_under(&design, &Assumptions::new()).unwrap();
    assert!(joined(&shipped, "plant/K12:11", "plant/K12:12"));
    assert!(!joined(&shipped, "plant/K12:11", "plant/K12:14"));
    let on = Assumptions::from([(
        "plant/K12".to_owned(),
        [("energised".to_owned(), true)].into(),
    )]);
    let energised = nodes_under(&design, &on).unwrap();
    assert!(joined(&energised, "plant/K12:11", "plant/K12:14"));
    assert!(!joined(&energised, "plant/K12:11", "plant/K12:12"));
    // What the coil does, derived from the conditions.
    let [actuation] = &actuations(&design).unwrap()[..] else {
        panic!()
    };
    assert_eq!(actuation.coil, ["plant/K12:A1", "plant/K12:A2"]);
    assert_eq!(actuation.closes, ["plant/K12/net:no"]);
    assert_eq!(actuation.opens, ["plant/K12/net:nc"]);
}

#[test]
fn a_condition_names_what_its_part_has() {
    let refused = |when: Value, states: Value| {
        let mut design = relay();
        design
            .nets
            .iter_mut()
            .find(|n| n.id == "plant/K12/net:no")
            .unwrap()
            .when = Some(when);
        design.types.get_mut("relay").unwrap()["states"] = states;
        check(&design).unwrap_err().to_string()
    };
    assert!(
        refused(json!({"energised": ["A1", "A9"]}), json!([])).contains("energised names pin A9")
    );
    assert!(refused(json!({"state": "open"}), json!([]))
        .contains("state open is not one of the type's states"));
    assert!(refused(json!({"open": true}), json!([])).contains("unknown variant"));
    // A declared state is the instance's attribute, as shipped.
    let mut design = relay();
    design
        .nets
        .iter_mut()
        .find(|n| n.id == "plant/K12/net:no")
        .unwrap()
        .when = Some(json!({"state": "manual"}));
    design.types.get_mut("relay").unwrap()["states"] = json!(["manual"]);
    assert!(check(&design).is_ok());
    // A module's net is a connection someone made: it has no condition.
    let mut design = relay();
    design
        .nets
        .iter_mut()
        .find(|n| n.id == "plant/net:common")
        .unwrap()
        .when = Some(json!({"state": "x"}));
    assert!(design
        .validate()
        .unwrap_err()
        .to_string()
        .contains("only a component's own net may carry `when`"));
}
