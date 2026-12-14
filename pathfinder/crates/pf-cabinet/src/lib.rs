//! A cabinet laid out: where its hardware sits, what it is mounted on, how full its rails are, and how long a wire between two
//! placed parts has to be. A 19-inch rack is laid out here too ([`rack`]):
//! its plates are cabinets' plates, at fixed mount points.
//!
//! The plates, rails and ducts are one surface that a cabinet and a rack
//! both build on, and that a crate of its own could hold: [`Layout`] and
//! what it is made of, [`plate`], [`fit`], [`run`], [`length`], [`lands`],
//! [`mounted`], [`Arrangement`], [`Estimate`], [`Mounted`], [`TOOL`];
//! `solve`'s [`solve::policy`], [`solve::unit`], [`solve::fill`] and
//! [`solve::solve_plate`]; and [`tables::strips`]. [`rack`] uses nothing
//! else of this crate, and nothing else here uses [`rack`]: the test
//! `the_rack_uses_only_the_plate_surface` holds both.
//!
//! This is the assembly crate for cabinets, at the explicit stage: it builds
//! exactly the layout a sheet describes or a layout file ports, derives every
//! millimetre from the parts' datasheets, and reports what is not described.
//! It chooses no position on its own.
//!
//! The layout is a file of its own beside the assembly's sheet,
//! `<sheet>.layout.json`. It names instances by path and can never create a
//! connection. Nothing here is in the kernel, and a design builds without it.
//!
//! A layout is described in the cabinet's sheet with `Panel(...)` and
//! solved here, or pinned in a layout file. Either way it is measured, in
//! mm: the panel as it is built, a mounting plate, the rails and ducts on it, and every part at its real size, read from the
//! dimensions its `part` states. What is on a rail is listed in order, and
//! its position follows from the widths of what comes before it. A wire
//! between two placed parts runs in the ducts, even between neighbours on one
//! rail: from the terminal it lands on into the nearest duct it reaches
//! without crossing another duct or part, along the ducts, and out the same
//! way to the other end. The way it runs is kept, and its length is a length the wire has to cover. That estimate is
//! held against the length the sheet states, and where the sheet states none
//! it becomes the wire's length, recorded as derived by this tool.
//!
//! The rails, the ducts and what holds a strip on its rail are hardware that
//! has no connectivity, so they are not instances: each is a part record a
//! library defines, named by the layout as a `load()` path and a name, and on
//! the bill of the assembly the layout is for. What reads the file resolves
//! those names; this crate is handed the records.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

pub mod faces;
pub mod rack;
pub mod scene;
pub mod solve;
pub mod tables;

/// The requirements this crate verifies, for a cabinet: that its parts are
/// on the panel its sheet states.
pub const IMPLEMENTED: [&str; 2] = [solve::PANEL, faces::ENCLOSURE];

use pf_aspects::{aspect, Assembly, AssemblyKind, Conductor, Finding, Mount, Outcome, Part};
use pf_ir::{within, Design, Index, Instance, InstanceKind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// What a layout file is called, after the stem of its sheet.
pub const FILE_SUFFIX: &str = ".layout.json";

/// The name this crate records as the source of a value it derived.
pub const TOOL: &str = "pf-cabinet";

/// The things this crate concludes from a measured layout.
pub const CHECKS: [&str; 5] = [
    "rail-fill",
    "panel-fit",
    "conductor-length",
    faces::HANDLE,
    faces::CLEARANCE,
];

/// A DIN rail's profile when its part states none: EN 60715 TS 35.
const RAIL_PROFILE: f64 = 35.0;

const EPSILON: f64 = 1e-6;

/// A layout file that cannot be read, or does not fit its assembly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutError(pub String);

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LayoutError {}

fn refuse<T>(message: impl Into<String>) -> Result<T, LayoutError> {
    Err(LayoutError(message.into()))
}

/// The mounting plate everything is fitted to, with its top left corner at
/// the origin: x runs right and y runs down, in mm.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub width: f64,
    pub height: f64,
}

/// A mounting rail, running right from `at`, the left end of its centre
/// line, and what it holds from left to right.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Rail {
    /// The rail's part, as `"@library/file.star:NAME"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub part: Option<String>,
    pub at: [f64; 2],
    /// Its cut length.
    pub length: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holds: Vec<Held>,
}

/// One thing on a rail, in the order they are snapped on: an instance by its
/// path, a part that is only mounting hardware, or a space left empty.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(untagged, try_from = "Value")]
pub enum Held {
    Instance(String),
    Gap {
        gap: f64,
    },
    Item {
        part: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        name: Option<String>,
    },
}

// Read from a JSON value rather than by serde's untagged matching, which
// cannot read a number once serde_json keeps numbers exact (starlark asks it
// to), and says nothing useful when an entry is wrong.
impl TryFrom<Value> for Held {
    type Error = String;
    fn try_from(value: Value) -> Result<Self, String> {
        let wrong = || {
            format!(
                "a rail holds an instance path, {{\"gap\": mm}} or {{\"part\": \"@library/file.star:NAME\"}}; got {value}"
            )
        };
        match &value {
            Value::String(path) => Ok(Held::Instance(path.clone())),
            Value::Object(fields) if fields.keys().all(|k| k == "gap") => {
                match fields.get("gap").and_then(Value::as_f64) {
                    Some(gap) => Ok(Held::Gap { gap }),
                    None => Err(wrong()),
                }
            }
            Value::Object(fields) if fields.keys().all(|k| k == "part" || k == "name") => {
                let part = fields
                    .get("part")
                    .and_then(Value::as_str)
                    .ok_or_else(wrong)?;
                let name = match fields.get("name") {
                    None => None,
                    Some(Value::String(name)) => Some(name.clone()),
                    Some(_) => return Err(wrong()),
                };
                Ok(Held::Item {
                    part: part.to_owned(),
                    name,
                })
            }
            _ => Err(wrong()),
        }
    }
}

/// A wiring duct along its centre line, from one point to another.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Duct {
    /// The duct's part. Its width is the part's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub part: Option<String>,
    pub from: [f64; 2],
    pub to: [f64; 2],
    /// The width of a duct with no part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub width: Option<f64>,
}

/// Where one instance sits off a rail: its centre, and how far it is turned.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub at: [f64; 2],
    /// Clockwise, in degrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rotation: Option<f64>,
}

/// A layout file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "CabinetLayout")]
#[serde(deny_unknown_fields)]
pub struct Layout {
    /// The name the assembly gives itself. When stated it has to match, so
    /// a file copied beside the wrong sheet says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assembly: Option<String>,
    /// Always `mm`: a layout is measured, and its positions are dimensions.
    pub units: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub panel: Option<Panel>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rails: BTreeMap<String, Rail>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ducts: BTreeMap<String, Duct>,
    /// Instances off any rail, by path below the assembly. Placing a module
    /// places what it contains.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub placements: BTreeMap<String, Placement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub doc: Option<String>,
}

impl Layout {
    /// Read a file and check everything that can be checked without the
    /// design: units, references between its own records, dimensions.
    pub fn parse(text: &str) -> Result<Self, LayoutError> {
        let layout: Layout = serde_json::from_str(text).map_err(|e| LayoutError(e.to_string()))?;
        layout.checked(true)
    }

    /// Check everything that can be checked without the design. A file
    /// names its parts by library path; a layout a solver made names the
    /// policy's and the types' parts by its own keys.
    pub(crate) fn checked(self, from_file: bool) -> Result<Self, LayoutError> {
        let layout = self;
        let reference = |text: &str| if from_file { reference(text) } else { Ok(()) };
        if layout.units != "mm" {
            return refuse(format!(
                "units are {:?}; a layout is measured, in mm",
                layout.units
            ));
        }
        let finite = |point: &[f64; 2]| point.iter().all(|c| c.is_finite());
        let positive = |value: f64| value.is_finite() && value > 0.0;
        if let Some(panel) = &layout.panel {
            if !(positive(panel.width) && positive(panel.height)) {
                return refuse("the panel needs a positive width and height");
            }
        }
        let mut seen = BTreeSet::new();
        let mut claim = |name: &str, what: &str| -> Result<(), LayoutError> {
            if !seen.insert(name.to_owned()) {
                return refuse(format!("{name} is {what} and already named in this layout"));
            }
            Ok(())
        };
        for (id, rail) in &layout.rails {
            if !finite(&rail.at) || !positive(rail.length) {
                return refuse(format!("rail {id} needs a position and a positive length"));
            }
            for held in &rail.holds {
                match held {
                    Held::Instance(path) => claim(path, &format!("on rail {id}"))?,
                    Held::Gap { gap } if !positive(*gap) => {
                        return refuse(format!("a gap on rail {id} needs a positive length"))
                    }
                    Held::Gap { .. } => {}
                    Held::Item { part, name } => {
                        reference(part).map_err(|e| LayoutError(format!("rail {id}: {}", e.0)))?;
                        if let Some(name) = name {
                            claim(name, &format!("a part on rail {id}"))?;
                        }
                    }
                }
            }
            if let Some(part) = &rail.part {
                reference(part).map_err(|e| LayoutError(format!("rail {id}: {}", e.0)))?;
            }
        }
        for (id, duct) in &layout.ducts {
            if !finite(&duct.from) || !finite(&duct.to) || duct.width.is_some_and(|w| !positive(w))
            {
                return refuse(format!(
                    "duct {id} needs two positions and, if any, a positive width"
                ));
            }
            match (&duct.part, duct.width) {
                (Some(_), Some(_)) => {
                    return refuse(format!(
                        "duct {id} has a part and a width; its width is its part's"
                    ))
                }
                (None, None) => return refuse(format!("duct {id} needs a part or a width")),
                (Some(part), None) => {
                    reference(part).map_err(|e| LayoutError(format!("duct {id}: {}", e.0)))?
                }
                (None, Some(_)) => {}
            }
        }
        for (path, placement) in &layout.placements {
            claim(path, "placed")?;
            if !finite(&placement.at) {
                return refuse(format!("{path} is placed at a point that is not a number"));
            }
            if placement.rotation.is_some_and(|r| !r.is_finite()) {
                return refuse(format!("{path} has a rotation that is not a number"));
            }
        }
        Ok(layout)
    }

