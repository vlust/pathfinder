use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type Attributes = BTreeMap<String, Value>;

/// The IR shape this crate reads and writes. Version 1 is the kernel described
/// in docs/kernel.md: links between ports replace version 0's segments between
/// nets, and a saved version 0 graph has to be rebuilt from its source.
pub const IR_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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

/// What a physical view shows. A kind is a claim about which face of the real
/// part you are looking at, so it is a closed set rather than a free label.
/// Photo and model views arrive with asset support; every kind here is drawn
/// geometry the graph can check on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ViewKind {
    Schematic,
    MatingFace,
    WireEntry,
    Footprint,
}

impl ViewKind {
    /// The words to use for this view in a picker, when the author gave none.
    pub fn label(&self) -> &'static str {
        match self {
            ViewKind::Schematic => "Schematic",
            ViewKind::MatingFace => "Mating face",
            ViewKind::WireEntry => "Wire entry",
            ViewKind::Footprint => "Footprint",
        }
    }
}

/// A clickable area of a view, in the view's own coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "lowercase")]
pub enum Shape {
    Circle {
        #[serde(deserialize_with = "coordinate")]
        cx: f64,
        #[serde(deserialize_with = "coordinate")]
        cy: f64,
        #[serde(deserialize_with = "coordinate")]
        r: f64,
    },
    Rect {
        #[serde(deserialize_with = "coordinate")]
        x: f64,
        #[serde(deserialize_with = "coordinate")]
        y: f64,
        #[serde(deserialize_with = "coordinate")]
        width: f64,
        #[serde(deserialize_with = "coordinate")]
        height: f64,
    },
}

// The evaluator enables serde_json's arbitrary_precision feature. Serde buffers
// internally tagged/flattened enum fields with deserialize_any, which represents
// fractional JSON numbers as a private map in that mode. Number understands both
// that representation and ordinary numeric visitors; f64 alone does not.
fn coordinate<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    let number = serde_json::Number::deserialize(deserializer)?;
    number
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| serde::de::Error::custom("shape coordinate must be a finite number"))
}

/// One contact's area in a view. The binding is to a physical contact name and
/// never to a signal or net, so mirroring artwork moves the shape without ever
/// moving which pin it means. Several regions may name one contact, and a view
/// need not expose every contact the component has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PinRegion {
    pub id: String,
    pub contact: String,
    #[serde(flatten)]
    pub shape: Shape,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// A named orientation feature: the thing you look for on the real part to
/// know which way round you are holding it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Landmark {
    pub id: String,
    pub label: String,
    pub at: [f64; 2],
}

/// A drawn physical view of a component type, in its own declared units.
/// Definition geometry belongs to the type; where an instance sits and how it
/// is routed belongs to the assembly, and never appears here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Representation {
    pub id: String,
    pub kind: ViewKind,
    pub label: String,
    /// Declared measurement unit for width, height, and every region. Only
    /// "mm" is supported; an unknown unit is refused rather than assumed.
    pub units: String,
    pub width: f64,
    pub height: f64,
    pub draw: Vec<Stroke>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub landmarks: Vec<Landmark>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<PinRegion>,
    /// Where the geometry came from. An authored sketch says so; a drawing
    /// taken from a datasheet cites it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
}

/// A measured value in the unit it was supplied in. Units are never converted:
/// numerical equivalence between two units does not prove that a commercial
/// wire size is approved for a contact specified in the other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quantity {
    pub value: f64,
    pub unit: String,
}

impl Quantity {
    pub fn same_size(&self, other: &Quantity) -> bool {
        self.unit == other.unit && self.value == other.value
    }
}

/// Where a component sits in a flattened loom drawing, and which way round it
/// faces. These are drawing coordinates, not measured dimensions: the sheet is
/// a diagram of the harness, and a route's real length is stated on the route.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub instance: String,
    pub at: [f64; 2],
    /// Degrees clockwise. Turning the drawing never renames a contact.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotation: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

/// A point where the bundle divides. A breakout is mechanical: the conductors
/// that leave through it are the same conductors that arrived, and none of
/// them is joined to another. A conductor that actually divides is a splice,
/// and a splice is a component with ports of its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Branch {
    pub id: String,
    pub at: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// One run of bundled harness between two points of the route. `carries` names
