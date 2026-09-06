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
    pub diagnostics: Vec<Diagnostic>,
}
