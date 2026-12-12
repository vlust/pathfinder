//! Route a harness through named sections. The diagram is independent of
//! the measured spans. Explicit carrier paths override shortest paths, and
//! section allowances increase the required cut without lengthening covers.
//! A sheet may state its sections directly, or provide a .formboard.json
//! file with measured runs and diagram positions.

mod reports;
pub mod sections;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

use pf_aspects::{aspect, Assembly, AssemblyKind, Conductor, Finding, Outcome, Part};
use pf_ir::{within, Design, Index, Instance};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use reports::{
    connections, cutlist, finishes, label_list, terminations, work_tables, WorkTables,
};

/// The name this crate's derived values carry.
pub const TOOL: &str = "pf-harness";

/// What a formboard file is called, after the stem of its sheet.
pub const FILE_SUFFIX: &str = ".formboard.json";

/// The three things this crate concludes about a routed carrier.
pub const CHECKS: [&str; 3] = ["route-membership", "route-continuity", "route-length"];

/// A formboard file that cannot be read, or does not fit its harness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormboardError(pub String);

impl fmt::Display for FormboardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FormboardError {}

fn refuse<T>(message: impl Into<String>) -> Result<T, FormboardError> {
    Err(FormboardError(message.into()))
}

/// A point of the board. With an `instance` it is where that part of the
/// harness sits; without one it is a breakout, where the bundle divides and
/// no conductor does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "FormboardNode")]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// A path below the harness: a connector, a splice, or a cable or wire
    /// whose free end is here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub instance: Option<String>,
    /// Where the drawing puts it. The sheet is a diagram and not to scale.
    pub at: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
}

/// A run of the board between two nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub from: String,
    pub to: String,
    /// Its measured length. Without one, nothing routed through it has a
    /// routed length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub length: Option<f64>,
    /// Extra length in mm for conductors and cables, separate from the span.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub allowance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
    /// Instances sent through this segment on purpose. Anything named in
    /// any segment takes exactly the segments that name it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carries: Vec<String>,
}

/// A formboard file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Formboard {
    /// The name the harness gives itself, `Harness(name = …)`. When stated
    /// it has to match, so a file copied beside the wrong sheet says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assembly: Option<String>,
    pub units: String,
    pub nodes: BTreeMap<String, Node>,
    /// A file beside a sheet that states its sections pins nodes only, and
    /// has none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub segments: BTreeMap<String, Segment>,
    /// Where the dimensions came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub doc: Option<String>,
}

impl Formboard {
    /// Read a file and check everything that can be checked without the
    /// design: units, references between its own records, dimensions.
    pub fn parse(text: &str) -> Result<Self, FormboardError> {
        let board: Formboard =
            serde_json::from_str(text).map_err(|error| FormboardError(error.to_string()))?;
        if board.units != "mm" {
            return refuse(format!("units are {:?}; a formboard is in mm", board.units));
        }
        let mut placed = BTreeMap::new();
        for (id, node) in &board.nodes {
            if !node.at.iter().all(|c| c.is_finite()) {
                return refuse(format!("node {id} is not at a finite position"));
            }
            if let Some(instance) = &node.instance {
                if let Some(other) = placed.insert(instance, id) {
                    return refuse(format!(
                        "{instance} is placed twice, at {other} and at {id}"
                    ));
                }
            }
        }
        for (id, segment) in &board.segments {
            for end in [&segment.from, &segment.to] {
                if !board.nodes.contains_key(end) {
                    return refuse(format!("segment {id} ends at {end}, which is not a node"));
                }
            }
            if segment.from == segment.to {
                return refuse(format!("segment {id} starts and ends at {}", segment.from));
            }
            if segment.allowance.is_some_and(|l| !l.is_finite() || l < 0.0) {
                return refuse(format!("segment {id} needs a non-negative allowance"));
            }
            if segment.length.is_some_and(|l| !l.is_finite() || l <= 0.0) {
                return refuse(format!("segment {id} needs a positive length"));
            }
        }
        Ok(board)
    }
}

/// The run of the board one carrier takes.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Route {
    /// What is routed as one thing: a cable, or a conductor on its own.
    pub carrier: String,
    /// The conductors it is made of, by connection id. A conductor on its
    /// own is its only one.
    pub conductors: Vec<String>,
    /// The nodes its two ends are at, when the board places them.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub to: Option<String>,
    /// The segments it runs through, in order from `from`.
    pub segments: Vec<String>,
    /// Their lengths added up, in mm, when every one of them has a length.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub length: Option<f64>,
    /// Extra length in mm for conductors and cables, separate from the span.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub allowance: Option<f64>,
    /// The length it is cut to, in mm, as the design states it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cut: Option<f64>,
}

impl Route {
    /// Minimum cut, with each service allowance counted once.
    pub fn required(&self) -> Option<f64> {
        self.length
            .map(|length| length + self.allowance.unwrap_or_default())
    }
}

