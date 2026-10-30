//! The checks that need nothing but the design: whether stated subjects are
//! one potential, whether they are kept apart, and whether a stated length is
//! within a limit; and, in [`mating`] and [`contacts`], whether mated housings
//! are a pair as products and whether each contact takes the wire in it.
//!
//! A sheet states a requirement with `require(check, at = [...], ...)` and
//! the kernel stores it unread. This crate is one engine that reads some of
//! them. It is optional: without it every requirement is reported as not
//! verified, and a design builds all the same.

use std::collections::HashMap;

mod mating;
pub use mating::{contacts, mating};

use pf_assemblies::{aspect, AspectError, Finding, Outcome, Requirement, Requirements};
use pf_ir::{Design, Index, Node};
use serde_json::Value;

/// The checks this engine implements. A build passes these to
/// `pf_assemblies::unverified`, so nothing is reported twice.
pub const IMPLEMENTED: [&str; 3] = ["connected", "isolated", "max-length"];

fn millimetres(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    (value.get("unit")?.as_str()? == "mm").then(|| value.get("value")?.as_f64())?
}

fn mm(value: f64) -> String {
    format!("{} mm", (value * 10.0).round() / 10.0)
}

/// Whether the subjects are one node, or all different ones. A subject is a
/// port or a net; an instance has no single potential to ask about.
fn potentials(
    check: &str,
    requirement: &Requirement,
    node_of: &HashMap<&str, &str>,
) -> (Outcome, String) {
    let nodes: Option<Vec<&str>> = (requirement.at.iter())
        .map(|subject| node_of.get(subject.as_str()).copied())
        .collect();
    let Some(nodes) = nodes else {
        return (
            Outcome::Insufficient,
            format!("{check} is about ports or nets, not whole instances"),
        );
    };
    let joined = nodes.iter().all(|node| *node == nodes[0]);
    let apart = (nodes.iter().enumerate()).all(|(i, node)| !nodes[..i].contains(node));
    match (check, joined, apart) {
        ("connected", true, _) => (Outcome::Pass, "all subjects are connected".into()),
        ("connected", false, _) => (Outcome::Fail, "the subjects are not all connected".into()),
        (_, _, true) => (Outcome::Pass, "no two subjects are connected".into()),
        _ => (Outcome::Fail, "at least two subjects are connected".into()),
    }
}

/// Whether every subject's length is within `limit`. The length is the
/// instance's own attribute, whoever supplied it.
fn max_length(index: &Index<'_>, requirement: &Requirement) -> (Outcome, String) {
    let Some(limit) = millimetres(requirement.params.get("limit")) else {
        return (
            Outcome::Insufficient,
            "max-length needs limit = mm(...)".into(),
        );
    };
    let mut over = vec![];
    for path in &requirement.at {
        let length = index
            .instance(path)
            .and_then(|i| millimetres(i.attributes.get("length")));
        match length {
            None => {
                return (
                    Outcome::Insufficient,
                    format!("{path} states no length in mm"),
                )
            }
            Some(length) if length > limit => over.push(format!("{path} is {}", mm(length))),
            Some(_) => {}
        }
    }
    if over.is_empty() {
        (
            Outcome::Pass,
            format!("every subject is at most {}", mm(limit)),
        )
    } else {
        (
            Outcome::Fail,
            format!("over {}: {}", mm(limit), over.join(", ")),
        )
    }
}

/// Verify every stated requirement this engine implements, against the
/// design and the nodes derived from it. One finding per requirement, under
/// the id an unverified one would have had.
pub fn requirements(design: &Design, nodes: &[Node]) -> Result<Vec<Finding>, AspectError> {
    let index = design.index();
    let mut node_of: HashMap<&str, &str> = HashMap::new();
    for node in nodes {
        for id in node.ports.iter().chain(&node.nets) {
            node_of.insert(id, &node.id);
        }
    }
    let mut findings = vec![];
    for instance in &design.instances {
        let stated = aspect::<Requirements>(instance, "requirements")?.unwrap_or_default();
        for (nth, requirement) in stated.0.iter().enumerate() {
            let (outcome, message) = match requirement.check.as_str() {
                check @ ("connected" | "isolated") => potentials(check, requirement, &node_of),
                "max-length" => max_length(&index, requirement),
                _ => continue,
            };
            findings.push(Finding::new(
                &index,
                &requirement.check,
                format_args!("{}#{nth}", instance.path),
                outcome,
                requirement.at.clone(),
                message,
            ));
        }
    }
    Ok(findings)
}
