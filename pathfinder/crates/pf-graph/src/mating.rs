//! Mated connector pairs, derived from the graph. A component that states a
//! gender in its `mating` aspect offers its face; two faces whose ports sit on
//! exactly the same nets are a mated pair. Nothing about a pair is authored,
//! so a pair can never disagree with the wiring it describes.
use std::collections::BTreeMap;

use crate::derive::{invalid, unknown};
use crate::*;

impl Mating {
    /// Whether a pin, by its physical name, is on this mating face. An empty
    /// face is the whole component: a part that is nothing but a mating face.
    pub fn on_face(&self, pin: &str) -> bool {
        self.face.is_empty()
            || pin
                .strip_prefix(self.face.as_str())
                .is_some_and(|rest| rest.starts_with('.'))
    }

    fn pin(&self, designation: &str) -> String {
        if self.face.is_empty() {
            designation.into()
        } else {
            format!("{}.{designation}", self.face)
        }
    }
}

impl Design {
    /// Every stated mating face, grouped by the nets its face ports sit on.
    /// A group of one is a face nothing mates with; a mated pair is a group of
    /// one male and one female.
    pub fn mating_faces(&self) -> Vec<Vec<&Instance>> {
        let mut groups: BTreeMap<Vec<&str>, Vec<&Instance>> = BTreeMap::new();
        for instance in &self.instances {
            let Some(mating) = instance.mating.as_ref().filter(|m| m.gender.is_some()) else {
                continue;
            };
            let mut nets: Vec<&str> = self
                .ports
                .iter()
                .filter(|p| p.instance == instance.path && mating.on_face(&p.name))
                .map(|p| p.net.as_str())
                .collect();
            nets.sort();
            nets.dedup();
            groups.entry(nets).or_default().push(instance);
        }
        groups.into_values().collect()
    }

    /// Mated pairs: one male and one female face on the same nets.
    pub fn mates(&self) -> Vec<Mate> {
        self.mating_faces()
            .into_iter()
            .filter(|group| {
                let genders: Vec<_> = group
                    .iter()
                    .filter_map(|i| i.mating.as_ref()?.gender)
                    .collect();
                genders.len() == 2 && genders[0] != genders[1]
            })
            .map(|group| {
                let mut connectors: Vec<String> = group.iter().map(|i| i.path.clone()).collect();
                connectors.sort();
                let mut nets: Vec<String> = self
                    .ports
                    .iter()
                    .filter(|p| {
                        group.iter().any(|i| {
                            p.instance == i.path && i.mating.as_ref().unwrap().on_face(&p.name)
                        })
                    })
                    .map(|p| p.net.clone())
                    .collect();
                nets.sort();
                nets.dedup();
                Mate {
                    id: format!("mate:{}", connectors.join("+")),
                    connectors,
                    nets,
                }
            })
            .collect()
    }

    /// A stated face has ports, and its allocation names them; the two halves
    /// of a pair agree on that allocation.
    pub(crate) fn validate_mating(&self) -> Result<(), GraphError> {
        for instance in &self.instances {
            let Some(mating) = &instance.mating else {
                continue;
            };
            if instance.kind != InstanceKind::Component {
                return Err(invalid(&instance.path, "mating belongs to components"));
            }
            if mating.gender.is_none() && mating.pinout.is_empty() {
                continue;
            }
            if !self
                .ports
                .iter()
                .any(|p| p.instance == instance.path && mating.on_face(&p.name))
            {
                return Err(invalid(
                    &instance.path,
                    format!("a mating face needs pins named {}.*", mating.face),
                ));
            }
            let mut used = std::collections::BTreeSet::new();
            for pin in mating.pinout.values() {
                if pin.trim().is_empty() || !used.insert(pin) {
                    return Err(invalid(
                        &instance.path,
                        "empty or duplicate physical contact",
                    ));
                }
                let port_id = format!("{}:{}", instance.path, mating.pin(pin));
                if !self.ports.iter().any(|port| port.id == port_id) {
                    return Err(unknown(&instance.path, "allocated contact", &port_id));
                }
            }
        }
        for group in self.mating_faces() {
            let pinouts: Vec<_> = group
                .iter()
                .map(|i| &i.mating.as_ref().unwrap().pinout)
                .collect();
            if pinouts.iter().any(|p| *p != pinouts[0]) {
                return Err(invalid(
                    &group[0].path,
                    "mating connector pin allocations disagree",
                ));
            }
        }
        Ok(())
    }
}