    /// Every library part the layout names, for the reader to resolve.
    pub fn references(&self) -> BTreeSet<String> {
        let rails = self.rails.values().flat_map(|rail| {
            rail.part
                .iter()
                .chain(rail.holds.iter().filter_map(|held| match held {
                    Held::Item { part, .. } => Some(part),
                    _ => None,
                }))
        });
        let ducts = self.ducts.values().filter_map(|duct| duct.part.as_ref());
        rails.chain(ducts).cloned().collect()
    }
}

/// A library part as a layout names it: a `load()` path and a name.
fn reference(text: &str) -> Result<(), LayoutError> {
    match text.rsplit_once(':') {
        Some((module, name)) if module.ends_with(".star") && !name.is_empty() => Ok(()),
        _ => refuse(format!(
            "{text:?} names no library part; write \"@library/file.star:NAME\""
        )),
    }
}

/// One placed instance, resolved.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Placed {
    /// Its centre, in mm from the plate's top left corner.
    pub at: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rotation: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rail: Option<String>,
    /// Where its left edge is along its rail.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub offset: Option<f64>,
    /// Its size as its part states it, before any rotation, in mm: how
    /// much rail it takes, and how tall it stands on the panel.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub height: Option<f64>,
    /// Distance from the mounting face to the back of a fitted part, in mm.
    /// Without a measured seat, its hosts locate it only in the panel view.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stand_off: Option<f64>,
    /// The placed parts it is fitted into, for a part the layout does not
    /// place because it has no place of its own: a bridge, a jumper bar.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub on: Vec<String>,
}

/// A part that is mounting hardware and nothing else, where it sits.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(rename = "RailItem")]
pub struct Item {
    /// What the layout names it, or its rail and its place among the
    /// parts there.
    pub id: String,
    pub part: Value,
    pub rail: String,
    pub offset: f64,
    pub at: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub height: Option<f64>,
}

/// A rail and what is on it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct RailUse {
    pub at: [f64; 2],
    pub length: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub part: Option<Value>,
    /// How much panel the profile takes across its run: its part's width,
    /// or a TS 35's.
    pub profile: f64,
    /// What it holds, left to right: instance paths and item ids.
    pub holds: Vec<String>,
    /// The widths of what it holds added up, when every one is stated.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub used: Option<f64>,
}

/// A duct, its width, and how much of it is cut.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct DuctUse {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub width: f64,
    pub length: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub part: Option<Value>,
}

/// The length a wire has to cover between the two placed parts it joins,
/// and the way it runs to cover it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Estimate {
    pub conductor: String,
    /// The placed instances its two ends are at.
    pub from: String,
    pub to: String,
    /// In mm, with no allowance for stripping or routing slack.
    pub length: f64,
    /// The way it runs on the plate, in mm from the plate's top left
    /// corner: from where end a lands, into the ducts and along them, out
    /// at the duct nearest end b, to where end b lands. Every leg is along
    /// one axis, so the route is as long as `length`. Empty where an end is
    /// on a face of the enclosure, off the plate.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub route: Vec<[f64; 2]>,
    /// The ducts the route runs in, in the order it enters them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub ducts: Vec<String>,
    /// The length the sheet states, in mm, when it states one, or its part
    /// does, for a lead a connector is delivered with.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub authored: Option<f64>,
}

/// An assembly with its layout read against the design: what a panel
/// drawing and a mounting plan are made from.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Arrangement {
    pub assembly: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub panel: Option<Panel>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub rails: BTreeMap<String, RailUse>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub ducts: BTreeMap<String, DuctUse>,
    /// Each placed instance, by its path in the design.
    pub placed: BTreeMap<String, Placed>,
    /// Mounting hardware on the rails that is no instance: end brackets,
    /// end covers. On the bill of this assembly.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub items: Vec<Item>,
    /// Hardware of this assembly the layout says nothing about. It is real
    /// and has no recorded position; none is invented.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub unplaced: Vec<String>,
    /// What the layout places that this build of the assembly does not
    /// contain, said in words. A configured sheet leaves things out; a
    /// misspelt path looks the same, so it is never silent.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub absent: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub estimates: Vec<Estimate>,
    /// The enclosure its sheet states, with what is on each face.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub enclosure: Option<faces::EnclosureUse>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub doc: Option<String>,
}

fn assembly(instance: &Instance) -> Option<Assembly> {
    aspect::<Assembly>(instance, "assembly").ok().flatten()
}

/// The nearest assembly an instance is part of.
fn owner<'a>(index: &Index<'a>, path: &str) -> Option<&'a str> {
    let mut at = index.instance(path)?;
    while let Some(parent) = at.parent.as_deref() {
        at = index.instance(parent)?;
        if at.aspects.contains_key("assembly") {
            return Some(&at.path);
        }
    }
    None
}

fn millimetres(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    (value.get("unit")?.as_str()? == "mm").then(|| value.get("value")?.as_f64())?
}

/// How far a part of `height` on a rail reaches above and below the rail's
/// centre line, in mm: from the line its `mount` states, or centred on the
/// rail where it states none.
pub(crate) fn reach(instance: &Instance, height: f64) -> [f64; 2] {
    match aspect::<Mount>(instance, "mount").ok().flatten() {
        Some(Mount::Rail { line }) => [height - line, line],
        _ => [height / 2.0, height / 2.0],
    }
}

/// A dimension a part record states, in mm.
fn dimension(part: &Value, name: &str) -> Option<f64> {
    millimetres(part.get(name)).filter(|v| v.is_finite() && *v > 0.0)
}

/// A length in words, to a tenth of a millimetre: `137 mm`.
pub fn mm(value: f64) -> String {
    format!("{} mm", (value * 10.0).round() / 10.0)
}

fn along(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs()
}

