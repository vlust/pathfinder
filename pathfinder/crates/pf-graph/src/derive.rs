use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::{
    Binding, Design, InstanceKind, Layout, Node, Representation, Shape, Symbol, IR_VERSION,
};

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

impl Representation {
    /// Check a physical view as geometry and as a set of contact bindings.
    /// Whether the contacts it names exist is the design's question, not the
    /// view's: a definition is checked here, its use where it is attached.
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
                "representation ID must be 1 to 64 characters of letters, digits, '.', '-', or '_'",
            ));
        }
        if self.label.trim().is_empty() || self.label.len() > 64 {
            return Err(invalid(at, "a view needs a label of 1 to 64 characters"));
        }
        // A drawing with no stated unit cannot be measured against a contact
        // specified in one, so the unit is required rather than assumed.
        if self.units != "mm" {
            return Err(invalid(
                at,
                format!(
                    "unsupported view units {:?}; only \"mm\" is supported",
                    self.units
                ),
            ));
        }
        for (label, value) in [("width", self.width), ("height", self.height)] {
            if !value.is_finite() || value <= 0.0 || value > 2000.0 {
                return Err(invalid(at, format!("view {label} must be 0 to 2000 mm")));
            }
        }
        if self.draw.is_empty() || self.draw.len() > 256 {
            return Err(invalid(at, "a view needs 1 to 256 drawn paths"));
        }
        for stroke in &self.draw {
            path_data(&stroke.d, at)?;
        }
        let inside = |x: f64, y: f64| {
            x.is_finite()
                && y.is_finite()
                && (0.0..=self.width).contains(&x)
                && (0.0..=self.height).contains(&y)
        };
        let mut seen = BTreeSet::new();
        if self.landmarks.len() > 32 {
            return Err(invalid(at, "a view may name at most 32 landmarks"));
        }
        for landmark in &self.landmarks {
            if landmark.id.is_empty() || landmark.label.trim().is_empty() {
                return Err(invalid(at, "a landmark needs an ID and a label"));
            }
            if !seen.insert(("landmark", landmark.id.as_str())) {
                return Err(GraphError::Duplicate {
                    kind: "landmark",
                    id: format!("{at}#{}", landmark.id),
                });
            }
            if !inside(landmark.at[0], landmark.at[1]) {
                return Err(invalid(
                    at,
                    format!("landmark {} lies outside the view", landmark.id),
                ));
            }
        }
        if self.regions.len() > 256 {
            return Err(invalid(at, "a view may declare at most 256 pin regions"));
        }
        for region in &self.regions {
            if region.id.is_empty() || region.contact.is_empty() {
                return Err(invalid(at, "a pin region needs an ID and a contact"));
            }
            if !seen.insert(("region", region.id.as_str())) {
                return Err(GraphError::Duplicate {
                    kind: "pin region",
                    id: format!("{at}#{}", region.id),
                });
            }
            // A region reaching past the drawing is a region nobody can click.
            let fits = match region.shape {
                Shape::Circle { cx, cy, r } => {
                    r.is_finite() && r > 0.0 && inside(cx - r, cy - r) && inside(cx + r, cy + r)
                }
                Shape::Rect {
                    x,
                    y,
                    width,
                    height,
                } => {
                    width.is_finite()
                        && height.is_finite()
                        && width > 0.0
                        && height > 0.0
                        && inside(x, y)
                        && inside(x + width, y + height)
                }
            };
            if !fits {
                return Err(invalid(
                    at,
                    format!(
                        "pin region {} must be a positive shape inside the view's own {} by {} mm area",
                        region.id, self.width, self.height
                    ),
                ));
            }
        }
        Ok(())
    }
}

