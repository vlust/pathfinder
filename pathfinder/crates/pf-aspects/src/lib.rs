//! What each aspect means, and what every tool reads from them.
//!
//! The kernel keeps an aspect as JSON under a name and reads none of it. The
//! types here are what that JSON means: the words the kernel stores and never
//! enumerates (an [`AssemblyKind`], a [`Domain`]), and the aspect types every
//! tool shares. Each parses with `TryFrom<&Value>` and fails loudly on what it
//! does not understand.
//!
//! From those it derives what every tool reads: the [`conductors`] and pipes
//! of a design and what their ends land on, the mated pairs ([`mates`]), the
//! class each node carries ([`classes`]) and the [`groups`] of ports joined
//! without a conductor, what each port takes
//! ([`landings`]), how conductor ends are finished ([`terminations`]), the
//! [`signals`] parts state, the channels devices state and what each pin
//! carries, what carries a part and how its maker's model lies on it
//! ([`Mount`], [`Solid`]), the size or colour a layout sheet gives the
//! conductors derived on a net ([`wired`]), and the
//! shape every check answers in ([`Finding`]), and what each domain calls a
//! port, a net and what builds a connection ([`words`]), from the standard
//! library's one table, compiled in.
//!
//! An assembly, here and everywhere, is a module that states its kind: the
//! `assembly` aspect. This crate reads no file at run time.

mod conductor;
mod earthing;
mod findings;
mod joining;
mod landing;
mod mating;
mod mounting;
mod network;
mod sheets;
mod signals;
pub use sheets::{function_boundaries, sheet_of};
mod terminations;
mod wired;
mod words;

use std::collections::BTreeMap;
use std::fmt;

use pf_ir::{Attributes, Design, Instance};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use conductor::{
    conductors, entries, landed, Conductor, End, BUILT, ENTRIES, LANDS, LEAVES, NOT_CONNECTED,
};
pub use earthing::{
    bonds, earth_points, feet, feet_on, rails, Bond, Bonds, Rail, StatedBond, BONDS,
    PROTECTIVE_EARTH,
};
pub use findings::{unverified, Finding, Outcome, Requirement, Requirements};
pub use joining::{classes, groups, joining, unmounted, Group, Joining};
pub use landing::{
    equivalent_area, landings, Contact, Form, Insulation, Landing, Offer, Size, Unlimited,
};
pub use mating::{
    mate_connections, mates, Face, Gender, HousingRole, Mate, Mating, Quantity, MATING,
};
pub use mounting::{Mount, Solid};
pub use network::{billed, jack, Category, Cord, Jack, NetworkFace, Sold, Speed, CORD};
pub use signals::{
    circuits, module_channels, signals, Carried, Channel, Circuit, Device, Field, Role, Signal,
    Signals, StatedChannel,
};
pub use terminations::{
    assembly_of, forget, record, resolve, terminations, OnEnd, Stated, Termination, Terminations,
};
pub use wired::{wired, Wired, WiredNets};
pub use words::{table_json, words, Words};

/// An aspect that does not say what its owner expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AspectError {
    /// The aspect, and the instance once the caller knows it.
    pub at: String,
    pub message: String,
}

impl AspectError {
    pub fn new(at: impl Into<String>, message: impl fmt::Display) -> Self {
        Self {
            at: at.into(),
            message: message.to_string(),
        }
    }

    fn on(mut self, instance: &str) -> Self {
        self.at = format!("{instance}: {}", self.at);
        self
    }
}

impl fmt::Display for AspectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.at, self.message)
    }
}

impl std::error::Error for AspectError {}