/// the cable and wire instances inside it; the conductors come from those
/// instances, so a route never invents a conductor of its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouteSection {
    pub id: String,
    /// A placed instance path or a branch ID, at each end.
    pub a: String,
    pub b: String,
    /// The authored dimension of this run. Absent means nobody measured it,
    /// which the checks report rather than deriving from the drawing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<Quantity>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carries: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// An assembly's authored physical layout: where its hardware sits, where the
/// bundle divides, and which run of harness carries what.
///
/// This is separate from the schematic on purpose. The schematic says what is
/// connected; the layout says what is routed where, and the two share instance,
/// port, and conductor identities rather than a second set of objects. Nothing
/// here is derived from the drawing: a diagram is not manufacturing geometry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// Declared measurement unit for route dimensions. Only "mm" is supported;
    /// an unknown unit is refused rather than assumed. Placement coordinates
    /// are not in this unit — they are not measured at all.
    pub units: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub placements: Vec<Placement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub branches: Vec<Branch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<RouteSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HousingRole {
    Plug,
    Receptacle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ContactRole {
    Pin,
    Socket,
}

/// What a contact accepts, as its manufacturer states it. An empty accepted
/// size list means nobody has said, which is different from accepting nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContactSpec {
    pub role: ContactRole,
    pub termination: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepts: Vec<Quantity>,
    /// Smallest and largest insulation diameter the contact will close over.
    /// Separate from conductor size on purpose: a wire can be the right gauge
    /// and still have insulation the contact cannot accept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insulation: Option<[Quantity; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// What one connector housing offers to the connector it mates with. Two
/// products are compatible because someone said so and said how the cavities
/// correspond, never because they have the same number of contacts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatingInterface {
    pub family: String,
    pub role: HousingRole,
    /// Polarisation variant. Two housings of one family in different keys do
    /// not mate, so this is part of the identity rather than a note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell: Option<String>,
    pub cavities: Vec<String>,
    /// Interface IDs this housing is stated to mate with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mates_with: Vec<String>,
    /// This housing's cavity to the mating housing's cavity.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub correspondence: BTreeMap<String, String>,
    /// The contact installed in each cavity. A cavity with no entry has no
    /// stated contact, which is different from having no contact.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub contacts: BTreeMap<String, ContactSpec>,
    /// Which of the component's ports carries the wire crimped into each
    /// cavity's contact. A cavity is a hole in a housing and a port is an
    /// electrical connection; only this record joins the two, and its absence
    /// means nobody has recorded the termination.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub terminations: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

impl MatingInterface {
    /// Family, role, and key together: what a compatible housing has to name.
    pub fn id(&self) -> String {
        format!(
            "{}/{}/{}",
            self.family,
            match self.role {
                HousingRole::Plug => "plug",
                HousingRole::Receptacle => "receptacle",
            },
            self.key.as_deref().unwrap_or("-")
        )
    }
}

/// What a check concluded. "Insufficient" is a first-class answer: a rule that
/// could not be applied has not been passed, and must never be counted as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Pass,
    Fail,
    Insufficient,
    NotApplicable,
}

/// A selectable subject resolved by the engine, never by parsing its ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubjectKind {
    Instances,
    Ports,
    Nets,
    Bundles,
    Links,
    Sections,
    Branches,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingSubject {
    pub kind: SubjectKind,
    pub id: String,
    /// Layout references use local IDs and an explicit assembly scope.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
}

/// One engineering check's result. `at` holds the IDs the reader should be
/// able to select: the parts, contacts, and conductors the finding is about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub check: String,
    pub outcome: Outcome,
    pub at: Vec<String>,
    pub message: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subjects: Vec<FindingSubject>,
    /// Exact affected instances, not blanket coverage of each owner's children.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub coverage: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub domains: Vec<Domain>,
}

/// A reference is a net ID or bundle ID; arrays and nested fields support interfaces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Binding {
    Ref(String),
    Array(Vec<Binding>),
    Fields(BTreeMap<String, Binding>),
}

