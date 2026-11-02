use pf_assemblies::Outcome;
use pf_eval::evaluate_source;
use pf_ir::{Design, Provenance};
use pf_wiring::{realize, restore, TOOL};

/// A library of three parts: a two-point terminal block, a card with two
/// points, and a wire; and a cabinet that wires by `strategy`.
const PARTS: &str = r#"
load("@pf/components.star", "Attribute", "ComponentType", "ConductorType", "Pin")
load("@pf/specs.star", "Landing", "UNLIMITED")
load("@pf/wiring.star", "Chain", "Star", "WiringPolicy")

point = Landing(gauge = [(mm2(0.25), mm2(4))], insulation = UNLIMITED)
Block = ComponentType("t.Block", pins = {"p1": Pin("1", Net), "p2": Pin("2", Net)},
    nets = [["1", "2"]], part = Part(kind = "through-terminal-block"),
    landing = {"p1": point, "p2": point})
Card = ComponentType("t.Card", pins = {"a": Pin("a", Net), "b": Pin("b", Net)},
    landing = {"a": point, "b": point})
Wire = ConductorType("t.Wire", part = {"kind": "wire"},
    attributes = {"colour": Attribute(str, required = True), "gauge": Attribute(mm2, required = True)})
Dc24 = net("electrical", netclass = "dc24v")
"#;

fn sheet(body: &str, strategy: &str) -> Design {
    let source = format!(
        "{PARTS}\nPolicy = WiringPolicy(wire = Wire, gauge = mm2(0.75), colour = {{\"dc24v\": \"RD\"}}, \
         default_colour = \"WH\", strategy = {strategy})\n{body}"
    );
    evaluate_source("plant.star", &source)
        .unwrap_or_else(|e| panic!("{e}"))
        .design
}

