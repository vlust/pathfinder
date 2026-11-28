//! One domain of a design as a network: clusters of ports that are one
//! ideal junction, and elements (a tube, a wire) between clusters.
//!
//! The design's own continuity is the zero-order model. Ports are ideally
//! joined where:
//!
//! - a component's own net joins them (a terminal's two sides, a tee, a
//!   splice), unless the component has a behaviour in this domain that puts
//!   two or more of its connectors on that net: then the behaviour tells
//!   those ports apart, as a tank's model tells its liquid nozzle from its
//!   vent, and the net is dropped;
//! - two ports mate;
//! - a conductor or pipe is not made an element (an ideal run), at its two
//!   ends;
//! - a module's net is not yet built: the ports on it that no connection
//!   reaches are joined to the first port on it that one does, so a net
//!   not yet built still conducts. A net with no connection at all joins
//!   all its ports. Where the connections that reach a net end in more
//!   than one place (the two ends of a pipe), which one an unreached port
//!   is at is a guess: it is recorded in [`Network::ambiguous`], and the
//!   compile says so.
//!
//! A module's net that names io fields is one net with the nets those
//! fields name outside, as the kernel derives nodes. Every other connection
//! becomes an element between the clusters its two ends land in; an end
//! that lands on several ports joins them.

use std::collections::{BTreeMap, BTreeSet};

use pf_aspects::Conductor;
use pf_ir::{Design, InstanceKind};

/// A union-find over indices.
#[derive(Debug, Clone)]
pub struct UnionFind(Vec<usize>);

impl UnionFind {
    pub fn new(n: usize) -> Self {
        Self((0..n).collect())
    }

    pub fn find(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    /// Join two sets; the smaller root stays the root, so a set's root is
    /// its first member.
    pub fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            let (low, high) = if a < b { (a, b) } else { (b, a) };
            self.0[high] = low;
        }
    }
}

/// A conductor or a pipe made an element: it lies between the clusters of
/// its two ends.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    /// The connection's id.
    pub id: String,
    pub by: String,
    pub a: Vec<String>,
    pub b: Vec<String>,
    pub a_cluster: usize,
    pub b_cluster: usize,
    pub attributes: pf_ir::Attributes,
}

/// One domain of a design, as clusters and elements.
#[derive(Debug, Clone, Default)]
pub struct Network {
    /// Each cluster's ports, sorted; clusters in the order of their first
    /// port.
    pub clusters: Vec<Vec<String>>,
    pub cluster_of: BTreeMap<String, usize>,
    pub elements: Vec<Element>,
    /// Ports a net's connections reach none of, where those connections end
    /// in more than one cluster: each is joined to the first port reached,
    /// which may be the wrong end of a pipe. Each with the clusters' first
    /// ports it could have been at.
    pub ambiguous: Vec<(String, Vec<String>)>,
}

