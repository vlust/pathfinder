use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type Attributes = BTreeMap<String, Value>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Domain {
    Electrical,
    Fluidic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstanceKind {
    Module,
    Component,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssemblyKind {
    Board,
    Cabinet,
    Harness,
    Skid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assembly {
    pub kind: AssemblyKind,
    #[serde(default)]
    pub attrs: Attributes,
}

/// Part fields stay open: purchased parts and generic cable specs differ.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Part {
    #[serde(flatten)]
    pub attrs: Attributes,
}

/// How a symbol path is painted. Symbols are line art in the viewer's own
/// palette; authors choose emphasis, never a colour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fill {
    #[default]
    None,
    Surface,
    Ink,
}

impl Fill {
    fn is_none(&self) -> bool {
        matches!(self, Fill::None)
    }
}

/// One stroked path in a symbol's own coordinate space.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub d: String,
    #[serde(default, skip_serializing_if = "Fill::is_none")]
    pub fill: Fill,
}

/// A drawn representation of an instance. Geometry is presentation only: it
/// never implies continuity, flow, or behaviour. An anchor names a point where
/// a connection reaches the drawing; the instance binds it to a real pin or io
/// field, and the viewer falls back to a labelled box when a binding is
/// missing. Anchors belong on the symbol's border so a contact and its label
/// have room outside the body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Symbol {
    pub id: String,
    pub width: f64,
    pub height: f64,
    pub draw: Vec<Stroke>,
    pub anchors: BTreeMap<String, [f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
}

/// An instance's use of a symbol: which one, and which contact each anchor
/// reaches. An anchor with no entry binds to the contact of the same name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SymbolRef {
    pub name: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub anchors: BTreeMap<String, String>,
}

/// A reference is a net ID or bundle ID; arrays and nested fields support interfaces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Binding {
    Ref(String),
    Array(Vec<Binding>),
    Fields(BTreeMap<String, Binding>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub path: String,
    pub parent: Option<String>,
    pub module: String,
    pub kind: InstanceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assembly: Option<Assembly>,
    #[serde(default)]
    pub io: BTreeMap<String, Binding>,
    #[serde(default)]
    pub config: Attributes,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub part: Option<Part>,
    /// Authored prose describing this instance. Graphs saved before
    /// documentation existed simply omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    /// Drawn representations, keyed by "default" or by the lens or connection
    /// domain they apply to. Graphs saved before symbols existed omit it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub symbol: BTreeMap<String, SymbolRef>,
    #[serde(default)]
    pub properties: Attributes,
    #[serde(default)]
    pub declarations: Attributes,
    #[serde(default)]
    pub edge: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Port {
    pub id: String,
    pub instance: String,
    pub name: String,
    pub domain: Domain,
    pub net: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Net {
    pub id: String,
    pub owner: String,
    pub domain: Domain,
    pub name: Option<String>,
    pub ports: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bundle {
    pub id: String,
    pub interface: String,
    pub fields: BTreeMap<String, Binding>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub id: String,
    pub owner: String,
    pub a: String,
    pub b: String,
    pub kind: String,
    #[serde(default)]
    pub attrs: Attributes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub domain: Domain,
    pub nets: Vec<String>,
    pub ports: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gender {
    Male,
    Female,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Connector {
    pub instance: String,
    pub gender: Gender,
    /// Circuit field to physical contact designation; empty for legacy designs.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pinout: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Face {
    pub bundle: String,
    pub connectors: Vec<Connector>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub level: Level,
    pub at: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Design {
    pub version: u32,
    pub root: String,
    pub instances: Vec<Instance>,
    pub ports: Vec<Port>,
    pub nets: Vec<Net>,
    pub bundles: Vec<Bundle>,
    pub segments: Vec<Segment>,
    pub nodes: Vec<Node>,
    pub faces: Vec<Face>,
    /// Symbol definitions referenced by instances, stored once per symbol.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<Symbol>,
    pub diagnostics: Vec<Diagnostic>,
}
