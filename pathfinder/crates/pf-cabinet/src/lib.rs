//! A cabinet, a board or a skid laid out: where its hardware sits, how full
//! its rails are, and how long a wire between two placed parts has to be.
//!
//! The layout is a file of its own beside the assembly's sheet,
//! `<sheet>.layout.json`. It names instances by path and can never create a
//! connection. Nothing here is in the kernel, and a design builds without it.
//!
//! A layout is either a drawing or a measurement. With no `units` its
//! positions only order a drawing, and nothing is computed from them. With
//! `"units": "mm"` they are dimensions: parts sit on rails at an offset, and
//! the distance between two of them is a length a wire has to cover. That
//! estimate is held against the length the sheet states, and where the sheet
//! states none it becomes the wire's length, recorded as derived by this
//! tool.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

use pf_assemblies::{aspect, Assembly, AssemblyKind, Conductor, Finding, Outcome, Part};
use pf_ir::{within, Design, Index, Instance, InstanceKind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// What a layout file is called, after the stem of its sheet.
pub const FILE_SUFFIX: &str = ".layout.json";

/// The name this crate records as the source of a value it derived.
pub const TOOL: &str = "pf-cabinet";

/// The two things this crate concludes from a measured layout.
pub const CHECKS: [&str; 2] = ["rail-fill", "wire-length"];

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enclosure {
    pub width: f64,
    pub height: f64,
}

/// A mounting rail, running right from `at`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rail {
    pub at: [f64; 2],
    pub length: f64,
}

/// A wiring duct between two points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Duct {
    pub from: [f64; 2],
    pub to: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
}

/// Where one instance sits: at a point, or on a rail at an offset from its
/// left end.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
    /// Clockwise, in degrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
}

/// A layout file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    /// The name the assembly gives itself. When stated it has to match, so
    /// a file copied beside the wrong sheet says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assembly: Option<String>,
    /// `mm` when positions are dimensions. Absent when they only order a
    /// drawing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enclosure: Option<Enclosure>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rails: BTreeMap<String, Rail>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ducts: BTreeMap<String, Duct>,
    /// Instances by path below the assembly. Placing a module places what
    /// it contains.
    pub placements: BTreeMap<String, Placement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
}

impl Layout {
    /// Read a file and check everything that can be checked without the
    /// design: units, references between its own records, dimensions.
    pub fn parse(text: &str) -> Result<Self, LayoutError> {
        let layout: Layout = serde_json::from_str(text).map_err(|e| LayoutError(e.to_string()))?;
        let measured = match layout.units.as_deref() {
            None => false,
            Some("mm") => true,
            Some(other) => {
                return refuse(format!("units are {other:?}; a measured layout is in mm"))
            }
        };
        let finite = |point: &[f64; 2]| point.iter().all(|c| c.is_finite());
        let positive = |value: f64| value.is_finite() && value > 0.0;
        let dimensioned =
            layout.enclosure.is_some() || !layout.rails.is_empty() || !layout.ducts.is_empty();
        if dimensioned && !measured {
            return refuse(
                "an enclosure, a rail or a duct is a dimension; the layout needs \"units\": \"mm\"",
            );
        }
        if let Some(enclosure) = &layout.enclosure {
            if !(positive(enclosure.width) && positive(enclosure.height)) {
                return refuse("the enclosure needs a positive width and height");
            }
        }
        for (id, rail) in &layout.rails {
            if !finite(&rail.at) || !positive(rail.length) {
                return refuse(format!("rail {id} needs a position and a positive length"));
            }
        }
        for (id, duct) in &layout.ducts {
            if !finite(&duct.from) || !finite(&duct.to) || duct.width.is_some_and(|w| !positive(w))
            {
                return refuse(format!(
                    "duct {id} needs two positions and, if any, a positive width"
                ));
            }
        }
        for (path, placement) in &layout.placements {
            match (&placement.at, &placement.rail, placement.offset) {
                (Some(at), None, None) if finite(at) => {}
                (None, Some(rail), Some(offset)) if offset.is_finite() && offset >= 0.0 => {
                    if !layout.rails.contains_key(rail) {
                        return refuse(format!(
                            "{path} is on rail {rail}, which the layout does not have"
                        ));
                    }
                }
                _ => {
                    return refuse(format!(
                        "{path} is placed either `at` a point or on a `rail` at an `offset`"
                    ))
                }
            }
            if placement.rotation.is_some_and(|r| !r.is_finite()) {
                return refuse(format!("{path} has a rotation that is not a number"));
            }
        }
        Ok(layout)
    }