/// The point of a duct nearest to `p`.
fn nearest(duct: &DuctUse, p: [f64; 2]) -> [f64; 2] {
    let (d, v) = (
        [duct.to[0] - duct.from[0], duct.to[1] - duct.from[1]],
        [p[0] - duct.from[0], p[1] - duct.from[1]],
    );
    let length = d[0] * d[0] + d[1] * d[1];
    let t = if length > 0.0 {
        ((v[0] * d[0] + v[1] * d[1]) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    [duct.from[0] + t * d[0], duct.from[1] + t * d[1]]
}

/// Where two ducts meet: the point on both centre lines, if each reaches it.
fn joint(a: &DuctUse, b: &DuctUse) -> Option<[f64; 2]> {
    let p = nearest(a, nearest(b, a.from));
    let q = nearest(b, p);
    (along(p, q) < 1e-6).then_some(p).or_else(|| {
        // Two ducts at right angles meet where their lines cross.
        let (h, v) = if a.from[1] == a.to[1] { (a, b) } else { (b, a) };
        let cross = [v.from[0], h.from[1]];
        (along(nearest(h, cross), cross) < 1e-6 && along(nearest(v, cross), cross) < 1e-6)
            .then_some(cross)
    })
}

/// The way from `p` to `q` along the axes: straight where they are in line,
/// else across first and then along, or along first where `upright`.
fn leg(route: &mut Vec<[f64; 2]>, p: [f64; 2], q: [f64; 2], upright: bool) {
    if route.last() != Some(&p) {
        route.push(p);
    }
    if (p[0] - q[0]).abs() > EPSILON && (p[1] - q[1]).abs() > EPSILON {
        route.push(if upright { [p[0], q[1]] } else { [q[0], p[1]] });
    }
    if route.last() != Some(&q) {
        route.push(q);
    }
}

/// How long a route along the axes is.
fn route_length(route: &[[f64; 2]]) -> f64 {
    route.windows(2).map(|w| along(w[0], w[1])).sum()
}

/// A way through the ducts: its points and the ducts it runs in.
type Ducted = (Vec<[f64; 2]>, Vec<String>);

/// The panel a duct covers: its run, and half its width to either side.
fn area(duct: &DuctUse) -> Rect {
    let half = duct.width / 2.0;
    let (across, down) = (
        if duct.from[0] == duct.to[0] {
            half
        } else {
            0.0
        },
        if duct.from[1] == duct.to[1] {
            half
        } else {
            0.0
        },
    );
    [
        duct.from[0].min(duct.to[0]) - across,
        duct.from[1].min(duct.to[1]) - down,
        duct.from[0].max(duct.to[0]) + across,
        duct.from[1].max(duct.to[1]) + down,
    ]
}

/// The shortest way from `a` to `b` through the ducts: into a duct, along
/// ducts and across their joints, and out of a duct to `b`. A wire runs in
/// the ducts and only there, so it leaves a part into a duct it reaches
/// without crossing another duct or a part in `around`, the bodies other
/// than the one it leaves, and arrives the same way; where no duct is
/// clear of them, it takes the nearest. None without ducts.
fn ducted(
    ducts: &BTreeMap<String, DuctUse>,
    (a, around_a): ([f64; 2], &[Rect]),
    (b, around_b): ([f64; 2], &[Rect]),
) -> Option<Ducted> {
    let names: Vec<&String> = ducts.keys().collect();
    let ducts: Vec<&DuctUse> = ducts.values().collect();
    if ducts.is_empty() {
        return None;
    }
    let areas: Vec<Rect> = ducts.iter().map(|d| area(d)).collect();
    // Whether a way between a part and duct `i` keeps clear of the other
    // ducts and of the bodies around it.
    let clear = |way: &[[f64; 2]], i: usize, around: &[Rect]| {
        way.windows(2).all(|w| {
            let span = [
                w[0][0].min(w[1][0]),
                w[0][1].min(w[1][1]),
                w[0][0].max(w[1][0]),
                w[0][1].max(w[1][1]),
            ];
            let others = areas.iter().enumerate().filter(|(j, _)| *j != i);
            others
                .map(|(_, r)| r)
                .chain(around)
                .all(|r| !overlap(&span, r))
        })
    };
    let into = |p: [f64; 2], q: [f64; 2]| {
        let mut way = vec![];
        leg(&mut way, p, q, false);
        way
    };
    let out_of = |q: [f64; 2], p: [f64; 2]| {
        let mut way = vec![];
        leg(&mut way, q, p, true);
        way
    };
    // The points a route can turn at, each on the ducts it lies on: every
    // joint, and each end's nearest point on every duct.
    let mut points: Vec<([f64; 2], Vec<usize>)> = vec![];
    for (i, x) in ducts.iter().enumerate() {
        for (j, y) in ducts.iter().enumerate().skip(i + 1) {
            if let Some(at) = joint(x, y) {
                points.push((at, vec![i, j]));
            }
        }
    }
    let first = points.len();
    for (i, duct) in ducts.iter().enumerate() {
        points.push((nearest(duct, a), vec![i]));
    }
    let last = points.len();
    for (i, duct) in ducts.iter().enumerate() {
        points.push((nearest(duct, b), vec![i]));
    }
    // The ways in and out a wire can take: the clear ones, else every one.
    let open = |ends: std::ops::Range<usize>, way: &dyn Fn([f64; 2]) -> Vec<[f64; 2]>, around| {
        let clear: Vec<usize> = (ends.clone())
            .filter(|&k| clear(&way(points[k].0), points[k].1[0], around))
            .collect();
        if clear.is_empty() {
            ends.collect()
        } else {
            clear
        }
    };
    let entries = open(first..last, &|q| into(a, q), around_a);
    let exits = open(last..points.len(), &|q| out_of(q, b), around_b);
    // From every entry point, the least distance to every point, moving
    // only along a duct both points are on.
    let mut best = vec![f64::INFINITY; points.len()];
    let mut from: Vec<Option<(usize, usize)>> = vec![None; points.len()];
    let mut done = vec![false; points.len()];
    for &k in &entries {
        best[k] = along(a, points[k].0);
    }
    while let Some(k) = (0..points.len())
        .filter(|&k| !done[k] && best[k].is_finite())
        .min_by(|&x, &y| best[x].total_cmp(&best[y]))
    {
        done[k] = true;
        for m in 0..points.len() {
            let Some(&duct) = points[k].1.iter().find(|d| points[m].1.contains(d)) else {
                continue;
            };
            let through = best[k] + along(points[k].0, points[m].0);
            if !done[m] && through < best[m] {
                best[m] = through;
                from[m] = Some((k, duct));
            }
        }
    }
    // An exit is reached from an entry, along at least one duct.
    let exit = (exits.into_iter())
        .filter(|&k| from[k].is_some())
        .min_by(|&x, &y| {
            (best[x] + along(points[x].0, b)).total_cmp(&(best[y] + along(points[y].0, b)))
        })?;
    // Back from the exit to the entry, each point with the duct it was
    // reached along.
    let (mut chain, mut used) = (vec![exit], vec![]);
    while let Some((previous, duct)) = from[*chain.last()?] {
        chain.push(previous);
        if used.last() != Some(&duct) {
            used.push(duct);
        }
    }
    chain.reverse();
    used.reverse();
    let mut route = vec![];
    leg(&mut route, a, points[chain[0]].0, false);
    for pair in chain.windows(2) {
        leg(&mut route, points[pair[0]].0, points[pair[1]].0, false);
    }
    leg(&mut route, points[exit].0, b, true);
    // A point it passes straight through is no turn.
    let mut turns: Vec<[f64; 2]> = vec![];
    for p in route {
        if let [.., o, q] = turns[..] {
            let on = |k: usize| (o[k] - q[k]).abs() < EPSILON && (q[k] - p[k]).abs() < EPSILON;
            let between = (along(o, q) + along(q, p) - along(o, p)).abs() < EPSILON;
            if (on(0) || on(1)) && between {
                turns.pop();
            }
        }
        turns.push(p);
    }
    Some((turns, used.into_iter().map(|d| names[d].clone()).collect()))
}

/// Where a wire lands on a placed part: the opening of its port on the
/// part's front, where the part's type draws its front at the body's own
/// proportions and the part stands unturned, as the panel drawing shows
/// it; else the part's centre.
fn landing(design: &Design, index: &Index, at: &str, placed: &Placed, port: &str) -> [f64; 2] {
    let centre = placed.at;
    let Some(port) = design.ports.iter().find(|p| p.id == port) else {
        return centre;
    };
    let (Some(width), Some(height)) = (placed.width, placed.height) else {
        return centre;
    };
    if port.instance != at || placed.rotation.is_some_and(|r| r.rem_euclid(360.0) != 0.0) {
        return centre;
    }
    let Some(instance) = index.instance(at) else {
        return centre;
    };
    let Some(record) = instance.ty.as_ref().and_then(|ty| design.types.get(ty)) else {
        return centre;
    };
    let shown = aspect::<pf_aspects::Presentation>(instance, "presentation")
        .ok()
        .flatten()
        .unwrap_or_default();
    // The first view, as the drawing draws the first.
    let Some(view) =
        (shown.representations.first()).and_then(|id| record.get("representations")?.get(id))
    else {
        return centre;
    };
    let size = |key: &str| view.get(key).and_then(Value::as_f64).filter(|v| *v > 0.0);
    let (Some(w), Some(h)) = (size("width"), size("height")) else {
        return centre;
    };
    if (w / h - width / height).abs() >= 0.02 {
        return centre;
    }
    let regions = view.get("regions").and_then(Value::as_array);
    let Some(region) = regions
        .into_iter()
        .flatten()
        .find(|r| r.get("port").and_then(Value::as_str) == Some(port.name.as_str()))
    else {
        return centre;
    };
    let number = |key: &str| region.get(key).and_then(Value::as_f64);
    let point = match region.get("shape").and_then(Value::as_str) {
        Some("circle") => number("cx").zip(number("cy")),
        _ => number("x")
            .zip(number("y"))
            .zip(number("width").zip(number("height")))
            .map(|((x, y), (rw, rh))| (x + rw / 2.0, y + rh / 2.0)),
    };
    point.map_or(centre, |(x, y)| {
        [
            centre[0] - width / 2.0 + x * width / w,
            centre[1] - height / 2.0 + y * height / h,
        ]
    })
}

/// A rectangle on the panel, as left, top, right, bottom.
type Rect = [f64; 4];

/// The panel a body of this size covers at `at`, turned by `rotation`.
fn footprint(at: [f64; 2], width: f64, height: f64, rotation: Option<f64>) -> Rect {
    let turn = rotation.unwrap_or(0.0).to_radians();
    let (c, s) = (turn.cos().abs(), turn.sin().abs());
    let (w, h) = (width * c + height * s, width * s + height * c);
    [
        at[0] - w / 2.0,
        at[1] - h / 2.0,
        at[0] + w / 2.0,
        at[1] + h / 2.0,
    ]
}

/// How far one of two overlapping rectangles has to move to clear the
/// other: the lesser of how far they overlap across and down.
fn depth(a: &Rect, b: &Rect) -> f64 {
    let across = a[2].min(b[2]) - a[0].max(b[0]);
    let down = a[3].min(b[3]) - a[1].max(b[1]);
    across.min(down)
}

fn overlap(a: &Rect, b: &Rect) -> bool {
    a[0] < b[2] - EPSILON && b[0] < a[2] - EPSILON && a[1] < b[3] - EPSILON && b[1] < a[3] - EPSILON
}

/// Read a layout against the assembly it belongs to, with the part records
/// it names resolved in `parts`. The result is the layout with every
/// position resolved, and one finding per rail, one for the panel and one
/// per wire where positions are dimensions. A layout made for another
/// assembly is refused. An instance it places that this build does not
/// contain is listed and otherwise left out.
pub fn arrange(
    design: &Design,
    conductors: &[Conductor],
    path: &str,
    layout: &Layout,
    parts: &BTreeMap<String, Value>,
) -> Result<(Arrangement, Vec<Finding>), LayoutError> {
    let index = design.index();
    let Some(stated) = index.instance(path).and_then(assembly) else {
        return refuse(format!("{path} is not an assembly"));
    };
    if stated.kind != AssemblyKind::Cabinet {
        return refuse(format!(
            "{path} is a {}, and this crate lays out cabinets",
            stated.kind
        ));
    }
    let instance = index.instance(path).unwrap();
    let name = stated.attrs.get("name").and_then(Value::as_str);
    // A sheet built on its own is the root, and the root is named after its
    // file, not by the parent that names it in the plant; the layout beside
    // the sheet is still the one for it.
    if let Some(expected) = layout
        .assembly
        .as_deref()
        .filter(|_| instance.parent.is_some())
    {
        if Some(expected) != name && expected != instance.name() {
            return refuse(format!(
                "the layout is for {expected:?}, and {path} is {:?}",
                name.unwrap_or(instance.name())
            ));
        }
    }
    let (mut arranged, mut findings) = plate(design, path, layout, parts)?;
    let named = |full: &str| {
        full.strip_prefix(path)
            .map_or(full, |rest| rest.trim_start_matches('/'))
            .to_owned()
    };
    let placed = &arranged.placed;

    // The nearest placed thing an instance is, or is part of.
    // A fitted part is where its hosts are and takes no wire of its own.
    let place_of = |instance: &str| {
        (placed.iter())
            .filter(|(_, p)| p.on.is_empty())
            .filter(|(at, _)| within(instance, at))
            .max_by_key(|(at, _)| at.len())
            .map(|(at, placed)| (at.as_str(), placed))
    };

    // What this assembly is built from and the layout does not mention: its
    // own components, and each nested assembly as the one object it is.
    // A cable is laid, not mounted: it has no place on the panel.
    let cables: BTreeSet<&str> = (conductors.iter())
        .filter_map(|c| c.cable.as_deref())
        .collect();
    // The enclosure's faces, as the sheet describes them: what is on them
    // is placed there, and what does not fit is a finding.
    let policy = solve::policy(design, path).cloned().unwrap_or(json!({}));
    let policy_mm = |name: &str, default: f64| millimetres(policy.get(name)).unwrap_or(default);
    let enclosure = faces::enclosure(
        design,
        path,
        policy_mm("margin", 30.0),
        policy_mm("gap", 10.0),
        &arranged,
    );
    if let Some(faces) = &enclosure {
        let problems = &faces.problems;
        let at = faces::stated(instance).map(|r| r.at).unwrap_or_default();
        let outcome = if problems.is_empty() {
            Outcome::Pass
        } else {
            Outcome::Fail
        };
        let message = if problems.is_empty() {
            format!(
                "every part on the faces of {}'s enclosure fits where its sheet states",
                instance.name()
            )
        } else {
            problems.join("; ")
        };
        findings.push(Finding::new(
            &index,
            faces::ENCLOSURE,
            format_args!("{path}#enclosure"),
            outcome,
            at,
            message,
        ));
        for said in &faces.said {
            findings.push(Finding::new(
                &index,
                said.check,
                &said.id,
                said.outcome,
                said.subjects.clone(),
                said.message.clone(),
            ));
        }
    }
    let enclosure = enclosure.map(|faces| faces.used);
    // The enclosure itself, where it is one of the cabinet's components:
    // placed as the enclosure, its earth studs on its body, door and plates.
    let enclosure_part: Option<String> =
        faces::stated(instance).and_then(|r| r.params.get("instance")?.as_str().map(str::to_owned));
    let on_face = |p: &str| {
        enclosure.as_ref().and_then(|e| e.place(p)).is_some()
            || enclosure_part.as_deref() == Some(p)
    };
    let mut unplaced: Vec<String> = (design.instances.iter())
        .filter(|i| owner(&index, &i.path) == Some(path))
        .filter(|i| i.kind == InstanceKind::Component || i.aspects.contains_key("assembly"))
        .filter(|i| {
            // A strip is placed where its parts are.
            let unit = solve::unit(design, &i.path).is_some()
                && placed.keys().any(|at| within(at, &i.path));
            !cables.contains(i.path.as_str())
                && !placed.keys().any(|at| within(&i.path, at))
                && !unit
                && !on_face(&i.path)
        })
        .map(|i| i.path.clone())
        .collect();
    unplaced.sort();

    findings.extend(fit(design, path, path, &arranged));

    // A wire between two placed parts has a length to cover, from where it
    // lands on one to where it lands on the other, through the ducts; on a
    // plate with no ducts, straight along the axes.
    let mut estimates = vec![];
    {
        let instance_of: HashMap<&str, &str> = (design.ports.iter())
            .map(|port| (port.id.as_str(), port.instance.as_str()))
            .collect();
        // Where a placed part is in the enclosure: on the plate, which is
        // its back, centred in it; or on a face.
        let plate = layout.panel.as_ref().map(|p| [p.width, p.height]);
        let in_enclosure = |at: &str, lands: Option<[f64; 2]>| -> Option<[f64; 3]> {
            let enclosure = enclosure.as_ref()?;
            if let Some(point) = enclosure.place(at) {
                return Some(point);
            }
            let lands = lands?;
            let [pw, ph] = plate.unwrap_or([enclosure.width, enclosure.height]);
            Some([
                (enclosure.width - pw) / 2.0 + lands[0],
                (enclosure.height - ph) / 2.0 + lands[1],
                0.0,
            ])
        };
        let face_parts: Vec<String> = (enclosure.iter())
            .flat_map(|e| {
                e.faces
                    .values()
                    .flat_map(|f| f.items.iter().map(|i| i.id.clone()))
            })
            .collect();
        // Each placed thing an end lands on, with where on it the wire
        // lands, for one on the plate.
        type Landed<'p> = (String, Option<(&'p Placed, [f64; 2])>);
        let end = |end: &pf_aspects::End| -> Vec<Landed<'_>> {
            let mut at: Vec<Landed<'_>> = (end.lands.iter())
                .filter_map(|port| Some((port, *instance_of.get(port.as_str())?)))
                .filter_map(|(port, instance)| {
                    if face_parts.iter().any(|p| p == instance)
                        || enclosure_part.as_deref() == Some(instance)
                    {
                        return Some((instance.to_owned(), None));
                    }
                    place_of(instance).map(|(p, placed)| {
                        let lands = landing(design, &index, p, placed, port);
                        (p.to_owned(), Some((placed, lands)))
                    })
                })
                .collect();
            at.sort_by(|x, y| x.0.cmp(&y.0));
            at.dedup_by(|x, y| x.0 == y.0);
            at
        };
        for conductor in
            (conductors.iter()).filter(|c| c.by == "conductor" || c.by == pf_aspects::CORD)
        {
            if conductor.owner != path && owner(&index, &conductor.owner) != Some(path) {
                continue;
            }
            let wire = conductor.designator.clone();
            let mut report = |outcome, message: String| {
                findings.push(Finding::new(
                    &index,
                    "conductor-length",
                    &conductor.id,
                    outcome,
                    vec![conductor.id.clone()],
                    message,
                ));
            };
            // An end that lands on nothing, a lead the layout sheet exposes,
            // runs on outside the cabinet, and one free on purpose, or one
            // the `open` check says is free, runs nowhere: the conductor's
            // length is its own, as stated, and not this layout's to
            // estimate. Where the sheet above lands it, it is estimated there.
            // A parent sheet may already have landed the exposed lead on
            // another assembly. Its route still leaves this panel.
            if conductor.ends().iter().any(|end| {
                end.lands.is_empty()
                    || (matches!(end.at, pf_ir::End::Io(_))
                        && end.lands.iter().all(|pin| !pf_ir::within(pin, path)))
            }) {
                continue;
            }
            let (ends_a, ends_b) = (end(&conductor.a), end(&conductor.b));
            let (a, b) = match (&ends_a[..], &ends_b[..]) {
                ([a], [b]) => (a.clone(), b.clone()),
                (a, b) => {
                    let (which, at) = if a.len() != 1 { ("a", a) } else { ("b", b) };
                    report(Outcome::Insufficient, match at.len() {
                        0 => format!("end {which} of {wire} lands on nothing the layout places, so its length is not estimated"),
                        _ => format!("end {which} of {wire} lands on {}, and which of them it runs to is not recorded",
                            at.iter().map(|(p, _)| named(p)).collect::<Vec<_>>().join(" and ")),
                    });
                    continue;
                }
            };
            let (length, route, through) = match (a.1, b.1) {
                (Some((_, la)), Some((_, lb))) => {
                    let (route, through) = run(&arranged, (&a.0, la), (&b.0, lb));
                    (route_length(&route), route, through)
                }
                // To a part on a face: along the enclosure's three axes.
                _ => match (
                    in_enclosure(&a.0, a.1.map(|(_, at)| at)),
                    in_enclosure(&b.0, b.1.map(|(_, at)| at)),
                ) {
                    (Some(x), Some(y)) => {
                        ((0..3).map(|k| (x[k] - y[k]).abs()).sum(), vec![], vec![])
                    }
                    _ => continue,
                },
            };
            let a = (a.0.as_str(), ());
            let b = (b.0.as_str(), ());
            let own = design.connections.iter().find(|c| c.id == conductor.id);
            // A length this tool wrote on an earlier build is not the sheet's.
            let authored = own
                .filter(|c| !c.provenance.contains_key("length"))
                .and_then(|c| millimetres(c.attributes.get("length")));
            // A lead its part fixes, a connector's moulded wires, is as long
            // as the part says, and held to its run as a stated length is.
            let fixed = own
                .and_then(|c| lead(design, c))
                .filter(|_| authored.is_none());
            let between = format!("{} and {}", named(a.0), named(b.0));
            // A cord is bought in the lengths it is sold in: the shortest
            // that covers the run, or none.
            let cord = own.and_then(|c| pf_aspects::Cord::of(design, c).ok().flatten());
            // A conductor the sheet gives no length is cut to its run, and a
            // cord bought in the shortest length that covers it: either
            // reaches, by construction.
            match (authored.or(fixed), &cord) {
                (Some(cut), _) if fixed.is_some() && cut + 1e-6 < length => report(Outcome::Fail, format!(
                    "{wire} is a {} lead, as its part states, and has {} to cover between {between}: {} short",
                    mm(cut), mm(length), mm(length - cut))),
                (Some(cut), _) if fixed.is_some() => report(Outcome::Pass, format!(
                    "{wire} is a {} lead, as its part states, and has {} to cover between {between}: {} to spare",
                    mm(cut), mm(length), mm(cut - length))),
                (None, Some(cord)) => match cord.bought(length) {
                    Some(bought) => report(Outcome::Pass, format!(
                        "{wire} is bought as {}, the shortest it is sold in that covers its run of {} between {between}",
                        mm(bought), mm(length))),
                    None => report(Outcome::Fail, format!(
                        "{wire} has {} to cover between {between}, and the longest it is sold in is {}",
                        mm(length), mm(cord.lengths().into_iter().fold(0.0, f64::max)))),
                },
                (None, None) => report(Outcome::Pass, format!(
                    "{wire} is cut to its run, {} between {between} on the layout", mm(length))),
                (Some(cut), _) if cut + 1e-6 < length => report(Outcome::Fail, format!(
                    "{wire} is {} and has {} to cover between {between}: {} short", mm(cut), mm(length), mm(length - cut))),
                (Some(cut), _) => report(Outcome::Pass, format!(
                    "{wire} is {} and has {} to cover between {between}: {} to spare", mm(cut), mm(length), mm(cut - length))),
            }
            estimates.push(Estimate {
                conductor: conductor.id.clone(),
                from: a.0.to_owned(),
                to: b.0.to_owned(),
                length,
                route,
                ducts: through,
                authored: authored.or(fixed),
            });
        }
    }

    arranged.unplaced = unplaced;
    arranged.estimates = estimates;
    arranged.enclosure = enclosure;
    Ok((arranged, findings))
}

