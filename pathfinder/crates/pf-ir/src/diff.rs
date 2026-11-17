use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Design;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changes {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignDiff {
    pub instances: Changes,
    pub ports: Changes,
    pub nets: Changes,
    pub connections: Changes,
}

fn changes<T: PartialEq>(before: &[T], after: &[T], key: impl Fn(&T) -> &str) -> Changes {
    let before: BTreeMap<_, _> = before.iter().map(|x| (key(x), x)).collect();
    let after: BTreeMap<_, _> = after.iter().map(|x| (key(x), x)).collect();
    Changes {
        added: after
            .keys()
            .filter(|id| !before.contains_key(**id))
            .map(|id| (*id).into())
            .collect(),
        removed: before
            .keys()
            .filter(|id| !after.contains_key(**id))
            .map(|id| (*id).into())
            .collect(),
        changed: after
            .iter()
            .filter(|(id, record)| before.get(**id).is_some_and(|old| old != *record))
            .map(|(id, _)| (*id).into())
            .collect(),
    }
}

/// Compare the four records of two designs. Record kinds stay separate so
/// an instance and a net cannot mask each other.
pub fn diff(before: &Design, after: &Design) -> DesignDiff {
    DesignDiff {
        instances: changes(&before.instances, &after.instances, |x| &x.path),
        ports: changes(&before.ports, &after.ports, |x| &x.id),
        nets: changes(&before.nets, &after.nets, |x| &x.id),
        connections: changes(&before.connections, &after.connections, |x| &x.id),
    }
}
