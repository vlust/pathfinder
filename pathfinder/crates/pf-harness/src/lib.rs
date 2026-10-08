//! Harness-specific route analysis over Pathfinder's graph IR.
//!
//! The graph crate owns the shared records and structural validation. This crate
//! consumes those records without participating in graph construction, so a
//! producer may derive and validate a graph without enabling harness policy.
//!
//! Public analysis and report functions expect a structurally valid `Design`,
//! checked with `Design::validate` or produced by `Design::derive_nodes`.
//! Carriers belong to their nearest assembly, including through ordinary
//! modules; a nested assembly establishes a separate analysis scope.

use std::collections::BTreeMap;

use pf_graph::{AssemblyKind, Design, Finding, Layout, Outcome, Quantity, RouteSection};

const ROUTE_CHECKS: [&str; 3] = ["route-membership", "route-continuity", "route-length"];

fn quantity(value: Option<&serde_json::Value>) -> Option<Quantity> {
    serde_json::from_value(value?.clone()).ok()
}

struct Review<'a> {
    design: &'a Design,
    findings: Vec<Finding>,
}

impl Review<'_> {
    fn report(
        &mut self,
        check: &str,
        id: String,
        outcome: Outcome,
        at: Vec<String>,
        message: impl Into<String>,
    ) {
        let mut finding = self.design.finding(check, id, outcome, at, message);
        // Route references are local to a layout. Record that scope explicitly;
        // the owning assembly is context, not coverage of unrelated siblings.
        if let Some(carrier) = finding.coverage.first().cloned() {
            if let Some(owner) = owning_assembly(self.design, &carrier) {
                if let Some(layout) = self
                    .design
                    .instances
                    .iter()
                    .find(|i| i.path == owner)
                    .and_then(|i| i.layout.as_ref())
                {
                    for section in &layout.sections {
                        if section.carries.contains(&carrier) {
                            finding.subjects.push(pf_graph::FindingSubject {
                                kind: pf_graph::SubjectKind::Sections,
                                id: section.id.clone(),
                                scope: Some(owner.to_owned()),
                            });
                        }
                    }
                }
            }
        }
        self.findings.push(finding);
    }

    fn routes(&mut self, assembly: &pf_graph::Instance) {
        let prefix = format!("{}/", assembly.path);
        let inside = |path: &str| path.starts_with(&prefix);
        let named = |path: &str| path.strip_prefix(&prefix).unwrap_or(path).to_owned();
        let mut carriers: Vec<&str> = self
            .design
            .links
            .iter()
            .filter(|link| {
                link.role.is_routed()
                    && inside(&link.component)
                    && owning_assembly(self.design, &link.component) == Some(assembly.path.as_str())
            })
            .map(|link| link.component.as_str())
            .collect();
        carriers.sort_unstable();
        carriers.dedup();
        for carrier in carriers {
            let Some(layout) = &assembly.layout else {
                self.report(
                    "route-membership",
                    carrier.to_owned(),
                    Outcome::Insufficient,
                    vec![carrier.to_owned()],
                    format!(
                        "{} has no authored layout; routing of {} is not recorded",
                        assembly.path, carrier
                    ),
                );
                continue;
            };
            let sections: Vec<&RouteSection> = layout
                .sections
                .iter()
                .filter(|section| section.carries.iter().any(|id| id == carrier))
                .collect();
            let at = vec![carrier.to_owned()];
            let names = |sections: &[&RouteSection]| {
                sections
                    .iter()
                    .map(|section| section.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            if sections.is_empty() {
                self.report(
                    "route-membership",
                    carrier.to_owned(),
                    Outcome::Insufficient,
                    at.clone(),
                    format!(
                        "no route section of {} carries {}, so where it runs is not recorded",
                        assembly.path,
                        named(carrier)
                    ),
                );
                for check in ["route-continuity", "route-length"] {
                    self.report(
                        check,
                        carrier.to_owned(),
                        Outcome::NotApplicable,
                        at.clone(),
                        format!("{} is not on any route section", named(carrier)),
                    );
                }
                continue;
            }
            self.report(
                "route-membership",
                carrier.to_owned(),
                Outcome::Pass,
                at.clone(),
                format!(
                    "{} runs through {} of {}",
                    named(carrier),
                    names(&sections),
                    assembly.path
                ),
            );
            let (outcome, message) = self.continuity(layout, carrier, &prefix, &sections);
            self.report(
                "route-continuity",
                carrier.to_owned(),
                outcome,
                at.clone(),
                message,
            );
            let (outcome, message) = self.length(carrier, &prefix, &sections);
            self.report("route-length", carrier.to_owned(), outcome, at, message);
        }
    }

    fn continuity(
        &self,
        layout: &Layout,
        carrier: &str,
        prefix: &str,
        sections: &[&RouteSection],
    ) -> (Outcome, String) {
        let named = |path: &str| path.strip_prefix(prefix).unwrap_or(path).to_owned();
        let name = named(carrier);
        let mut degree: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for section in sections {
            degree
                .entry(section.a.as_str())
                .or_default()
                .push(section.id.as_str());
            degree
                .entry(section.b.as_str())
                .or_default()
                .push(section.id.as_str());
        }
        for (point, through) in &degree {
            if through.len() > 2 {
                return (
                    Outcome::Fail,
                    format!(
                        "{name} is carried into {} sections ({}) at {}; a breakout divides a bundle, not a conductor, so a conductor that divides needs a splice with ports of its own",
                        through.len(),
                        through.join(", "),
                        named(point)
                    ),
                );
            }
        }
        let mut reached: Vec<&str> = vec![sections[0].a.as_str()];
        let mut visited: Vec<&str> = vec![];
        while let Some(point) = reached.pop() {
            if visited.contains(&point) {
                continue;
            }
            visited.push(point);
            for section in sections {
                for (own, other) in [
                    (section.a.as_str(), section.b.as_str()),
                    (section.b.as_str(), section.a.as_str()),
                ] {
                    if own == point {
                        reached.push(other);
                    }
                }
            }
        }
        let stranded: Vec<&str> = sections
            .iter()
            .filter(|section| !visited.contains(&section.a.as_str()))
            .map(|section| section.id.as_str())
            .collect();
        if !stranded.is_empty() {
            return (
                Outcome::Fail,
                format!(
                    "{name} is carried by sections that do not meet: {} is separate from the run through {}",
                    stranded.join(", "),
                    sections[0].id
                ),
            );
        }
        let placed = |path: &str| {
            layout
                .placements
                .iter()
                .map(|placement| placement.instance.as_str())
                .filter(|instance| path == *instance || path.starts_with(&format!("{instance}/")))
                .max_by_key(|instance| instance.len())
        };
        let routed_ends: Vec<&str> = self
            .design
            .links
            .iter()
            .filter(|link| link.component == carrier && link.role.is_routed())
            .flat_map(|link| [link.a.as_str(), link.b.as_str()])
            .collect();
        let nets: Vec<&str> = self
            .design
            .ports
            .iter()
            .filter(|port| routed_ends.contains(&port.id.as_str()))
            .map(|port| port.net.as_str())
            .collect();
        let mut ends: Vec<&str> = self
            .design
            .ports
            .iter()
            .filter(|port| port.instance != carrier && nets.contains(&port.net.as_str()))
            .map(|port| port.instance.as_str())
            .collect();
        ends.sort_unstable();
        ends.dedup();
        let mut unplaced: Vec<&str> = vec![];
        let mut unreached: Vec<String> = vec![];
        for end in &ends {
            match placed(end) {
                None => unplaced.push(end),
                Some(placement) if !visited.contains(&placement) => {
                    unreached.push(if placement == *end {
                        named(placement)
                    } else {
                        format!("{} in {}", named(end), named(placement))
                    });
                }
                Some(_) => {}
            }
        }
        if !unreached.is_empty() {
            return (
                Outcome::Fail,
                format!(
                    "{name} is terminated at {}, which no section carrying it reaches",
                    unreached.join(", ")
                ),
            );
        }
        if !unplaced.is_empty() {
            return (
                Outcome::Insufficient,
                format!(
                    "{name} is terminated at {}, which this layout does not place, so whether its route reaches them is unknown",
                    unplaced
                        .iter()
                        .map(|end| named(end))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            );
        }
        (
            Outcome::Pass,
            format!(
                "{name} runs as one length of harness reaching {}",
                if ends.is_empty() {
                    "no terminated end".to_owned()
                } else {
                    ends.iter()
                        .map(|end| named(end))
                        .collect::<Vec<_>>()
                        .join(" and ")
                }
            ),
        )
    }

    fn length(&self, carrier: &str, prefix: &str, sections: &[&RouteSection]) -> (Outcome, String) {
        let name = carrier.strip_prefix(prefix).unwrap_or(carrier);
        let unmeasured: Vec<&str> = sections
            .iter()
            .filter(|section| section.length.is_none())
            .map(|section| section.id.as_str())
            .collect();
        if !unmeasured.is_empty() {
            return (
                Outcome::Insufficient,
                format!(
                    "{name} runs through {}, which state no route dimension",
                    unmeasured.join(", ")
                ),
            );
        }
        let unit = sections[0]
            .length
            .as_ref()
            .expect("measured section")
            .unit
            .clone();
        let routed: f64 = sections
            .iter()
            .map(|section| section.length.as_ref().expect("measured section").value)
            .sum();
        let cut = self
            .design
            .instances
            .iter()
            .find(|instance| instance.path == carrier)
            .and_then(authored_length);
        let Some(cut) = cut else {
            return (
                Outcome::Insufficient,
                format!("{name} is routed {routed} {unit}, but no cut length is authored for it"),
            );
        };
        if cut.unit != unit {
            return (
                Outcome::Insufficient,
                format!(
                    "{name} is routed {routed} {unit} and cut to {} {}; the two are not stated in one unit",
                    cut.value, cut.unit
                ),
            );
        }
        if routed > cut.value {
            return (
                Outcome::Fail,
                format!(
                    "{name} is cut to {} {unit} and has to run {routed} {unit} through {}",
                    cut.value,
                    sections
                        .iter()
                        .map(|section| section.id.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            );
        }
        (
            Outcome::Pass,
            format!(
                "the {} {unit} cut covers the {routed} {unit} route; the remaining {} {unit} is spare material, not an authored termination or service allowance",
                cut.value,
                cut.value - routed
            ),
        )
    }
}

fn authored_length(instance: &pf_graph::Instance) -> Option<Quantity> {
    quantity(
        instance
            .properties
            .get("attributes")
            .and_then(|attributes| attributes.get("length"))
            .or_else(|| instance.properties.get("length")),
    )
}

/// Evaluate route checks for harness assemblies without changing the graph.
pub fn analyze(design: &Design) -> Vec<Finding> {
    let mut findings: Vec<_> = design
        .instances
        .iter()
        .filter(|instance| is_harness_assembly(instance))
        .flat_map(|instance| analyze_assembly(design, &instance.path))
        .collect();
    findings.sort_by(|a, b| a.id.cmp(&b.id));
    findings
}

/// Evaluate one explicitly selected harness assembly. Missing paths and other
/// assembly kinds are outside this engine's scope and produce no findings.
pub fn analyze_assembly(design: &Design, assembly_path: &str) -> Vec<Finding> {
    let Some(assembly) = design
        .instances
        .iter()
        .find(|instance| instance.path == assembly_path && is_harness_assembly(instance))
    else {
        return vec![];
    };
    let mut review = Review {
        design,
        findings: vec![],
    };
    review.routes(assembly);
    review.findings.sort_by(|a, b| a.id.cmp(&b.id));
    review.findings
}

fn is_harness_assembly(instance: &pf_graph::Instance) -> bool {
    instance
        .assembly
        .as_ref()
        .is_some_and(|record| record.kind == AssemblyKind::Harness)
}

fn owning_assembly<'a>(design: &'a Design, instance_path: &str) -> Option<&'a str> {
    let instances: BTreeMap<_, _> = design
        .instances
        .iter()
        .map(|instance| (instance.path.as_str(), instance))
        .collect();
    let mut current = instances.get(instance_path).copied()?;
    loop {
        if current.assembly.is_some() {
            return Some(&current.path);
        }
        current = instances.get(current.parent.as_deref()?).copied()?;
    }
}

/// Rebuild harness findings while preserving findings owned by other engines.
/// This is idempotent, making it suitable for both fresh evaluator output and
/// saved `design.json` input.
pub fn review(design: &mut Design) {
    let route_findings = analyze(design);
    design
        .findings
        .retain(|finding| !ROUTE_CHECKS.contains(&finding.check.as_str()));
    design.findings.extend(route_findings);
    design.findings.sort_by(|a, b| a.id.cmp(&b.id));
}

/// Summarize an instance's authored route inside its owning harness assembly.
/// This is the harness-specific enrichment used by generic material reports.
pub fn route_summary(design: &Design, path: &str) -> Option<serde_json::Value> {
    let owner = owning_assembly(design, path)?;
    let assembly = design
        .instances
        .iter()
        .find(|instance| instance.path == owner && is_harness_assembly(instance))?;
    let layout = assembly.layout.as_ref()?;
    let sections: Vec<&RouteSection> = layout
        .sections
        .iter()
        .filter(|section| section.carries.iter().any(|id| id == path))
        .collect();
    if sections.is_empty() {
        return None;
    }
    let ids: Vec<&str> = sections.iter().map(|section| section.id.as_str()).collect();
    let measured: Option<f64> = sections
        .iter()
        .map(|section| section.length.as_ref().map(|length| length.value))
        .sum();
    Some(serde_json::json!({
        "assembly": assembly.path,
        "sections": ids,
        "length": measured.map(|value| serde_json::json!({"value": value, "unit": layout.units})),
    }))
}