    /// Whether positions are dimensions.
    pub fn measured(&self) -> bool {
        self.units.is_some()
    }
}

/// One placed instance, resolved.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Placed {
    pub at: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rail: Option<String>,
    /// How much rail it takes, from its part's stated width, in mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
}

/// A rail and what is on it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RailUse {
    pub at: [f64; 2],
    pub length: f64,
    /// What it holds, left to right.
    pub holds: Vec<String>,
    /// The widths of what it holds added up, when every one is stated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used: Option<f64>,
}

/// The length a wire has to cover between the two placed parts it joins.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Estimate {
    pub conductor: String,
    /// The placed instances its two ends are at.
    pub from: String,
    pub to: String,
    /// In mm, with no allowance for stripping or routing slack.
    pub length: f64,
    /// The length the sheet states, in mm, when it states one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authored: Option<f64>,
}

/// An assembly with its layout read against the design: what a panel
/// drawing is made from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Arrangement {
    pub assembly: String,
    /// Whether positions are dimensions in mm, or only order a drawing.
    pub measured: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enclosure: Option<Enclosure>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub rails: BTreeMap<String, RailUse>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ducts: BTreeMap<String, Duct>,
    /// Each placed instance, by its path in the design.
    pub placed: BTreeMap<String, Placed>,
    /// Hardware of this assembly the layout says nothing about. It is real
    /// and has no recorded position; none is invented.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unplaced: Vec<String>,
    /// What the layout places that this build of the assembly does not
    /// contain, said in words. A configured sheet leaves things out; a
    /// misspelt path looks the same, so it is never silent.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub absent: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub estimates: Vec<Estimate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
}

fn assembly(instance: &Instance) -> Option<Assembly> {
    aspect::<Assembly>(instance, "assembly").ok().flatten()
}

