//! Pathfinder's kernel: a source of truth for what connects to what, in any
//! physical domain, with the path preserved.
//!
//! This doc comment is the whole contract of the kernel. Anything that does
//! not fit in it is a library, a derivation or a consumer, and must not need
//! the kernel to change: a new record needs a reason it cannot be an aspect,
//! and a new invariant a reason it cannot be a check.
//!
//! # Four records
//!
//! A net says which ports must be one. A connection is one built span of a
//! net, between two of its ports. The first is what a schematic states; the
//! second is what a workshop builds, and the path is the connections.
//!
//! **[`Instance`].** A node of the design tree: a part or a module. Every
//! instance owns nets. A *module* also owns children and declares io; a
//! *component* also owns ports. From outside, both are a thing with ports.
//!
//! ```text
//! {"path": "plant/CAB-1/X10", "parent": "plant/CAB-1", "kind": "component",
//!  "type": "pf.Connector", "attributes": {"gender": "female"},
//!  "aspects": {"part": {…}, "mating": {…}}}
//! {"path": "plant/CAB-1", "parent": "plant", "kind": "module",
//!  "io": {"x10.loop_p": "plant/net:CAB-1.x10.loop_p"},
//!  "aspects": {"assembly": {"kind": "cabinet"}}}
//! ```
//!
//! **[`Port`].** One place on a component where a connection ends, in one
//! domain, on exactly one net owned by an ancestor module: a terminal's
//! clamp, a connector's cavity, a valve's port. "Which net is this port on"
//! is a field read.
//!
//! ```text
//! {"id": "plant/CAB-1/X10:face.1", "instance": "plant/CAB-1/X10", "name": "face.1",
//!  "domain": "electrical", "net": "plant/net:CAB-1.x10.loop_p"}
//! ```
//!
//! **[`Net`].** Ports meant to be one: an ideal junction, owned by an
//! instance, joining ports within it. A module's net joins ports of its
//! descendants, which name it: what a sheet states must be joined, or what a
//! conductor implies. A component's net joins ports of itself and names
//! them, where they are the same metal or the same volume: a terminal's two
//! sides, a connector's mating port and wire-entry port, the branches of a
//! tee. A fuse, a regulator, a relay's switch and a valve's seat join
//! nothing. A module's net may also name io fields of that module, and
//! joins them inside it, as a component's net joins its ports: a cable whose
//! two sides leave a harness, or a splice that joins a screen to its lead,
//! is on such a net, and each field still names the net it was given
//! outside.
//! One record type; the owner decides which way the reference runs.
//!
//! ```text
//! {"id": "plant/CAB-1/net:back.loop_p", "owner": "plant/CAB-1", "domain": "electrical", "name": "back.loop_p"}
//! {"id": "plant/CAB-1/X10/net:1", "owner": "plant/CAB-1/X10", "domain": "electrical", "name": "1",
//!  "ports": ["plant/CAB-1/X10:face.1", "plant/CAB-1/X10:back.1"]}
//! ```
//!
//! A net has a name and, optionally, a class: one word the kernel stores and
//! never reads (`dc24v`, `pe`) saying what the net carries. The class is
//! stated on a net type and travels with it into whichever module owns the
//! net; a net keeps the first class stated for it.
//!
//! **[`Connection`].** One built span of a net, between two of its ports,
//! owned by the module that states or derives it. It says what it is built
//! by, one word the kernel compares and never enumerates: a `conductor`, a
//! `pipe`, or `mate` for two ports that touch. A conductor's gauge,
//! colour and length are the connection's attributes, and a conductor that
//! is one of several in a cable names the cable, which is an instance: it is
//! bought, listed and routed as one thing.
//!
//! ```text
//! {"id": "plant/W-FIELD-1/connection:W1.1", "owner": "plant/W-FIELD-1",
//!  "net": "plant/net:JB-1.field.rtd1_p", "by": "conductor",
//!  "a": {"port": "plant/W-FIELD-1/X1:back.1"}, "b": {"io": "jb.rtd1_p"},
//!  "designator": "W1/1", "type": "hardware.Belden9842", "cable": "plant/W-FIELD-1/W1",
//!  "attributes": {"colour": "WHBU", "gauge": {"value": 24, "unit": "AWG"}}}
//! ```
//!
//! An end is a port on the net, an io field of the owner that names the net
//! (a flying lead: where it lands outside is derived, as a border is), or
//! free. A free end lands nowhere: a screen cut back at the field end, a
//! conductor parked. A connection with a free end joins nothing. A
//! conductor with both ends free joins nothing at all and is no connection;
//! its cable's record lists it.
//!
//! Beside the records, a [`Design`] carries one table of the library types
//! its instances and connections reference by name, written once per type:
//! port table, attribute schema, datasheet. The kernel stores it unread, so
//! that `design.json` is self-contained for consumers that cannot load
//! Starlark.
//!
//! # Five invariants
//!
//! [`Design::validate`] checks these on every evaluated and every loaded
//! design. A design that breaks one does not exist.
//!
//! 1. Instance paths form a tree rooted at a module. A component has no
//!    children; a module has no ports.
//! 2. A net's ports all lie within its owner: ports of the owner itself, or
//!    of its descendants. A net never mixes domains. The io fields a net
//!    names are fields of its owner, a module, in the net's domain.
//! 3. A port names exactly one net, owned by an ancestor module, and is named
//!    by at most one net owned by its own component.
//! 4. A module's io fields name nets owned by the module or by an ancestor.
//!    A field is the module's name for a net and no place to land: two
//!    fields may name one net, as two ports may be on one.
//! 5. A connection belongs to one module and names one net, owned by that
//!    module or an ancestor. Each end is a port on that net within the owner,
//!    an io field of the owner that names that net or that the net names, or
//!    free; at most one end is free, and the two ends differ. A cable it
//!    names is a component within the owner.
//!
//! Nothing else is an invariant. Whether a net is built, whether a conductor
//! fits a port, whether two housings mate, whether a cable reaches: those
//! are checks, an optional layer outside the kernel. A check produces a
//! finding and never stops a build.
//!
//! # Derived, never stored as truth
//!
//! **Nodes** ([`Node`]). Ports joined transitively through nets: what is
//! one piece of metal or one connected volume. The node is the only thing
//! derived from joining; nothing splits it again. Every net is
//! followed, whoever owns it, and a module's net that names io fields joins
//! the nets those fields name. A connection never changes a node: both its
//! ends are on one net already.
//!
//! The design never knows what state a part is in. A relay's switching
//! ports and a valve's seat join nothing: a trace stops at them, and whether one is
//! normally open or closed is a plain attribute of its type, for a
//! simulation to read.
//!
//! **Borders** ([`Boundary`]). For each io field of a module: the ports on
//! that net inside the module, and the ports on it outside; a net that
//! names an io field whose net that is counts with it, on whichever side its
//! ports are. Where a module is reached is derived, never declared. Which of several inside ports is
//! the plug is a judgement a library makes from the mating aspect.
//!
//! Both are recomputed on every build ([`Design::derive`]) and ignored when a
//! saved design is loaded.
//!
//! # Attribute sources
//!
//! An instance's attributes are one flat map of values, and so are a
//! connection's. A value has a source ([`Provenance`]):
//!
//! | Source | Meaning | Example |
//! |---|---|---|
//! | authored | written in the sheet; a constraint when another source exists | `length = mm(320)` |
//! | derived | computed by a named tool from the design | a cabinet's estimated conductor length |
//! | input | supplied to the evaluation from outside | a parameter database, an as-built record |
//!
//! Resolution is authored, else input, else derived; a disagreement is a
//! finding. The kernel records the source per attribute and resolves
//! nothing itself. Starlark is hermetic, so an input reaches the evaluation
//! as a file passed to the build, never by a query from inside a sheet. A
//! record a tool made says so with an `origin` (`{"origin": "derived",
//! "tool": "pf-wiring"}`), and [`Design::clear_derived`] forgets a tool's
//! records with its values.
//!
//! # Aspects
//!
//! Everything that is not connectivity is an aspect: typed data under a
//! name, attached to an instance or a connection, stored by the kernel
//! unread. The kernel checks that an aspect name is one of [`ASPECTS`] or
//! namespaced (`library.name`), and nothing about its contents. The crate
//! that owns an aspect defines its Rust type, parses it, and fails loudly on
//! what it does not understand. Kinds and domains are such words: the kernel
//! compares them for equality and never enumerates them.
//!
//! How an end is finished (a ferrule, a crimp) is not connectivity: it is
//! the connection's `terminations` aspect, by end, never an instance. An
//! instance is something with ports of its own, or something bought, traced
//! or tested as one thing; a line on a bill of materials alone does not
//! make one.
//!
//! # Simulation is a consumer
//!
//! A model is an aspect on any instance: what to put in place of everything
//! inside it, attached to its ports. A simulation chooses per instance
//! whether to use the model or descend into the children; an instance with
//! neither is ideal, and its nets are shorts. The kernel knows none of this.
//!
//! # Not in the kernel
//!
//! Links and roles, declared access, mating tables, layout, placements and
//! routes, symbols and drawings, overlays, check engines, and io aliases
//! (two fields on one net). Each was in an earlier draft and no design
//! needed it.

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

