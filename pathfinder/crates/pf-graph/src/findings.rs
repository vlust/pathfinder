//! Shared subject resolution for engineering report producers.
use crate::{Binding, Design, Domain, Finding, FindingSubject, Outcome, SubjectKind};

impl Design {
    /// Build a finding with exact, indexed ownership. `at` is retained for old
    /// consumers; new consumers use typed subjects and explicit affected instances.
    /// Engines can extend coverage for a rule whose effects exceed its subjects.
    pub fn finding(
        &self,
        check: &str,
        id: String,
        outcome: Outcome,
        at: Vec<String>,
        message: impl Into<String>,
    ) -> Finding {
        let mut subjects = vec![];
        let mut coverage = vec![];
        let mut domains = vec![];
        for id in &at {
            let resolved = if self.instances.iter().any(|i| i.path == *id) {
                Some((SubjectKind::Instances, vec![id.clone()]))
            } else if let Some(p) = self.ports.iter().find(|p| p.id == *id) {
                Some((SubjectKind::Ports, vec![p.instance.clone()]))
            } else if let Some(n) = self.nets.iter().find(|n| n.id == *id) {
                Some((
                    SubjectKind::Nets,
                    self.ports
                        .iter()
                        .filter(|p| p.net == n.id)
                        .map(|p| p.instance.clone())
                        .chain([n.owner.clone()])
                        .collect(),
                ))
            } else if let Some(l) = self.links.iter().find(|l| l.id == *id) {
                Some((SubjectKind::Links, vec![l.component.clone()]))
            } else {
                self.bundles.iter().find(|b| b.id == *id).map(|b| {
                    (
                        SubjectKind::Bundles,
                        binding_nets(self, &Binding::Fields(b.fields.clone()), &mut vec![])
                            .iter()
                            .flat_map(|id| {
                                self.nets.iter().filter(move |n| n.id == *id).flat_map(|n| {
                                    self.ports
                                        .iter()
                                        .filter(|p| p.net == n.id)
                                        .map(|p| p.instance.clone())
                                        .chain([n.owner.clone()])
                                })
                            })
                            .collect(),
                    )
                })
            };
            if let Some((kind, owners)) = resolved {
                subjects.push(FindingSubject {
                    kind,
                    id: id.clone(),
                    scope: None,
                });
                coverage.extend(owners);
            }
        }
        coverage.sort();
        coverage.dedup();
        let mut net_ids = vec![];
        // A link's ends are ports of its own component, so the component's
        // ports already name every net a link touches.
        for subject in &subjects {
            match subject.kind {
                SubjectKind::Instances => {
                    let inside = |path: &str| {
                        path == subject.id || path.starts_with(&format!("{}/", subject.id))
                    };
                    net_ids.extend(
                        self.ports
                            .iter()
                            .filter(|p| inside(&p.instance))
                            .map(|p| p.net.clone()),
                    );
                }
                SubjectKind::Ports => net_ids.extend(
                    self.ports
                        .iter()
                        .filter(|p| p.id == subject.id)
                        .map(|p| p.net.clone()),
                ),
                SubjectKind::Links => {
                    let ends: Vec<&str> = self
                        .links
                        .iter()
                        .filter(|l| l.id == subject.id)
                        .flat_map(|l| [l.a.as_str(), l.b.as_str()])
                        .collect();
                    net_ids.extend(
                        self.ports
                            .iter()
                            .filter(|p| ends.contains(&p.id.as_str()))
                            .map(|p| p.net.clone()),
                    );
                }
                SubjectKind::Nets | SubjectKind::Bundles => net_ids.extend(binding_nets(
                    self,
                    &Binding::Ref(subject.id.clone()),
                    &mut vec![],
                )),
                _ => {}
            }
        }
        for domain in [Domain::Electrical, Domain::Fluidic] {
            if self
                .nets
                .iter()
                .any(|n| net_ids.contains(&n.id) && n.domain == domain)
            {
                domains.push(domain);
            }
        }
        Finding {
            id: format!("{check}:{id}"),
            check: check.into(),
            outcome,
            at,
            message: message.into(),
            subjects,
            coverage,
            domains,
        }
    }
}

fn binding_nets(design: &Design, binding: &Binding, seen: &mut Vec<String>) -> Vec<String> {
    match binding {
        Binding::Ref(id) if design.nets.iter().any(|n| n.id == *id) => vec![id.clone()],
        Binding::Ref(id) => {
            if seen.contains(id) {
                return vec![];
            }
            seen.push(id.clone());
            design
                .bundles
                .iter()
                .find(|b| b.id == *id)
                .map(|b| {
                    b.fields
                        .values()
                        .flat_map(|v| binding_nets(design, v, seen))
                        .collect()
                })
                .unwrap_or_default()
        }
        Binding::Array(items) => items
            .iter()
            .flat_map(|v| binding_nets(design, v, seen))
            .collect(),
        Binding::Fields(items) => items
            .values()
            .flat_map(|v| binding_nets(design, v, seen))
            .collect(),
    }
}