/// The assemblies a layout file lays out: every one that is not a harness,
/// which has a formboard instead. In path order.
pub fn assemblies(design: &Design) -> Vec<&Instance> {
    let mut found: Vec<_> = (design.instances.iter())
        .filter(|i| assembly(i).is_some_and(|a| a.kind != AssemblyKind::Harness))
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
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

fn mm(value: f64) -> String {
    format!("{} mm", (value * 10.0).round() / 10.0)
}

fn along(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs()
}

/// The point of a duct nearest to `p`.
fn nearest(duct: &Duct, p: [f64; 2]) -> [f64; 2] {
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

/// Read a layout against the assembly it belongs to. The result is the
/// layout with every position resolved, and one finding per rail and per
/// wire where positions are dimensions. A layout made for another assembly
/// is refused. An instance it places that this build does not contain is
/// listed and otherwise left out.
pub fn arrange(
    design: &Design,
    conductors: &[Conductor],
    path: &str,
    layout: &Layout,
) -> Result<(Arrangement, Vec<Finding>), LayoutError> {
    let index = design.index();
    let Some(stated) = index.instance(path).and_then(assembly) else {
        return refuse(format!("{path} is not an assembly"));
    };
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
    let named = |full: &str| {
        full.strip_prefix(path)
            .map_or(full, |rest| rest.trim_start_matches('/'))
            .to_owned()
    };
    let width = |instance: &Instance| {
        let part = aspect::<Part>(instance, "part").ok().flatten()?;
        millimetres(part.0.get("width"))
    };

    let mut absent = vec![];
    let mut placed = BTreeMap::new();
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
        let at = match (&placement.at, &placement.rail) {
            (Some(at), _) => *at,
            (None, Some(rail)) => {
                let rail = &layout.rails[rail];
                [rail.at[0] + placement.offset.unwrap_or(0.0), rail.at[1]]
            }
            (None, None) => unreachable!("a parsed placement has a point or a rail"),
        };
        placed.insert(
            full,
            Placed {
                at,
                rotation: placement.rotation,
                rail: placement.rail.clone(),
                width: width(instance),
            },
        );
    }
    // The nearest placed thing an instance is, or is part of.
    let place_of = |instance: &str| {
        (placed.iter())
            .filter(|(at, _)| within(instance, at))
            .max_by_key(|(at, _)| at.len())
            .map(|(at, placed)| (at.as_str(), placed))
    };

    // What this assembly is built from and the layout does not mention: its
    // own components, and each nested assembly as the one object it is.
    let conducting: BTreeSet<&str> = conductors.iter().map(|c| c.instance.as_str()).collect();
    let inside_conductor = |at: &str| conducting.iter().any(|c| within(at, c));
    let mut unplaced: Vec<String> = (design.instances.iter())
        .filter(|i| owner(&index, &i.path) == Some(path))
        .filter(|i| i.kind == InstanceKind::Component || i.aspects.contains_key("assembly"))
        .filter(|i| !inside_conductor(&i.path) && place_of(&i.path).is_none())
        .map(|i| i.path.clone())
        .collect();
    unplaced.sort();

    let mut findings = vec![];
    let mut rails = BTreeMap::new();
    for (id, rail) in &layout.rails {
        let mut holds: Vec<(&str, &Placed)> = (placed.iter())
            .filter(|(_, p)| p.rail.as_deref() == Some(id))
            .map(|(at, p)| (at.as_str(), p))
            .collect();
        holds.sort_by(|a, b| a.1.at[0].total_cmp(&b.1.at[0]));
        let widths: Option<Vec<f64>> = holds.iter().map(|(_, p)| p.width).collect();
        let used = widths.map(|widths| (widths.iter().sum::<f64>() * 1000.0).round() / 1000.0);
        let offset = |p: &Placed| p.at[0] - rail.at[0];
        let end = |p: &Placed| offset(p) + p.width.unwrap_or(0.0);
        let all = || {
            holds
                .iter()
                .map(|(at, _)| (*at).to_owned())
                .collect::<Vec<_>>()
        };
        // Each outcome is about the parts that caused it.
        let (outcome, subjects, message) = if let Some((at, _)) =
            holds.iter().find(|(_, p)| p.width.is_none())
        {
            let message = format!("{} is on rail {id} and its part states no width", named(at));
            (Outcome::Insufficient, vec![(*at).to_owned()], message)
        } else if let Some(pair) = holds
            .windows(2)
            .find(|pair| end(pair[0].1) > offset(pair[1].1) + 1e-6)
        {
            let message = format!(
                "on rail {id}, {} is {} wide from {} and {} starts at {}",
                named(pair[0].0),
                mm(pair[0].1.width.unwrap_or(0.0)),
                mm(offset(pair[0].1)),
                named(pair[1].0),
                mm(offset(pair[1].1))
            );
            (
                Outcome::Fail,
                vec![pair[0].0.to_owned(), pair[1].0.to_owned()],
                message,
            )
        } else if let Some((at, p)) = holds.last().filter(|(_, p)| end(p) > rail.length + 1e-6) {
            let message = format!(
                "{} ends {} along rail {id}, which is {} long",
                named(at),
                mm(end(p)),
                mm(rail.length)
            );
            (Outcome::Fail, vec![(*at).to_owned()], message)
        } else {
            let message = format!(
                "rail {id} holds {} parts in {} of {}",
                holds.len(),
                mm(used.unwrap_or(0.0)),
                mm(rail.length)
            );
            let subjects = if holds.is_empty() {
                vec![path.to_owned()]
            } else {
                all()
            };
            (Outcome::Pass, subjects, message)
        };
        findings.push(Finding::new(
            &index,
            "rail-fill",
            format_args!("{path}#{id}"),
            outcome,
            subjects,
            message,
        ));
        rails.insert(
            id.clone(),
            RailUse {
                at: rail.at,
                length: rail.length,
                holds: holds.iter().map(|(at, _)| (*at).to_owned()).collect(),
                used,
            },
        );
    }

    // A wire between two placed parts has a length to cover: straight along
    // a rail the two share, and through the nearest duct otherwise.
    let mut estimates = vec![];
    if layout.measured() {
        let instance_of: HashMap<&str, &str> = (design.ports.iter())
            .map(|port| (port.id.as_str(), port.instance.as_str()))
            .collect();
        let end = |end: &pf_assemblies::End| -> Vec<(&str, &Placed)> {
            let mut at: Vec<_> = (end.lands.iter())
                .filter_map(|port| instance_of.get(port.as_str()))
                .filter(|instance| !inside_conductor(instance))
                .filter_map(|instance| place_of(instance))
                .collect();
            at.sort_by_key(|(path, _)| *path);
            at.dedup_by_key(|(path, _)| *path);
            at
        };
        for conductor in conductors {
            if conductor.inside.is_some() || owner(&index, &conductor.instance) != Some(path) {
                continue;
            }
            let wire = named(&conductor.instance);
            let mut report = |outcome, message: String| {
                findings.push(Finding::new(
                    &index,
                    "wire-length",
                    &conductor.instance,
                    outcome,
                    vec![conductor.instance.clone()],
                    message,
                ));
            };
            let (a, b) = match (&end(&conductor.a)[..], &end(&conductor.b)[..]) {
                ([a], [b]) => (*a, *b),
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
            let direct = along(a.1.at, b.1.at);
            let shared = a.1.rail.is_some() && a.1.rail == b.1.rail;
            let ducted = (layout.ducts.values())
                .map(|duct| {
                    let (enter, leave) = (nearest(duct, a.1.at), nearest(duct, b.1.at));
                    along(a.1.at, enter) + along(enter, leave) + along(leave, b.1.at)
                })
                .min_by(f64::total_cmp);
            let length = if shared {
                direct
            } else {
                ducted.unwrap_or(direct)
            };
            let own = index.instance(&conductor.instance);
            // A length this tool wrote on an earlier build is not the sheet's.
            let authored = own
                .filter(|i| !i.provenance.contains_key("length"))
                .and_then(|i| millimetres(i.attributes.get("length")));
            let between = format!("{} and {}", named(a.0), named(b.0));
            match authored {
                None => report(Outcome::NotApplicable, format!(
                    "{wire} states no length; {} between {between} is estimated from the layout", mm(length))),
                Some(cut) if cut + 1e-6 < length => report(Outcome::Fail, format!(
                    "{wire} is {} and has {} to cover between {between}: {} short", mm(cut), mm(length), mm(length - cut))),
                Some(cut) => report(Outcome::Pass, format!(
                    "{wire} is {} and has {} to cover between {between}: {} to spare", mm(cut), mm(length), mm(cut - length))),
            }
            estimates.push(Estimate {
                conductor: conductor.instance.clone(),
                from: a.0.to_owned(),
                to: b.0.to_owned(),
                length,
                authored,
            });
        }
    }

    let arrangement = Arrangement {
        assembly: path.to_owned(),
        measured: layout.measured(),
        enclosure: layout.enclosure.clone(),
        rails,
        ducts: layout.ducts.clone(),
        placed,
        unplaced,
        absent,
        estimates,
        source: layout.source.clone(),
        doc: layout.doc.clone(),
    };
    Ok((arrangement, findings))
}

/// Give each wire the sheet states no length for the length its layout
/// estimates, recorded as derived by this tool. An authored length stands:
/// it is the constraint the estimate was held against.
pub fn annotate(design: &mut Design, arrangements: &[Arrangement]) {
    let estimated: HashMap<&str, f64> = (arrangements.iter())
        .flat_map(|a| &a.estimates)
        .filter(|estimate| estimate.authored.is_none())
        .map(|estimate| (estimate.conductor.as_str(), estimate.length))
        .collect();
    for instance in &mut design.instances {
        if let Some(length) = estimated.get(instance.path.as_str()) {
            let rounded = (length * 10.0).round() / 10.0;
            instance.derive("length", json!({"value": rounded, "unit": "mm"}), TOOL);
        }
    }
}