fn wires(design: &Design) -> Vec<(String, String, String)> {
    let derived = Some(Provenance::Derived { tool: TOOL.into() });
    let mut out: Vec<_> = (design.instances.iter())
        .filter(|i| i.origin == derived)
        .map(|i| {
            let end = |pin: &str| {
                let net = &design
                    .ports
                    .iter()
                    .find(|p| p.id == format!("{}:{pin}", i.path))
                    .unwrap()
                    .net;
                let mut on: Vec<&str> = (design.ports.iter())
                    .filter(|p| p.net == *net && p.instance != i.path)
                    .map(|p| p.id.as_str())
                    .collect();
                on.sort();
                on.join(",")
            };
            (
                end("a"),
                end("b"),
                i.attributes["colour"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    out.sort();
    out
}

#[test]
fn a_potential_across_three_groups_is_a_star_from_the_block_coloured_by_its_class() {
    let mut design = sheet(
        r#"
rail = Dc24("rail")
Block("X1", p1 = rail)
Card("K1", a = rail)
Card("K2", a = rail)
Cabinet(name = "CAB", wiring = Policy)
"#,
        "Star()",
    );
    let before = design.nodes().unwrap().len();
    let findings = realize(&mut design).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
    // The block is the hub: the point the sheet named first, then its next.
    assert_eq!(
        wires(&design),
        [
            ("plant/X1:1".into(), "plant/K1:a".into(), "RD".into()),
            ("plant/X1:2".into(), "plant/K2:a".into(), "RD".into()),
        ]
    );
    assert_eq!(design.nodes().unwrap().len(), before);
    let wire = design.instance("plant/W1").unwrap();
    assert_eq!(
        wire.provenance["gauge"],
        Provenance::Derived { tool: TOOL.into() }
    );
    assert_eq!(
        wire.aspects["conductor"],
        serde_json::json!({"a": "a", "b": "b"})
    );
    assert!(design.types.contains_key("t.Wire"));
    // The logical net is gone, and the module says what it became.
    assert!(!design.nets.iter().any(|n| n.id == "plant/net:rail"));
    let realized = &design.instance("plant").unwrap().aspects["realized"]["plant/net:rail"];
    assert_eq!(realized["rule"], "star");
    assert_eq!(
        realized["conductors"],
        serde_json::json!(["plant/W1", "plant/W2"])
    );
    // Restored, the sheet is the sheet again.
    restore(&mut design);
    assert!(design.nets.iter().any(|n| n.id == "plant/net:rail"));
    assert!(!design.instances.iter().any(|i| i.origin.is_some()));
    assert!(design.validate().is_ok());
}

#[test]
fn without_a_hub_the_groups_are_chained_and_a_full_group_is_a_finding() {
    let mut design = sheet(
        r#"
s = Net("s")
Card("K1", a = s)
Card("K2", a = s)
Card("K3", a = s)
Cabinet(name = "CAB", wiring = Policy)
"#,
        "Chain()",
    );
    let findings = realize(&mut design).unwrap();
    // K2 is in the middle of the chain and needs two ends, on a card with
    // one free point on this net: nothing is wired, and the finding says so.
    let [finding] = &findings[..] else {
        panic!("{findings:?}")
    };
    assert_eq!(finding.check, "wiring");
    assert_eq!(finding.outcome, Outcome::Fail);
    assert_eq!(
        finding.message,
        "s needs 2 wires at the group of plant/K2:a, which has 1 free points"
    );
    assert!(wires(&design).is_empty());

    let mut design = sheet(
        r#"
s = Net("s")
Card("K1", a = s)
Card("K2", a = s)
Cabinet(name = "CAB", wiring = Policy)
"#,
        "Chain()",
    );
    assert!(realize(&mut design).unwrap().is_empty());
    assert_eq!(
        wires(&design),
        [("plant/K1:a".into(), "plant/K2:a".into(), "WH".into())]
    );
}

#[test]
fn a_net_already_wired_or_outside_a_policy_is_left_alone() {
    let body = r#"
s = Net("s")
t = Net("t")
u = Net("u")
Card("K1", a = s, b = t)
Card("K2", a = s)
Wire("W-1", a = t, b = u, colour = "BK", gauge = mm2(1))
Card("K3", a = u)
"#;
    // No policy: nothing changes at all.
    let mut design = sheet(body, "Star()");
    let unchanged = design.clone();
    assert!(realize(&mut design).unwrap().is_empty());
    assert_eq!(design, unchanged);
    // A policy: s gets a wire; t already has one landing on it, and keeps
    // only that.
    let mut design = sheet(
        &format!("{body}\nCabinet(name = \"CAB\", wiring = Policy)"),
        "Star()",
    );
    realize(&mut design).unwrap();
    assert_eq!(
        wires(&design),
        [("plant/K1:a".into(), "plant/K2:a".into(), "WH".into())]
    );
}

#[test]
fn a_lock_keeps_built_wires_and_reports_every_difference_the_rule_makes() {
    use pf_wiring::{lock_of, realize_locked, Lock};
    use std::collections::BTreeMap;
    let body = |third: &str| {
        format!(
            r#"
rail = Dc24("rail")
Block("X1", p1 = rail)
Card("K1", a = rail)
{third}
Cabinet(name = "CAB", wiring = Policy)
"#
        )
    };
    let mut design = sheet(&body("Card(\"K2\", a = rail)"), "Star()");
    realize(&mut design).unwrap();
    let lock: Lock = lock_of(&design, "plant");
    assert_eq!(lock.wires.len(), 2);
    assert_eq!(
        (lock.wires[0].a.as_str(), lock.wires[0].b.as_str()),
        ("K1:a", "X1:1")
    );
    let locks = BTreeMap::from([(
        "plant".to_owned(),
        ("plant.wiring.lock.json".to_owned(), lock.clone()),
    )]);
    // Built again unchanged: the same wires, under their locked names, with
    // their values as inputs, and nothing to report.
    let mut again = sheet(&body("Card(\"K2\", a = rail)"), "Star()");
    assert!(realize_locked(&mut again, &BTreeMap::new(), &locks)
        .unwrap()
        .is_empty());
    assert_eq!(lock_of(&again, "plant"), lock);
    assert_eq!(
        again.instance("plant/W1").unwrap().provenance["colour"],
        Provenance::Input {
            source: "plant.wiring.lock.json".into()
        }
    );
    // K2 moves to its other point: the wire to K1 keeps X1 point 1, and the
    // change is two findings, one gone and one new.
    let mut moved = sheet(&body("Card(\"K2\", b = rail)"), "Star()");
    let findings = realize_locked(&mut moved, &BTreeMap::new(), &locks).unwrap();
    let messages: Vec<&str> = findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "the rule derives a wire from K2:b to X1:2 that plant.wiring.lock.json does not have; run pf lock to keep it",
            "plant.wiring.lock.json has W2 from K2:a to X1:2, and the rule no longer derives it",
        ]
    );
    assert!(findings
        .iter()
        .all(|f| f.check == "wiring-lock" && f.outcome == Outcome::Fail));
    assert_eq!(
        moved.instance("plant/W1").unwrap().attributes["colour"],
        "RD"
    );
}
