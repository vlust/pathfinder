use std::collections::BTreeMap;

use pf_graph::{
    Assembly, AssemblyKind, Attributes, Branch, Builder, Design, Domain, Finding, InstanceKind,
    Layout, LinkRole, Outcome, Placement, Quantity, RouteSection,
};
use serde_json::json;

const HARNESS: &str = "plant/H";
const WIRE: &str = "plant/H/W1";
const X1: &str = "plant/H/X1";
const X2: &str = "plant/H/X2";

fn section(id: &str, a: &str, b: &str, length: Option<f64>) -> RouteSection {
    RouteSection {
        id: id.into(),
        a: a.into(),
        b: b.into(),
        length: length.map(|value| Quantity {
            value,
            unit: "mm".into(),
        }),
        carries: vec![WIRE.into()],
        label: None,
    }
}

fn design(sections: Vec<RouteSection>, cut: Option<f64>) -> Design {
    let mut builder = Builder::new("plant", "plant.star").unwrap();
    builder
        .begin_instance("H", "harness.star", InstanceKind::Module)
        .unwrap();
    builder.current_instance_mut().assembly = Some(Assembly {
        kind: AssemblyKind::Harness,
        attrs: Attributes::new(),
    });
    let a = builder.net(Domain::Electrical, Some("a")).unwrap();
    let b = builder.net(Domain::Electrical, Some("b")).unwrap();
    for (name, net) in [("X1", &a), ("X2", &b)] {
        builder
            .begin_instance(name, "connector.star", InstanceKind::Component)
            .unwrap();
        builder.port("1", net).unwrap();
        builder.end_instance().unwrap();
    }
    builder
        .begin_instance("W1", "wire.star", InstanceKind::Component)
        .unwrap();
    builder.port("a", &a).unwrap();
    builder.port("b", &b).unwrap();
    builder
        .link("a", "b", LinkRole::Conductor, Some("wire"), BTreeMap::new())
        .unwrap();
    if let Some(cut) = cut {
        builder
            .current_instance_mut()
            .attributes
            .insert("length".into(), json!({"value": cut, "unit": "mm"}));
    }
    builder.end_instance().unwrap();
    builder.end_instance().unwrap();
    let mut design = builder.finish().unwrap();
    design
        .instances
        .iter_mut()
        .find(|instance| instance.path == HARNESS)
        .unwrap()
        .layout = Some(Layout {
        units: "mm".into(),
        placements: [X1, X2]
            .into_iter()
            .enumerate()
            .map(|(index, instance)| Placement {
                instance: instance.into(),
                at: [index as f64 * 100.0, 0.0],
                rotation: 0.0,
                label: None,
            })
            .collect(),
        branches: ["B1", "B2"]
            .into_iter()
            .enumerate()
            .map(|(index, id)| Branch {
                id: id.into(),
                at: [40.0 + index as f64 * 20.0, 0.0],
                label: None,
            })
            .collect(),
        sections,
        source: None,
        doc: None,
    });
    design.derive_nodes().unwrap();
    design
}

fn finding<'a>(findings: &'a [Finding], check: &str) -> &'a Finding {
    findings
        .iter()
        .find(|finding| finding.check == check)
        .unwrap_or_else(|| panic!("no {check} finding in {findings:?}"))
}

#[test]
fn graph_derivation_is_independent_and_harness_review_is_idempotent() {
    let mut design = design(
        vec![
            section("S1", X1, "B1", Some(250.0)),
            section("S2", "B1", X2, Some(250.0)),
        ],
        Some(600.0),
    );
    assert!(
        design
            .findings
            .iter()
            .all(|finding| !finding.check.starts_with("route-")),
        "pf-graph does not implicitly run harness policy"
    );

    pf_harness::review(&mut design);
    assert_eq!(
        finding(&design.findings, "route-membership").outcome,
        Outcome::Pass
    );
    assert_eq!(
        finding(&design.findings, "route-continuity").outcome,
        Outcome::Pass
    );
    let length = finding(&design.findings, "route-length");
    assert_eq!(length.outcome, Outcome::Pass);
    assert!(length.message.contains("not an authored"));

    let once = design.findings.clone();
    pf_harness::review(&mut design);
    assert_eq!(design.findings, once);
}