/// How long a conductor is by its part, where its part fixes it: one of a
/// cable whose part states its `length`, the wires a connector is
/// delivered with or a cordset. None for one cut to its run.
pub fn lead(design: &Design, conductor: &pf_ir::Connection) -> Option<f64> {
    let cable = design.instance(conductor.cable.as_deref()?)?;
    millimetres(cable.aspects.get("part")?.get("length"))
}

/// The way a wire runs on a plate between where it lands on two placed
/// things, each by its path: from the one into the nearest duct it reaches
/// without crossing another duct or body, along the ducts, and out the same
/// way to the other; on a plate with no ducts, straight along the axes. Its
/// points, every leg along one axis, and the ducts it runs in.
pub fn run(
    arranged: &Arrangement,
    (a, la): (&str, [f64; 2]),
    (b, lb): (&str, [f64; 2]),
) -> (Vec<[f64; 2]>, Vec<String>) {
    // The bodies a wire may not cross between a part and a duct: every
    // placed one but the part it leaves.
    let bodies: Vec<(&str, Rect)> = (arranged.placed.iter())
        .filter(|(_, p)| p.on.is_empty())
        .filter_map(|(at, p)| {
            Some((
                at.as_str(),
                footprint(p.at, p.width?, p.height?, p.rotation),
            ))
        })
        .collect();
    let around = |own: &str| -> Vec<Rect> {
        (bodies.iter())
            .filter(|(at, _)| *at != own)
            .map(|(_, r)| *r)
            .collect()
    };
    let (around_a, around_b) = (around(a), around(b));
    ducted(&arranged.ducts, (la, &around_a), (lb, &around_b)).unwrap_or_else(|| {
        let mut direct = vec![];
        leg(&mut direct, la, lb, false);
        (direct, vec![])
    })
}