/// What runs through a section, as one thing a cut through the harness
/// shows: a cable with its conductors, or a conductor on its own.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum MemberKind {
    Cable,
    Conductor,
}

/// One member of a section.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Member {
    pub path: String,
    pub kind: MemberKind,
    /// A cable's conductors that run through the section, in the cable's
    /// own order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub conductors: Vec<String>,
    /// Its outside diameter in mm, where its type states one: a cable's
    /// part's `diameter`, a conductor's `insulation`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub diameter: Option<f64>,
}

/// A segment of the board as built: as authored, with what runs through it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Section {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub length: Option<f64>,
    /// Extra length in mm for conductors and cables, separate from the span.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub allowance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
    /// The conductors that run through it, derived.
    pub carries: Vec<String>,
    /// The same conductors as a cut through the section shows them: cables
    /// first, each with its cores, then single wires, each group by
    /// designator in natural order (W2 before W10).
    pub members: Vec<Member>,
    /// The members whose type states no outside diameter, which a drawing
    /// of the cross-section cannot size.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub without_diameter: Vec<String>,
    /// The bundle's outside diameter in mm, when every member states its
    /// own: the circle that holds their cross sections at a fill of
    /// `BUNDLE_FILL`. A rule of thumb for round members, not a measurement.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub diameter: Option<f64>,
}

/// One label on a harness: its text, derived from designators, the marker
/// it is printed on, what it is on and where on the board.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Label {
    pub text: String,
    pub part: Value,
    /// A conductor's end, `<connection>#a`, or a cable's side,
    /// `<cable>#b`.
    pub on: String,
    /// The board node it is at, where the board places one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub at: Option<String>,
}

/// The labels a harness's sheet asks for, `Labels(conductor = ..., cable =
/// ...)`: one on each conductor end that lands on a connector or a splice,
/// its text the conductor's designator and the part and cavity it lands
/// on; one on each end of a cable, its designator. A marker that does not
/// fit what it goes on, by the diameters both state, is a finding.
pub fn labels(
    design: &Design,
    conductors: &[Conductor],
    harness: &Harness,
) -> (Vec<Label>, Vec<Finding>) {
    let index = design.index();
    let path = harness.assembly.as_str();
    let Some(stated) = index
        .instance(path)
        .and_then(|i| i.aspects.get("pf.labels"))
    else {
        return (vec![], vec![]);
    };
    let node_of = |instance: &str| {
        (harness.nodes.iter())
            .find(|(_, node)| node.instance.as_deref() == Some(instance))
            .map(|(id, _)| id.clone())
    };
    let local = |p: &str| p.strip_prefix(&format!("{path}/")).unwrap_or(p).to_owned();
    let range = |part: &Value| -> Option<(f64, f64)> {
        let r = part.get("fits")?.as_array()?;
        Some((millimetres(r.first())?, millimetres(r.get(1))?))
    };
    let mut labels = vec![];
    let mut findings = vec![];
    let mut fit = |text: &str, part: &Value, diameter: Option<f64>, subject: &str| {
        let (Some(d), Some((low, high))) = (diameter, range(part)) else {
            return;
        };
        if d < low || d > high {
            let mpn = part
                .get("mpn")
                .and_then(Value::as_str)
                .unwrap_or("its marker");
            findings.push(Finding::new(
                &index,
                "label-fit",
                format_args!("{subject}#label"),
                Outcome::Fail,
                vec![subject.to_owned()],
                format!(
                    "label {text}: {mpn} fits {} to {}, and what it goes on is {}",
                    mm(low),
                    mm(high),
                    mm(d)
                ),
            ));
        }
    };
    if let Some(part) = stated.get("conductor") {
        for conductor in conductors
            .iter()
            .filter(|c| c.by == "conductor" && builder(&index, c) == Some(path))
        {
            for end in conductor.ends() {
                let [port] = &end.lands[..] else { continue };
                let Some(at) = design.ports.iter().find(|p| &p.id == port) else {
                    continue;
                };
                let instance = index.instance(&at.instance);
                let onto = instance.is_some_and(|i| {
                    i.aspects.contains_key("mating")
                        || aspect::<Part>(i, "part")
                            .ok()
                            .flatten()
                            .is_some_and(|p| p.is("splice"))
                });
                if !onto {
                    continue;
                }
                let cavity = at.name.strip_prefix("back.").unwrap_or(&at.name);
                let text = format!("{} {}-{cavity}", conductor.designator, local(&at.instance));
                let insulation = millimetres(conductor.attributes.get("insulation"));
                fit(&text, part, insulation, &conductor.id);
                labels.push(Label {
                    text,
                    part: part.clone(),
                    on: end.key(&conductor.id),
                    at: node_of(&at.instance),
                });
            }
        }
    }
    if let Some(part) = stated.get("cable") {
        let cables: BTreeSet<&str> = (conductors.iter())
            .filter(|c| builder(&index, c) == Some(path))
            .filter_map(|c| c.cable.as_deref())
            .collect();
        for cable in cables {
            let instance = index.instance(cable);
            let designator = local(cable);
            let diameter = instance
                .and_then(|i| aspect::<Part>(i, "part").ok().flatten())
                .and_then(|p| millimetres(p.0.get("diameter")));
            for side in ["a", "b"] {
                // Where its conductors' ends on that side land, or its own
                // free end's node.
                let landed = (conductors.iter())
                    .filter(|c| c.cable.as_deref() == Some(cable))
                    .filter_map(|c| c.end(side))
                    .filter_map(|end| end.lands.first())
                    .filter_map(|port| design.ports.iter().find(|p| &p.id == port))
                    .find_map(|p| node_of(&p.instance))
                    .or_else(|| {
                        harness
                            .nodes
                            .contains_key(&format!("{designator}.{side}"))
                            .then(|| format!("{designator}.{side}"))
                    });
                fit(&designator, part, diameter, cable);
                labels.push(Label {
                    text: designator.clone(),
                    part: part.clone(),
                    on: format!("{cable}#{side}"),
                    at: landed,
                });
            }
        }
    }
    (labels, findings)
}

