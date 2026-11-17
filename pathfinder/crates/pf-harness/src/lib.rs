//! A harness on its formboard: where its hardware sits, which run of the
//! board each conductor takes, and whether it was cut long enough to get
//! there.
//!
//! This is the assembly crate for harnesses, at the explicit stage: it
//! builds exactly the formboard a file pins and reports what is not on it.
//! It chooses no route or position on its own.
//!
//! The design says what is connected to what. The formboard is a file of its
//! own beside the harness's sheet, `<sheet>.formboard.json`: nodes, some of
//! them placing an instance of the harness, and the segments between them
//! with their lengths. It names instances by path and can never create a
//! connection. Nothing here is in the kernel, and a design builds without it.
//!
//! Which segments carry which conductor is derived. A conductor's two ends
//! land on hardware, that hardware sits at nodes, and the route is the
//! shortest run of segments between the two. A segment lists what it
//! `carries` only to send a conductor another way on purpose.

mod reports;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

use pf_aspects::{aspect, Assembly, AssemblyKind, Conductor, Finding, Outcome, Part};
use pf_ir::{within, Design, Index, Instance, InstanceKind};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use reports::{connections, cutlist};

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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// A path below the harness: a connector, a splice, or a cable or wire
    /// whose free end is here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    /// Where the drawing puts it. The sheet is a diagram and not to scale.
    pub at: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// A run of the board between two nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub from: String,
    pub to: String,
    /// Its measured length. Without one, nothing routed through it has a
    /// routed length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Instances sent through this segment on purpose. Anything named in
    /// any segment takes exactly the segments that name it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carries: Vec<String>,
}

/// A formboard file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Formboard {
    /// The name the harness gives itself, `Harness(name = …)`. When stated
    /// it has to match, so a file copied beside the wrong sheet says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assembly: Option<String>,
    pub units: String,
    pub nodes: BTreeMap<String, Node>,
    pub segments: BTreeMap<String, Segment>,
    /// Where the dimensions came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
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
            if segment.length.is_some_and(|l| !l.is_finite() || l <= 0.0) {
                return refuse(format!("segment {id} needs a positive length"));
            }
        }
        Ok(board)
    }
}

/// The run of the board one carrier takes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Route {
    /// What is routed as one thing: a cable, or a conductor on its own.
    pub carrier: String,
    /// The conductors it is made of. A wire is its own only one.
    pub conductors: Vec<String>,
    /// The nodes its two ends are at, when the board places them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The segments it runs through, in order from `from`.
    pub segments: Vec<String>,
    /// Their lengths added up, in mm, when every one of them has a length.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// The length it is cut to, in mm, as the design states it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut: Option<f64>,
}

/// What runs through a section, as one thing a cut through the harness
/// shows: a cable with its cores, or a single wire.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MemberKind {
    Cable,
    Wire,
}

/// One member of a section.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Member {
    pub path: String,
    pub kind: MemberKind,
    /// A cable's conductors that run through the section, in the cable's
    /// own order: the order its ends declare them in, a screen's drain after
    /// its screen.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cores: Vec<String>,
    /// Its outside diameter in mm, where its type states one: a cable's
    /// part's `diameter`, a wire's `insulation`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diameter: Option<f64>,
}

/// A segment of the board as built: as authored, with what runs through it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Section {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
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
    pub without_diameter: Vec<String>,
}

/// A harness with its board read against the design: what a drawing of the
/// formboard and a cut list are made from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Harness {
    pub assembly: String,
    /// The board as authored, with instances as paths of the design.
    pub nodes: BTreeMap<String, Node>,
    /// The board's segments, with what runs through each, derived.
    pub segments: BTreeMap<String, Section>,
    pub routes: Vec<Route>,
    /// What the board names that this build of the harness does not
    /// contain, said in words. A configured sheet leaves things out; a
    /// misspelt path looks the same, so it is never silent.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub absent: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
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

