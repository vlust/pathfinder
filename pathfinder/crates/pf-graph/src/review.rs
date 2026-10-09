//! Engineering checks over the authored records.
//!
//! These are separate from `validate`, which asks whether the graph is a
//! well-formed document. These ask whether the hardware it describes could be
//! built, and they answer in four ways rather than two: a rule that could not
//! be applied has not been passed. A design with unstated specifications stays
//! explorable — nothing here fails a build — but it can never report itself
//! validated, because the checks say plainly what they could not check.

use std::collections::BTreeMap;

use crate::{
    ContactSpec, Design, Finding, Instance, Link, MatingInterface, Outcome, Quantity, Requirement,
};

fn quantity(value: Option<&serde_json::Value>) -> Option<Quantity> {
    serde_json::from_value(value?.clone()).ok()
}

struct Review<'a> {
    design: &'a Design,
    findings: Vec<Finding>,
}

impl<'a> Review<'a> {
    fn report(
        &mut self,
        check: &str,
        id: String,
        outcome: Outcome,
        at: Vec<String>,
        message: impl Into<String>,
    ) {
        self.findings
            .push(self.design.finding(check, id, outcome, at, message));
    }

    /// Two mated housings have to be stated compatible, and have to agree
    /// about which cavity meets which. Equal contact counts prove nothing.
    fn mating(&mut self) {
        let instances: BTreeMap<&str, &Instance> = self
            .design
            .instances
            .iter()
            .map(|i| (i.path.as_str(), i))
            .collect();
        for mate in self.design.mates() {
            let sides: Vec<(&str, Option<&MatingInterface>)> = mate
                .connectors
                .iter()
                .map(|path| {
                    (
                        path.as_str(),
                        instances
                            .get(path.as_str())
                            .and_then(|i| i.mating.as_ref()?.interface.as_ref()),
                    )
                })
                .collect();
            let at: Vec<String> = sides.iter().map(|(path, _)| (*path).to_owned()).collect();
            let unstated: Vec<&str> = sides
                .iter()
                .filter(|(_, mating)| mating.is_none())
                .map(|(path, _)| *path)
                .collect();
            if !unstated.is_empty() {
                self.report(
                    "mating-interface",
                    mate.id.clone(),
                    Outcome::Insufficient,
                    at,
                    format!(
                        "no mating interface is stated for {}, so whether these housings mate is unknown",
                        unstated.join(" and ")
                    ),
                );
                continue;
            }
            let [(a_path, Some(a)), (b_path, Some(b))] = sides[..] else {
                continue;
            };
            let (a_id, b_id) = (a.id(), b.id());
            let mut problems = vec![];
            for (from, from_id, to_id) in [(a, &a_id, &b_id), (b, &b_id, &a_id)] {
                if !from.mates_with.contains(to_id) {
                    problems.push(format!(
                        "{from_id} does not state that it mates with {to_id}"
                    ));
                }
            }
            // Correspondence is the whole point of the record: without it, two
            // compatible housings still say nothing about which pin meets which.
            for (own, own_face, other, other_face) in
                [(a, a_path, b, b_path), (b, b_path, a, a_path)]
            {
                let missing: Vec<&str> = own
                    .cavities
                    .iter()
                    .filter(|cavity| !own.correspondence.contains_key(*cavity))
                    .map(String::as_str)
                    .collect();
                if !missing.is_empty() {
                    problems.push(format!(
                        "{own_face} states no opposite cavity for {}",
                        missing.join(", ")
                    ));
                }
                for (cavity, opposite) in &own.correspondence {
                    if !own.cavities.contains(cavity) {
                        problems.push(format!("{own_face} has no cavity {cavity}"));
                    } else if !other.cavities.contains(opposite) {
                        problems.push(format!(
                            "{own_face} cavity {cavity} names cavity {opposite}, which {other_face} does not have"
                        ));
                    } else if other.correspondence.get(opposite) != Some(cavity) {
                        problems.push(format!(
                            "{own_face} pairs {cavity} with {opposite}, but {other_face} does not pair {opposite} back"
                        ));
                    }
                }
            }
            let outcome = if problems.is_empty() {
                Outcome::Pass
            } else {
                Outcome::Fail
            };
            let message = if problems.is_empty() {
                format!(
                    "{a_id} and {b_id} are stated to mate, with all {} cavities paired both ways",
                    a.cavities.len()
                )
            } else {
                problems.join("; ")
            };
            self.report("mating-interface", mate.id.clone(), outcome, at, message);
        }
    }