impl Layout {
    /// Check a layout as a drawing and as a route graph. Whether the instances
    /// it places belong to this assembly is the design's question, checked
    /// where the layout is attached; everything self-contained is checked here.
    pub fn check(&self, at: &str) -> Result<(), GraphError> {
        // A route dimension with no stated unit cannot be compared with a cut
        // length stated in one, so the unit is required rather than assumed.
        if self.units != "mm" {
            return Err(invalid(
                at,
                format!(
                    "unsupported route units {:?}; only \"mm\" is supported",
                    self.units
                ),
            ));
        }
        let finite = |[x, y]: [f64; 2]| {
            x.is_finite() && y.is_finite() && x.abs() <= 100_000.0 && y.abs() <= 100_000.0
        };
        let mut points: BTreeSet<&str> = BTreeSet::new();
        for placement in &self.placements {
            if placement.instance.is_empty() {
                return Err(invalid(at, "a placement needs the instance it places"));
            }
            if !points.insert(placement.instance.as_str()) {
                return Err(GraphError::Duplicate {
                    kind: "placement",
                    id: format!("{at}#{}", placement.instance),
                });
            }
            if !finite(placement.at) {
                return Err(invalid(
                    at,
                    format!("{} is placed outside the drawing", placement.instance),
                ));
            }
            if !placement.rotation.is_finite()
                || placement.rotation < 0.0
                || placement.rotation >= 360.0
            {
                return Err(invalid(
                    at,
                    format!(
                        "{} is rotated {} degrees; a rotation is 0 up to 360",
                        placement.instance, placement.rotation
                    ),
                ));
            }
        }
        for branch in &self.branches {
            if branch.id.is_empty() {
                return Err(invalid(at, "a branch point needs an ID"));
            }
            // A branch ID and an instance path share one namespace because a
            // route section names either at each end.
            if !points.insert(branch.id.as_str()) {
                return Err(GraphError::Duplicate {
                    kind: "route point",
                    id: format!("{at}#{}", branch.id),
                });
            }
            if !finite(branch.at) {
                return Err(invalid(
                    at,
                    format!("branch {} lies outside the drawing", branch.id),
                ));
            }
        }
        let mut ids = BTreeSet::new();
        for section in &self.sections {
            if section.id.is_empty() {
                return Err(invalid(at, "a route section needs an ID"));
            }
            if !ids.insert(section.id.as_str()) {
                return Err(GraphError::Duplicate {
                    kind: "route section",
                    id: format!("{at}#{}", section.id),
                });
            }
            if section.a == section.b {
                return Err(invalid(
                    at,
                    format!(
                        "route section {} starts and ends at {}",
                        section.id, section.a
                    ),
                ));
            }
            for end in [&section.a, &section.b] {
                if !points.contains(end.as_str()) {
                    return Err(unknown(at, "route point", end));
                }
            }
            if let Some(length) = &section.length {
                if length.unit != self.units {
                    return Err(invalid(
                        at,
                        format!(
                            "route section {} is {} {} in a layout declared in {}",
                            section.id, length.value, length.unit, self.units
                        ),
                    ));
                }
                if !length.value.is_finite() || length.value <= 0.0 {
                    return Err(invalid(
                        at,
                        format!("route section {} needs a positive length", section.id),
                    ));
                }
            }
            let mut carried = BTreeSet::new();
            for instance in &section.carries {
                if !carried.insert(instance.as_str()) {
                    return Err(invalid(
                        at,
                        format!("route section {} carries {instance} twice", section.id),
                    ));
                }
            }
        }
        Ok(())
    }
}