/// How long a route along the axes is, in mm.
pub fn length(route: &[[f64; 2]]) -> f64 {
    route_length(route)
}

/// The placed thing on a plate a port is on, the nearest one its instance
/// is or is part of, and where on it a wire to the port lands: the opening
/// of the port on the part's front where its type draws one, else the
/// part's centre. A part fitted into others, a bridge, takes no wire of its
/// own and is never the answer.
pub fn lands<'a>(
    design: &Design,
    arranged: &'a Arrangement,
    port: &str,
) -> Option<(&'a str, &'a Placed, [f64; 2])> {
    let index = design.index();
    let instance = design
        .ports
        .iter()
        .find(|p| p.id == port)?
        .instance
        .as_str();
    let (at, placed) = (arranged.placed.iter())
        .filter(|(_, p)| p.on.is_empty())
        .filter(|(at, _)| within(instance, at))
        .max_by_key(|(at, _)| at.len())?;
    Some((
        at.as_str(),
        placed,
        landing(design, &index, at, placed, port),
    ))
}

/// A jumper spans one aligned slot per leg. A shared potential alone
/// cannot locate it in 3D. Check the physical pitch in rail order, even
/// when lexical order puts terminal 10 ahead of terminal 2.
fn jumper_seat(
    index: &Index<'_>,
    instance: &Instance,
    hosts: &[String],
    placed: &BTreeMap<String, Placed>,
) -> Option<([f64; 2], f64)> {
    let part = instance.aspects.get("part")?;
    if part.get("kind")?.as_str()? != "jumper" || part.get("ways")?.as_u64()? != hosts.len() as u64
    {
        return None;
    }
    let pitch = dimension(part, "pitch")?;
    let depth = dimension(part, "depth")?;
    let mut slots = Vec::new();
    for host in hosts {
        let block = &placed[host];
        let slot = index
            .instance(host)?
            .aspects
            .get("part")?
            .get("jumper_slot")?;
        let y = block.at[1] + block.height? / 2.0 - millimetres(slot.get(0))?;
        let base = millimetres(slot.get(1))? - depth;
        if base < 0.0 {
            return None;
        }
        slots.push((block.at[0], y, base));
    }
    slots.sort_by(|a, b| a.0.total_cmp(&b.0));
    let &(left, y, base) = slots.first()?;
    // Different housing widths can put the middle of the slots off
    // centre relative to the outside edges of the terminal strip.
    let centre = (left + slots.last()?.0) / 2.0;
    slots
        .iter()
        .enumerate()
        .all(|(i, &(x, at, z))| {
            (x - left - i as f64 * pitch).abs() < EPSILON
                && (at - y).abs() < EPSILON
                && (z - base).abs() < EPSILON
        })
        .then_some(([centre, y], base))
}

