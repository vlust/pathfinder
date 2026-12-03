//! The nets of a board as its copper has them: which ports one net of the
//! layout joins.
//!
//! Pathfinder's nets are joined into one where a module's net names its io
//! (the same wire under two names). A component's own net joins nothing
//! here: a net tie says its four pads are one node, and on the board each
//! pad is on the net that reaches it, with the part's own copper between
//! them. So a node of the design may be several nets of the board, and a net
//! of the board is never more than one node.
//!
//! [`crate::zen`] writes these nets as the package's, and [`crate::check`]
//! holds the layout's pads to them.
use std::collections::{BTreeMap, HashMap};

use pf_ir::{within, Design, InstanceKind};

/// Union-find over net ids.
pub(crate) struct Joins {
    pub index: HashMap<String, usize>,
    parent: Vec<usize>,
}

impl Joins {
    /// The nets of the modules on `board`, joined where one names its io.
    pub fn of(design: &Design, board: &str) -> Self {
        let mut joins = Joins {
            index: HashMap::new(),
            parent: vec![],
        };
        let index = design.index();
        for net in &design.nets {
            let Some(owner) = index.instance(&net.owner) else {
                continue;
            };
            if owner.kind != InstanceKind::Module || !within(&owner.path, board) {
                continue;
            }
            for field in &net.io {
                if let Some(outside) = owner.io.get(field) {
                    joins.join(&net.id, outside);
                }
            }
        }
        joins
    }

    pub fn add(&mut self, net: &str) -> usize {
        if let Some(&at) = self.index.get(net) {
            return at;
        }
        let at = self.parent.len();
        self.parent.push(at);
        self.index.insert(net.to_owned(), at);
        at
    }

    pub fn root(&mut self, mut at: usize) -> usize {
        while self.parent[at] != at {
            self.parent[at] = self.parent[self.parent[at]];
            at = self.parent[at];
        }
        at
    }

    pub fn join(&mut self, a: &str, b: &str) {
        let (a, b) = (self.add(a), self.add(b));
        let (a, b) = (self.root(a), self.root(b));
        if a != b {
            self.parent[a.max(b)] = a.min(b);
        }
    }
}

/// The net of the board each port of its parts is on, by port id: the
/// first, by id, of the Pathfinder nets that are that one net.
pub(crate) fn of_ports(design: &Design, board: &str) -> BTreeMap<String, String> {
    let mut joins = Joins::of(design, board);
    let ports: Vec<_> = (design.ports.iter())
        .filter(|p| within(&p.instance, board))
        .collect();
    for port in &ports {
        joins.add(&port.net);
    }
    let mut first: HashMap<usize, String> = HashMap::new();
    let ids: Vec<(String, usize)> = joins.index.iter().map(|(k, v)| (k.clone(), *v)).collect();
    for (net, at) in ids {
        let name = first.entry(joins.root(at)).or_insert_with(|| net.clone());
        if net < *name {
            *name = net;
        }
    }
    ports
        .into_iter()
        .map(|port| {
            let root = joins.root(joins.index[&port.net]);
            (port.id.clone(), first[&root].clone())
        })
        .collect()
}
