use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::{Binding, Design, InstanceKind, Node, Symbol};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum GraphError {
    #[error("duplicate {kind} ID: {id}")]
    Duplicate { kind: &'static str, id: String },
    #[error("{at}: unknown {kind} {id}")]
    Unknown {
        at: String,
        kind: &'static str,
        id: String,
    },
    #[error("{at}: {message}")]
    Invalid { at: String, message: String },
    #[error("{at}: cannot connect nets from different domains ({a}, {b})")]
    DomainMismatch { at: String, a: String, b: String },
}

pub(crate) fn invalid(at: impl Into<String>, message: impl Into<String>) -> GraphError {
    GraphError::Invalid {
        at: at.into(),
        message: message.into(),
    }
}

pub(crate) fn unknown(at: &str, kind: &'static str, id: &str) -> GraphError {
    GraphError::Unknown {
        at: at.into(),
        kind,
        id: id.into(),
    }
}

fn index<'a, T>(
    records: &'a [T],
    kind: &'static str,
    id: impl Fn(&T) -> &str,
) -> Result<BTreeMap<&'a str, &'a T>, GraphError> {
    let mut result = BTreeMap::new();
    for record in records {
        let key = id(record);
        if result.insert(key, record).is_some() {
            return Err(GraphError::Duplicate {
                kind,
                id: key.into(),
            });
        }
    }
    Ok(result)
}

/// Path data is drawing geometry, never markup: only path commands and numbers
/// are accepted, so a symbol cannot carry anything else into the viewer.
fn path_data(d: &str, at: &str) -> Result<(), GraphError> {
    if d.is_empty() || d.len() > 2000 {
        return Err(invalid(at, "symbol path data must be 1 to 2000 characters"));
    }
    if !d.starts_with(['M', 'm']) {
        return Err(invalid(
            at,
            "symbol path data must start with a move (M or m)",
        ));
    }
    if let Some(c) = d.chars().find(|c| {
        !matches!(
            c,
            'M' | 'm'
                | 'L'
                | 'l'
                | 'H'
                | 'h'
                | 'V'
                | 'v'
                | 'C'
                | 'c'
                | 'S'
                | 's'
                | 'Q'
                | 'q'
                | 'T'
                | 't'
                | 'A'
                | 'a'
                | 'Z'
                | 'z'
                | '0'..='9' | '.' | ',' | '+' | '-' | 'e' | 'E' | ' '
        )
    }) {
        return Err(invalid(
            at,
            format!("symbol path data may only contain path commands and numbers; found {c:?}"),
        ));
    }
    Ok(())
}

impl Symbol {
    /// Check a symbol as drawing geometry. Producers other than the evaluator
    /// reach the viewer through saved JSON, so the graph checks this itself.
    pub fn check(&self) -> Result<(), GraphError> {
        let at = &self.id;
        if self.id.is_empty()
            || self.id.len() > 64
            || !self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        {
            return Err(invalid(
                at,
                "symbol name must be 1 to 64 characters of letters, digits, '.', '-', or '_'",
            ));
        }
        for (label, value) in [("width", self.width), ("height", self.height)] {
            if !value.is_finite() || value <= 0.0 || value > 2000.0 {
                return Err(invalid(at, format!("symbol {label} must be 0 to 2000")));
            }
        }
        if self.draw.is_empty() || self.draw.len() > 64 {
            return Err(invalid(at, "a symbol needs 1 to 64 drawn paths"));
        }
        for stroke in &self.draw {
            path_data(&stroke.d, at)?;
        }
        if self.anchors.len() > 64 {
            return Err(invalid(at, "a symbol may declare at most 64 anchors"));
        }
        for (name, [x, y]) in &self.anchors {
            if name.is_empty() {
                return Err(invalid(at, "symbol anchor names must not be empty"));
            }
            if !x.is_finite()
                || !y.is_finite()
                || *x < 0.0
                || *y < 0.0
                || *x > self.width
                || *y > self.height
            {
                return Err(invalid(
                    at,
                    format!(
                        "anchor {name} lies outside the symbol's own {} by {} area",
                        self.width, self.height
                    ),
                ));
            }
        }
        Ok(())
    }
}