/// The network of `domain`. `bound` gives, per component with a behaviour
/// in the domain, the markings its connectors sit on; `element` says which
/// conductors and pipes become elements, the others being ideal runs.
pub fn network(
    design: &Design,
    conductors: &[Conductor],
    domain: &str,
    bound: &BTreeMap<String, BTreeSet<String>>,
    element: impl Fn(&Conductor) -> bool,
) -> Network {
    let index = design.index();
    let ports: Vec<&pf_ir::Port> = {
        let mut ports: Vec<_> = design.ports.iter().filter(|p| p.domain == domain).collect();
        ports.sort_by(|a, b| a.id.cmp(&b.id));
        ports
    };
    let at: BTreeMap<&str, usize> = ports
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id.as_str(), i))
        .collect();
    let mut joins = UnionFind::new(ports.len());
    let join = |joins: &mut UnionFind, a: &str, b: &str| {
        if let (Some(&a), Some(&b)) = (at.get(a), at.get(b)) {
            joins.join(a, b);
        }
    };

    // Module nets, one with the nets their io fields name.
    let nets: Vec<&pf_ir::Net> = design
        .nets
        .iter()
        .filter(|n| n.domain == domain && index.is(&n.owner, InstanceKind::Module))
        .collect();
    let net_at: BTreeMap<&str, usize> = nets
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();
    let mut groups = UnionFind::new(nets.len());
    for (i, net) in nets.iter().enumerate() {
        let fields = index.instance(&net.owner).map(|owner| &owner.io);
        for field in &net.io {
            if let Some(&outside) = fields
                .and_then(|io| io.get(field))
                .and_then(|n| net_at.get(n.as_str()))
            {
                groups.join(i, outside);
            }
        }
    }
    let group_of = |groups: &mut UnionFind, net: &str| net_at.get(net).map(|&i| groups.find(i));
    let mut on: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
    for port in &ports {
        if let Some(group) = group_of(&mut groups, &port.net) {
            on.entry(group).or_default().push(&port.id);
        }
    }

    // What the connections of each group reach.
    let mut reached: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
    let mut elements = vec![];
    for conductor in conductors {
        let Some(group) = group_of(&mut groups, &conductor.a.net) else {
            continue;
        };
        let (a, b) = (&conductor.a.lands, &conductor.b.lands);
        if a.is_empty() || b.is_empty() {
            continue;
        }
        let mut ends: Vec<&String> = a.iter().chain(b.iter()).collect();
        ends.retain(|p| at.contains_key(p.as_str()));
        if ends.len() < 2 {
            continue;
        }
        reached
            .entry(group)
            .or_default()
            .extend(ends.iter().map(|p| p.as_str()));
        for lands in [a, b] {
            for port in &lands[1..] {
                join(&mut joins, &lands[0], port);
            }
        }
        if element(conductor) {
            elements.push(Element {
                id: conductor.id.clone(),
                by: conductor.by.clone(),
                a: a.clone(),
                b: b.clone(),
                a_cluster: 0,
                b_cluster: 0,
                attributes: conductor.attributes.clone(),
            });
        } else {
            join(&mut joins, &a[0], &b[0]);
        }
    }
    for connection in design.connections.iter().filter(|c| c.by == "mate") {
        let (Some(a), Some(b)) = (connection.a.port(), connection.b.port()) else {
            continue;
        };
        if !at.contains_key(a) || !at.contains_key(b) {
            continue;
        }
        if let Some(group) = group_of(&mut groups, &connection.net) {
            reached.entry(group).or_default().extend([a, b]);
        }
        join(&mut joins, a, b);
    }
    // Ports a net's connections reach none of are joined to the first port
    // one does, once the rest is joined: where the connections end in more
    // than one place, which one is a guess, and it is said.
    let mut unreached: Vec<(&str, &str, Vec<&str>)> = vec![];
    for (group, members) in &on {
        let reach = reached.get(group);
        let first = reach
            .and_then(|r| r.iter().next().copied())
            .unwrap_or(members[0]);
        for port in members {
            if reach.is_none_or(|r| !r.contains(port)) {
                let all: Vec<&str> = reach
                    .map(|r| r.iter().copied().collect())
                    .unwrap_or_default();
                unreached.push((port, first, all));
            }
        }
    }

    // Components' own nets, except where a behaviour tells their ports apart.
    for net in design
        .nets
        .iter()
        .filter(|n| n.domain == domain && index.is(&n.owner, InstanceKind::Component))
    {
        if let Some(markings) = bound.get(&net.owner) {
            let held = net
                .ports
                .iter()
                .filter(|p| {
                    p.rsplit_once(':')
                        .is_some_and(|(_, marking)| markings.contains(marking))
                })
                .count();
            if held >= 2 {
                continue;
            }
        }
        for port in net.ports.iter().skip(1) {
            join(&mut joins, &net.ports[0], port);
        }
    }

    let mut ambiguous = vec![];
    for (port, first, reach) in unreached {
        // Joined already to a port the connections reach, through a part's
        // own net (a supply's second terminal, a bridged block's other
        // clamp): it is where that one is, and no guess is made.
        let own = at.get(port).map(|&i| joins.find(i));
        if reach
            .iter()
            .filter_map(|p| at.get(p))
            .any(|&i| Some(joins.find(i)) == own)
        {
            continue;
        }
        let mut ends: Vec<&str> = vec![];
        let mut roots: BTreeSet<usize> = BTreeSet::new();
        for p in &reach {
            if let Some(&i) = at.get(p) {
                if roots.insert(joins.find(i)) {
                    ends.push(p);
                }
            }
        }
        if roots.len() > 1 {
            ambiguous.push((
                port.to_owned(),
                ends.iter().map(|e| (*e).to_owned()).collect(),
            ));
        }
        join(&mut joins, first, port);
    }

    let mut clusters: Vec<Vec<String>> = vec![];
    let mut by_root: BTreeMap<usize, usize> = BTreeMap::new();
    let mut cluster_of = BTreeMap::new();
    for (i, port) in ports.iter().enumerate() {
        let root = joins.find(i);
        let cluster = *by_root.entry(root).or_insert_with(|| {
            clusters.push(vec![]);
            clusters.len() - 1
        });
        clusters[cluster].push(port.id.clone());
        cluster_of.insert(port.id.clone(), cluster);
    }
    for element in &mut elements {
        element.a_cluster = cluster_of[&element.a[0]];
        element.b_cluster = cluster_of[&element.b[0]];
    }
    Network {
        clusters,
        cluster_of,
        elements,
        ambiguous,
    }
}