/// A closed set of words, serialised as the words: the kernel stores the
/// word and a Rust consumer gets the variant.
macro_rules! words {
    ($(#[$doc:meta])* $name:ident, $what:literal { $($variant:ident => $word:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ts_rs::TS)]
        #[non_exhaustive]
        pub enum $name { $(#[serde(rename = $word)] $variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $word),+ }
            }
        }

        impl TryFrom<&str> for $name {
            type Error = AspectError;
            fn try_from(word: &str) -> Result<Self, AspectError> {
                match word {
                    $($word => Ok($name::$variant),)+
                    other => Err(AspectError::new(
                        $what,
                        format!("unknown {} {other:?}; expected {}", $what, [$($word),+].join(", ")),
                    )),
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

words! {
    /// Which physical unit a module is built as.
    AssemblyKind, "assembly kind" {
        Board => "board", Cabinet => "cabinet", Harness => "harness",
        Rack => "rack", Skid => "skid", Strip => "strip", System => "system",
    }
}

words! {
    /// What a port carries. The kernel only ever compares these for equality.
    Domain, "domain" {
        Electrical => "electrical", Fluidic => "fluidic", Network => "network",
    }
}

/// The drawing lenses a presentation may open on or attach a symbol to.
pub const LENSES: [&str; 4] = ["overview", "electrical", "fluidic", "network"];

fn parse<T: serde::de::DeserializeOwned>(aspect: &str, value: &Value) -> Result<T, AspectError> {
    T::deserialize(value).map_err(|error| AspectError::new(aspect, error))
}

/// The `part` aspect: purchased-part identity. Fields stay open, because a
/// purchased part and a generic cable specification say different things.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(transparent)]
pub struct Part(pub Attributes);

impl Part {
    pub fn kind(&self) -> Option<&str> {
        self.0.get("kind")?.as_str()
    }

    /// Whether the part is under the type that introduces `word`: its
    /// `kinds`, the words of its type's tree from the root down, name it.
    /// A part with no type in the tree is under none.
    pub fn is(&self, word: &str) -> bool {
        (self.0.get("kinds").and_then(Value::as_array))
            .is_some_and(|kinds| kinds.iter().any(|k| k.as_str() == Some(word)))
    }

    /// Whether the part is chosen: it names the part number it is ordered
    /// by, what it is made from, or the part it is delivered with, such as
    /// the leads a panel connector comes with. A generic's part names none
    /// of them until a library's part takes its place.
    pub fn chosen(&self) -> bool {
        self.0.get("mpn").and_then(Value::as_str).is_some()
            || self.0.contains_key("made")
            || self.0.contains_key("included_with")
    }
}

/// Whether a part record, as a design or a type carries it, is under the
/// type that introduces `word`. See [`Part::is`].
pub fn part_is(part: &Value, word: &str) -> bool {
    (part.get("kinds").and_then(Value::as_array))
        .is_some_and(|kinds| kinds.iter().any(|k| k.as_str() == Some(word)))
}

impl TryFrom<&Value> for Part {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        parse("part", value)
    }
}

/// The `assembly` aspect: the module is built as one physical unit of `kind`.
// ts-rs cannot flatten a map into a record, so the shape is written out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(type = "{ kind: AssemblyKind } & { [key in string]?: JsonValue }")]
pub struct Assembly {
    pub kind: AssemblyKind,
    /// What the unit's own sheet says about it: its name, anything else.
    #[serde(flatten)]
    pub attrs: Attributes,
}

impl TryFrom<&Value> for Assembly {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        parse("assembly", value)
    }
}

/// How a parent drawing shows an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum Draw {
    /// A closed box with its io, entered to see inside: what a module is
    /// unless its sheet says otherwise.
    Box,
    Connection,
    /// Open: a frame on its parent's sheet with its children inside. Only a
    /// module that is not an assembly is drawn so; an assembly is a body of
    /// its own.
    Frame,
}

/// An instance's use of a drawn symbol. The geometry itself is the viewer's
/// to read and to check: it is found under this name in the instance's type
/// record, or given here when the drawing was made for this instance alone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct SymbolUse {
    pub name: String,
    /// Which port each anchor reaches. An anchor with no entry reaches
    /// the port of its own name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub anchors: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub definition: Option<Value>,
}

/// The `presentation` aspect: how a viewer names and draws an instance. Every
/// field is optional and a viewer falls back to what the records say.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Presentation {
    /// What the instance is called in prose: "terminal strip", "cable".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub purpose: Option<String>,
    /// The drawing a module opens on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub lens: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub draw: Option<Draw>,
    /// Symbols by "default" or by the lens they apply to.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub symbol: BTreeMap<String, SymbolUse>,
    /// Physical views of the instance's type, by name in the type record.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub representations: Vec<String>,
}

impl TryFrom<&Value> for Presentation {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        let presentation: Presentation = parse("presentation", value)?;
        let known = |view: &str| LENSES.contains(&view);
        if let Some(lens) = presentation.lens.as_deref().filter(|lens| !known(lens)) {
            return Err(AspectError::new(
                "presentation",
                format!("unknown lens {lens:?}; expected {}", LENSES.join(", ")),
            ));
        }
        if let Some(view) = presentation
            .symbol
            .keys()
            .find(|view| *view != "default" && !known(view))
        {
            return Err(AspectError::new(
                "presentation",
                format!(
                    "unknown symbol view {view:?}; expected default, {}",
                    LENSES.join(", ")
                ),
            ));
        }
        Ok(presentation)
    }
}

