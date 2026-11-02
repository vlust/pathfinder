use pf_assemblies::Outcome;
use pf_checks::{requirements, IMPLEMENTED};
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

fn part(design: &mut Design, path: &str, pins: &[(&str, &str)]) {
    design
        .instances
        .push(Instance::new(path, Some("plant"), InstanceKind::Component));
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

/// A terminal joining n1 to n2, a wire of 300 mm from n2 to n3, and n4 on
/// its own.
fn design(stated: Value) -> Design {
    let mut design = Design::new("plant");
    let nets: Vec<String> = ["n1", "n2", "n3", "n4"]
        .iter()
        .map(|n| net(&mut design, "plant", n, &[]))
        .collect();
    part(&mut design, "plant/X1", &[("1", &nets[0]), ("2", &nets[1])]);
    net(&mut design, "plant/X1", "1", &["1", "2"]);
    part(&mut design, "plant/W1", &[("a", &nets[1]), ("b", &nets[2])]);
    net(&mut design, "plant/W1", "a", &["a", "b"]);
    design
        .instances
        .last_mut()
        .unwrap()
        .attributes
        .insert("length".into(), json!({"value": 300, "unit": "mm"}));
    part(&mut design, "plant/W2", &[("a", &nets[3])]);
    design.instances[0]
        .aspects
        .insert("requirements".into(), stated);
    design.validate().unwrap();
    design
}

fn verdicts(stated: Value) -> Vec<(String, Outcome, String)> {
    let design = design(stated);
    let found = requirements(&design, &design.nodes().unwrap()).unwrap();
    found
        .into_iter()
        .map(|f| (f.id, f.outcome, f.message))
        .collect()
}

#[test]
fn connected_and_isolated_are_read_off_the_nodes() {
    let found = verdicts(json!([
        {"check": "connected", "at": ["plant/net:n1", "plant/W1:b"]},
        {"check": "connected", "at": ["plant/net:n1", "plant/net:n4"]},
        {"check": "isolated", "at": ["plant/net:n1", "plant/net:n4"]},
        {"check": "isolated", "at": ["plant/net:n4", "plant/X1:1", "plant/net:n3"]},
        {"check": "connected", "at": ["plant/W1", "plant/net:n1"]},
        {"check": "voltage-drop", "at": ["plant/W1"]},
    ]));
    // A terminal and a wire carry one potential from n1 to n3, and a net or
    // a port names it equally.
    assert_eq!(
        found[0],
        (
            "connected:plant#0".into(),
            Outcome::Pass,
            "all subjects are connected".into()
        )
    );
    assert_eq!(found[1].1, Outcome::Fail);
    assert_eq!(
        found[2],
        (
            "isolated:plant#2".into(),
            Outcome::Pass,
            "no two subjects are connected".into()
        )
    );
    assert_eq!(
        found[3],
        (
            "isolated:plant#3".into(),
            Outcome::Fail,
            "at least two subjects are connected".into()
        )
    );
    // An instance is not a potential, and a check nobody here implements
    // is left to be reported as not verified.
    assert_eq!(found[4].1, Outcome::Insufficient);
    assert_eq!(found.len(), 5);
    assert!(!IMPLEMENTED.contains(&"voltage-drop"));
}

#[test]
fn a_length_is_held_to_its_limit_whoever_supplied_it() {
    let limit = |mm: u32, at: Value| json!([{"check": "max-length", "at": at, "params": {"limit": {"value": mm, "unit": "mm"}}}]);
    assert_eq!(
        verdicts(limit(500, json!(["plant/W1"])))[0],
        (
            "max-length:plant#0".into(),
            Outcome::Pass,
            "every subject is at most 500 mm".into()
        )
    );
    assert_eq!(
        verdicts(limit(250, json!(["plant/W1"])))[0].2,
        "over 250 mm: plant/W1 is 300 mm"
    );
    // A subject with no length cannot be held to one, and a limit that is
    // not a length is not a limit.
    assert_eq!(
        verdicts(limit(500, json!(["plant/W1", "plant/W2"])))[0],
        (
            "max-length:plant#0".into(),
            Outcome::Insufficient,
            "plant/W2 states no length in mm".into()
        )
    );
    let unitless = json!([{"check": "max-length", "at": ["plant/W1"], "params": {"limit": 5}}]);
    assert_eq!(verdicts(unitless)[0].2, "max-length needs limit = mm(...)");
}