/// Lay out one plate of the assembly at `path`: its rails packed from the
/// left in the order they are listed, the parts placed off any rail, its
/// ducts, and every part fitted into placed ones, a bridge, where its hosts
/// are. One `rail-fill` finding per rail, `{path}#{rail id}`. What makes it
/// a cabinet, an enclosure and the wires between its parts, is not here:
/// an assembly of several plates lays out each with this, and measures the
/// rest itself. The result's `unplaced`, `estimates` and `enclosure` are empty.
pub fn plate(
    design: &Design,
    path: &str,
    layout: &Layout,
    parts: &BTreeMap<String, Value>,
) -> Result<(Arrangement, Vec<Finding>), LayoutError> {
    let index = design.index();
    let resolved = |reference: &String| -> Result<Value, LayoutError> {
        parts.get(reference).cloned().ok_or_else(|| {
            LayoutError(format!(
                "the part {reference} was not resolved from its library"
            ))
        })
    };
    let named = |full: &str| {
        full.strip_prefix(path)
            .map_or(full, |rest| rest.trim_start_matches('/'))
            .to_owned()
    };
    let size = |instance: &Instance| {
        let part = aspect::<Part>(instance, "part").ok().flatten();
        let value = part.map(|part| Value::Object(part.0.into_iter().collect()));
        let of = |name| value.as_ref().and_then(|part| dimension(part, name));
        (of("width"), of("height"))
    };

    let mut absent = vec![];
    let mut placed = BTreeMap::new();
    let mut items = vec![];
    let mut findings = vec![];
    let mut rails = BTreeMap::new();
    let mut fill: Vec<(String, Outcome, Vec<String>, String)> = vec![];

    // A rail is packed from its left end in the order its parts are listed:
    // each starts where the one before it ends, so a position on a rail is
    // never authored and two parts on one rail cannot overlap.
    for (id, rail) in &layout.rails {
        let part = rail.part.as_ref().map(resolved).transpose()?;
        // A rail's catalogue width is its profile, across the run.
        let profile = part
            .as_ref()
            .and_then(|part| dimension(part, "width"))
            .unwrap_or(RAIL_PROFILE);
        let mut offset = 0.0;
        let mut holds = vec![];
        let mut used = Some(0.0);
        let mut unsized_: Option<String> = None;
        let mut count = 0;
        for held in &rail.holds {
            let width = match held {
                Held::Gap { gap } => {
                    offset += gap;
                    continue;
                }
                Held::Instance(relative) => {
                    let full = format!("{path}/{relative}");
                    let Some(instance) = index.instance(&full) else {
                        absent.push(format!(
                            "{relative} is on rail {id}, and {path} does not contain it"
                        ));
                        continue;
                    };
                    if let Ok(Some(Mount::Wall)) = aspect::<Mount>(instance, "mount") {
                        return refuse(format!(
                            "{relative} is on rail {id}, and it mounts on a wall; place it on the plate"
                        ));
                    }
                    let (width, height) = size(instance);
                    let left = offset;
                    // Seated at its line: its centre is as far from the
                    // rail as it reaches farther one way than the other.
                    let [above, below] = height.map_or([0.0; 2], |h| reach(instance, h));
                    let centre = [
                        rail.at[0] + left + width.unwrap_or(0.0) / 2.0,
                        rail.at[1] + (below - above) / 2.0,
                    ];
                    placed.insert(
                        full.clone(),
                        Placed {
                            at: centre,
                            rotation: None,
                            rail: Some(id.clone()),
                            offset: Some(left),
                            width,
                            height,
                            stand_off: None,
                            on: vec![],
                        },
                    );
                    holds.push(full.clone());
                    if width.is_none() && unsized_.is_none() {
                        unsized_ = Some(full);
                    }
                    width
                }
                Held::Item { part, name } => {
                    count += 1;
                    let record = resolved(part)?;
                    let (width, height) =
                        (dimension(&record, "width"), dimension(&record, "height"));
                    let item = name.clone().unwrap_or_else(|| format!("{id}.{count}"));
                    items.push(Item {
                        id: item.clone(),
                        part: record,
                        rail: id.clone(),
                        offset,
                        at: [rail.at[0] + offset + width.unwrap_or(0.0) / 2.0, rail.at[1]],
                        width,
                        height,
                    });
                    holds.push(item.clone());
                    if width.is_none() && unsized_.is_none() {
                        unsized_ = Some(item);
                    }
                    width
                }
            };
            used = used.zip(width).map(|(u, w)| u + w);
            offset += width.unwrap_or(0.0);
        }
        let used = used.map(|u| (u * 1000.0).round() / 1000.0);
        let subjects = || {
            let instances: Vec<String> = holds
                .iter()
                .filter(|h| h.starts_with(path))
                .cloned()
                .collect();
            if instances.is_empty() {
                vec![path.to_owned()]
            } else {
                instances
            }
        };
        // Each outcome is about the parts that caused it.
        let label = |held: &str| {
            if held.starts_with(path) {
                named(held)
            } else {
                held.to_owned()
            }
        };
        let (outcome, about, message) = if let Some(at) = &unsized_ {
            (
                Outcome::Insufficient,
                if at.starts_with(path) {
                    vec![at.clone()]
                } else {
                    subjects()
                },
                format!(
                    "{} is on rail {id} and its part states no width, so what follows it is not placed where it is",
                    label(at)
                ),
            )
        } else if offset > rail.length + EPSILON {
            let last = holds.last().map(|h| label(h)).unwrap_or_default();
            // What adds up, and what the sheet would change.
            let parts = used.unwrap_or(offset);
            let gaps = offset - parts;
            let made = if gaps > EPSILON {
                format!("its parts take {} and its gaps {}", mm(parts), mm(gaps))
            } else {
                format!("its parts take {}", mm(parts))
            };
            let change = if layout.source.as_deref() == Some(solve::SOLVED) {
                "move a row to another rail, take out a Gap, or a wider plate"
            } else {
                "move a part to another rail, or lengthen the rail in the layout file"
            };
            (
                Outcome::Fail,
                subjects(),
                format!(
                    "what rail {id} holds ends {} along it, with {last}, and the rail is {} long: {} too much; {made}: {change}",
                    mm(offset),
                    mm(rail.length),
                    mm(offset - rail.length)
                ),
            )
        } else {
            (
                Outcome::Pass,
                subjects(),
                format!(
                    "rail {id} holds {} parts in {} of {}",
                    holds.len(),
                    mm(offset),
                    mm(rail.length)
                ),
            )
        };
        fill.push((id.clone(), outcome, about, message));
        rails.insert(
            id.clone(),
            RailUse {
                at: rail.at,
                length: rail.length,
                part,
                profile,
                holds,
                used,
            },
        );
    }
    for (relative, placement) in &layout.placements {
        let full = format!("{path}/{relative}");
        // A sheet that is configured builds without some of what its layout
        // places. The build says what it found nothing for.
        let Some(instance) = index.instance(&full) else {
            absent.push(format!(
                "{relative} is placed, and {path} does not contain it"
            ));
            continue;
        };
        let (width, height) = size(instance);
        placed.insert(
            full,
            Placed {
                at: placement.at,
                rotation: placement.rotation,
                rail: None,
                offset: None,
                width,
                height,
                stand_off: None,
                on: vec![],
            },
        );
    }
    let mut ducts = BTreeMap::new();
    for (id, duct) in &layout.ducts {
        let part = duct.part.as_ref().map(resolved).transpose()?;
        let width = match (&part, duct.width) {
            (_, Some(width)) => width,
            (Some(part), None) => dimension(part, "width")
                .ok_or_else(|| LayoutError(format!("duct {id}'s part states no width")))?,
            (None, None) => unreachable!("a parsed duct has a part or a width"),
        };
        let length =
            ((duct.to[0] - duct.from[0]).powi(2) + (duct.to[1] - duct.from[1]).powi(2)).sqrt();
        ducts.insert(
            id.clone(),
            DuctUse {
                from: duct.from,
                to: duct.to,
                width,
                length,
                part,
            },
        );
    }
    for (id, outcome, subjects, message) in fill {
        findings.push(Finding::new(
            &index,
            "rail-fill",
            format_args!("{path}#{id}"),
            outcome,
            subjects,
            message,
        ));
    }

    // A part mounted into others, a bridge in the blocks it commons, is
    // where they are. Every port of it is joined by mounting, and the parts
    // on the other side of those joins are placed, so its place is theirs:
    // the layout never states it and never has to.
    {
        let construction = |instance: &Instance| -> Option<BTreeSet<String>> {
            let record = design.types.get(instance.ty.as_ref()?)?;
            let pins = record.get("construction")?.as_array()?;
            Some(
                pins.iter()
                    .filter_map(|pin| pin.as_str().map(str::to_owned))
                    .collect(),
            )
        };
        // The parts a mounted port touches: those with a mounted port on
        // its net. A clamp a conductor lands on shares the net, and holds
        // nothing fitted.
        let mut on_net: HashMap<&str, Vec<&str>> = HashMap::new();
        for port in &design.ports {
            let mounted = (index.instance(&port.instance))
                .and_then(construction)
                .is_some_and(|pins| pins.contains(&port.name));
            if mounted {
                on_net
                    .entry(port.net.as_str())
                    .or_default()
                    .push(port.instance.as_str());
            }
        }
        let mut fitted = vec![];
        for instance in (design.instances.iter())
            .filter(|i| i.kind == InstanceKind::Component && owner(&index, &i.path) == Some(path))
            .filter(|i| !placed.contains_key(&i.path))
        {
            let Some(mounted) = construction(instance) else {
                continue;
            };
            let ports: Vec<_> = design
                .ports
                .iter()
                .filter(|p| p.instance == instance.path)
                .collect();
            if ports.is_empty() || ports.iter().any(|p| !mounted.contains(&p.name)) {
                continue;
            }
            let mut hosts: Vec<String> = (ports.iter())
                .flat_map(|p| on_net.get(p.net.as_str()).into_iter().flatten())
                .filter(|host| **host != instance.path && placed.contains_key(**host))
                .map(|host| (*host).to_owned())
                .collect();
            hosts.sort();
            hosts.dedup();
            if hosts.is_empty() {
                continue;
            }
            let spans: Vec<_> = hosts.iter().map(|h| &placed[h]).collect();
            let left = spans
                .iter()
                .map(|p| p.at[0] - p.width.unwrap_or(0.0) / 2.0)
                .fold(f64::INFINITY, f64::min);
            let right = spans
                .iter()
                .map(|p| p.at[0] + p.width.unwrap_or(0.0) / 2.0)
                .fold(f64::NEG_INFINITY, f64::max);
            let y = spans.iter().map(|p| p.at[1]).sum::<f64>() / spans.len() as f64;
            let rail = spans[0]
                .rail
                .clone()
                .filter(|r| spans.iter().all(|p| p.rail.as_ref() == Some(r)));
            let (width, height) = size(instance);
            let seat = rail
                .as_ref()
                .and_then(|_| jumper_seat(&index, instance, &hosts, &placed));
            fitted.push((
                instance.path.clone(),
                Placed {
                    at: seat.map_or([(left + right) / 2.0, y], |s| s.0),
                    stand_off: seat.map(|s| s.1),
                    rotation: None,
                    rail,
                    offset: None,
                    width: width.or(Some(right - left)),
                    height,
                    on: hosts,
                },
            ));
        }
        placed.extend(fitted);
    }

    let arrangement = Arrangement {
        assembly: path.to_owned(),
        panel: layout.panel.clone(),
        rails,
        ducts,
        placed,
        items,
        unplaced: vec![],
        absent,
        estimates: vec![],
        enclosure: None,
        source: layout.source.clone(),
        doc: layout.doc.clone(),
    };
    Ok((arrangement, findings))
}

/// The `panel-fit` finding of a plate, with `id`, about the assembly at
/// `path`: everything mounted is on the plate, and nothing mounted is where
/// something else is, a part on another rail, a duct, a rail it is not
/// snapped onto. None for a layout with no panel, rail or duct.
pub fn fit(design: &Design, id: &str, path: &str, arranged: &Arrangement) -> Option<Finding> {
    fit_within(design, id, path, arranged, [0.0, 0.0], Holder::Cabinet)
}

/// What a plate is fitted into, which says what its sheet changes to make
/// it fit: a cabinet's `Panel`, or a rack's `Unit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    Cabinet,
    Unit,
}