#[test]
fn route_policy_reports_discontinuity_branching_and_missing_dimensions() {
    let disconnected = design(
        vec![
            section("S1", X1, "B1", Some(200.0)),
            section("S2", "B2", X2, Some(200.0)),
        ],
        Some(500.0),
    );
    // Use analysis directly here: callers that already own finding storage do
    // not have to mutate the graph.
    let findings = pf_harness::analyze(&disconnected);
    assert_eq!(
        finding(&findings, "route-continuity").outcome,
        Outcome::Fail
    );
    assert!(finding(&findings, "route-continuity")
        .message
        .contains("do not meet"));

    let split = design(
        vec![
            section("S1", X1, "B1", Some(100.0)),
            section("S2", "B1", X2, Some(100.0)),
            section("S3", "B1", X1, Some(100.0)),
        ],
        Some(500.0),
    );
    let findings = pf_harness::analyze(&split);
    assert!(finding(&findings, "route-continuity")
        .message
        .contains("a breakout divides a bundle, not a conductor"));

    let unmeasured = design(
        vec![
            section("S1", X1, "B1", Some(100.0)),
            section("S2", "B1", X2, None),
        ],
        Some(500.0),
    );
    assert_eq!(
        finding(&pf_harness::analyze(&unmeasured), "route-length").outcome,
        Outcome::Insufficient
    );
}

#[test]
fn only_explicit_harness_assemblies_are_analyzed() {
    let mut cabinet = design(vec![], None);
    cabinet
        .instances
        .iter_mut()
        .find(|instance| instance.path == HARNESS)
        .unwrap()
        .assembly
        .as_mut()
        .unwrap()
        .kind = AssemblyKind::Cabinet;
    assert!(pf_harness::analyze(&cabinet).is_empty());
    assert!(pf_harness::analyze_assembly(&cabinet, HARNESS).is_empty());

    let harness = design(vec![], None);
    assert_eq!(pf_harness::analyze_assembly(&harness, HARNESS).len(), 3);
    assert!(pf_harness::analyze_assembly(&harness, "plant/missing").is_empty());

    // A root harness may contain another harness. Its prefix includes the
    // nested conductors, but the nearest assembly owns them and is the only
    // scope that may report them.
    let mut nested = design(
        vec![
            section("S1", X1, "B1", Some(250.0)),
            section("S2", "B1", X2, Some(250.0)),
        ],
        Some(600.0),
    );
    let root = nested
        .instances
        .iter_mut()
        .find(|instance| instance.path == "plant")
        .unwrap();
    root.assembly = Some(Assembly {
        kind: AssemblyKind::Harness,
        attrs: Attributes::new(),
    });
    root.layout = Some(Layout {
        units: "mm".into(),
        placements: vec![],
        branches: vec![],
        sections: vec![],
        source: None,
        doc: None,
    });
    nested.validate().unwrap();
    assert!(pf_harness::analyze_assembly(&nested, "plant").is_empty());
    assert_eq!(pf_harness::analyze(&nested).len(), 3);
}

#[test]
fn route_summary_is_scoped_to_the_owning_harness() {
    let design = design(
        vec![
            section("S1", X1, "B1", Some(250.0)),
            section("S2", "B1", X2, Some(250.0)),
        ],
        Some(600.0),
    );
    assert_eq!(
        pf_harness::route_summary(&design, WIRE),
        Some(json!({
            "assembly": HARNESS,
            "sections": ["S1", "S2"],
            "length": {"value": 500.0, "unit": "mm"}
        }))
    );
    assert_eq!(pf_harness::route_summary(&design, X1), None);
}

