//! Requirements are checks, and overlays are values from outside the source.
use pf_eval::evaluate_source;
use pf_graph::{Design, Origin, Outcome, Overlay};
use serde_json::json;

const WIRED: &str = r#"
a = Net("a")
b = Net("b")
c = Net("c")
X = Component("X", pins = {"1": a, "2": c})
Y = Component("Y", pins = {"1": b})
W = Component("W", pins = {"A": a, "B": b}, links = [link("A", "B")],
    attributes = {"length": mm(1200)})
"#;

fn build(extra: &str) -> Design {
    evaluate_source("plant.star", &format!("{WIRED}\n{extra}")).unwrap()
}

fn outcome(design: &Design, id: &str) -> (Outcome, String) {
    let finding = design
        .findings
        .iter()
        .find(|f| f.id == id)
        .unwrap_or_else(|| panic!("no finding {id} in {:?}", design.findings));
    (finding.outcome, finding.message.clone())
}

#[test]
fn stated_requirements_are_checked_and_unknown_ones_stay_unverified() {
    let design = build(
        r#"
require("connected", at = [X["1"], Y["1"]])
require("isolated", at = [X["2"], Y["1"]])
require("isolated", at = [X, Y])
require("max-length", at = W, limit = mm(1000))
require("max-length", at = [W], limit = mm(1500))
require("ampacity", at = W, current = 2)
"#,
    );
    assert_eq!(design.instances[0].requirements.len(), 6);
    assert_eq!(
        design.instances[0].requirements[5].params["current"],
        json!(2)
    );
    // The wire's link joins X:1 to Y:1, and nothing joins X:2 to Y.
    assert_eq!(outcome(&design, "connected:plant#0").0, Outcome::Pass);
    assert_eq!(outcome(&design, "isolated:plant#1").0, Outcome::Pass);
    // A whole instance has many ports: whether it is isolated is not one answer.
    assert_eq!(
        outcome(&design, "isolated:plant#2").0,
        Outcome::Insufficient
    );
    let (over, message) = outcome(&design, "max-length:plant#3");
    assert_eq!(over, Outcome::Fail);
    assert!(message.contains("plant/W is 1200 mm"), "{message}");
    assert_eq!(outcome(&design, "max-length:plant#4").0, Outcome::Pass);
    // Nobody implements this check: unverified, never passed.
    let (unknown, message) = outcome(&design, "ampacity:plant#5");
    assert_eq!(unknown, Outcome::Insufficient);
    assert!(message.contains("no check engine implements"), "{message}");

    let failing = build(r#"require("connected", at = [X["2"], Y["1"]])"#);
    assert_eq!(outcome(&failing, "connected:plant#0").0, Outcome::Fail);
    let unmeasured = build(r#"require("max-length", at = X, limit = mm(10))"#);
    assert_eq!(
        outcome(&unmeasured, "max-length:plant#0").0,
        Outcome::Insufficient
    );
}

#[test]
fn requirements_name_real_subjects_inside_their_module() {
    for (source, message) in [
        ("require(\"connected\", at = [])", "at least one subject"),
        ("require(\" \", at = X)", "check name"),
        ("require(\"connected\", at = \"X\")", "require at= takes"),
    ] {
        let error = evaluate_source("plant.star", &format!("{WIRED}\n{source}"))
            .unwrap_err()
            .to_string();
        assert!(error.contains(message), "{source}: {error}");
    }
    let mut design = build("require(\"connected\", at = X)");
    design.instances[0].requirements[0].at = vec!["elsewhere/Q".into()];
    assert!(design
        .validate()
        .unwrap_err()
        .to_string()
        .contains("requirement subject"));
}

#[test]
fn an_overlay_supplies_values_and_says_where_they_came_from() {
    let mut design = build("");
    let overlay: Overlay = serde_json::from_value(json!({
        "source": "bench measurement 2026-10-01",
        "instances": {
            "W": {"attributes": {"length": {"value": 1180, "unit": "mm"}}},
            "": {"extensions": {"acme.cooling": {"airflow": 3}}}
        }
    }))
    .unwrap();
    design.apply_overlay(&overlay, "bench.json").unwrap();
    design.derive_nodes().unwrap();
    let wire = design
        .instances
        .iter()
        .find(|i| i.path == "plant/W")
        .unwrap();
    assert_eq!(
        wire.attributes["length"],
        json!({"value": 1180, "unit": "mm"})
    );
    let from = &wire.provenance["attributes.length"];
    assert_eq!(from.origin, Origin::Overlay);
    assert_eq!(from.by, "bench measurement 2026-10-01");
    assert_eq!(
        design.instances[0].provenance["extensions.acme.cooling"].origin,
        Origin::Overlay
    );
    // A saved design round-trips its provenance.
    let saved: Design = serde_json::from_str(&serde_json::to_string(&design).unwrap()).unwrap();
    assert_eq!(saved, design);

    // An overlay names instances that exist, and provenance names values
    // that exist.
    let missing: Overlay =
        serde_json::from_value(json!({"instances": {"nowhere": {"attributes": {"x": 1}}}}))
            .unwrap();
    assert!(build("")
        .apply_overlay(&missing, "bad.json")
        .unwrap_err()
        .to_string()
        .contains("overlay instance"));
    let mut tampered = design.clone();
    tampered
        .instances
        .iter_mut()
        .find(|i| i.path == "plant/W")
        .unwrap()
        .attributes
        .remove("length");
    assert!(tampered
        .validate()
        .unwrap_err()
        .to_string()
        .contains("provenance names attributes.length"));
    let mut namespaced = build("");
    namespaced.instances[0]
        .extensions
        .insert("cooling".into(), json!(1));
    assert!(namespaced
        .validate()
        .unwrap_err()
        .to_string()
        .contains("namespaced"));
}