/// [`fit`], with the parts let reach `room` mm past the panel's top and its
/// bottom: a rail unit in a rack, whose parts stand into the units above
/// and below it. Whether they meet anything there is the rack's to say.
pub fn fit_within(
    design: &Design,
    id: &str,
    path: &str,
    arranged: &Arrangement,
    room: [f64; 2],
    holder: Holder,
) -> Option<Finding> {
    let index = design.index();
    let named = |full: &str| {
        full.strip_prefix(path)
            .map_or(full, |rest| rest.trim_start_matches('/'))
            .to_owned()
    };
    let (placed, items, rails, ducts) = (
        &arranged.placed,
        &arranged.items,
        &arranged.rails,
        &arranged.ducts,
    );
    // Everything mounted has to be on the panel, and nothing mounted may be
    // where something else is: a part on another rail, a duct, a rail it is
    // not snapped onto.
    if arranged.panel.is_none() && rails.is_empty() && ducts.is_empty() {
        return None;
    }
    {
        let mut bodies: Vec<(String, Option<Rect>, Option<&str>)> = vec![];
        // What a body does not state, said for the ones that leave it out.
        let mut missing: Vec<String> = vec![];
        let mut body =
            |name: String, at, width: Option<f64>, height: Option<f64>, rotation, rail| {
                let lacks = match (width, height) {
                    (Some(_), Some(_)) => None,
                    (Some(_), None) => Some("height"),
                    (None, Some(_)) => Some("width"),
                    (None, None) => Some("width or height"),
                };
                if let Some(lacks) = lacks {
                    missing.push(format!("{name} states no {lacks}"));
                }
                let rect = width
                    .zip(height)
                    .map(|(w, h)| footprint(at, w, h, rotation));
                bodies.push((name, rect, rail));
            };
        for (at, p) in placed.iter().filter(|(_, p)| p.on.is_empty()) {
            body(
                named(at),
                p.at,
                p.width,
                p.height,
                p.rotation,
                p.rail.as_deref(),
            );
        }
        for item in items {
            body(
                item.id.clone(),
                item.at,
                item.width,
                item.height,
                None,
                Some(item.rail.as_str()),
            );
        }
        let mut fixed: Vec<(String, Rect, Option<&str>)> = vec![];
        for (id, rail) in rails {
            let half = rail.profile / 2.0;
            fixed.push((
                format!("rail {id}"),
                [
                    rail.at[0],
                    rail.at[1] - half,
                    rail.at[0] + rail.length,
                    rail.at[1] + half,
                ],
                Some(id.as_str()),
            ));
        }
        for (id, duct) in ducts {
            fixed.push((format!("duct {id}"), area(duct), None));
        }
        let mut clashes = vec![];
        let mut outside: Vec<(String, [f64; 4])> = vec![];
        if let Some(panel) = &arranged.panel {
            // A part may stand into the room; a rail or a duct is on the
            // plate itself.
            let plate = [0.0, 0.0, panel.width, panel.height];
            let room = [0.0, -room[0], panel.width, panel.height + room[1]];
            // How far past each edge, left, top, right and bottom.
            let past = |r: &Rect, plate: &Rect| {
                [
                    plate[0] - r[0],
                    plate[1] - r[1],
                    r[2] - plate[2],
                    r[3] - plate[3],
                ]
            };
            for (name, rect, _) in &bodies {
                if let Some(r) = rect {
                    let by = past(r, &room);
                    if by.iter().any(|d| *d > EPSILON) {
                        outside.push((name.clone(), by));
                    }
                }
            }
            for (name, rect, _) in &fixed {
                let by = past(rect, &plate);
                if by.iter().any(|d| *d > EPSILON) {
                    outside.push((name.clone(), by));
                }
            }
        }
        let sized: Vec<_> = bodies
            .iter()
            .filter_map(|(n, r, rail)| r.map(|r| (n, r, *rail)))
            .collect();
        for (i, (a, ra, _)) in sized.iter().enumerate() {
            for (b, rb, _) in &sized[i + 1..] {
                if overlap(ra, rb) {
                    clashes.push(format!("{a} overlaps {b} by {}", mm(depth(ra, rb))));
                }
            }
            for (f, rf, rail) in &fixed {
                // A part is snapped onto its own rail; any other is in its way.
                let own = rail.is_some() && sized[i].2 == *rail;
                if !own && overlap(ra, rf) {
                    clashes.push(format!("{a} overlaps {f} by {}", mm(depth(ra, rf))));
                }
            }
        }
        // Two ducts that join meet on purpose.
        let joined = |a: &str, b: &str| {
            let duct = |name: &str| name.strip_prefix("duct ").and_then(|id| ducts.get(id));
            duct(a)
                .zip(duct(b))
                .is_some_and(|(x, y)| joint(x, y).is_some())
        };
        for (i, (a, ra, _)) in fixed.iter().enumerate() {
            for (b, rb, _) in &fixed[i + 1..] {
                if overlap(ra, rb) && !joined(a, b) {
                    clashes.push(format!("{a} overlaps {b} by {}", mm(depth(ra, rb))));
                }
            }
        }
        let panel = arranged.panel.as_ref().map(|p| {
            format!(
                "the {} × {} panel{}",
                mm(p.width).trim_end_matches(" mm"),
                mm(p.height),
                if room == [0.0, 0.0] {
                    ""
                } else {
                    " and the rack above and below it"
                }
            )
        });
        let (outcome, message) = if !outside.is_empty() || !clashes.is_empty() {
            let mut said = vec![];
            if !outside.is_empty() {
                said.push(overflow(
                    design,
                    path,
                    arranged,
                    &outside,
                    &panel.clone().unwrap_or_default(),
                    holder,
                ));
            }
            if !clashes.is_empty() {
                said.push(clashes.join("; "));
            }
            (Outcome::Fail, said.join("; "))
        } else if !missing.is_empty() {
            (
                Outcome::Insufficient,
                format!(
                    "{}, so whether {} is not known",
                    missing.join(", "),
                    if arranged.panel.is_some() {
                        "everything fits the panel without overlapping"
                    } else {
                        "anything overlaps"
                    }
                ),
            )
        } else {
            let count =
                |n: usize, noun: &str| format!("{n} {noun}{}", if n == 1 { "" } else { "s" });
            (
                Outcome::Pass,
                format!(
                    "{}, {} and {} fit {} without overlapping",
                    count(bodies.len(), "part"),
                    count(rails.len(), "rail"),
                    count(ducts.len(), "duct"),
                    panel.unwrap_or_else(|| "the layout".into())
                ),
            )
        };
        Some(Finding::new(
            &index,
            "panel-fit",
            id,
            outcome,
            vec![path.to_owned()],
            message,
        ))
    }
}

