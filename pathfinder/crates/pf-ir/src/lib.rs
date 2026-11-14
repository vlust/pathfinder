//! Pathfinder's kernel, version 2: three records, four invariants, and the
//! two derivations every consumer shares. docs/v2/kernel.md is the contract;
//! anything that does not fit there is a library, a derivation or a consumer.

mod derive;
mod diff;
mod validate;

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use derive::{Boundary, Derived, Node};
pub use diff::{diff, Changes, DesignDiff};

pub type Attributes = BTreeMap<String, Value>;

/// The IR shape this crate reads and writes. A saved version 1 design has to
/// be rebuilt from its source.
pub const IR_VERSION: u32 = 2;

/// Aspect names the kernel knows. Any other aspect needs a namespaced key,
/// `library.name`, so it says which library owns it. Contents are never read.
pub const ASPECTS: [&str; 12] = [
    "part",
    "assembly",
    "conductor",
    "mating",
    "presentation",
    "model",
    "device",
    "requirements",
    "wiring",
    "realized",
    "terminations",
    "layout",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstanceKind {
    Module,
    Component,
}

/// Where an attribute value came from, when it was not written in the sheet.
/// An attribute with no entry is authored. The kernel records the source and
/// resolves nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "origin", rename_all = "lowercase", deny_unknown_fields)]
pub enum Provenance {
    /// Supplied to the evaluation from outside the source.
    Input { source: String },
    /// Computed by a named tool from the design.
    Derived { tool: String },
}

/// A node of the design tree. Every instance owns nets. A module also owns
/// children and declares io; a component also owns ports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub path: String,
    pub parent: Option<String>,
    pub kind: InstanceKind,
    /// A library record in the design's `types` table, by name.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub ty: Option<String>,
    /// A module's io: field path to the net it names.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub io: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attributes: Attributes,
    /// The source of each attribute that was not authored.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub provenance: BTreeMap<String, Provenance>,
    /// Everything that is not connectivity, under the name of its owner.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub aspects: BTreeMap<String, Value>,
    /// Where the instance came from, when the source did not write it: a
    /// tool that derived it, or an input that supplied it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Provenance>,
}

impl Instance {
    pub fn new(path: impl Into<String>, parent: Option<&str>, kind: InstanceKind) -> Self {
        Self {
            path: path.into(),
            parent: parent.map(str::to_owned),
            kind,
            ty: None,
            io: BTreeMap::new(),
            attributes: Attributes::new(),
            provenance: BTreeMap::new(),
            aspects: BTreeMap::new(),
            origin: None,
        }
    }

    /// Record a value a tool computed, with the tool as its source. A value
    /// that was authored or supplied as input stands, and the tool's is not
    /// written: resolution is authored, else input, else derived. Says
    /// whether it was written.
    pub fn derive(&mut self, attribute: &str, value: Value, tool: &str) -> bool {
        let derived = Provenance::Derived { tool: tool.into() };
        if self.attributes.contains_key(attribute)
            && self.provenance.get(attribute) != Some(&derived)
        {
            return false;
        }
        self.attributes.insert(attribute.into(), value);
        self.provenance.insert(attribute.into(), derived);
        true
    }

    /// The last part of the path: the name the parent gave this instance.
    pub fn name(&self) -> &str {
        self.path.rsplit_once('/').map_or(&self.path, |(_, n)| n)
    }
}

/// One contact of a component, in one domain, on exactly one net owned by an
/// ancestor module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    pub id: String,
    pub instance: String,
    pub name: String,
    pub domain: String,
    pub net: String,
}

/// An ideal junction of ports within its owner. A module's net is named by
/// the ports on it; a component's net names its own ports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Net {
    pub id: String,
    pub owner: String,
    pub domain: String,
    /// What the net carries, as a word the kernel stores and never reads:
    /// `dc24v`, `pe`. It travels with the net's type into whichever module
    /// owns the net, as the domain does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    pub name: String,
    /// Where the net came from, when the source did not write it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Provenance>,
    /// The owner's own ports this net joins, when the owner is a component.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<String>,
    /// Reserved: a condition under which this net exists. Version 2 rejects
    /// a net that has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Design {
    pub version: u32,
    pub root: String,
    pub instances: Vec<Instance>,
    pub ports: Vec<Port>,
    pub nets: Vec<Net>,
    /// The library records instances reference by name, written once per
    /// type and stored unread.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub types: BTreeMap<String, Value>,
}

