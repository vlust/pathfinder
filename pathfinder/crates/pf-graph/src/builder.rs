use std::collections::BTreeMap;

use crate::derive::{invalid, unknown};
use crate::*;

/// A stack of instance scopes. Failed operations leave the builder unchanged.
pub struct Builder {
    design: Design,
    stack: Vec<usize>,
    net_ordinals: BTreeMap<String, usize>,
    link_ordinals: BTreeMap<String, usize>,
}

/// Dots separate the parts of a name Pathfinder composed, so an authored dot
/// or percent sign is escaped before the parts are joined. `escape` is applied
/// per part and `unescape` reads a whole composed name back: because `%` is
/// escaped first, no `%` survives that is not the start of an escape, and one
/// left-to-right pass is exact.
pub fn escape(value: &str) -> String {
    value.replace('%', "%25").replace('.', "%2E")
}

pub fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let (decoded, width) = match rest.get(at..at + 3) {
            Some("%25") => ('%', 3),
            Some("%2E") => ('.', 3),
            // A percent sign this escaping did not write is left as it is.
            _ => ('%', 1),
        };
        out.push(decoded);
        rest = &rest[at + width..];
    }
    out.push_str(rest);
    out
}

fn name(value: &str) -> Result<(), GraphError> {
    if value.is_empty()
        || value == "."
        || value == ".."
        || value
            .chars()
            .any(|c| matches!(c, '/' | ':' | '#') || c.is_control())
    {
        return Err(invalid(
            value,
            "name must be nonempty and contain no '/', ':', '#', or control characters",
        ));
    }
    Ok(())
}

fn instance(path: String, parent: Option<String>, module: &str, kind: InstanceKind) -> Instance {
    Instance {
        path,
        parent,
        module: module.into(),
        kind,
        assembly: None,
        io: BTreeMap::new(),
        access: vec![],
        attributes: Attributes::new(),
        tag: None,
        part: None,
        doc: None,
        symbol: BTreeMap::new(),
        representations: vec![],
        mating: None,
        layout: None,
        component_type: None,
        presentation: None,
        extensions: Attributes::new(),
        requirements: vec![],
        provenance: BTreeMap::new(),
        edge: false,
    }
}

impl Builder {
    pub fn new(root: &str, module: &str) -> Result<Self, GraphError> {
        name(root)?;
        Ok(Self {
            design: Design {
                version: IR_VERSION,
                root: root.into(),
                instances: vec![instance(root.into(), None, module, InstanceKind::Module)],
                ports: vec![],
                nets: vec![],
                bundles: vec![],
                links: vec![],
                nodes: vec![],
                symbols: vec![],
                representations: vec![],
                findings: vec![],
                diagnostics: vec![],
                boundaries: Boundaries::default(),
                read: ReadModel::default(),
            },
            stack: vec![0],
            net_ordinals: BTreeMap::new(),
            link_ordinals: BTreeMap::new(),
        })
    }

    pub fn current_instance(&self) -> &Instance {
        &self.design.instances[*self.stack.last().expect("root scope is always present")]
    }

    /// Populate metadata such as io, assembly, part, and properties. Identity and
    /// hierarchy edits are checked along with all other authored records at finish.
    pub fn current_instance_mut(&mut self) -> &mut Instance {
        let index = *self.stack.last().expect("root scope is always present");
        &mut self.design.instances[index]
    }

    pub fn begin_instance(
        &mut self,
        local_name: &str,
        module: &str,
        kind: InstanceKind,
    ) -> Result<String, GraphError> {
        name(local_name)?;
        let parent = self.current_instance();
        if parent.kind != InstanceKind::Module {
            return Err(invalid(&parent.path, "components cannot contain instances"));
        }
        let path = format!("{}/{}", parent.path, local_name);
        if self.design.instances.iter().any(|i| i.path == path) {
            return Err(GraphError::Duplicate {
                kind: "instance",
                id: path,
            });
        }
        let child = instance(path.clone(), Some(parent.path.clone()), module, kind);
        self.stack.push(self.design.instances.len());
        self.design.instances.push(child);
        Ok(path)
    }