/// The share of a bundle's cross section its members fill: round wires and
/// cables laid together leave the rest as gaps between them.
pub const BUNDLE_FILL: f64 = 0.75;

/// A harness with its board read against the design: what a drawing of the
/// formboard and a cut list are made from.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Harness {
    pub assembly: String,
    /// The board as authored, with instances as paths of the design.
    pub nodes: BTreeMap<String, Node>,
    /// The board's segments, with what runs through each, derived.
    pub segments: BTreeMap<String, Section>,
    pub routes: Vec<Route>,
    /// The cover over each section that has one, by segment: cut to the
    /// section's length, on the harness's bill.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub covers: BTreeMap<String, Value>,
    /// Every label the harness's `Labels` puts on it, derived.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub labels: Vec<Label>,
    /// What the board names that this build of the harness does not
    /// contain, said in words. A configured sheet leaves things out; a
    /// misspelt path looks the same, so it is never silent.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub absent: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub doc: Option<String>,
}

fn is_harness(instance: &Instance) -> bool {
    aspect::<Assembly>(instance, "assembly")
        .ok()
        .flatten()
        .is_some_and(|assembly| assembly.kind == AssemblyKind::Harness)
}

/// The nearest assembly an instance is part of. A nested assembly is its
/// own unit, laid out by its own tool.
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

/// Designators compared the way a reader counts: a run of digits as a
/// number, so W2 comes before W10.
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    fn parts(text: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = vec![];
        for c in text.chars() {
            let digit = c.is_ascii_digit();
            match out.last_mut() {
                Some((was, run)) if *was == digit => run.push(c),
                _ => out.push((digit, c.to_string())),
            }
        }
        out
    }
    let (x, y) = (parts(a), parts(b));
    for (p, q) in x.iter().zip(&y) {
        let order = match (p.0, q.0) {
            (true, true) => (p.1.len(), &p.1).cmp(&(q.1.len(), &q.1)),
            _ => p.1.cmp(&q.1),
        };
        if order.is_ne() {
            return order;
        }
    }
    x.len().cmp(&y.len())
}

/// The nearest assembly a conductor is built in: the module that states
/// it, or the assembly it is part of.
fn builder<'a>(index: &Index<'a>, conductor: &Conductor) -> Option<&'a str> {
    let module = index.instance(&conductor.owner)?;
    if module.aspects.contains_key("assembly") {
        return Some(&module.path);
    }
    owner(index, &conductor.owner)
}

/// What a carrier is called in a harness and on its board: a cable's path,
/// or for a conductor on its own its connection id.
fn carrier_of(conductor: &Conductor) -> &str {
    conductor.cable.as_deref().unwrap_or(&conductor.id)
}