    /// The wire crimped into a contact has to be a wire that contact accepts.
    /// Gauge alone does not settle it: a contact states a conductor size range
    /// and an insulation diameter range, and a wire can satisfy one and not
    /// the other.
    fn contacts(&mut self) {
        let ports: BTreeMap<&str, &str> = self
            .design
            .ports
            .iter()
            .map(|p| (p.id.as_str(), p.net.as_str()))
            .collect();
        // A length of wire someone crimps into a contact is a conductor link;
        // a screen is terminated some other way and a contact is not a wire.
        let mut on_net: BTreeMap<&str, Vec<&Link>> = BTreeMap::new();
        for link in self.design.links.iter().filter(|l| l.role.is_conductor()) {
            for end in [&link.a, &link.b] {
                if let Some(net) = ports.get(end.as_str()) {
                    on_net.entry(net).or_default().push(link);
                }
            }
        }
        for instance in &self.design.instances {
            let Some(mating) = instance.mating.as_ref().and_then(|m| m.interface.as_ref()) else {
                continue;
            };
            for cavity in &mating.cavities {
                let id = format!("{}:{cavity}", instance.path);
                let mut at = vec![instance.path.clone()];
                let Some(contact) = mating.contacts.get(cavity) else {
                    self.report(
                        "contact-wire",
                        id,
                        Outcome::Insufficient,
                        at,
                        format!("no contact is stated for cavity {cavity}"),
                    );
                    continue;
                };
                let Some(port) = mating.terminations.get(cavity) else {
                    self.report(
                        "contact-wire",
                        id,
                        Outcome::Insufficient,
                        at,
                        format!(
                            "a {} contact is stated for cavity {cavity}, but not which wire end is terminated in it",
                            contact.termination
                        ),
                    );
                    continue;
                };
                let port = format!("{}:{port}", instance.path);
                at.push(port.clone());
                let conductors = ports
                    .get(port.as_str())
                    .and_then(|net| on_net.get(net))
                    .cloned()
                    .unwrap_or_default();
                let (outcome, message) = match conductors.as_slice() {
                    [] => (
                        Outcome::NotApplicable,
                        format!("no conductor reaches cavity {cavity}"),
                    ),
                    [one] => {
                        at.push(one.id.clone());
                        self.judge(cavity, contact, one)
                    }
                    several => (
                        Outcome::Insufficient,
                        format!(
                            "{} conductors share the potential at cavity {cavity}; which one is crimped into it is not recorded",
                            several.len()
                        ),
                    ),
                };
                self.report("contact-wire", id, outcome, at, message);
            }
        }
    }