/// The IR shape this crate reads and writes. A saved design of an earlier
/// version has to be rebuilt from its source: version 2 made every wire a
/// component with a net of its own at each end.
pub const IR_VERSION: u32 = 3;

/// Aspect names the kernel knows. Any other aspect needs a namespaced key,
/// `library.name`, so it says which library owns it. Contents are never read.
pub const ASPECTS: [&str; 15] = [
    "part",
    "assembly",
    "mating",
    "presentation",
    "model",
    "device",
    "requirements",
    "wiring",
    "realized",
    "terminations",
    "layout",
    "functions",
    "footprint",
    "solid",
    "mount",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum InstanceKind {
    Module,
    Component,
}

/// Where an attribute value came from, when it was not written in the sheet.
/// An attribute with no entry is authored. The kernel records the source and
/// resolves nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "origin", rename_all = "lowercase", deny_unknown_fields)]
pub enum Provenance {
    /// Supplied to the evaluation from outside the source.
    Input { source: String },
    /// Computed by a named tool from the design.
    Derived { tool: String },
}

/// A node of the design tree. Every instance owns nets. A module also owns
/// children and declares io; a component also owns ports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Instance {
    pub path: String,
    pub parent: Option<String>,
    pub kind: InstanceKind,
    /// A library record in the design's `types` table, by name.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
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
    #[ts(optional)]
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
        derive_value(
            &mut self.attributes,
            &mut self.provenance,
            attribute,
            value,
            tool,
        )
    }

    /// The last part of the path: the name the parent gave this instance.
    pub fn name(&self) -> &str {
        self.path.rsplit_once('/').map_or(&self.path, |(_, n)| n)
    }
}