/// What runs through one section, as members: each cable with its
/// conductors in its own order, then each conductor on its own.
fn members(
    index: &Index<'_>,
    conductors: &[&Conductor],
    carries: &[String],
) -> (Vec<Member>, Vec<String>) {
    let by_id: HashMap<&str, &Conductor> = conductors.iter().map(|c| (c.id.as_str(), *c)).collect();
    let mut cables: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut alone = vec![];
    for id in carries {
        match by_id.get(id.as_str()).and_then(|c| c.cable.as_deref()) {
            Some(cable) => cables.entry(cable.to_owned()).or_default().push(id),
            None => alone.push(id.as_str()),
        }
    }
    let mut out = vec![];
    let mut cable_paths: Vec<&String> = cables.keys().collect();
    cable_paths.sort_by(|a, b| natural(a, b));
    for path in cable_paths {
        let mut members: Vec<&str> = cables[path].clone();
        members.sort_by(|a, b| natural(a, b));
        let part = index
            .instance(path)
            .and_then(|cable| aspect::<Part>(cable, "part").ok().flatten());
        out.push(Member {
            path: path.clone(),
            kind: MemberKind::Cable,
            conductors: members.into_iter().map(str::to_owned).collect(),
            diameter: part.and_then(|p| millimetres(p.0.get("diameter"))),
        });
    }
    alone.sort_by(|a, b| natural(a, b));
    for id in alone {
        out.push(Member {
            path: id.to_owned(),
            kind: MemberKind::Conductor,
            conductors: vec![],
            diameter: by_id
                .get(id)
                .and_then(|c| millimetres(c.attributes.get("insulation"))),
        });
    }
    let without = (out.iter())
        .filter(|m| m.diameter.is_none())
        .map(|m| m.path.clone())
        .collect();
    (out, without)
}

fn millimetres(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    (value.get("unit")?.as_str()? == "mm").then(|| value.get("value")?.as_f64())?
}

fn mm(value: f64) -> String {
    format!("{} mm", (value * 1000.0).round() / 1000.0)
}

/// What is routed as one thing, before it is routed.
struct Carrier<'a> {
    path: String,
    /// What the board places for it: its cable, also for a core of one that
    /// is routed on its own, so a core's flying lead is where its cable is.
    placed: String,
    members: Vec<&'a Conductor>,
    /// The nodes each end's conductors land at, for end a and end b.
    ends: [BTreeSet<&'a str>; 2],
}

/// Where one end of a carrier is, or why that is not known.
enum At<'a> {
    Node(&'a str),
    Unplaced(String),
}

struct Board<'a> {
    harness: &'a str,
    board: &'a Formboard,
    /// Each placed instance, as a path of the design, and its node.
    placed: Vec<(String, &'a str)>,
    /// What each conductor is called: its designator, by connection id.
    designators: HashMap<&'a str, &'a str>,
}

impl<'a> Board<'a> {
    fn named(&self, path: &str) -> String {
        if let Some(designator) = self.designators.get(path) {
            return (*designator).to_owned();
        }
        let named = path
            .strip_prefix(self.harness)
            .and_then(|rest| rest.strip_prefix('/'))
            .unwrap_or(path);
        pf_ir::unescape(named.strip_prefix("connection:").unwrap_or(named))
    }

    /// The node that places `path` or the nearest thing it is part of.
    fn node_of(&self, path: &str) -> Option<&'a str> {
        (self.placed.iter())
            .filter(|(instance, _)| within(path, instance))
            .max_by_key(|(instance, _)| instance.len())
            .map(|(_, node)| *node)
    }

    /// The shortest run of segments between two nodes: by length, and by
    /// the number of segments where lengths do not decide.
    fn path(&self, from: &str, to: &str) -> Option<Vec<&'a str>> {
        let mut best: BTreeMap<&str, (f64, usize, Vec<&'a str>)> = BTreeMap::new();
        best.insert(from, (0.0, 0, vec![]));
        let mut done = BTreeSet::new();
        loop {
            let (at, (length, hops, via)) = (best.iter())
                .filter(|(node, _)| !done.contains(*node))
                .min_by(|a, b| (a.1 .0, a.1 .1).partial_cmp(&(b.1 .0, b.1 .1)).unwrap())
                .map(|(node, cost)| (*node, cost.clone()))?;
            if at == to {
                return Some(via);
            }
            done.insert(at);
            for (id, segment) in &self.board.segments {
                let next = match (segment.from == at, segment.to == at) {
                    (true, _) => segment.to.as_str(),
                    (_, true) => segment.from.as_str(),
                    _ => continue,
                };
                let cost = (length + segment.length.unwrap_or(0.0), hops + 1);
                if best.get(next).is_none_or(|old| cost < (old.0, old.1)) {
                    let mut via = via.clone();
                    via.push(id.as_str());
                    best.insert(next, (cost.0, cost.1, via));
                }
            }
        }
    }

    /// Put the segments that name a carrier in order from one node to the
    /// other. They are a route only if they are one unbroken run.
    fn stated(&self, mut left: BTreeSet<&'a str>, from: &str, to: &str) -> Option<Vec<&'a str>> {
        let (mut at, mut run) = (from, vec![]);
        while at != to || !left.is_empty() {
            let mut next = left.iter().filter_map(|id| {
                let segment = &self.board.segments[*id];
                match (segment.from == at, segment.to == at) {
                    (true, _) => Some((*id, segment.to.as_str())),
                    (_, true) => Some((*id, segment.from.as_str())),
                    _ => None,
                }
            });
            let (id, node) = next.next()?;
            if next.next().is_some() {
                return None;
            }
            left.remove(id);
            run.push(id);
            at = node;
        }
        Some(run)
    }
}

