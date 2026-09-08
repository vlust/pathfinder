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
    ContactSpec, Design, Finding, Instance, Layout, MatingInterface, Outcome, Quantity,
    RouteSection, Segment,
};

/// The segment kinds that are a length of wire someone crimps into a contact.
fn is_conductor(segment: &Segment) -> bool {
    matches!(segment.kind.as_str(), "core" | "wire" | "drain")
}

/// The segment kinds that occupy space inside a bundle. A screen is not
/// crimped into a contact, but it is routed through the loom like everything
/// else, so route membership asks about it and contact checks do not.
fn is_routed(segment: &Segment) -> bool {
    is_conductor(segment) || segment.kind == "shield"
}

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
        self.findings.push(Finding {
            id: format!("{check}:{id}"),
            check: check.into(),
            outcome,
            at,
            message: message.into(),
        });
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
        for face in &self.design.faces {
            let sides: Vec<(&str, Option<&MatingInterface>)> = face
                .connectors
                .iter()
                .map(|c| {
                    (
                        c.instance.as_str(),
                        instances
                            .get(c.instance.as_str())
                            .and_then(|i| i.mating.as_ref()),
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
                    face.bundle.clone(),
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
            self.report(
                "mating-interface",
                face.bundle.clone(),
                outcome,
                at,
                message,
            );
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
        let mut on_net: BTreeMap<&str, Vec<&Segment>> = BTreeMap::new();
        for segment in self.design.segments.iter().filter(|s| is_conductor(s)) {
            on_net.entry(segment.a.as_str()).or_default().push(segment);
            on_net.entry(segment.b.as_str()).or_default().push(segment);
        }
        for instance in &self.design.instances {
            let Some(mating) = &instance.mating else {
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

    fn judge(&self, cavity: &str, contact: &ContactSpec, wire: &Segment) -> (Outcome, String) {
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
    /// A conductor's path through the loom. These ask three separate questions,
    /// because the honest answer to each is often different: is this cable on
    /// the route at all, do the sections carrying it actually meet, and does
    /// the cut it was ordered at cover the route it has to take.
    fn routes(&mut self) {
        for assembly in &self.design.instances {
            let Some(layout) = &assembly.layout else {
                continue;
            };
            let prefix = format!("{}/", assembly.path);
            let inside = |path: &str| path.starts_with(&prefix);
            // A route message reads inside its own assembly, so it names the
            // hardware the way that assembly's sheet does. The finding's `at`
            // still carries the full path the reader can select.
            let named = |path: &str| path.strip_prefix(&prefix).unwrap_or(path).to_owned();
            let mut carriers: Vec<&str> = self
                .design
                .segments
                .iter()
                .filter(|segment| is_routed(segment) && inside(&segment.owner))
                .map(|segment| segment.owner.as_str())
                .collect();
            carriers.sort_unstable();
            carriers.dedup();
            for carrier in carriers {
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
    }

    /// The sections carrying one conductor have to form a single run that
    /// reaches everything the conductor is terminated at. A breakout divides a
    /// bundle, never a conductor: a wire that leaves one in three directions
    /// is a splice, and a splice is a component with ports of its own.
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
        // Walk the sections from one end: a run that leaves anything behind is
        // two pieces of harness that never meet.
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
        // Everything this conductor is terminated at has to be somewhere the
        // route actually goes.
        let placed = |path: &str| {
            layout
                .placements
                .iter()
                .map(|placement| placement.instance.as_str())
                .filter(|instance| path == *instance || path.starts_with(&format!("{instance}/")))
                .max_by_key(|instance| instance.len())
        };
        let nets: Vec<&str> = self
            .design
            .segments
            .iter()
            .filter(|segment| segment.owner == carrier && is_routed(segment))
            .flat_map(|segment| [segment.a.as_str(), segment.b.as_str()])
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

    /// The cut and the route are different quantities. A cut shorter than the
    /// run it has to make is wrong; a longer one is not thereby an allowance,
    /// because nobody has authored one.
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
        let instance = self
            .design
            .instances
            .iter()
            .find(|instance| instance.path == carrier);
        let cut = instance.and_then(|instance| {
            quantity(
                instance
                    .properties
                    .get("attributes")
                    .and_then(|attributes| attributes.get("length"))
                    .or_else(|| instance.properties.get("length")),
            )
        });
        let Some(cut) = cut else {
            return (
                Outcome::Insufficient,
                format!("{name} is routed {routed} {unit}, but no cut length is authored for it"),
            );
        };
        if cut.unit != unit {
            // Route and cut in two units is not a conversion problem to solve
            // here: it is a question nobody has answered in one unit.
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
        review.routes();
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