/// One place on a component where a connection ends, in one domain, on
/// exactly one net owned by an ancestor module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Port {
    pub id: String,
    pub instance: String,
    pub name: String,
    pub domain: String,
    pub net: String,
}

/// An ideal junction of ports within its owner. A module's net is named by
/// the ports on it and may name io fields of the module; a component's net
/// names its own ports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Net {
    pub id: String,
    pub owner: String,
    pub domain: String,
    /// What the net carries, as a word the kernel stores and never reads:
    /// `dc24v`, `pe`. It travels with the net's type into whichever module
    /// owns the net, as the domain does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub class: Option<String>,
    pub name: String,
    /// Where the net came from, when the source did not write it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub origin: Option<Provenance>,
    /// The owner's own ports this net joins, when the owner is a component.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<String>,
    /// The owner's io fields this net joins inside it, when the owner is a
    /// module: what a cable's conductor or a splice inside reaches at each of
    /// those doors. Each field still names the net it was given outside.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub io: Vec<String>,
}

/// Resolution is authored, else input, else derived: a tool's value is
/// written only where no other source wrote one.
fn derive_value(
    attributes: &mut Attributes,
    provenance: &mut BTreeMap<String, Provenance>,
    attribute: &str,
    value: Value,
    tool: &str,
) -> bool {
    let derived = Provenance::Derived { tool: tool.into() };
    if attributes.contains_key(attribute) && provenance.get(attribute) != Some(&derived) {
        return false;
    }
    attributes.insert(attribute.into(), value);
    provenance.insert(attribute.into(), derived);
    true
}

