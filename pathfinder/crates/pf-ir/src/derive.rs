//! Derived, never stored as truth: nodes and boundaries. Both are recomputed
//! on every build and ignored when a saved design is loaded.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{within, Design, InstanceKind, IrError};

/// Ports joined transitively through nets: one piece of metal, one connected
/// volume, one signal. Every net is followed, whoever owns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Node {
    pub id: String,
    pub domain: String,
    pub nets: Vec<String>,
    pub ports: Vec<String>,
}

/// Where one io field of a module is reached: the ports on its net inside the
/// module, and the ports on it outside. The inside set may have several
/// members; which of them is the plug is a library's judgement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Boundary {
    pub module: String,
    pub field: String,
    pub net: String,
    pub inside: Vec<String>,
    pub outside: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Derived {
    pub nodes: Vec<Node>,
    pub boundaries: Vec<Boundary>,
}

impl Design {
    /// Validate, then derive nodes and boundaries together.
    pub fn derive(&self) -> Result<Derived, IrError> {
        self.validate()?;
        Ok(Derived {
            nodes: self.join(|_, _| true),
            boundaries: self.reach(),
        })
    }

    pub fn nodes(&self) -> Result<Vec<Node>, IrError> {
        self.validate().map(|()| self.join(|_, _| true))
    }

    /// Derive a view with selected port-to-internal-net joins opened.
    /// The external net of each port and all module boundaries stay intact.
    pub fn nodes_through(
        &self,
        joined: impl Fn(&crate::Net, &str) -> bool,
    ) -> Result<Vec<Node>, IrError> {
        self.validate().map(|()| self.join(joined))
    }

    pub fn boundaries(&self) -> Result<Vec<Boundary>, IrError> {
        self.validate().map(|()| self.reach())
    }

    /// Union-find over every net. A port joins the module's net it sits on
    /// to the net of its own component that names it, and a module's net
    /// that names io fields joins the nets those fields name, so a node
    /// includes isolated nets and is named by its smallest module-owned net.
    fn join(&self, joined: impl Fn(&crate::Net, &str) -> bool) -> Vec<Node> {
        let mut nets: Vec<_> = self.nets.iter().collect();
        nets.sort_by(|a, b| a.id.cmp(&b.id));
        let at: BTreeMap<&str, usize> = nets
            .iter()
            .enumerate()
            .map(|(i, net)| (net.id.as_str(), i))
            .collect();
        let sits: BTreeMap<&str, usize> = self
            .ports
            .iter()
            .map(|p| (p.id.as_str(), at[p.net.as_str()]))
            .collect();
        let mut sets = UnionFind::new(nets.len());
        let index = self.index();
        for (i, net) in nets.iter().enumerate() {
            for port in &net.ports {
                if joined(net, port) {
                    sets.join(i, sits[port.as_str()]);
                }
            }
            let fields = index.instance(&net.owner).map(|owner| &owner.io);
            for field in &net.io {
                if let Some(outside) = fields.and_then(|io| io.get(field)) {
                    sets.join(i, at[outside.as_str()]);
                }
            }
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for i in 0..nets.len() {
            groups.entry(sets.find(i)).or_default().push(i);
        }
        let mut ports: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for port in &self.ports {
            let root = sets.find(sits[port.id.as_str()]);
            ports.entry(root).or_default().push(port.id.clone());
        }
        let module = |i: &usize| index.is(&nets[*i].owner, InstanceKind::Module);
        let mut nodes: Vec<Node> = groups
            .into_iter()
            .map(|(root, members)| {
                let first = members.iter().find(|i| module(i)).unwrap_or(&members[0]);
                let mut ports = ports.remove(&root).unwrap_or_default();
                ports.sort();
                Node {
                    id: format!("node:{}", nets[*first].id),
                    domain: nets[*first].domain.clone(),
                    nets: members.iter().map(|&i| nets[i].id.clone()).collect(),
                    ports,
                }
            })
            .collect();
        nodes.sort_by(|a, b| a.id.cmp(&b.id));
        nodes
    }

    fn reach(&self) -> Vec<Boundary> {
        let mut on: BTreeMap<&str, Vec<&crate::Port>> = BTreeMap::new();
        for port in &self.ports {
            on.entry(port.net.as_str()).or_default().push(port);
        }
        // A module's net that names its io fields reaches, at each, the net
        // the field names: a splice joining a screen to its lead, or a cable
        // leaving a harness on both sides.
        let index = self.index();
        let mut joined: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for net in &self.nets {
            let fields = index.instance(&net.owner).map(|owner| &owner.io);
            for field in &net.io {
                if let Some(outside) = fields.and_then(|io| io.get(field)) {
                    joined
                        .entry(outside.as_str())
                        .or_default()
                        .push(net.id.as_str());
                }
            }
        }
        let mut result = vec![];
        for module in &self.instances {
            for (field, net) in &module.io {
                let side = |inside: bool| {
                    let nets = std::iter::once(net.as_str())
                        .chain(joined.get(net.as_str()).into_iter().flatten().copied());
                    let mut ports: Vec<String> = nets
                        .flat_map(|net| on.get(net).into_iter().flatten())
                        .filter(|port| within(&port.instance, &module.path) == inside)
                        .map(|port| port.id.clone())
                        .collect();
                    ports.sort();
                    ports.dedup();
                    ports
                };
                result.push(Boundary {
                    module: module.path.clone(),
                    field: field.clone(),
                    net: net.clone(),
                    inside: side(true),
                    outside: side(false),
                });
            }
        }
        result.sort_by(|a, b| (&a.module, &a.field).cmp(&(&b.module, &b.field)));
        result
    }
}

struct UnionFind {
    parents: Vec<usize>,
    ranks: Vec<u8>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self {
            parents: (0..n).collect(),
            ranks: vec![0; n],
        }
    }

    fn find(&mut self, x: usize) -> usize {
        if self.parents[x] != x {
            self.parents[x] = self.find(self.parents[x]);
        }
        self.parents[x]
    }

    fn join(&mut self, a: usize, b: usize) {
        let (mut a, mut b) = (self.find(a), self.find(b));
        if a == b {
            return;
        }
        if self.ranks[a] < self.ranks[b] {
            std::mem::swap(&mut a, &mut b);
        }
        self.parents[b] = a;
        if self.ranks[a] == self.ranks[b] {
            self.ranks[a] += 1;
        }
    }
}