impl Design {
    pub fn new(root: impl Into<String>) -> Self {
        let root = root.into();
        Self {
            version: IR_VERSION,
            instances: vec![Instance::new(root.clone(), None, InstanceKind::Module)],
            root,
            ports: vec![],
            nets: vec![],
            types: BTreeMap::new(),
        }
    }

    /// Order every record by its identity, so two builds of one source are
    /// the same file.
    pub fn canonicalize(&mut self) {
        self.instances.sort_by(|a, b| a.path.cmp(&b.path));
        self.ports.sort_by(|a, b| a.id.cmp(&b.id));
        self.nets.sort_by(|a, b| a.id.cmp(&b.id));
    }

    /// Forget everything `tool` derived, before it derives it again: its
    /// values, and the instances and nets it made, with what they own. A
    /// saved design carries them, and a tool's answer is never its own input.
    /// A tool that rewrote what the source wrote, rather than adding to it,
    /// keeps what it replaced and puts it back itself.
    pub fn clear_derived(&mut self, tool: &str) {
        let by = |origin: &Option<Provenance>| matches!(origin, Some(Provenance::Derived { tool: t }) if t == tool);
        let made: Vec<String> = (self.instances.iter())
            .filter(|i| by(&i.origin))
            .map(|i| i.path.clone())
            .collect();
        let gone = |path: &str| made.iter().any(|root| within(path, root));
        self.instances.retain(|i| !gone(&i.path));
        self.ports.retain(|p| !gone(&p.instance));
        self.nets.retain(|n| !gone(&n.owner) && !by(&n.origin));
        for instance in &mut self.instances {
            let attributes = &mut instance.attributes;
            instance.provenance.retain(|attribute, source| {
                let stale = matches!(source, Provenance::Derived { tool: by } if by == tool);
                if stale {
                    attributes.remove(attribute);
                }
                !stale
            });
        }
    }

    /// One instance by path, found by scanning. Anything that asks more than
    /// once takes [`Design::index`] and asks that.
    pub fn instance(&self, path: &str) -> Option<&Instance> {
        self.instances.iter().find(|i| i.path == path)
    }

    /// The design's instances by path, built once. The records are plain
    /// public vectors that a producer edits freely, so the index is a
    /// borrowed view made when it is wanted and never a cache kept inside
    /// the design, which an edit would leave stale.
    pub fn index(&self) -> Index<'_> {
        let mut instances = HashMap::with_capacity(self.instances.len());
        for instance in &self.instances {
            // The first of two instances under one path, as a scan finds it.
            // Validation is what refuses the second.
            instances.entry(instance.path.as_str()).or_insert(instance);
        }
        Index {
            design: self,
            instances,
        }
    }
}

/// A design with its instances indexed by path. See [`Design::index`].
#[derive(Debug, Clone)]
pub struct Index<'a> {
    design: &'a Design,
    instances: HashMap<&'a str, &'a Instance>,
}

impl<'a> Index<'a> {
    pub fn design(&self) -> &'a Design {
        self.design
    }

    pub fn instance(&self, path: &str) -> Option<&'a Instance> {
        self.instances.get(path).copied()
    }

    /// Whether `path` names an instance of `kind`.
    pub fn is(&self, path: &str, kind: InstanceKind) -> bool {
        self.instance(path).is_some_and(|i| i.kind == kind)
    }
}

/// Whether `path` is `owner` itself or one of its descendants.
pub fn within(path: &str, owner: &str) -> bool {
    path.strip_prefix(owner)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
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

/// A name usable as one part of an identity: an instance, a port or a net.
pub fn valid_name(value: &str) -> bool {
    !(value.is_empty()
        || value == "."
        || value == ".."
        || value
            .chars()
            .any(|c| matches!(c, '/' | ':' | '#') || c.is_control()))
}

/// A design that breaks an invariant does not exist; this says which, where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrError {
    pub at: String,
    pub message: String,
}

impl IrError {
    pub(crate) fn new(at: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            at: at.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for IrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.at, self.message)
    }
}

impl std::error::Error for IrError {}