/// One end of a connection.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "ConnectionEnd")]
#[serde(rename_all = "lowercase")]
pub enum End {
    /// A port on the connection's net, by its id.
    Port(String),
    /// An io field of the connection's owner that names the net: a flying
    /// lead, landing wherever the net is reached outside the owner.
    Io(String),
    /// Nowhere: a screen cut back, a conductor parked.
    Free,
}

impl End {
    /// The port this end is on, if it is on one.
    pub fn port(&self) -> Option<&str> {
        match self {
            End::Port(id) => Some(id),
            _ => None,
        }
    }
}

/// One built span of a net, between two of its ports: a conductor, a pipe,
/// or two ports that touch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Connection {
    /// The owner's path, `/connection:`, and a name unique in the owner.
    pub id: String,
    /// The module that states it, or that a tool derived it in.
    pub owner: String,
    /// The net it builds.
    pub net: String,
    pub a: End,
    pub b: End,
    /// What builds it, one word the kernel compares and never enumerates:
    /// `conductor`, `pipe`, `mate`.
    pub by: String,
    /// What is printed on it, when anything is: `W1/1`, `L-001`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub designator: Option<String>,
    /// A library record in the design's `types` table, by name.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ty: Option<String>,
    /// The instance it is one of several in, a cable, by path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cable: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attributes: Attributes,
    /// The source of each attribute that was not authored.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub provenance: BTreeMap<String, Provenance>,
    /// Everything that is not connectivity, under the name of its owner.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub aspects: BTreeMap<String, Value>,
    /// Where it came from, when the source did not write it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub origin: Option<Provenance>,
}

impl Connection {
    /// A connection of `owner` named `name`, building `net` by `by`.
    pub fn new(owner: &str, name: &str, net: &str, by: &str, a: End, b: End) -> Self {
        Self {
            id: format!("{owner}/connection:{name}"),
            owner: owner.into(),
            net: net.into(),
            a,
            b,
            by: by.into(),
            designator: None,
            ty: None,
            cable: None,
            attributes: Attributes::new(),
            provenance: BTreeMap::new(),
            aspects: BTreeMap::new(),
            origin: None,
        }
    }

    /// The name its owner gave it: what follows `/connection:`.
    pub fn name(&self) -> &str {
        self.id
            .rsplit_once("/connection:")
            .map_or(&self.id, |(_, n)| n)
    }

    /// The two ends, a first.
    pub fn ends(&self) -> [&End; 2] {
        [&self.a, &self.b]
    }

    /// Record a value a tool computed, as [`Instance::derive`] does.
    pub fn derive(&mut self, attribute: &str, value: Value, tool: &str) -> bool {
        derive_value(
            &mut self.attributes,
            &mut self.provenance,
            attribute,
            value,
            tool,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Design {
    pub version: u32,
    pub root: String,
    pub instances: Vec<Instance>,
    pub ports: Vec<Port>,
    pub nets: Vec<Net>,
    /// The built spans of the nets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub connections: Vec<Connection>,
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
            connections: vec![],
            types: BTreeMap::new(),
        }
    }

    /// Order every record by its identity, so two builds of one source are
    /// the same file.
    pub fn canonicalize(&mut self) {
        self.instances.sort_by(|a, b| a.path.cmp(&b.path));
        self.ports.sort_by(|a, b| a.id.cmp(&b.id));
        self.nets.sort_by(|a, b| a.id.cmp(&b.id));
        self.connections.sort_by(|a, b| a.id.cmp(&b.id));
    }

    /// Forget everything `tool` derived, before it derives it again: its
    /// values, and the instances, nets and connections it made, with what
    /// they own. A saved design carries them, and a tool's answer is never
    /// its own input.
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
        self.connections
            .retain(|c| !gone(&c.owner) && !by(&c.origin));
        let forget = |attributes: &mut Attributes,
                      provenance: &mut BTreeMap<String, Provenance>| {
            provenance.retain(|attribute, source| {
                let stale = matches!(source, Provenance::Derived { tool: by } if by == tool);
                if stale {
                    attributes.remove(attribute);
                }
                !stale
            });
        };
        for instance in &mut self.instances {
            forget(&mut instance.attributes, &mut instance.provenance);
        }
        for connection in &mut self.connections {
            forget(&mut connection.attributes, &mut connection.provenance);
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

/// A name usable as one part of an identity: an instance, a port, a net or
/// a connection.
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
