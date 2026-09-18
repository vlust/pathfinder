use pf_graph::{Builder, Domain, Finding, InstanceKind, Outcome, SubjectKind};

#[test]
fn indexed_subjects_resolve_cross_boundary_coverage_without_guessing_domains() {
    let mut builder = Builder::new("plant", "plant.star").unwrap();
    let net = builder.net(Domain::Electrical, Some("a.b")).unwrap();
    let fluid = builder.net(Domain::Fluidic, Some("fluid")).unwrap();
    for name in ["A", "B"] {
        builder
            .begin_instance(name, "housing.star", InstanceKind::Component)
            .unwrap();
        builder.port("a.b", &net).unwrap();
        builder.end_instance().unwrap();
    }
    builder
        .begin_instance("unrelated", "fluid.star", InstanceKind::Component)
        .unwrap();
    builder.port("p", &fluid).unwrap();
    builder.end_instance().unwrap();
    let design = builder.finish().unwrap();
    let finding = design.finding(
        "rule",
        "stable-id".into(),
        Outcome::Fail,
        vec![net.clone()],
        "bad connection",
    );
    assert_eq!(finding.subjects[0].kind, SubjectKind::Nets);
    assert_eq!(finding.subjects[0].id, net);
    assert_eq!(finding.coverage, ["plant", "plant/A", "plant/B"]);
    // The net's owner contains a fluidic sibling, but the check is electrical.
    assert_eq!(finding.domains, [Domain::Electrical]);
    let unknown = design.finding(
        "rule",
        "unknown".into(),
        Outcome::Insufficient,
        vec!["plant/A:fake".into()],
        "missing record",
    );
    assert!(unknown.coverage.is_empty());
    assert!(unknown.subjects.is_empty());
    let legacy: Finding = serde_json::from_value(serde_json::json!({
        "id":"old", "check":"rule", "outcome":"not-applicable", "at":[], "message":"legacy"
    }))
    .unwrap();
    assert!(legacy.subjects.is_empty());
    assert!(legacy.coverage.is_empty());
}