impl Design {
    /// Validate authored records. Derived nodes, net port lists, and edge markers
    /// are rebuilt by `derive_nodes`, never treated as the source of truth.
    pub fn validate(&self) -> Result<(), GraphError> {
        if self.version != 0 {
            return Err(invalid(
                &self.root,
                format!("unsupported IR version {}", self.version),
            ));
        }
        let instances = index(&self.instances, "instance", |x| &x.path)?;
        let nets = index(&self.nets, "net", |x| &x.id)?;
        let bundles = index(&self.bundles, "bundle", |x| &x.id)?;
        index(&self.ports, "port", |x| &x.id)?;
        index(&self.segments, "segment", |x| &x.id)?;
        index(&self.faces, "face", |x| &x.bundle)?;
        let symbols = index(&self.symbols, "symbol", |x| &x.id)?;
        for symbol in &self.symbols {
            symbol.check()?;
        }
        let root = instances
            .get(self.root.as_str())
            .ok_or_else(|| unknown(&self.root, "root instance", &self.root))?;
        if root.parent.is_some() || root.kind != InstanceKind::Module {
            return Err(invalid(&self.root, "root must be a module with no parent"));
        }
        for instance in &self.instances {
            if instance.path != self.root {
                let parent = instance
                    .parent
                    .as_deref()
                    .ok_or_else(|| invalid(&instance.path, "non-root instance needs a parent"))?;
                let parent_instance = instances
                    .get(parent)
                    .ok_or_else(|| unknown(&instance.path, "parent instance", parent))?;
                if parent_instance.kind != InstanceKind::Module
                    || instance.path.rsplit_once('/').map(|(p, _)| p) != Some(parent)
                    || !instance.path.starts_with(&format!("{}/", self.root))
                    || instance.path.ends_with('/')
                {
                    return Err(invalid(
                        &instance.path,
                        "path must be an immediate child of its parent module",
                    ));
                }
            }
            for reference in instance.symbol.values() {
                let symbol = symbols
                    .get(reference.name.as_str())
                    .ok_or_else(|| unknown(&instance.path, "symbol", &reference.name))?;
                for anchor in reference.anchors.keys() {
                    if !symbol.anchors.contains_key(anchor) {
                        return Err(unknown(&instance.path, "symbol anchor", anchor));
                    }
                }
            }
            if instance.kind == InstanceKind::Component
                && (!instance.io.is_empty() || instance.assembly.is_some())
            {
                return Err(invalid(
                    &instance.path,
                    "only modules have io and assembly declarations",
                ));
            }
        }
        for net in &self.nets {
            let owner = instances
                .get(net.owner.as_str())
                .ok_or_else(|| unknown(&net.id, "owner instance", &net.owner))?;
            if owner.kind != InstanceKind::Module {
                return Err(invalid(&net.id, "net owner must be a module"));
            }
        }
        for port in &self.ports {
            let instance = instances
                .get(port.instance.as_str())
                .ok_or_else(|| unknown(&port.id, "instance", &port.instance))?;
            if instance.kind != InstanceKind::Component {
                return Err(invalid(&port.id, "ports belong to components"));
            }
            if port.id != format!("{}:{}", port.instance, port.name) {
                return Err(invalid(
                    &port.id,
                    "port ID must be instance path + ':' + port name",
                ));
            }
            let net = nets
                .get(port.net.as_str())
                .ok_or_else(|| unknown(&port.id, "net", &port.net))?;
            if port.domain != net.domain {
                return Err(invalid(&port.id, "port and net domains must agree"));
            }
        }
        for segment in &self.segments {
            if !instances.contains_key(segment.owner.as_str()) {
                return Err(unknown(&segment.id, "owner instance", &segment.owner));
            }
            let a = nets
                .get(segment.a.as_str())
                .ok_or_else(|| unknown(&segment.id, "net", &segment.a))?;
            let b = nets
                .get(segment.b.as_str())
                .ok_or_else(|| unknown(&segment.id, "net", &segment.b))?;
            if a.domain != b.domain {
                return Err(GraphError::DomainMismatch {
                    at: segment.id.clone(),
                    a: a.id.clone(),
                    b: b.id.clone(),
                });
            }
        }
        fn binding(value: &Binding, at: &str, refs: &BTreeSet<&str>) -> Result<(), GraphError> {
            match value {
                Binding::Ref(id) if !refs.contains(id.as_str()) => {
                    Err(unknown(at, "net or bundle", id))
                }
                Binding::Ref(_) => Ok(()),
                Binding::Array(values) => values.iter().try_for_each(|v| binding(v, at, refs)),
                Binding::Fields(fields) => fields.values().try_for_each(|v| binding(v, at, refs)),
            }
        }
        let refs = nets.keys().chain(bundles.keys()).copied().collect();
        for instance in &self.instances {
            for value in instance.io.values() {
                binding(value, &instance.path, &refs)?;
            }
        }
        for bundle in &self.bundles {
            for value in bundle.fields.values() {
                binding(value, &bundle.id, &refs)?;
            }
        }
        for face in &self.faces {
            if !bundles.contains_key(face.bundle.as_str()) {
                return Err(unknown(&face.bundle, "bundle", &face.bundle));
            }
            for connector in &face.connectors {
                if !instances.contains_key(connector.instance.as_str()) {
                    return Err(unknown(
                        &face.bundle,
                        "connector instance",
                        &connector.instance,
                    ));
                }
                if face
                    .connectors
                    .iter()
                    .any(|other| other.pinout != connector.pinout)
                {
                    return Err(invalid(
                        &face.bundle,
                        "mating connector pin allocations disagree",
                    ));
                }
                if !connector.pinout.is_empty() {
                    let fields = &bundles[face.bundle.as_str()].fields;
                    if !connector.pinout.keys().eq(fields.keys()) {
                        return Err(invalid(
                            &connector.instance,
                            "pin allocation must cover every face field",
                        ));
                    }
                    let mut used = BTreeSet::new();
                    for (field, pin) in &connector.pinout {
                        if pin.trim().is_empty() || !used.insert(pin) {
                            return Err(invalid(
                                &connector.instance,
                                "empty or duplicate physical contact",
                            ));
                        }
                        let port_id = format!("{}:face.{pin}", connector.instance);
                        let Some(port) = self.ports.iter().find(|port| port.id == port_id) else {
                            return Err(unknown(
                                &connector.instance,
                                "allocated contact",
                                &port_id,
                            ));
                        };
                        if fields[field] != Binding::Ref(port.net.clone()) {
                            return Err(invalid(
                                &port_id,
                                "allocated contact does not carry its face field",
                            ));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Compute connected components with union-find, including isolated nets.
    /// The smallest member net names each node, so unrelated nodes keep IDs.
    pub fn derive_nodes(&mut self) -> Result<(), GraphError> {
        self.validate()?;
        self.instances.sort_by(|a, b| a.path.cmp(&b.path));
        self.ports.sort_by(|a, b| a.id.cmp(&b.id));
        self.nets.sort_by(|a, b| a.id.cmp(&b.id));
        self.bundles.sort_by(|a, b| a.id.cmp(&b.id));
        self.segments.sort_by(|a, b| a.id.cmp(&b.id));
        self.faces.sort_by(|a, b| a.bundle.cmp(&b.bundle));
        self.symbols.sort_by(|a, b| a.id.cmp(&b.id));
        for face in &mut self.faces {
            face.connectors.sort_by(|a, b| a.instance.cmp(&b.instance));
        }
        let indices: BTreeMap<_, _> = self
            .nets
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id.clone(), i))
            .collect();
        let mut uf = UnionFind::new(self.nets.len());
        for segment in &self.segments {
            uf.join(indices[&segment.a], indices[&segment.b]);
        }
        for net in &mut self.nets {
            net.ports.clear();
        }
        for port in &self.ports {
            self.nets[indices[&port.net]].ports.push(port.id.clone());
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for i in 0..self.nets.len() {
            groups.entry(uf.find(i)).or_default().push(i);
        }
        self.nodes = groups
            .into_values()
            .map(|members| {
                let first = &self.nets[members[0]];
                let mut ports: Vec<_> = members
                    .iter()
                    .flat_map(|&i| self.nets[i].ports.iter().cloned())
                    .collect();
                ports.sort();
                Node {
                    id: format!("node:{}", first.id),
                    domain: first.domain,
                    nets: members.iter().map(|&i| self.nets[i].id.clone()).collect(),
                    ports,
                }
            })
            .collect();
        self.nodes.sort_by(|a, b| a.id.cmp(&b.id));
        for instance in &mut self.instances {
            let ends: BTreeSet<_> = self
                .segments
                .iter()
                .filter(|s| s.owner == instance.path)
                .flat_map(|s| [&s.a, &s.b])
                .collect();
            let ports: Vec<_> = self
                .ports
                .iter()
                .filter(|p| p.instance == instance.path)
                .collect();
            instance.edge = instance.kind == InstanceKind::Component
                && instance.declarations.is_empty()
                && !self
                    .faces
                    .iter()
                    .any(|face| face.connectors.iter().any(|c| c.instance == instance.path))
                && !ends.is_empty()
                && !ports.is_empty()
                && ports.iter().all(|p| ends.contains(&p.net));
        }
        Ok(())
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
