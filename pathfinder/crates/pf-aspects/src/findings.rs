//! The shape every check engine answers in, and the `requirements` aspect a
//! sheet states its constraints with. No engine lives here: checks are a
//! separate, optional layer, and Pathfinder works with none of them
//! present.
use std::collections::BTreeSet;

use pf_ir::{within, Attributes, Design, Index, Instance};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{aspect, AspectError};

/// What a check concluded. "Insufficient" is a first-class answer: a rule that
/// could not be applied has not been passed, and must never be counted as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Pass,
    Fail,
    /// A planning concern, without evidence of a hard violation.
    Advisory,
    Insufficient,
    NotApplicable,
}

/// One check's result: which check, about what, with what outcome, and what
/// it used to conclude it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Finding {
    pub id: String,
    pub check: String,
    pub outcome: Outcome,
    /// Instance paths, port ids and net ids a reader can select.
    pub subjects: Vec<String>,
    pub message: String,
    /// Stable common cause for checks resolved by the same change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cause: Option<String>,
    /// The instances and connections the finding is about, resolved from
    /// its subjects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub coverage: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub domains: Vec<String>,
    /// The source of the quantity the check compared against, when it had
    /// a choice: a signal class, a stated requirement, a simulation result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub used: Option<String>,
}

impl Finding {
    /// Build a finding and resolve its subjects against the design, so a
    /// consumer never has to parse an id to know what it selects.
    pub fn new(
        index: &Index<'_>,
        check: &str,
        id: impl std::fmt::Display,
        outcome: Outcome,
        subjects: Vec<String>,
        message: impl Into<String>,
    ) -> Self {
        let design = index.design();
        let mut coverage = BTreeSet::new();
        let mut domains = BTreeSet::new();
        for subject in &subjects {
            if index.instance(subject).is_some() {
                coverage.insert(subject.clone());
                for port in design.ports.iter().filter(|p| within(&p.instance, subject)) {
                    domains.insert(port.domain.clone());
                }
            } else if let Some(port) = design.ports.iter().find(|p| p.id == *subject) {
                coverage.insert(port.instance.clone());
                domains.insert(port.domain.clone());
            } else if let Some(connection) = design.connections.iter().find(|c| c.id == *subject) {
                coverage.insert(connection.id.clone());
                if let Some(net) = design.nets.iter().find(|n| n.id == connection.net) {
                    domains.insert(net.domain.clone());
                }
            } else if let Some(net) = design.nets.iter().find(|n| n.id == *subject) {
                coverage.insert(net.owner.clone());
                domains.insert(net.domain.clone());
                for port in design.ports.iter().filter(|p| p.net == net.id) {
                    coverage.insert(port.instance.clone());
                }
            }
        }
        Self {
            id: format!("{check}:{id}"),
            check: check.into(),
            outcome,
            subjects,
            message: message.into(),
            cause: None,
            coverage: coverage.into_iter().collect(),
            domains: domains.into_iter().collect(),
            used: None,
        }
    }
}

/// A stated constraint: which check, on which subjects (instance paths, port
/// ids or net ids), with what parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub check: String,
    pub at: Vec<String>,
    #[serde(default, skip_serializing_if = "Attributes::is_empty")]
    pub params: Attributes,
}

/// The `requirements` aspect: the constraints a module states with
/// `require()`, in the order it stated them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(transparent)]
pub struct Requirements(pub Vec<Requirement>);

impl TryFrom<&Value> for Requirements {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        let stated =
            Self::deserialize(value).map_err(|error| AspectError::new("requirements", error))?;
        match stated
            .0
            .iter()
            .find(|r| r.check.trim().is_empty() || r.at.is_empty())
        {
            Some(_) => Err(AspectError::new(
                "requirements",
                "a requirement names a check and at least one subject",
            )),
            None => Ok(stated),
        }
    }
}

/// Every stated requirement nothing verifies, reported as insufficient.
/// `verified` says, for the module that states it and its check, whether a
/// crate present verifies it. A `require()` nobody checks has not been
/// passed, and with no check crate present that is all of them.
pub fn unverified(
    design: &Design,
    verified: impl Fn(&Instance, &str) -> bool,
) -> Result<Vec<Finding>, AspectError> {
    let index = design.index();
    let mut findings = vec![];
    for instance in &design.instances {
        let stated = aspect::<Requirements>(instance, "requirements")?.unwrap_or_default();
        for (nth, requirement) in stated.0.iter().enumerate() {
            if verified(instance, &requirement.check) {
                continue;
            }
            findings.push(Finding::new(
                &index,
                &requirement.check,
                format_args!("{}#{nth}", instance.path),
                Outcome::Insufficient,
                requirement.at.clone(),
                format!(
                    "{} states {:?}, and no check engine present implements it",
                    instance.path, requirement.check
                ),
            ));
        }
    }
    Ok(findings)
}