/// One job a module's parts do together, which a schematic frames: the
/// `functions` aspect is a list of them, one per `Function(...)` in the
/// sheet. It builds nothing; it is how the sheet is shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Function {
    /// What the job is called: the frame's title.
    pub name: String,
    /// The module's own children that do it, by path.
    pub parts: Vec<String>,
    /// What the job is and how it is done, shown inside the frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub doc: Option<String>,
}

/// The `functions` aspect: every job the module's sheet names.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(transparent)]
pub struct Functions(pub Vec<Function>);

impl TryFrom<&Value> for Functions {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        parse("functions", value)
    }
}

/// A module's functions frame its own children, each in one frame at most,
/// under names that tell the frames apart. An error names the one function,
/// `functions#n`, so it is reported on the line that stated it.
fn functions(design: &Design) -> Result<(), AspectError> {
    for instance in &design.instances {
        let Some(Functions(list)) = aspect::<Functions>(instance, "functions")? else {
            continue;
        };
        let mut framed: BTreeMap<&str, &str> = BTreeMap::new();
        let mut names: BTreeMap<&str, usize> = BTreeMap::new();
        for (n, function) in list.iter().enumerate() {
            let fail = |message: String| {
                Err(AspectError::new(format!("functions#{n}"), message).on(&instance.path))
            };
            if names.insert(function.name.as_str(), n).is_some() {
                return fail(format!("two functions are called {:?}", function.name));
            }
            for part in &function.parts {
                let child = design.instances.iter().find(|one| one.path == *part);
                if child.and_then(sheet_of) != Some(instance.path.as_str()) {
                    return fail(format!(
                        "function {:?} frames {part}, which is not one of this module's parts",
                        function.name
                    ));
                }
                if let Some(other) = framed.insert(part, function.name.as_str()) {
                    return fail(format!(
                        "{part} is in function {other:?} already; a part is in one function at most"
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Read one aspect of an instance as its owner's type. Absent is `None`; a
/// value its owner cannot read is an error that names the instance.
pub fn aspect<'a, T>(instance: &'a Instance, name: &str) -> Result<Option<T>, AspectError>
where
    T: TryFrom<&'a Value, Error = AspectError>,
{
    instance
        .aspects
        .get(name)
        .map(|value| T::try_from(value).map_err(|error| error.on(&instance.path)))
        .transpose()
}

/// Parse every aspect this crate owns, on every instance, and say where the
/// first one that does not read is. The kernel never looks; a build that
/// wants loud failures calls this.
pub fn check(design: &Design) -> Result<(), AspectError> {
    sheets::check(design)?;
    for instance in &design.instances {
        aspect::<Part>(instance, "part")?;
        if aspect::<Assembly>(instance, "assembly")?.is_some()
            && instance.kind != pf_ir::InstanceKind::Module
        {
            return Err(AspectError::new("assembly", "an assembly is a module").on(&instance.path));
        }
        let shown = aspect::<Presentation>(instance, "presentation")?;
        if shown.and_then(|p| p.draw) == Some(Draw::Frame)
            && (instance.kind != pf_ir::InstanceKind::Module
                || instance.aspects.contains_key("assembly"))
        {
            return Err(AspectError::new(
                "presentation",
                "only a module that is not an assembly is drawn open; an assembly is a body of its own",
            )
            .on(&instance.path));
        }
        aspect::<Requirements>(instance, "requirements")?;
        aspect::<Solid>(instance, "solid")?;
        aspect::<Mount>(instance, "mount")?;
        module_channels(instance)?;
    }
    circuits(design)?;
    functions(design)?;
    bonds(design)?;
    wired(design)?;
    conductors(design)?;
    joining(design)?;
    landings(design)?;
    for instance in &design.instances {
        aspect::<Terminations>(instance, "terminations")?;
    }
    mates(design).map(|_| ())
}
