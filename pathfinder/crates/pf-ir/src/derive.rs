//! Derived, never stored as truth: nodes and boundaries. Both are recomputed
//! on every build and ignored when a saved design is loaded.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{within, Design, InstanceKind, IrError};

/// Ports joined transitively through nets: one potential, one connected
/// volume, one signal. Every net is followed, whoever owns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub domain: String,
    pub nets: Vec<String>,
    pub ports: Vec<String>,
}

/// Where one io field of a module is reached: the ports on its net inside the
/// module, and the ports on it outside. The inside set may have several
/// members; which of them is the plug is a library's judgement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
            nodes: self.join(),
            boundaries: self.reach(),
        })
    }

    pub fn nodes(&self) -> Result<Vec<Node>, IrError> {
        self.validate().map(|()| self.join())
    }

    pub fn boundaries(&self) -> Result<Vec<Boundary>, IrError> {
        self.validate().map(|()| self.reach())
    }

    /// Union-find over every net. A port joins the module's net it sits on
    /// to the net of its own component that names it, so a node includes
    /// isolated nets and is named by its smallest module-owned net. A net
    /// with a condition joins nothing here: a node is what is always joined,
    /// and what is joined in a state is a derivation above the kernel.
    fn join(&self) -> Vec<Node> {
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
        for (i, net) in nets
            .iter()
            .enumerate()
            .filter(|(_, net)| net.when.is_none())
        {
            for port in &net.ports {
                sets.join(i, sits[port.as_str()]);
            }
        }
        // A conditional net is in no node: it joins nothing always.
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for i in (0..nets.len()).filter(|&i| nets[i].when.is_none()) {
            groups.entry(sets.find(i)).or_default().push(i);
        }
        let mut ports: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for port in &self.ports {
            let root = sets.find(sits[port.id.as_str()]);
            ports.entry(root).or_default().push(port.id.clone());
        }
        let index = self.index();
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
        let mut result = vec![];
        for module in &self.instances {
            for (field, net) in &module.io {
                let side = |inside: bool| {
                    let mut ports: Vec<String> = on
                        .get(net.as_str())
                        .into_iter()
                        .flatten()
                        .filter(|port| within(&port.instance, &module.path) == inside)
                        .map(|port| port.id.clone())
                        .collect();
                    ports.sort();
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