#[test]
fn route_must_reach_its_terminations_and_distinguish_missing_placement() {
    let mut graph = design(vec![section("S1", X1, "B1", Some(200.0))], None);
    let findings = pf_harness::analyze(&graph);
    let continuity = finding(&findings, "route-continuity");
    assert_eq!(continuity.outcome, Outcome::Fail);
    assert!(continuity.message.contains("X2"));

    graph
        .instances
        .iter_mut()
        .find(|i| i.path == HARNESS)
        .unwrap()
        .layout
        .as_mut()
        .unwrap()
        .placements
        .retain(|p| p.instance != X2);
    graph.validate().unwrap();
    let findings = pf_harness::analyze(&graph);
    let continuity = finding(&findings, "route-continuity");
    assert_eq!(continuity.outcome, Outcome::Insufficient);
    assert!(continuity.message.contains("does not place"));

    let findings = pf_harness::analyze(&design(vec![], None));
    assert_eq!(
        finding(&findings, "route-membership").outcome,
        Outcome::Insufficient
    );
    assert_eq!(
        finding(&findings, "route-continuity").outcome,
        Outcome::NotApplicable
    );
    assert_eq!(
        finding(&findings, "route-length").outcome,
        Outcome::NotApplicable
    );
}

#[test]
fn route_lengths_do_not_infer_cuts_or_complete_missing_measurements() {
    for (cut, measured, outcome) in [
        (Some(600.0), Some(250.0), Outcome::Pass),
        (Some(400.0), Some(250.0), Outcome::Fail),
        (None, Some(250.0), Outcome::Insufficient),
        (Some(600.0), None, Outcome::Insufficient),
    ] {
        let graph = design(
            vec![
                section("S1", X1, "B1", Some(250.0)),
                section("S2", "B1", X2, measured),
            ],
            cut,
        );
        let findings = pf_harness::analyze(&graph);
        let length = finding(&findings, "route-length");
        assert_eq!(length.outcome, outcome);
        if outcome == Outcome::Fail {
            assert!(length.message.contains("has to run 500 mm"));
        }
        let summary = pf_harness::route_summary(&graph, WIRE).unwrap();
        assert_eq!(
            summary["length"],
            if measured.is_some() {
                json!({"value": 500.0, "unit": "mm"})
            } else {
                json!(null)
            }
        );
    }
}

#[test]
fn reviewing_removed_layout_clears_only_harness_findings() {
    let mut graph = design(vec![], None);
    let external = Finding {
        id: "other-engine:check".into(),
        check: "other-engine".into(),
        outcome: Outcome::Insufficient,
        at: vec![HARNESS.into()],
        message: "A finding from another analysis engine".into(),
        subjects: vec![],
        coverage: vec![],
        domains: vec![],
    };
    graph.findings.push(external.clone());
    pf_harness::review(&mut graph);
    assert_eq!(graph.findings.len(), 4);
    graph
        .instances
        .iter_mut()
        .find(|i| i.path == HARNESS)
        .unwrap()
        .layout = None;
    pf_harness::review(&mut graph);
    assert!(graph.findings.contains(&external));
    let missing = finding(&graph.findings, "route-membership");
    assert_eq!(missing.outcome, Outcome::Insufficient);
    assert_eq!(missing.coverage, vec![WIRE.to_owned()]);
    assert!(!graph.findings.iter().any(|f| f.check == "route-length"));
}

#[test]
fn route_findings_record_exact_carrier_coverage_and_scoped_sections() {
    let graph = design(vec![section("run", X1, X2, Some(100.0))], Some(200.0));
    let results = pf_harness::analyze(&graph);
    for result in results {
        assert_eq!(result.coverage, vec![WIRE.to_owned()]);
        assert_eq!(result.domains, vec![Domain::Electrical]);
        assert!(result
            .subjects
            .iter()
            .any(|subject| subject.kind == pf_graph::SubjectKind::Sections
                && subject.id == "run"
                && subject.scope.as_deref() == Some(HARNESS)));
    }
}