    fn judge(&self, cavity: &str, contact: &ContactSpec, wire: &Link) -> (Outcome, String) {
        let gauge = quantity(wire.attrs.get("gauge"));
        let insulation = quantity(wire.attrs.get("insulation"));
        let mut unknown = vec![];
        let mut refused = vec![];
        match (&gauge, contact.accepts.as_slice()) {
            (_, []) => unknown.push("the contact states no accepted conductor sizes".to_owned()),
            (None, _) => unknown.push("the conductor states no size".to_owned()),
            (Some(size), accepted) => {
                if accepted.iter().any(|a| a.same_size(size)) {
                    // Accepted verbatim, in the unit the manufacturer used.
                } else if accepted.iter().all(|a| a.unit != size.unit) {
                    // Equal areas in two unit systems are not evidence that a
                    // commercial size is approved; say so rather than convert.
                    unknown.push(format!(
                        "the conductor is {} {} and the contact is specified in {}",
                        size.value, size.unit, accepted[0].unit
                    ));
                } else {
                    refused.push(format!(
                        "{} {} is not among the accepted sizes ({})",
                        size.value,
                        size.unit,
                        accepted
                            .iter()
                            .map(|a| format!("{} {}", a.value, a.unit))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
            }
        }
        match (&insulation, &contact.insulation) {
            (_, None) => unknown.push("the contact states no insulation diameter range".to_owned()),
            (None, Some(_)) => {
                unknown.push("the conductor states no insulation diameter".to_owned())
            }
            (Some(actual), Some([low, high])) => {
                if actual.unit != low.unit || actual.unit != high.unit {
                    unknown.push(format!(
                        "insulation is given in {} and the contact's range in {}",
                        actual.unit, low.unit
                    ));
                } else if actual.value < low.value || actual.value > high.value {
                    refused.push(format!(
                        "{} {} insulation is outside the accepted {}–{} {}",
                        actual.value, actual.unit, low.value, high.value, low.unit
                    ));
                }
            }
        }
        if !refused.is_empty() {
            return (
                Outcome::Fail,
                format!("cavity {cavity}: {}", refused.join("; ")),
            );
        }
        if !unknown.is_empty() {
            return (
                Outcome::Insufficient,
                format!("cavity {cavity}: {}", unknown.join("; ")),
            );
        }
        (
            Outcome::Pass,
            format!(
                "cavity {cavity}: the terminated conductor is within the contact's accepted size and insulation diameter"
            ),
        )
    }
}

impl Review<'_> {
    /// Every stated requirement gets a finding. Checks this engine knows are
    /// evaluated; any other is reported insufficient, so a requirement nobody
    /// implements can never read as met.
    fn requirements(&mut self) {
        let design = self.design;
        // Nets joined by any link: what a requirement about connection asks.
        let net_of: BTreeMap<&str, &str> = design
            .ports
            .iter()
            .map(|p| (p.id.as_str(), p.net.as_str()))
            .collect();
        let mut parent: BTreeMap<&str, &str> = BTreeMap::new();
        for link in &design.links {
            if let (Some(&a), Some(&b)) = (net_of.get(link.a.as_str()), net_of.get(link.b.as_str()))
            {
                let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                if ra != rb {
                    parent.insert(ra, rb);
                }
            }
        }
        for module in design
            .instances
            .iter()
            .filter(|i| !i.requirements.is_empty())
        {
            for (n, requirement) in module.requirements.iter().enumerate() {
                let id = format!("{}#{n}", module.path);
                let (outcome, message) = match requirement.check.as_str() {
                    "connected" | "isolated"
                        if !requirement.at.iter().all(|s| {
                            net_of.contains_key(s.as_str()) || design.nets.iter().any(|n| &n.id == s)
                        }) =>
                    {
                        (
                            Outcome::Insufficient,
                            format!("{} is about ports or nets, not whole instances", requirement.check),
                        )
                    }
                    check @ ("connected" | "isolated") => {
                        let nodes: Vec<&str> = requirement
                            .at
                            .iter()
                            .map(|s| root(&mut parent, net_of.get(s.as_str()).copied().unwrap_or(s)))
                            .collect();
                        let joined = nodes.iter().all(|n| *n == nodes[0]);
                        let apart = nodes
                            .iter()
                            .enumerate()
                            .all(|(i, a)| nodes[i + 1..].iter().all(|b| a != b));
                        match (check, joined, apart) {
                            ("connected", true, _) => (Outcome::Pass, "all subjects are connected".to_owned()),
                            ("connected", false, _) => (Outcome::Fail, "the subjects are not all connected".to_owned()),
                            (_, _, true) => (Outcome::Pass, "no two subjects are connected".to_owned()),
                            _ => (Outcome::Fail, "two of the subjects are connected".to_owned()),
                        }
                    }
                    "max-length" => max_length(design, requirement),
                    other => (
                        Outcome::Insufficient,
                        format!("no check engine implements {other:?}, so this requirement is unverified"),
                    ),
                };
                self.report(
                    &requirement.check,
                    id,
                    outcome,
                    requirement.at.clone(),
                    message,
                );
            }
        }
    }
}

/// The node a net belongs to, through links. Unknown subjects stand alone.
fn root<'n>(parent: &mut BTreeMap<&'n str, &'n str>, net: &'n str) -> &'n str {
    let mut root = net;
    while let Some(&up) = parent.get(root).filter(|&&up| up != root) {
        root = up;
    }
    parent.insert(net, root);
    root
}

/// Every subject states a length in mm, and none is longer than `limit`.
fn max_length(design: &Design, requirement: &Requirement) -> (Outcome, String) {
    let Some(limit) = quantity(requirement.params.get("limit")).filter(|q| q.unit == "mm") else {
        return (
            Outcome::Insufficient,
            "max-length needs limit = mm(...)".into(),
        );
    };
    let mut over = vec![];
    for path in &requirement.at {
        let length = design
            .instances
            .iter()
            .find(|i| &i.path == path)
            .and_then(|i| quantity(i.attributes.get("length")))
            .filter(|q| q.unit == "mm");
        match length {
            None => {
                return (
                    Outcome::Insufficient,
                    format!("{path} states no length in mm"),
                )
            }
            Some(length) if length.value > limit.value => {
                over.push(format!("{path} is {} mm", length.value));
            }
            Some(_) => {}
        }
    }
    if over.is_empty() {
        (
            Outcome::Pass,
            format!("every subject is at most {} mm", limit.value),
        )
    } else {
        (
            Outcome::Fail,
            format!("over {} mm: {}", limit.value, over.join(", ")),
        )
    }
}

impl Design {
    /// Rebuild the engineering findings from the authored records. Called
    /// wherever derived data is rebuilt, so a saved graph and a freshly
    /// evaluated one are judged by exactly the same rules.
    pub fn review(&mut self) {
        let mut review = Review {
            design: self,
            findings: vec![],
        };
        review.mating();
        review.contacts();
        review.requirements();
        let mut findings = review.findings;
        findings.sort_by(|a, b| a.id.cmp(&b.id));
        self.findings = findings;
    }

    /// How many findings landed on each outcome. A design with anything
    /// unresolved is not a validated design, however many checks passed.
    pub fn tally(&self) -> BTreeMap<Outcome, usize> {
        let mut counts = BTreeMap::new();
        for finding in &self.findings {
            *counts.entry(finding.outcome).or_default() += 1;
        }
        counts
    }
}