/// Names one access by where its physical contacts were first declared: the
/// module that declared it and the name it gave the access. A module that
/// re-exports a child's access keeps the child's reference, so one connector
/// stays one connector however many boundaries it is reached through.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccessRef {
    pub instance: String,
    pub name: String,
}

/// Where a module's io is physically reached. Resolved when the module is
/// evaluated; the graph only checks it. `kind` is library vocabulary
/// (`connector`, `terminals`, `leads`, `entry`, `pads`, ...) and nothing in the
/// kernel branches on it. An access without `origin` declares no hardware:
/// its contacts name nets, never ports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Access {
    /// The exposed io, relative to the module; a field path such as `field.p`
    /// exposes part of an io.
    pub io: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<AccessRef>,
    /// Every contact of the physical group, including the ones this access
    /// does not expose, so a spare terminal stays visible as a spare.
    pub contacts: Vec<AccessContact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccessContact {
    /// The designation on the physical group, or the io field when generic.
    pub label: String,
    /// The io field, relative to `Access::io`, exposed here; absent for a
    /// contact of the group that this access leaves unused. A scalar io's one
    /// field is the empty string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// The physical port; exactly one of `port` and `net` is present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net: Option<String>,
}

/// Derived boundary access for consumers that cannot run the resolver. Every
/// field points back at existing records: `port` and `net` are the design's own
/// IDs, and `instance` is the component that actually owns the contact.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Boundaries {
    pub version: u32,
    pub access: Vec<BoundaryAccess>,
}

impl Boundaries {
    pub fn is_empty(&self) -> bool {
        self.access.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoundaryAccess {
    /// Stable scoped identity. Not a list position and not a DOM id.
    pub id: String,
    /// The module whose boundary this is; its parent's drawing shows it.
    pub scope: String,
    /// The exposed IO, relative to that module.
    pub io: String,
    /// How this access is reached from outside. An entry stays an entry even
    /// when the contacts behind it are terminals.
    pub kind: String,
    /// The physical group behind it, when one was declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<AccessRef>,
    /// What that group physically is, independent of `kind`: the kind its
    /// declaring module gave it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub termination: Option<String>,
    /// The components owning these contacts. A terminal strip spans several.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owners: Vec<String>,
    /// Every contact of the group, whether this access exposes it or not.
    pub contacts: Vec<BoundaryContact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoundaryContact {
    /// The designation on the physical group, or the IO field when generic.
    pub label: String,
    /// The relative IO field this access exposes here. Absent means the
    /// contact belongs to the group but is not exposed by this access.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net: Option<String>,
    /// The actual physical port. Absent where no hardware was declared; a
    /// generic access never invents one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    /// Something outside this contact's own component is on its net.
    pub wired: bool,
}

/// How a value that is not written in source got into the design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// Computed by a named function or rule.
    Derived,
    /// Supplied from outside the source by an overlay file.
    Overlay,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    pub origin: Origin,
    /// The rule or the overlay that supplied it.
    pub by: String,
}

/// A stated constraint: which check, on which subjects (instance paths, port
/// IDs, or net IDs), with what parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub check: String,
    pub at: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: Attributes,
}

/// What a component type declares about every instance made from it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeAspect {
    pub name: String,
    /// Each attribute's type, default, allowed values, and documentation.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub schema: Attributes,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<String>,
}

/// How a viewer names and draws an instance. Every field is optional and a
/// viewer falls back to what the records say.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Presentation {
    /// What the instance is called in prose: "terminal strip", "cable".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
    /// The drawing a module opens on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lens: Option<String>,
    /// `box` or `connection`: overrides how a parent drawing shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draw: Option<String>,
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
    /// Where this module's io is physically reached.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub access: Vec<Access>,
    /// The instance's own parameter values in one flat map: a module's
    /// config, a component type's attributes, and authored extras.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attributes: Attributes,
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
    /// Physical views this instance's type defines, by representation ID.
    /// Graphs saved before representations existed omit it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub representations: Vec<String>,
    /// How this component mates, when it is a connector half: its face,
    /// gender, allocation, and the product's stated mating interface.
    /// Absence means unstated, never "mates with anything".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mating: Option<Mating>,
    /// This assembly's authored physical layout: where its hardware sits and
    /// which run of harness carries what. Absence means nobody has drawn one,
    /// which is different from a harness that is routed nowhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
    /// The `type` aspect: the component type this instance was made from.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub component_type: Option<TypeAspect>,
    /// The `presentation` aspect: how a viewer names and draws this instance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presentation: Option<Presentation>,
    /// Aspects owned by other libraries, under namespaced keys such as
    /// `acme.cooling`. The kernel stores them and checks only their names.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extensions: Attributes,
    /// The `requirements` aspect: constraints this module states, which a
    /// check engine verifies. One no engine implements is reported as
    /// insufficient, never passed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requirements: Vec<Requirement>,
    /// Where values that were not written in source came from, keyed by
    /// `attributes.<name>`, an aspect name, or `extensions.<key>`. Anything
    /// without an entry is authored.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub provenance: BTreeMap<String, Provenance>,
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