/// The cable a conductor is a core of, when it is one: its parent, a module
/// with a part.
fn cable_of<'a>(index: &Index<'a>, assembly: &str, conductor: &str) -> Option<&'a Instance> {
    let parent = index.instance(conductor)?.parent.as_deref()?;
    (parent != assembly)
        .then(|| index.instance(parent))
        .flatten()
        .filter(|i| {
            i.kind == InstanceKind::Module && aspect::<Part>(i, "part").ok().flatten().is_some()
        })
}

/// What runs through one section, as members: each cable with its cores in
/// its own order, then each single wire.
fn members(
    index: &Index<'_>,
    assembly: &str,
    conductors: &[&Conductor],
    carries: &[String],
) -> (Vec<Member>, Vec<String>) {
    let by_path: HashMap<&str, &Conductor> = conductors
        .iter()
        .map(|c| (c.instance.as_str(), *c))
        .collect();
    let mut cables: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut wires = vec![];
    for path in carries {
        match cable_of(index, assembly, path) {
            Some(cable) => cables.entry(cable.path.clone()).or_default().push(path),
            None => wires.push(path.as_str()),
        }
    }
    let mut out = vec![];
    let mut cable_paths: Vec<&String> = cables.keys().collect();
    cable_paths.sort_by(|a, b| natural(a, b));
    for path in cable_paths {
        let cable = index.instance(path).unwrap();
        // The cable's own order: the fields of its end A, as declared, each
        // the net a conductor's end a is on; a drain lies on its screen's
        // nets and comes after it.
        let fields = (cable.aspects.get("pf.io"))
            .and_then(|io| io.get("A")?.get("fields")?.as_array().cloned())
            .unwrap_or_default();
        let order: Vec<&str> = (fields.iter())
            .filter_map(|field| cable.io.get(field.as_str()?).map(String::as_str))
            .collect();
        let rank = |core: &str| {
            let at = (by_path.get(core))
                .and_then(|c| order.iter().position(|net| *net == c.a.net))
                .unwrap_or(order.len());
            let drain = index
                .instance(core)
                .is_some_and(|i| i.attributes.contains_key("shield"));
            (at, drain)
        };
        let mut cores: Vec<&str> = cables[path].clone();
        cores.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| natural(a, b)));
        let part = aspect::<Part>(cable, "part").ok().flatten();
        out.push(Member {
            path: path.clone(),
            kind: MemberKind::Cable,
            cores: cores.into_iter().map(str::to_owned).collect(),
            diameter: part.and_then(|p| millimetres(p.0.get("diameter"))),
        });
    }
    wires.sort_by(|a, b| natural(a, b));
    for path in wires {
        out.push(Member {
            path: path.to_owned(),
            kind: MemberKind::Wire,
            cores: vec![],
            diameter: index
                .instance(path)
                .and_then(|i| millimetres(i.attributes.get("insulation"))),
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
}

impl<'a> Board<'a> {
    fn named(&self, path: &str) -> String {
        path.strip_prefix(self.harness)
            .and_then(|rest| rest.strip_prefix('/'))
            .unwrap_or(path)
            .to_owned()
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
    let absolute = |path: &str| format!("{assembly}/{path}");
    let mut absent = vec![];
    let mut placed = vec![];
    for (id, node) in &board.nodes {
        if let Some(instance) = &node.instance {
            let path = absolute(instance);
            // A sheet that is configured builds without some of what the
            // board places. The node is still a point of the board, and the
            // build says what it found nothing for.
            if index.instance(&path).is_none() {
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
    };

    // The conductors this harness is built from. One that is part of another
    // is routed with it, and one inside a nested assembly is that unit's.
    let mine: Vec<&Conductor> = (conductors.iter())
        .filter(|c| owner(&index, &c.instance) == Some(assembly))
        .collect();
    let instance_of: HashMap<&str, &str> = (design.ports.iter())
        .map(|port| (port.id.as_str(), port.instance.as_str()))
        .collect();
    // What an end lands on that is hardware: another conductor is not a
    // place, and where it is comes from that conductor's own ends, below.
    let conducting: BTreeSet<&str> = conductors.iter().map(|c| c.instance.as_str()).collect();
    let landed = |end: &pf_aspects::End| -> BTreeSet<&str> {
        (end.lands.iter())
            .filter_map(|port| instance_of.get(port.as_str()))
            .filter(|instance| !conducting.contains(*instance))
            .filter_map(|instance| on.node_of(instance))
            .collect()
    };
    // The cores of one cable are carried together, so a cable is routed as
    // one thing wherever its cores agree on where its two ends are.
    let mut groups: BTreeMap<&str, Vec<&Conductor>> = BTreeMap::new();
    for conductor in &mine {
        let parent = index
            .instance(&conductor.instance)
            .and_then(|i| i.parent.as_deref());
        let cable = parent.filter(|path| {
            *path != assembly
                && index.instance(path).is_some_and(|i| {
                    i.kind == InstanceKind::Module
                        && aspect::<Part>(i, "part").ok().flatten().is_some()
                })
        });
        groups
            .entry(cable.unwrap_or(&conductor.instance))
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
                    path: member.instance.clone(),
                    members: vec![member],
                    ends: [landed(&member.a), landed(&member.b)],
                });
            }
        } else {
            carriers.push(Carrier {
                path: path.to_owned(),
                members,
                ends,
            });
        }
    }

    // An end that lands on nothing placed may land on another conductor,
    // a drain lead on a screen, and is then where that one's end is.
    let end_of: HashMap<String, (usize, usize)> = (carriers.iter().enumerate())
        .flat_map(|(i, carrier)| {
            carrier.members.iter().flat_map(move |c| {
                [(&c.a, 0), (&c.b, 1)]
                    .map(|(end, n)| (format!("{}:{}", c.instance, end.name), (i, n)))
            })
        })
        .collect();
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
                    || carrier.members.iter().any(|c| c.instance == path)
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
        let free = on.node_of(&carrier.path);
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
            conductors: carrier.members.iter().map(|c| c.instance.clone()).collect(),
            from: None,
            to: None,
            segments: vec![],
            length: None,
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
        match (found.length, cut) {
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
            (Some(routed), None) => report(
                "route-length",
                Outcome::Insufficient,
                format!("{name} is routed {} and has no cut length", mm(routed)),
            ),
            (Some(routed), Some(cut)) if cut < routed => report(
                "route-length",
                Outcome::Fail,
                format!(
                    "{name} is cut {} and routed {}: {} short",
                    mm(cut),
                    mm(routed),
                    mm(routed - cut)
                ),
            ),
            (Some(routed), Some(cut)) => report(
                "route-length",
                Outcome::Pass,
                format!(
                    "{name} is cut {} and routed {}: {} to spare",
                    mm(cut),
                    mm(routed),
                    mm(cut - routed)
                ),
            ),
        }
        routes.push(found);
    }
    for (id, segment) in &board.segments {
        for entry in &segment.carries {
            if index.instance(&absolute(entry)).is_none() {
                absent.push(format!(
                    "segment {id} carries {entry}, which {assembly} does not contain"
                ));
            }
        }
    }

    let nodes = (board.nodes.iter())
        .map(|(id, node)| {
            let instance = node.instance.as_deref().map(absolute);
            let instance = instance.filter(|path| index.instance(path).is_some());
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
            let (members, without_diameter) = members(&index, assembly, &mine, &carries);
            (
                id.clone(),
                Section {
                    from: segment.from.clone(),
                    to: segment.to.clone(),
                    length: segment.length,
                    label: segment.label.clone(),
                    carries,
                    members,
                    without_diameter,
                },
            )
        })
        .collect();
    let harness = Harness {
        assembly: assembly.to_owned(),
        nodes,
        segments,
        routes,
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
        .filter(|c| owner(&index, &c.instance) == Some(assembly))
        .count();
    (count > 0).then(|| {
        Finding::new(
            &index,
            "route-membership",
            assembly,
            Outcome::Insufficient,
            vec![assembly.to_owned()],
            format!(
                "{assembly} has no formboard ({expected}), so where its {count} conductors run is not recorded"
            ),
        )
    })
}
