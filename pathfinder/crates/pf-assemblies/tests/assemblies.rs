use pf_assemblies::{
    aspect, check, mates, unverified, Assembly, AssemblyKind, Domain, Draw, Gender, Mating,
    Outcome, Part, Presentation, Requirements,
};
use pf_ir::{Design, Instance, InstanceKind, Net, Port};
use serde_json::{json, Value};

fn net(design: &mut Design, owner: &str, name: &str, ports: &[&str]) -> String {
    let id = format!("{owner}/net:{name}");
    design.nets.push(Net {
        id: id.clone(),
        owner: owner.into(),
        domain: "electrical".into(),
        name: name.into(),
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
            "cavities": ["1", "2", "3", "4"], "correspondence": {"1": "1"},
            "contacts": {"1": {"role": "pin", "accepts": [{"value": 0.5, "unit": "mm2"}],
                "insulation": [{"value": 1.3, "unit": "mm"}, {"value": 2.1, "unit": "mm"}]}}})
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
    assert_eq!(mating.faces[0].contacts["1"].accepts[0].value, 0.5);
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
        // How a wire is terminated is the part's datasheet's business and no
        // check's input, so a contact does not carry it.
        (
            json!({"face": ["face.1"], "cavities": ["1"],
                "contacts": {"1": {"role": "pin", "termination": "crimp"}}}),
            "unknown field `termination`",
        ),
        (
            json!({"face": ["face.1", "face.2"], "cavities": ["1"]}),
            "one cavity per pin",
        ),
        (
            json!({"face": ["face.1"], "cavities": ["1"], "contacts": {"7": {"role": "pin"}}}),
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