/// What reaches past the plate's edges, by how much, and why: down the
/// plate, everything that runs across it, each with its height and the space
/// between, added up against the plate's height; across it, each rail and
/// each row on the plate that runs past, against its width. Then what the
/// sheet would change to make it fit.
fn overflow(
    design: &Design,
    path: &str,
    arranged: &Arrangement,
    outside: &[(String, [f64; 4])],
    panel: &str,
    holder: Holder,
) -> String {
    const EDGES: [&str; 4] = ["left", "top", "right", "bottom"];
    let named = |full: &str| {
        full.strip_prefix(path)
            .map_or(full, |rest| rest.trim_start_matches('/'))
            .to_owned()
    };
    let number = |value: f64| format!("{}", (value * 10.0).round() / 10.0);
    let mut said = vec![];
    for edge in [1, 3, 0, 2] {
        let word = EDGES[edge];
        let here: Vec<String> = (outside.iter())
            .filter(|(_, by)| by[edge] > EPSILON)
            .map(|(name, by)| format!("{name} by {}", mm(by[edge])))
            .collect();
        if !here.is_empty() {
            said.push(format!(
                "{} {} past the {word} edge of {panel}",
                and(&here),
                if here.len() == 1 { "reaches" } else { "reach" }
            ));
        }
    }
    let mut text = said.join("; ");
    let Some(plate) = &arranged.panel else {
        return text;
    };
    // The panel the sheet states, where it states one: what a change is
    // made to.
    let index = design.index();
    let stated = index.instance(path).and_then(solve::stated);
    let params = stated.as_ref().map(|(_, r)| solve::params(r));
    let solved = arranged.source.as_deref() == Some(solve::SOLVED);
    let in_rack = holder == Holder::Unit;
    let plate_stated = params.as_ref().is_some_and(|p| p.get("plate").is_some());
    let ducts_stated = params.as_ref().map_or(0, solve::ducts_stated);
    let rails = arranged.rails.len();

    if outside
        .iter()
        .any(|(_, by)| by[1] > EPSILON || by[3] > EPSILON)
    {
        // Down the plate: what runs across it, by its top edge.
        let mut across: Vec<(String, f64, f64)> = vec![];
        for (id, rail) in &arranged.rails {
            let mut top = rail.at[1] - rail.profile / 2.0;
            let mut bottom = rail.at[1] + rail.profile / 2.0;
            let mut tallest: Option<(f64, String)> = None;
            for (at, p) in (arranged.placed.iter()).filter(|(_, p)| p.rail.as_deref() == Some(id)) {
                if let Some(h) = p.height {
                    top = top.min(p.at[1] - h / 2.0);
                    bottom = bottom.max(p.at[1] + h / 2.0);
                    if tallest.as_ref().is_none_or(|(t, _)| h > *t) {
                        tallest = Some((h, named(at)));
                    }
                }
            }
            for item in (arranged.items.iter()).filter(|i| i.rail == *id) {
                if let Some(h) = item.height {
                    top = top.min(item.at[1] - h / 2.0);
                    bottom = bottom.max(item.at[1] + h / 2.0);
                }
            }
            let label = match tallest {
                Some((_, part)) => {
                    format!("rail {id} {} ({part} the tallest on it)", mm(bottom - top))
                }
                None => format!("rail {id} {}", mm(bottom - top)),
            };
            across.push((label, top, bottom));
        }
        // The parts on the plate, a row of them by the line they stand on.
        let mut rows: BTreeMap<i64, (Vec<String>, f64, f64)> = BTreeMap::new();
        for (at, p) in (arranged.placed.iter()).filter(|(_, p)| p.rail.is_none() && p.on.is_empty())
        {
            let Some(h) = p.height else { continue };
            let row = rows.entry((p.at[1] * 10.0).round() as i64).or_insert((
                vec![],
                f64::INFINITY,
                f64::NEG_INFINITY,
            ));
            row.0.push(named(at));
            row.1 = row.1.min(p.at[1] - h / 2.0);
            row.2 = row.2.max(p.at[1] + h / 2.0);
        }
        for (_, (parts, top, bottom)) in rows {
            across.push((
                format!("{} on the plate {}", and(&parts), mm(bottom - top)),
                top,
                bottom,
            ));
        }
        for (id, duct) in
            (arranged.ducts.iter()).filter(|(_, d)| (d.from[1] - d.to[1]).abs() < EPSILON)
        {
            let half = duct.width / 2.0;
            across.push((
                format!("duct {id} {}", mm(duct.width)),
                duct.from[1] - half,
                duct.from[1] + half,
            ));
        }
        across.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)));
        let mut terms = vec![];
        let mut reached: f64 = 0.0;
        for (label, top, bottom) in across {
            if top - reached > 0.05 {
                terms.push(mm(top - reached));
            }
            terms.push(label);
            reached = reached.max(bottom);
        }
        let over = reached - plate.height;
        text += &format!(
            "; from the top, the plate holds {}: {} down a plate {} tall, {} too many",
            terms.join(", "),
            mm(reached),
            mm(plate.height),
            mm(over.max(0.0)),
        );
        let mut change = vec![];
        if in_rack {
            change.push(
                "state the Ducts the Unit needs, as the policy lays one above every rail and below the last"
                    .to_owned(),
            );
        } else if solved && ducts_stated > 0 {
            change.push(format!(
                "drop one of the {ducts_stated} Ducts the Panel states"
            ));
        } else if solved && !arranged.ducts.is_empty() {
            change.push(
                "state the Ducts the Panel needs, as the policy lays one above every rail and band and below the last"
                    .to_owned(),
            );
        }
        if rails > 1 {
            change.push("move a rail's rows onto another rail".to_owned());
        }
        let needed = number(reached.ceil());
        change.push(if in_rack {
            format!("a Unit whose panel is at least {needed} mm tall")
        } else if !solved {
            format!("move them in the layout file, or a plate at least {needed} mm tall")
        } else if plate_stated {
            format!(
                "a taller plate, plate = (mm({}), mm({needed}))",
                number(plate.width)
            )
        } else {
            format!("an enclosure whose mounting panel is at least {needed} mm tall")
        });
        text += &format!(": {}", or(&change));
    }

    if outside
        .iter()
        .any(|(_, by)| by[0] > EPSILON || by[2] > EPSILON)
    {
        // Across the plate: each rail, and each row on the plate, that runs
        // past the side, with what it is made of.
        let mut runs = vec![];
        for (id, rail) in &arranged.rails {
            let end = rail.at[0] + rail.length;
            if end > plate.width + EPSILON || rail.at[0] < -EPSILON {
                runs.push(format!(
                    "rail {id} runs from {} to {} on a plate {} wide",
                    mm(rail.at[0]),
                    mm(end),
                    mm(plate.width)
                ));
            }
        }
        let mut rows: BTreeMap<i64, Vec<(f64, f64, String)>> = BTreeMap::new();
        for (at, p) in (arranged.placed.iter()).filter(|(_, p)| p.rail.is_none() && p.on.is_empty())
        {
            let Some(w) = p.width else { continue };
            rows.entry((p.at[1] * 10.0).round() as i64)
                .or_default()
                .push((p.at[0] - w / 2.0, p.at[0] + w / 2.0, named(at)));
        }
        for (_, mut row) in rows {
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (start, end) = (row[0].0, row.iter().map(|r| r.1).fold(f64::MIN, f64::max));
            if end <= plate.width + EPSILON && start >= -EPSILON {
                continue;
            }
            let mut terms = vec![];
            let mut reached = start;
            for (left, right, name) in &row {
                if left - reached > 0.05 {
                    terms.push(mm(left - reached));
                }
                terms.push(format!("{name} {}", mm(right - left)));
                reached = reached.max(*right);
            }
            runs.push(format!(
                "the row on the plate from {} holds {}: it ends at {} on a plate {} wide",
                mm(start),
                terms.join(", "),
                mm(end),
                mm(plate.width)
            ));
        }
        if !runs.is_empty() {
            let wider = if in_rack {
                "move a part to another Rail or Unit".to_owned()
            } else if !solved {
                "move them in the layout file, or a wider plate".to_owned()
            } else if plate_stated {
                "move a part to another OnPlate or Rail, or a wider plate".to_owned()
            } else {
                "move a part to another OnPlate or Rail, or an enclosure with a wider mounting panel"
                    .to_owned()
            };
            text += &format!("; {}: {wider}", runs.join("; "));
        }
    }
    text
}

/// Names in a sentence: `X1`, `X1 and X2`, `X1, X2 and X3`.
fn and(names: &[String]) -> String {
    joined(names, "and")
}

/// The same, as a choice: `X1 or X2`.
/// The same, as a choice, with a comma before the last of three or more,
/// since a choice may hold commas of its own: `a, b, or c`.
fn or(names: &[String]) -> String {
    match names {
        [rest @ .., last] if rest.len() > 1 => format!("{}, or {last}", rest.join(", ")),
        _ => joined(names, "or"),
    }
}

fn joined(names: &[String], word: &str) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {word} {last}", rest.join(", ")),
    }
}

/// Give each conductor the sheet states no length for the length its layout
/// estimates, recorded as derived by this tool, and each cord the shortest
/// length it is sold in that covers it; a cord no length covers gets none.
/// An authored length stands: it is the constraint the estimate was held
/// against.
pub fn annotate(design: &mut Design, arrangements: &[Arrangement]) {
    let estimated: HashMap<&str, f64> = (arrangements.iter())
        .flat_map(|a| &a.estimates)
        .filter(|estimate| estimate.authored.is_none())
        .map(|estimate| (estimate.conductor.as_str(), estimate.length))
        .collect();
    let bought: HashMap<String, Option<f64>> = (design.connections.iter())
        .filter_map(|c| {
            let length = estimated.get(c.id.as_str())?;
            let cord = pf_aspects::Cord::of(design, c).ok().flatten()?;
            Some((c.id.clone(), cord.bought(*length)))
        })
        .collect();
    for connection in &mut design.connections {
        let length = match bought.get(&connection.id) {
            Some(bought) => *bought,
            None => estimated.get(connection.id.as_str()).copied(),
        };
        if let Some(length) = length {
            let rounded = (length * 10.0).round() / 10.0;
            connection.derive("length", json!({"value": rounded, "unit": "mm"}), TOOL);
        }
    }
}

/// One line of an assembly's bill that its layout adds: mounting hardware
/// that is no instance, with where each piece of it is.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mounted {
    pub part: Value,
    /// Where each piece is: a rail or duct by its id, or an item by its id
    /// with the rail and offset it sits at.
    pub at: Vec<String>,
    /// For what is bought by length, rails and ducts, the length of each.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lengths: Vec<f64>,
}

/// What an arrangement adds to its assembly's bill: each rail and duct with
/// a part, by its cut length, and each item on a rail.
pub fn mounted(arrangement: &Arrangement) -> Vec<Mounted> {
    let mut lines: Vec<Mounted> = vec![];
    let mut add = |part: &Value, at: String, length: Option<f64>| match lines
        .iter_mut()
        .find(|line| &line.part == part)
    {
        Some(line) => {
            line.at.push(at);
            line.lengths.extend(length);
        }
        None => lines.push(Mounted {
            part: part.clone(),
            at: vec![at],
            lengths: length.into_iter().collect(),
        }),
    };
    for (id, rail) in &arrangement.rails {
        if let Some(part) = &rail.part {
            add(part, format!("rail {id}"), Some(rail.length));
        }
    }
    for (id, duct) in &arrangement.ducts {
        if let Some(part) = &duct.part {
            add(
                part,
                format!("duct {id}"),
                Some((duct.length * 10.0).round() / 10.0),
            );
        }
    }
    for item in &arrangement.items {
        add(
            &item.part,
            format!("{} on rail {} at {}", item.id, item.rail, mm(item.offset)),
            None,
        );
    }
    // The enclosure itself, the hardware on its faces, a gland or a door
    // handle, and the shafts from switches to their handles.
    if let Some(enclosure) = &arrangement.enclosure {
        if enclosure.instance.is_none() {
            add(&enclosure.part, "enclosure".to_owned(), None);
        }
        // A plate the enclosure takes that is ordered apart, by its own
        // order number; one supplied with it states none, or the part it
        // comes with.
        let ordered =
            |part: &&Value| part.get("mpn").is_some() && part.get("included_with").is_none();
        if let Some(plate) = enclosure.part.get("mounting_panel").filter(ordered) {
            add(plate, "mounting plate".to_owned(), None);
        }
        for plate in (enclosure.part.get("gland_plates").and_then(Value::as_array))
            .into_iter()
            .flatten()
            .filter(ordered)
        {
            add(plate, "gland plate".to_owned(), None);
        }
        let named = |p: &str| p.rsplit_once('/').map_or(p, |(_, n)| n).to_owned();
        for (face, used) in &enclosure.faces {
            for item in &used.items {
                if let Some(part) = &item.part {
                    let what = match (&item.turns, &item.cable) {
                        (Some(switch), _) => format!("handle of {}", named(switch)),
                        (None, Some(cable)) => format!("{} for {}", item.id, named(cable)),
                        (None, None) => item.id.clone(),
                    };
                    add(
                        part,
                        format!(
                            "{what} on the {face} at {}, {}",
                            mm(item.at[0]),
                            mm(item.at[1])
                        ),
                        None,
                    );
                }
            }
        }
        for shaft in &enclosure.shafts {
            if let Some(part) = &shaft.part {
                add(
                    part,
                    format!(
                        "shaft of {}, {} from its front to the door's outside",
                        named(&shaft.switch),
                        mm(shaft.distance)
                    ),
                    None,
                );
            }
        }
    }
    lines
}