/// Read a formboard against the harness it belongs to. The result is the
/// board with every carrier's route, and one finding per carrier and check.
/// A board made for another harness is refused. An instance it names that
/// this build does not contain is listed and otherwise left out.
pub fn route(
    design: &Design,
    conductors: &[Conductor],
    assembly: &str,
    board: &Formboard,
) -> Result<(Harness, Vec<Finding>), FormboardError> {
    let index = design.index();
    let Some(harness) = index.instance(assembly).filter(|i| is_harness(i)) else {
        return refuse(format!("{assembly} is not a harness"));
    };
    let stated = aspect::<Assembly>(harness, "assembly").ok().flatten();
    let name = stated.as_ref().and_then(|a| a.attrs.get("name")?.as_str());
    if let Some(expected) = board.assembly.as_deref() {
        if Some(expected) != name && expected != harness.name() {
            return refuse(format!(
                "the formboard is for {expected:?}, and {assembly} is {:?}",
                name.unwrap_or(harness.name())
            ));
        }
    }
    // A board names an instance by its path in the harness, and a
    // conductor on its own, which is no instance, by its name.
    let absolute = |path: &str| {
        let instance = format!("{assembly}/{path}");
        let conductor = format!("{assembly}/connection:{}", pf_ir::escape(path));
        if index.instance(&instance).is_none()
            && design.connections.iter().any(|c| c.id == conductor)
        {
            conductor
        } else {
            instance
        }
    };
    let exists = |path: &str| {
        index.instance(path).is_some() || design.connections.iter().any(|c| c.id == path)
    };
    let mut absent = vec![];
    let mut placed = vec![];
    for (id, node) in &board.nodes {
        if let Some(instance) = &node.instance {
            let path = absolute(instance);
            // A sheet that is configured builds without some of what the
            // board places. The node is still a point of the board, and the
            // build says what it found nothing for.
            if !exists(&path) {
                absent.push(format!(
                    "node {id} places {instance}, which {assembly} does not contain"
                ));
                continue;
            }
            placed.push((path, id.as_str()));
        }
    }
    let on = Board {
        harness: assembly,
        board,
        placed,
        designators: (conductors.iter())
            .map(|c| (c.id.as_str(), c.designator.as_str()))
            .collect(),
    };

    // The conductors this harness is built from. One that is part of another
    // is routed with it, and one inside a nested assembly is that unit's.
    let mine: Vec<&Conductor> = (conductors.iter())
        .filter(|c| c.by == "conductor" && builder(&index, c) == Some(assembly))
        .collect();
    let instance_of: HashMap<&str, &str> = (design.ports.iter())
        .map(|port| (port.id.as_str(), port.instance.as_str()))
        .collect();
    // The placed things an end lands on. An end landing on nothing placed,
    // a drain in a splice the board does not place, is where the other
    // conductors in the same port are, below.
    let landed = |end: &pf_aspects::End| -> BTreeSet<&str> {
        (end.lands.iter())
            .filter_map(|port| instance_of.get(port.as_str()))
            .filter_map(|instance| on.node_of(instance))
            .collect()
    };
    // The conductors of one cable are carried together, so a cable is
    // routed as one thing wherever they agree on where its two ends are.
    let mut groups: BTreeMap<&str, Vec<&Conductor>> = BTreeMap::new();
    for conductor in &mine {
        groups
            .entry(carrier_of(conductor))
            .or_default()
            .push(conductor);
    }
    let mut carriers = vec![];
    for (path, members) in groups {
        let ends = [0, 1].map(|end| {
            let of = |c: &&Conductor| landed(if end == 0 { &c.a } else { &c.b });
            members.iter().flat_map(of).collect::<BTreeSet<_>>()
        });
        if members.len() > 1 && ends.iter().any(|nodes| nodes.len() > 1) {
            // A cable whose cores part ways is routed core by core.
            for member in members {
                carriers.push(Carrier {
                    path: member.id.clone(),
                    placed: path.to_owned(),
                    members: vec![member],
                    ends: [landed(&member.a), landed(&member.b)],
                });
            }
        } else {
            carriers.push(Carrier {
                path: path.to_owned(),
                placed: path.to_owned(),
                members,
                ends,
            });
        }
    }

    // An end that lands on nothing placed may share its port with another
    // conductor's end, a drain lead with its screen in a splice, and is then
    // where that one's end is.
    let mut end_of: HashMap<&str, Vec<(usize, usize)>> = HashMap::new();
    for (i, carrier) in carriers.iter().enumerate() {
        for c in &carrier.members {
            for (end, n) in [(&c.a, 0), (&c.b, 1)] {
                for pin in &end.lands {
                    end_of.entry(pin.as_str()).or_default().push((i, n));
                }
            }
        }
    }
    let direct: Vec<[BTreeSet<&str>; 2]> = carriers.iter().map(|c| c.ends.clone()).collect();
    for carrier in &mut carriers {
        for end in 0..2 {
            if !carrier.ends[end].is_empty() {
                continue;
            }
            let lands =
                (carrier.members.iter())
                    .flat_map(|c| if end == 0 { &c.a.lands } else { &c.b.lands });
            carrier.ends[end] = lands
                .filter_map(|port| end_of.get(port.as_str()))
                .flatten()
                .flat_map(|(other, at)| direct[*other][*at].iter().copied())
                .collect();
        }
    }

    let overridden = |carrier: &Carrier| -> BTreeSet<&str> {
        let mut through = BTreeSet::new();
        for (id, segment) in &board.segments {
            for entry in &segment.carries {
                let path = absolute(entry);
                if within(&carrier.path, &path)
                    || carrier.placed == path
                    || carrier.members.iter().any(|c| c.id == path)
                {
                    through.insert(id.as_str());
                }
            }
        }
        through
    };

    let mut routes = vec![];
    let mut findings = vec![];
    let mut carried: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for carrier in &carriers {
        let name = on.named(&carrier.path);
        let mut report = |check: &str, outcome, message: String| {
            findings.push(Finding::new(
                &index,
                check,
                &carrier.path,
                outcome,
                vec![carrier.path.clone()],
                message,
            ));
        };
        // A free end, a flying lead, is where the board places the carrier
        // itself. Only one end can be: two free ends are nowhere.
        let free = on.node_of(&carrier.placed);
        let at =
            |end: usize| match carrier.ends[end].iter().collect::<Vec<_>>()[..] {
                [node] => At::Node(node),
                [] => match free.filter(|_| !carrier.ends[1 - end].is_empty()) {
                    Some(node) => At::Node(node),
                    None => At::Unplaced(format!(
                        "end {} of {name} lands on nothing the formboard places",
                        ["a", "b"][end]
                    )),
                },
                ref several => {
                    At::Unplaced(format!(
                "end {} of {name} lands at {}, and which of them it runs to is not recorded",
                ["a", "b"][end],
                several.iter().map(|n| **n).collect::<Vec<_>>().join(" and ")
            ))
                }
            };
        let cut = index
            .instance(&carrier.path)
            .and_then(|i| millimetres(i.attributes.get("length")))
            .or_else(|| millimetres(carrier.members.first()?.attributes.get("length")));
        let mut found = Route {
            carrier: carrier.path.clone(),
            conductors: carrier.members.iter().map(|c| c.id.clone()).collect(),
            from: None,
            to: None,
            segments: vec![],
            length: None,
            allowance: None,
            cut,
        };
        let (from, to) = match (at(0), at(1)) {
            (At::Node(from), At::Node(to)) => (from, to),
            (At::Unplaced(why), _) | (_, At::Unplaced(why)) => {
                report(
                    "route-membership",
                    Outcome::Insufficient,
                    format!("{why}, so where it runs is not recorded"),
                );
                report(
                    "route-length",
                    Outcome::NotApplicable,
                    format!("{name} is not routed"),
                );
                routes.push(found);
                continue;
            }
        };
        found.from = Some(from.to_owned());
        found.to = Some(to.to_owned());
        let through = overridden(carrier);
        let run = if through.is_empty() {
            on.path(from, to)
        } else {
            let run = on.stated(through.clone(), from, to);
            let listed = through.iter().copied().collect::<Vec<_>>().join(", ");
            match &run {
                Some(_) => report("route-continuity", Outcome::Pass,
                    format!("{name} is sent through {listed}, one unbroken run from {from} to {to}")),
                None => report("route-continuity", Outcome::Fail,
                    format!("{name} is sent through {listed}, which is not one unbroken run from {from} to {to}")),
            }
            run
        };
        let Some(run) = run else {
            if through.is_empty() {
                report(
                    "route-membership",
                    Outcome::Fail,
                    format!("{name} runs from {from} to {to}, and no segments join them"),
                );
            } else {
                report(
                    "route-membership",
                    Outcome::Insufficient,
                    format!("where {name} runs between {from} and {to} is not one route"),
                );
            }
            report(
                "route-length",
                Outcome::NotApplicable,
                format!("{name} is not routed"),
            );
            routes.push(found);
            continue;
        };
        let lengths: Option<Vec<f64>> = run.iter().map(|id| board.segments[*id].length).collect();
        found.segments = run.iter().map(|id| (*id).to_owned()).collect();
        found.length = lengths.map(|lengths| lengths.iter().sum());
        let extra: f64 = run
            .iter()
            .filter_map(|id| board.segments[*id].allowance)
            .sum();
        found.allowance = (extra > 0.0).then_some(extra);
        for id in &run {
            carried
                .entry(id)
                .or_default()
                .extend(found.conductors.iter().cloned());
        }
        report(
            "route-membership",
            Outcome::Pass,
            match run.len() {
                0 => format!("{name} stays at {from}"),
                _ => format!("{name} runs from {from} to {to} through {}", run.join(", ")),
            },
        );
        let requirement = |total| match found.allowance {
            Some(extra) => format!("{} including {} allowance", mm(total), mm(extra)),
            None => mm(total),
        };
        match (found.required(), cut) {
            (Some(0.0), None) => report(
                "route-length",
                Outcome::Insufficient,
                format!("{name} stays at {from}, so its jumper needs an explicit cut length"),
            ),
            (None, _) => report(
                "route-length",
                Outcome::Insufficient,
                format!(
                    "{name} runs through {}, which has no length",
                    run.iter()
                        .filter(|id| board.segments[**id].length.is_none())
                        .copied()
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ),
            // For a split cable this is the requirement for one core.
            (Some(routed), None) => report(
                "route-length",
                Outcome::NotApplicable,
                format!("{name} requires {} from its route", requirement(routed)),
            ),
            (Some(routed), Some(cut)) if cut + 1e-9 < routed => report(
                "route-length",
                Outcome::Fail,
                format!(
                    "{name} is cut {} and routed {}: {} short",
                    mm(cut),
                    requirement(routed),
                    mm(routed - cut)
                ),
            ),
            (Some(routed), Some(cut)) => report(
                "route-length",
                Outcome::Pass,
                format!(
                    "{name} is cut {} and routed {}: {} to spare",
                    mm(cut),
                    requirement(routed),
                    mm(cut - routed)
                ),
            ),
        }
        routes.push(found);
    }
    for (id, segment) in &board.segments {
        for entry in &segment.carries {
            if !exists(&absolute(entry)) {
                absent.push(format!(
                    "segment {id} carries {entry}, which {assembly} does not contain"
                ));
            }
        }
    }

    let nodes = (board.nodes.iter())
        .map(|(id, node)| {
            let instance = node.instance.as_deref().map(absolute);
            let instance = instance.filter(|path| exists(path));
            (
                id.clone(),
                Node {
                    instance,
                    ..node.clone()
                },
            )
        })
        .collect();
    let segments = (board.segments.iter())
        .map(|(id, segment)| {
            let mut carries = carried.remove(id.as_str()).unwrap_or_default();
            carries.sort();
            let (members, without_diameter) = members(&index, &mine, &carries);
            let diameter = (without_diameter.is_empty() && !members.is_empty()).then(|| {
                let area: f64 = members
                    .iter()
                    .filter_map(|m| m.diameter)
                    .map(|d| d * d)
                    .sum();
                ((area / BUNDLE_FILL).sqrt() * 10.0).round() / 10.0
            });
            (
                id.clone(),
                Section {
                    from: segment.from.clone(),
                    to: segment.to.clone(),
                    length: segment.length,
                    allowance: segment.allowance,
                    label: segment.label.clone(),
                    carries,
                    members,
                    without_diameter,
                    diameter,
                },
            )
        })
        .collect();
    let harness = Harness {
        assembly: assembly.to_owned(),
        nodes,
        segments,
        routes,
        covers: BTreeMap::new(),
        labels: vec![],
        absent,
        source: board.source.clone(),
        doc: board.doc.clone(),
    };
    Ok((harness, findings))
}

/// A harness nobody has laid out: one finding that says so, and says how
/// many conductors that leaves without a route. A harness with nothing to
/// route has nothing to report.
pub fn unrouted(
    design: &Design,
    conductors: &[Conductor],
    assembly: &str,
    expected: &str,
) -> Option<Finding> {
    let index = design.index();
    let count = (conductors.iter())
        .filter(|c| c.by == "conductor" && builder(&index, c) == Some(assembly))
        .count();
    (count > 0).then(|| {
        Finding::new(
            &index,
            "route-membership",
            assembly,
            Outcome::Insufficient,
            vec![assembly.to_owned()],
            format!(
                "{assembly} has no formboard ({expected}), so where its {count} {}s run is not recorded",
                pf_aspects::words(pf_aspects::Domain::Electrical.as_str()).built()
            ),
        )
    })
}

/// What a harness whose sheet states its sections leaves out of them, said
/// as findings: a part of it on no section, which no route can reach, and
/// a section nothing runs through.
pub fn layout_findings(design: &Design, harness: &Harness) -> Vec<Finding> {
    let index = design.index();
    let path = harness.assembly.as_str();
    let placed: BTreeSet<String> = (harness.nodes.values())
        .filter_map(|node| node.instance.as_ref())
        .map(|at| {
            if at.starts_with(&format!("{path}/")) {
                at.clone()
            } else {
                format!("{path}/{at}")
            }
        })
        .collect();
    let cables: BTreeSet<&str> = (design.connections.iter())
        .filter_map(|c| c.cable.as_deref())
        .collect();
    let name = |p: &str| p.strip_prefix(&format!("{path}/")).unwrap_or(p).to_owned();
    let mut findings = vec![];
    for instance in design.instances.iter().filter(|i| {
        i.kind == pf_ir::InstanceKind::Component
            && owner(&index, &i.path) == Some(path)
            && !cables.contains(i.path.as_str())
            && !placed.contains(&i.path)
            && design.ports.iter().any(|p| p.instance == i.path)
    }) {
        findings.push(Finding::new(
            &index,
            "harness-layout",
            format_args!("{}#section", instance.path),
            Outcome::Fail,
            vec![instance.path.clone()],
            format!(
                "{} is on no section of {}, so nothing that lands on it is routed",
                name(&instance.path),
                name(path)
            ),
        ));
    }
    for (id, cover) in &harness.covers {
        let Some(section) = harness.segments.get(id) else {
            continue;
        };
        let range = cover
            .get("expansion")
            .and_then(Value::as_array)
            .and_then(|r| Some((millimetres(r.first())?, millimetres(r.get(1))?)));
        let designation = cover
            .get("mpn")
            .and_then(Value::as_str)
            .unwrap_or("its cover");
        let (outcome, message) = match (section.diameter, range) {
            (Some(d), Some((low, high))) if d >= low && d <= high => (Outcome::Pass, format!(
                "section {id}'s bundle, {}, is within {designation}'s {} to {}", mm(d), mm(low), mm(high))),
            (Some(d), Some((low, high))) => (Outcome::Fail, format!(
                "section {id}'s bundle, {}, is outside {designation}'s {} to {}", mm(d), mm(low), mm(high))),
            (None, _) => (Outcome::Insufficient, format!(
                "section {id}'s bundle states no diameter, so whether {designation} fits it is not known")),
            (_, None) => (Outcome::Insufficient, format!(
                "{designation} states no range it fits, so whether it fits section {id} is not known")),
        };
        findings.push(Finding::new(
            &index,
            "harness-cover",
            format_args!("{path}#{id}.cover"),
            outcome,
            vec![path.to_owned()],
            message,
        ));
    }
    for (id, section) in &harness.segments {
        if section.carries.is_empty() {
            findings.push(Finding::new(
                &index,
                "harness-layout",
                format_args!("{path}#{id}"),
                Outcome::Fail,
                vec![path.to_owned()],
                format!(
                    "section {id} from {} to {} carries nothing",
                    section.from, section.to
                ),
            ));
        }
    }
    findings
}

/// A cable whose ends fan out is still cut once. Keep the longest
/// required run for the cutting table, withholding a derived length when
/// any of the runs is unknown.
fn cut_routes<'a>(design: &Design, harnesses: &'a [Harness]) -> BTreeMap<String, &'a Route> {
    let cables: HashMap<_, _> = design
        .connections
        .iter()
        .filter_map(|c| Some((c.id.as_str(), c.cable.as_deref()?)))
        .collect();
    let mut groups = BTreeMap::<String, Vec<&Route>>::new();
    for route in harnesses.iter().flat_map(|h| &h.routes) {
        let path = cables
            .get(route.carrier.as_str())
            .copied()
            .unwrap_or(&route.carrier);
        groups.entry(path.to_owned()).or_default().push(route);
    }
    groups
        .into_iter()
        .filter_map(|(path, runs)| {
            if runs.len() > 1 && runs.iter().any(|r| r.required().is_none_or(|n| n <= 0.0)) {
                return None;
            }
            let longest = runs
                .into_iter()
                .max_by(|a, b| a.required().partial_cmp(&b.required()).unwrap())?;
            Some((path, longest))
        })
        .collect()
}

/// Apply a derived length to both the cable and its conductors, or to a
/// loose conductor. Never infer a zero-length cut for a local jumper.
pub fn annotate(design: &mut Design, harnesses: &[Harness]) {
    let derived: BTreeMap<String, f64> = cut_routes(design, harnesses)
        .into_iter()
        .filter_map(|(path, route)| {
            Some((
                path,
                route
                    .required()
                    .filter(|l| *l > 0.0 && route.cut.is_none())?,
            ))
        })
        .collect();
    // Round up to a tenth to avoid silently deriving a cut shorter than its span.
    let rounded = |length: f64| {
        let tenths = (length * 10.0 - 1e-9).ceil().max(1.0);
        serde_json::json!({"value": tenths / 10.0, "unit": "mm"})
    };
    for instance in &mut design.instances {
        if let Some(length) = derived.get(instance.path.as_str()) {
            instance.derive("length", rounded(*length), TOOL);
        }
    }
    for connection in &mut design.connections {
        let carrier = connection
            .cable
            .as_deref()
            .unwrap_or(connection.id.as_str());
        if let Some(length) = derived.get(carrier) {
            connection.derive("length", rounded(*length), TOOL);
        }
    }
}