impl Design {
    /// Validate authored records. Derived nodes, net port lists, and edge markers
    /// are rebuilt by `derive_nodes`, never treated as the source of truth.
    pub fn validate(&self) -> Result<(), GraphError> {
        if self.version != IR_VERSION {
            return Err(invalid(
                &self.root,
                format!(
                    "unsupported IR version {}; this build reads version {IR_VERSION}, so rebuild the design from its source",
                    self.version
                ),
            ));
        }
        let instances = index(&self.instances, "instance", |x| &x.path)?;
        let nets = index(&self.nets, "net", |x| &x.id)?;
        let bundles = index(&self.bundles, "bundle", |x| &x.id)?;
        let ports = index(&self.ports, "port", |x| &x.id)?;
        index(&self.links, "link", |x| &x.id)?;
        index(&self.faces, "face", |x| &x.bundle)?;
        let symbols = index(&self.symbols, "symbol", |x| &x.id)?;
        for symbol in &self.symbols {
            symbol.check()?;
        }
        let views = index(&self.representations, "representation", |x| &x.id)?;
        for view in &self.representations {
            view.check()?;
        }
        // A contact a view points at has to be a contact the component has.
        // Saved graphs reach the viewer without passing the evaluator, so the
        // binding is checked again here rather than trusted.
        let mut contacts: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for port in &self.ports {
            contacts
                .entry(port.instance.as_str())
                .or_default()
                .insert(port.name.as_str());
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
            // Where hardware sits and how it is routed is assembly data: a
            // component is placed in a loom, it does not contain one.
            if let Some(layout) = &instance.layout {
                if instance.assembly.is_none() {
                    return Err(invalid(
                        &instance.path,
                        "a physical layout belongs to an assembly",
                    ));
                }
                layout.check(&instance.path)?;
                let inside = |path: &str| {
                    path.starts_with(&format!("{}/", instance.path)) && instances.contains_key(path)
                };
                for placement in &layout.placements {
                    if !inside(&placement.instance) {
                        return Err(invalid(
                            &instance.path,
                            format!(
                                "{} places {}, which is not hardware inside it",
                                instance.path, placement.instance
                            ),
                        ));
                    }
                }
                for section in &layout.sections {
                    for carried in &section.carries {
                        if !inside(carried) {
                            return Err(invalid(
                                &instance.path,
                                format!(
                                    "route section {} carries {carried}, which is not hardware inside {}",
                                    section.id, instance.path
                                ),
                            ));
                        }
                    }
                }
            }
            if instance.kind == InstanceKind::Module && !instance.representations.is_empty() {
                return Err(invalid(
                    &instance.path,
                    "physical views belong to components, not modules",
                ));
            }
            // A cavity is housing geometry and a port is an electrical
            // connection; the termination record is the only thing that
            // crosses between them, so it is the only one checked against pins.
            if let Some(mating) = &instance.mating {
                let known = contacts.get(instance.path.as_str());
                for (cavity, port) in &mating.terminations {
                    if !mating.cavities.contains(cavity) {
                        return Err(invalid(
                            &instance.path,
                            format!("a termination names cavity {cavity}, which this housing does not have"),
                        ));
                    }
                    if !known.is_some_and(|names| names.contains(port.as_str())) {
                        return Err(invalid(
                            &instance.path,
                            format!("cavity {cavity} terminates at {port:?}, which this component does not have"),
                        ));
                    }
                }
                for cavity in mating.contacts.keys().chain(mating.correspondence.keys()) {
                    if !mating.cavities.contains(cavity) {
                        return Err(invalid(
                            &instance.path,
                            format!(
                                "{} refers to cavity {cavity}, which it does not have",
                                mating.id()
                            ),
                        ));
                    }
                }
                if mating.cavities.is_empty() {
                    return Err(invalid(
                        &instance.path,
                        "a mating interface needs its cavity list",
                    ));
                }
            }
            for id in &instance.representations {
                let view = views
                    .get(id.as_str())
                    .ok_or_else(|| unknown(&instance.path, "representation", id))?;
                let known = contacts.get(instance.path.as_str());
                for region in &view.regions {
                    if !known.is_some_and(|names| names.contains(region.contact.as_str())) {
                        return Err(invalid(
                            &instance.path,
                            format!(
                                "{} binds pin region {} to contact {:?}, which this component does not have",
                                view.id, region.id, region.contact
                            ),
                        ));
                    }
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
        // A link is inside one component: both of its ends are that
        // component's own ports, they are two different ports, and they are in
        // one domain. Anything else would join things no part joins.
        for link in &self.links {
            let owner = instances
                .get(link.component.as_str())
                .ok_or_else(|| unknown(&link.id, "component", &link.component))?;
            if owner.kind != InstanceKind::Component {
                return Err(invalid(&link.id, "links belong to components"));
            }
            if link.a == link.b {
                return Err(invalid(&link.id, "a link joins two different ports"));
            }
            let mut ends = vec![];
            for end in [&link.a, &link.b] {
                let port = ports
                    .get(end.as_str())
                    .ok_or_else(|| unknown(&link.id, "port", end))?;
                if port.instance != link.component {
                    return Err(invalid(
                        &link.id,
                        format!("{end} is not a port of {}", link.component),
                    ));
                }
                ends.push(port);
            }
            if ends[0].domain != ends[1].domain {
                return Err(GraphError::DomainMismatch {
                    at: link.id.clone(),
                    a: link.a.clone(),
                    b: link.b.clone(),
                });
            }
            if link
                .kind
                .as_deref()
                .is_some_and(|kind| kind.trim().is_empty())
            {
                return Err(invalid(&link.id, "a link kind, when given, is not blank"));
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
        self.validate_endpoints()?;
        Ok(())
    }

    /// Compute connected components with union-find, including isolated nets.
    /// The smallest member net names each node, so unrelated nodes keep IDs.
    pub fn derive_nodes(&mut self) -> Result<(), GraphError> {
        self.validate()?;
        // Generic connector findings are rebuilt here with the nodes. Domain
        // engines such as pf-harness add their findings in application
        // orchestration after the canonical graph has been derived.
        self.review();
        self.instances.sort_by(|a, b| a.path.cmp(&b.path));
        self.ports.sort_by(|a, b| a.id.cmp(&b.id));
        self.nets.sort_by(|a, b| a.id.cmp(&b.id));
        self.bundles.sort_by(|a, b| a.id.cmp(&b.id));
        self.links.sort_by(|a, b| a.id.cmp(&b.id));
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
        let port_nets: BTreeMap<&str, &str> = self
            .ports
            .iter()
            .map(|p| (p.id.as_str(), p.net.as_str()))
            .collect();
        let mut uf = UnionFind::new(self.nets.len());
        for link in &self.links {
            uf.join(
                indices[port_nets[link.a.as_str()]],
                indices[port_nets[link.b.as_str()]],
            );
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
        // A component whose every port is the end of one of its own links is
        // nothing but those links, so it can be drawn as an edge. A connector
        // is a place two harnesses meet, however it is built inside.
        for instance in &mut self.instances {
            let ends: BTreeSet<&str> = self
                .links
                .iter()
                .filter(|l| l.component == instance.path)
                .flat_map(|l| [l.a.as_str(), l.b.as_str()])
                .collect();
            let ports: Vec<_> = self
                .ports
                .iter()
                .filter(|p| p.instance == instance.path)
                .collect();
            instance.edge = instance.kind == InstanceKind::Component
                && !self
                    .faces
                    .iter()
                    .any(|face| face.connectors.iter().any(|c| c.instance == instance.path))
                && !ends.is_empty()
                && !ports.is_empty()
                && ports.iter().all(|p| ends.contains(p.id.as_str()));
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