    pub fn end_instance(&mut self) -> Result<(), GraphError> {
        if self.stack.len() == 1 {
            return Err(invalid(
                &self.design.root,
                "cannot close the root scope; use finish",
            ));
        }
        self.stack.pop();
        Ok(())
    }

    /// Nets created while inside a component belong to its nearest module.
    /// Named nets have stable IDs; anonymous ordinals are local to the module.
    pub fn net(&mut self, domain: Domain, net_name: Option<&str>) -> Result<String, GraphError> {
        self.build_net(domain, net_name, None)
    }

    /// A net whose name Pathfinder composed itself, from an instance and a pin
    /// or from an io lead and a field. The parts are escaped before they are
    /// joined so that `a.b:c` and `a:b.c` cannot land on one ID — that escaping
    /// is identity, not language. The ID keeps it; the name reads back the way
    /// the author wrote it, because that is the name anyone is shown.
    pub fn composed_net(&mut self, domain: Domain, composed: &str) -> Result<String, GraphError> {
        self.build_net(domain, Some(composed), Some(&unescape(composed)))
    }

    fn build_net(
        &mut self,
        domain: Domain,
        net_name: Option<&str>,
        label: Option<&str>,
    ) -> Result<String, GraphError> {
        if let Some(value) = net_name {
            name(value)?;
        }
        let owner = self
            .stack
            .iter()
            .rev()
            .map(|&i| &self.design.instances[i])
            .find(|i| i.kind == InstanceKind::Module)
            .ok_or_else(|| invalid(&self.design.root, "no enclosing module"))?
            .path
            .clone();
        let ordinal = self.net_ordinals.get(&owner).copied().unwrap_or(0);
        let id = match net_name {
            Some(value) => format!("{owner}/net:{value}"),
            None => format!("{owner}/net#{ordinal}"),
        };
        if self.design.nets.iter().any(|n| n.id == id) {
            return Err(GraphError::Duplicate { kind: "net", id });
        }
        if net_name.is_none() {
            self.net_ordinals.insert(owner.clone(), ordinal + 1);
        }
        self.design.nets.push(Net {
            id: id.clone(),
            owner,
            domain,
            name: label.or(net_name).map(str::to_owned),
            ports: vec![],
        });
        Ok(id)
    }

    /// A port inherits the domain of its net. An unbound port can first call net.
    pub fn port(&mut self, port_name: &str, net: &str) -> Result<String, GraphError> {
        name(port_name)?;
        let owner = self.current_instance();
        if owner.kind != InstanceKind::Component {
            return Err(invalid(&owner.path, "ports belong to components"));
        }
        let id = format!("{}:{port_name}", owner.path);
        if self.design.ports.iter().any(|p| p.id == id) {
            return Err(GraphError::Duplicate { kind: "port", id });
        }
        let domain = self
            .design
            .nets
            .iter()
            .find(|n| n.id == net)
            .ok_or_else(|| unknown(&id, "net", net))?
            .domain;
        self.design.ports.push(Port {
            id: id.clone(),
            instance: owner.path.clone(),
            name: port_name.into(),
            domain,
            net: net.into(),
        });
        Ok(id)
    }