/// What a link physically is. The set is closed because the kernel and every
/// consumer have to agree on it; a free description belongs in `kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkRole {
    /// Material with a cross-section carrying the medium end to end: a wire,
    /// a cable core, a drain wire, a tube.
    Conductor,
    /// A conductor enclosing others: a braid or foil shield.
    Screen,
    /// A zero-length path through a part: a connector contact, a terminal bar,
    /// a splice joint, a shield bond.
    Contact,
}

impl LinkRole {
    /// Runs through a harness as a length of material, so a route carries it.
    pub fn is_routed(self) -> bool {
        matches!(self, LinkRole::Conductor | LinkRole::Screen)
    }

    /// A length with a cross-section: crimped into a contact, sized, coloured.
    pub fn is_conductor(self) -> bool {
        self == LinkRole::Conductor
    }
}

/// A path inside one component between two of its own ports. A net is an
/// ideal junction between components; a link is the material, or the contact,
/// that joins two of one component's ports. Links are what keep the path when
/// nets merge into nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub id: String,
    /// The component that owns both ends.
    pub component: String,
    /// Port IDs of the two ends.
    pub a: String,
    pub b: String,
    pub role: LinkRole,
    /// A description for readers (`core`, `drain`, `terminal`); nothing
    /// branches on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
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

fn default_face() -> String {
    "face".into()
}

/// The `mating` aspect: how a component mates with another. Its pins named
/// `<face>.*` are the mating face; a component that states a `gender` mates
/// with whichever other component's face ports sit on the same nets. The
/// product's own record of what it mates with, when someone has stated one,
/// is `interface`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mating {
    #[serde(default = "default_face")]
    pub face: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gender: Option<Gender>,
    /// Circuit field to physical contact designation, as allocated.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pinout: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<MatingInterface>,
}

impl Mating {
    pub fn new(interface: Option<MatingInterface>) -> Self {
        Self {
            face: default_face(),
            gender: None,
            pinout: BTreeMap::new(),
            interface,
        }
    }
}

/// Two components whose mating faces sit on the same nets: derived from the
/// graph, never authored. `connectors` are the component paths, sorted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mate {
    pub id: String,
    pub connectors: Vec<String>,
    pub nets: Vec<String>,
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
    pub links: Vec<Link>,
    pub nodes: Vec<Node>,
    /// Symbol definitions referenced by instances, stored once per symbol.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<Symbol>,
    /// Physical view definitions referenced by instances, stored once each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub representations: Vec<Representation>,
    /// Engineering check results rebuilt from records rather than authored.
    /// The graph supplies generic checks; domain engines may add their own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<Finding>,
    pub diagnostics: Vec<Diagnostic>,
    /// Resolved boundary access, derived rather than authored: recomputed on
    /// every build and ignored when a saved graph is loaded, so it can never
    /// become input that contradicts the declarations it came from.
    #[serde(
        default,
        skip_deserializing,
        skip_serializing_if = "Boundaries::is_empty"
    )]
    pub boundaries: Boundaries,
    /// The derived read model: mated pairs and per-instance facts, so
    /// renderers draw from records instead of inferring from kind strings.
    /// Like `boundaries`, recomputed per build and ignored on load.
    #[serde(
        default,
        skip_deserializing,
        skip_serializing_if = "crate::ReadModel::is_empty"
    )]
    pub read: crate::ReadModel,
}