    /// Join two of the current component's own ports, named as declared. A
    /// link is the material or contact inside a part, so both ends belong to
    /// the component declaring it; a link from a port to itself or across
    /// domains joins nothing and is refused.
    pub fn link(
        &mut self,
        a: &str,
        b: &str,
        role: LinkRole,
        kind: Option<&str>,
        attrs: Attributes,
    ) -> Result<String, GraphError> {
        let owner = self.current_instance();
        if owner.kind != InstanceKind::Component {
            return Err(invalid(&owner.path, "links belong to components"));
        }
        let owner = owner.path.clone();
        if a == b {
            return Err(invalid(
                &owner,
                format!("a link joins two ports; {a} cannot be both of its ends"),
            ));
        }
        let end = |name: &str| {
            let id = format!("{owner}:{name}");
            self.design
                .ports
                .iter()
                .find(|p| p.id == id)
                .ok_or_else(|| unknown(&owner, "port", &id))
        };
        let (port_a, port_b) = (end(a)?, end(b)?);
        if port_a.domain != port_b.domain {
            return Err(GraphError::DomainMismatch {
                at: owner,
                a: port_a.id.clone(),
                b: port_b.id.clone(),
            });
        }
        let (a, b) = (port_a.id.clone(), port_b.id.clone());
        let ordinal = self.link_ordinals.entry(owner.clone()).or_default();
        let id = format!("{owner}/link#{ordinal}");
        *ordinal += 1;
        self.design.links.push(Link {
            id: id.clone(),
            component: owner,
            a,
            b,
            role,
            kind: kind.map(str::to_owned),
            attrs,
        });
        Ok(id)
    }

    pub fn bundle(
        &mut self,
        local_name: &str,
        interface: &str,
        fields: BTreeMap<String, Binding>,
    ) -> Result<String, GraphError> {
        name(local_name)?;
        let id = format!("bundle:{}:{}", self.current_instance().path, local_name);
        if self.design.bundles.iter().any(|b| b.id == id) {
            return Err(GraphError::Duplicate { kind: "bundle", id });
        }
        self.design.bundles.push(Bundle {
            id: id.clone(),
            interface: interface.into(),
            fields,
        });
        Ok(id)
    }

    /// An instance already built, by path, to add aspects that are stated
    /// after it was created, such as how a connector mates.
    pub fn instance_mut(&mut self, path: &str) -> Option<&mut Instance> {
        self.design.instances.iter_mut().find(|i| i.path == path)
    }

    /// Register a symbol definition once. Two different drawings cannot share
    /// one name: the reference on an instance would be ambiguous.
    /// Declare where the current module's `io` is physically reached; see
    /// [`AccessTarget`]. `pins` maps io fields to contact designations and may
    /// expose a subset; without it every field is matched to the one contact
    /// on its net. Returns how many access records the call produced.
    pub fn expose(
        &mut self,
        name: Option<&str>,
        io: &str,
        kind: Option<&str>,
        target: &AccessTarget,
        pins: &BTreeMap<String, String>,
    ) -> Result<usize, GraphError> {
        let module = self.current_instance();
        let found = crate::access::resolve(&self.design, module, name, io, kind, target, pins)?;
        let count = found.len();
        self.current_instance_mut().access.extend(found);
        Ok(count)
    }

    pub fn symbol(&mut self, symbol: Symbol) -> Result<(), GraphError> {
        symbol.check()?;
        match self.design.symbols.iter().find(|s| s.id == symbol.id) {
            Some(existing) if *existing == symbol => Ok(()),
            Some(_) => Err(GraphError::Duplicate {
                kind: "symbol",
                id: symbol.id,
            }),
            None => {
                self.design.symbols.push(symbol);
                Ok(())
            }
        }
    }

    /// Register a physical view definition once, on the same terms as a symbol:
    /// one ID names one drawing, so a reference on an instance is never
    /// ambiguous about which geometry it meant.
    pub fn representation(&mut self, view: Representation) -> Result<(), GraphError> {
        view.check()?;
        match self
            .design
            .representations
            .iter()
            .find(|existing| existing.id == view.id)
        {
            Some(existing) if *existing == view => Ok(()),
            Some(_) => Err(GraphError::Duplicate {
                kind: "representation",
                id: view.id,
            }),
            None => {
                self.design.representations.push(view);
                Ok(())
            }
        }
    }

    pub fn diagnostic(&mut self, diagnostic: Diagnostic) {
        self.design.diagnostics.push(diagnostic);
    }

    pub fn finish(mut self) -> Result<Design, GraphError> {
        if self.stack.len() != 1 {
            return Err(invalid(
                &self.current_instance().path,
                "unclosed instance scope",
            ));
        }
        self.design.derive_nodes()?;
        Ok(self.design)
    }
}
