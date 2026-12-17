//! A system's top level, as the bodies and parts it is made of and the runs
//! that join them.
//!
//! This is the assembly crate for the `system` kind, at the explicit stage:
//! it derives exactly what the design states and reports what it cannot
//! place. It chooses nothing and guesses nothing.
//!
//! From one system module's own children it derives:
//!
//! - each **body**: a child module that is not a harness, such as a cabinet
//!   or a junction box, with the **connectors** it is reached at: the mating
//!   housings inside it whose ports are on its boundary and which are not
//!   mated to another housing inside it;
//! - each **part**: a child component that is not a cable, such as a valve,
//!   a tank, an instrument or a supply;
//! - each **run** between them: a harness; a cable, which is the connections
//!   that name it; or a conductor or a pipe of the system's own in no cable.
//!   Two ports that touch are a mate and run nowhere;
//! - each **joint**: two harnesses' housings mated to each other, where one
//!   harness plugs into the next, as a test article's cable plugs into a
//!   rack's panel harness. Each harness lands on the joint as it would on a
//!   body's connector.
//!
//! A part joined to another part at a port with nothing built between them,
//! a transmitter on a tank's nozzle, is [`Attached`] to it.
//!
//! For each run it derives where it lands ([`Landing`]): on which body or
//! part, and at which of its connectors (a harness's plug mated to a
//! cabinet's receptacle) or ports (a lead on a terminal, a cable's
//! conductor on an instrument's pin). An end that lands on no body or part
//! of the system is a finding that names the run and the end.
//!
//! Its documents are the interconnect drawing, which the viewer draws from
//! the derived [`System`] and nothing else, and the cable list
//! ([`cable_list`]).
use std::collections::{BTreeMap, BTreeSet};

use pf_aspects::{aspect, Assembly, AssemblyKind, Conductor, Finding, Outcome, Part};
use pf_ir::{within, Boundary, Design, Index, Instance, InstanceKind};
use serde::Serialize;
use serde_json::{json, Value};

/// The check a run end that lands on nothing is reported under.
pub const CHECK: &str = "system-landing";

/// What a system's top level is made of, and where each run lands.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct System {
    /// The system's module.
    pub assembly: String,
    /// Its child modules that are not harnesses, by path.
    pub bodies: Vec<Body>,
    /// Its child components that are not cables, by path.
    pub parts: Vec<String>,
    /// Everything that runs between its bodies and parts, by id.
    pub runs: Vec<Run>,
    /// Each part joined to another part at a port with nothing built
    /// between them, by part.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub attached: Vec<Attached>,
    /// Where two of its harnesses plug into each other, by id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub joints: Vec<Joint>,
}

/// Two harnesses' housings mated to each other: a place on the drawing
/// that both harnesses land on, each at the other's housing.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
pub struct Joint {
    /// The two housings' paths, joined by `+`, in path order.
    pub id: String,
    /// The two housings, in path order.
    pub housings: Vec<String>,
    /// The harness each housing is in, in the same order.
    pub runs: Vec<String>,
}

/// A part joined to another at one of its ports with nothing built between
/// them: a transmitter on a tank's nozzle, a probe in its well. It stands
/// where that port is.
///
/// Two parts are joined so where a net holds one port of each and nothing
/// else, and no connection builds it. The part with fewer ports in that
/// net's domain is the one attached; of two with as many, the second by
/// path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
pub struct Attached {
    /// The part attached, and its port that touches.
    pub part: String,
    pub port: String,
    /// The part it is attached to, and the port it touches there.
    pub to: String,
    pub at: String,
}

/// A body of a system: an assembly that stands somewhere, and the
/// connectors it is reached at from outside.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Body {
    pub path: String,
    /// The mating housings inside it whose ports are on its boundary, by
    /// path.
    pub connectors: Vec<String>,
}

/// What a run is: what is bought and laid as one piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum RunKind {
    /// A harness: a module of its own, built on its formboard.
    Harness,
    /// A cable: the conductors that name it.
    Cable,
    /// A conductor in no cable.
    Conductor,
    /// A pipe.
    Pipe,
    /// A network cord: bought made, plugged into a jack at each end.
    Cord,
}

/// One run between bodies and parts.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Run {
    /// The harness's or the cable's path, or the connection's id.
    pub id: String,
    pub kind: RunKind,
    /// What is printed on it.
    pub designator: String,
    /// The connections it is made of, in id order.
    pub connections: Vec<String>,
    /// Where it lands, in the order of [`Landing`]'s fields.
    pub lands: Vec<Landing>,
    /// The body or part it leaves: where the first of its connections, in
    /// id order, lands with its end `a`. A cable's end A is where its sheet
    /// starts it; a harness leaves where it is plugged in.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<String>,
    /// The ends that leave it at an io field and land on nothing, by field.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub open: Vec<Open>,
    /// What the interconnect drawing draws of it, by [`fold`]: one leg per
    /// place it lands. A run of two legs is a line, of more a bundle.
    pub legs: Vec<Leg>,
}

/// Ends of a run that leave it at one io field of its owner and land on
/// nothing there: a spare leg nobody has landed yet.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
pub struct Open {
    /// The io the ends leave at, as its owner names it: `spare`.
    pub io: String,
    pub ends: Vec<String>,
    /// The run's own housing that leaves there, mated to one outside the
    /// system: a vehicle harness's umbilical receptacle.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plug: Option<String>,
}

/// One leg of a run on the interconnect drawing: one place it lands.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
pub struct Leg {
    /// The body or part it lands on; none for an open leg.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub on: Option<String>,
    /// The housing it is mated to, for a leg that is a mated connector.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub connector: Option<String>,
    /// The run's own housing mated to it, for a leg that is a mated
    /// connector.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plug: Option<String>,
    /// The ports its leads land on, for a leg of leads.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub ports: Vec<String>,
    /// The io it leaves at, for an open leg.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub io: Option<String>,
    /// The connection ends in it.
    pub ends: Vec<String>,
}

/// A leg's place: on, connector, io.
type Place = (Option<String>, Option<String>, Option<String>);

/// What folds into one thing on the interconnect drawing: the one rule for
/// it, and the viewer has none of its own.
///
/// The interconnect drawing folds by what is one physical thing. A run is
/// drawn whole: a cable is one line, and a harness is one bundle with one
/// leg per place it lands. A mated connector is a place. All the leads that
/// land in one body or part without a connector are one place. The ends
/// that leave at one io field and land on nothing are one place, left open.
/// A conductor or a pipe in no cable is a run of its own, and so its own
/// line.
///
/// Nothing else folds: two runs are never one, so two cables between the
/// same two bodies are two lines. The Schematic folds nothing at all: it
/// draws one line per connection, and a cable is the box its conductors
/// pass through.
pub fn fold(lands: &[Landing], open: &[Open]) -> Vec<Leg> {
    let mut legs: BTreeMap<Place, Leg> = BTreeMap::new();
    for landing in lands {
        let key = (Some(landing.on.clone()), landing.connector.clone(), None);
        let leg = legs.entry(key).or_insert_with(|| Leg {
            on: Some(landing.on.clone()),
            connector: landing.connector.clone(),
            plug: landing.plug.clone(),
            ports: vec![],
            io: None,
            ends: vec![],
        });
        leg.ports.extend(landing.port.clone());
        leg.ends.extend(landing.ends.iter().cloned());
    }
    for one in open {
        let key = (None, None, Some(one.io.clone()));
        let leg = legs.entry(key).or_insert_with(|| Leg {
            on: None,
            connector: None,
            plug: one.plug.clone(),
            ports: vec![],
            io: Some(one.io.clone()),
            ends: vec![],
        });
        leg.ends.extend(one.ends.iter().cloned());
    }
    legs.into_values()
        .map(|mut leg| {
            leg.ports.sort();
            leg.ends.sort();
            leg
        })
        .collect()
}

/// One place a run lands: a connector of a body or part, or one of its
/// ports.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
#[ts(rename = "RunLanding")]
pub struct Landing {
    /// The body or part it lands on.
    pub on: String,
    /// The housing of `on` it is mated to, where it lands on a connector.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub connector: Option<String>,
    /// The port of `on` it lands on, where it lands without a connector.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub port: Option<String>,
    /// The run's own housing mated to `connector`: a harness's plug.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plug: Option<String>,
    /// The connection ends that land here, `<connection>#a`.
    pub ends: Vec<String>,
}

fn assembly_kind(instance: &Instance) -> Option<AssemblyKind> {
    aspect::<Assembly>(instance, "assembly")
        .ok()
        .flatten()
        .map(|a| a.kind)
}

/// What one system is made of and where each of its runs lands, with a
/// finding for every run end that lands on nothing it holds.
///
/// `conductors` and `boundaries` are the design's, as the build derives
/// them: they say where a flying lead lands and which ports a body is
/// reached at.
pub fn derive(
    design: &Design,
    conductors: &[Conductor],
    boundaries: &[Boundary],
    system: &str,
) -> (System, Vec<Finding>) {
    let index = design.index();
    let children: Vec<&Instance> = (design.instances.iter())
        .filter(|i| {
            if i.aspects.contains_key("pf.function") {
                return false;
            }
            let mut parent = i.parent.as_deref();
            while let Some(sheet) = parent
                .and_then(|p| index.instance(p))
                .filter(|p| p.aspects.contains_key("pf.function"))
            {
                parent = sheet.parent.as_deref();
            }
            parent == Some(system)
        })
        .collect();
    let cables: BTreeSet<&str> = (design.connections.iter())
        .filter_map(|c| c.cable.as_deref())
        .collect();
    let harness = |i: &Instance| assembly_kind(i) == Some(AssemblyKind::Harness);
    let port_instance: BTreeMap<&str, &str> = (design.ports.iter())
        .map(|p| (p.id.as_str(), p.instance.as_str()))
        .collect();

    // Each housing mated to another, with the housing it is mated to.
    let mut mated: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for mate in design.connections.iter().filter(|c| c.by == "mate") {
        let [Some(a), Some(b)] = [mate.a.port(), mate.b.port()] else {
            continue;
        };
        if let (Some(a), Some(b)) = (port_instance.get(a), port_instance.get(b)) {
            mated.entry(a).or_default().push(b);
            mated.entry(b).or_default().push(a);
        }
    }
    let mut bodies = vec![];
    for body in children
        .iter()
        .filter(|i| i.kind == InstanceKind::Module && !harness(i))
    {
        // A housing mated only inside the body, a scope's input and the
        // lead plugged into it, is no connector the body is reached at.
        let inner = |path: &str| {
            (mated.get(path)).is_some_and(|others| others.iter().all(|o| within(o, &body.path)))
        };
        let connectors: BTreeSet<String> = (boundaries.iter())
            .filter(|b| b.module == body.path)
            .flat_map(|b| &b.inside)
            .filter_map(|port| port_instance.get(port.as_str()))
            .filter_map(|path| index.instance(path))
            .filter(|i| i.aspects.contains_key("mating") && !inner(&i.path))
            .map(|i| i.path.clone())
            .collect();
        bodies.push(Body {
            path: body.path.clone(),
            connectors: connectors.into_iter().collect(),
        });
    }
    let parts: Vec<String> = (children.iter())
        .filter(|i| i.kind == InstanceKind::Component && !cables.contains(i.path.as_str()))
        .map(|i| i.path.clone())
        .collect();
    let places: Vec<String> = (bodies.iter().map(|b| b.path.clone()))
        .chain(parts.iter().cloned())
        .collect();
    // The body or part of this system a port is in.
    let place = |port: &str| -> Option<String> {
        let instance = port_instance.get(port)?;
        places.iter().find(|path| within(instance, path)).cloned()
    };

    let mut findings = vec![];
    let mut runs = vec![];
    let mut lost = |run: &str, subjects: Vec<String>, id: String, message: String| {
        let mut subjects = subjects;
        subjects.insert(0, run.to_owned());
        findings.push(Finding::new(
            &index,
            CHECK,
            id,
            Outcome::Insufficient,
            subjects,
            message,
        ));
    };

    let harnesses: Vec<&str> = (children.iter())
        .filter(|i| harness(i))
        .map(|i| i.path.as_str())
        .collect();
    let mut joints: BTreeSet<Joint> = BTreeSet::new();
    for run in children.iter().filter(|i| harness(i)) {
        let mut lands: BTreeMap<(String, Option<String>, Option<String>), Vec<String>> =
            BTreeMap::new();
        // Each housing of the harness mated to one outside it: where it
        // plugs in.
        let mut plugged: BTreeMap<&str, (String, String)> = BTreeMap::new();
        let mut unplaced = BTreeSet::new();
        // A housing mated to one outside the system leaves it at the io its
        // face's nets are, as a lead does: a vehicle's harness plugs into the
        // umbilical at the vehicle's edge.
        let mut open: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut leaves: BTreeMap<String, String> = BTreeMap::new();
        let edge = |port: &str| -> Option<String> {
            let net = design.ports.iter().find(|p| p.id == port)?.net.as_str();
            let io = &index.instance(system)?.io;
            io.iter()
                .find(|(_, n)| n.as_str() == net)
                .map(|(field, _)| io_of(field))
        };
        for mate in design.connections.iter().filter(|c| c.by == "mate") {
            let [Some(a), Some(b)] = [mate.a.port(), mate.b.port()] else {
                continue;
            };
            for (own_port, other_port) in [(a, b), (b, a)] {
                let (Some(own), Some(other)) =
                    (port_instance.get(own_port), port_instance.get(other_port))
                else {
                    continue;
                };
                if !within(own, &run.path) || within(other, &run.path) {
                    continue;
                }
                if !within(other, system) {
                    if let Some(io) = edge(own_port) {
                        open.entry(io.clone()).or_default();
                        leaves.insert(io, (*own).to_owned());
                        continue;
                    }
                }
                // Mated to another harness of the system: both land on the
                // joint between them.
                if let Some(other_run) = harnesses.iter().find(|h| within(other, h)) {
                    let mut pair = [(*own).to_owned(), (*other).to_owned()];
                    let mut of = [run.path.clone(), (*other_run).to_owned()];
                    if pair[0] > pair[1] {
                        pair.swap(0, 1);
                        of.swap(0, 1);
                    }
                    let id = format!("{}+{}", pair[0], pair[1]);
                    joints.insert(Joint {
                        id: id.clone(),
                        housings: pair.to_vec(),
                        runs: of.to_vec(),
                    });
                    plugged.insert(own, (id.clone(), (*other).to_owned()));
                    lands
                        .entry((id, Some((*other).to_owned()), None))
                        .or_default();
                    continue;
                }
                match place(other_port) {
                    Some(on) => {
                        plugged.insert(own, (on.clone(), (*other).to_owned()));
                        lands
                            .entry((on, Some((*other).to_owned()), None))
                            .or_default();
                    }
                    None if unplaced.insert((*own, *other)) => lost(
                        &run.path,
                        vec![(*own).to_owned(), (*other).to_owned()],
                        format!("{own}+{other}"),
                        format!(
                            "{} of {} mates {}, which is in no body or part of {}",
                            local(own, &run.path),
                            run.name(),
                            other,
                            local_root(system)
                        ),
                    ),
                    None => {}
                }
            }
        }
        let own: Vec<&Conductor> = (conductors.iter())
            .filter(|c| within(&c.owner, &run.path))
            .collect();
        // The ends in a housing that leaves at an io are that open leg's
        // ends, so the conductors it carries out of the system are known.
        let leaving: BTreeMap<&str, &str> = (leaves.iter())
            .map(|(io, own)| (own.as_str(), io.as_str()))
            .collect();
        for conductor in &own {
            for end in conductor.ends() {
                let key = end.key(&conductor.id);
                match &end.at {
                    pf_ir::End::Port(port) => {
                        let Some(instance) = port_instance.get(port.as_str()) else {
                            continue;
                        };
                        if let Some((on, connector)) = plugged.get(instance) {
                            lands
                                .entry((on.clone(), Some(connector.clone()), None))
                                .or_default()
                                .push(key);
                        } else if let Some(io) = leaving.get(*instance) {
                            open.entry((*io).to_owned()).or_default().push(key);
                        } else if !within(instance, &run.path) {
                            land_port(&mut lands, &mut lost, &place, &run.path, port, key);
                        }
                    }
                    pf_ir::End::Io(field) => {
                        if end.lands.is_empty() {
                            open.entry(io_of(field)).or_default().push(key.clone());
                            lost(
                                &run.path,
                                vec![conductor.id.clone()],
                                key.clone(),
                                format!(
                                    "{}, end {}, leaves {} at {field} and lands on nothing outside it",
                                    conductor.designator,
                                    end.name,
                                    run.name()
                                ),
                            );
                        }
                        for port in &end.lands {
                            land_port(&mut lands, &mut lost, &place, &run.path, port, key.clone());
                        }
                    }
                    pf_ir::End::Free => {}
                }
            }
        }
        let mut built = made(
            run.path.clone(),
            RunKind::Harness,
            run.name().to_owned(),
            own.iter().map(|c| c.id.clone()).collect(),
            lands,
            open,
        );
        // The housing that leaves at an io is that open leg's plug.
        for (io, plug) in &leaves {
            for one in built.open.iter_mut().filter(|o| &o.io == io) {
                one.plug = Some(plug.clone());
            }
            for leg in built.legs.iter_mut().filter(|l| l.io.as_ref() == Some(io)) {
                leg.plug = Some(plug.clone());
            }
        }
        // Which of its own housings is mated at each connector it lands on.
        let plug_of: BTreeMap<&str, &str> = (plugged.iter())
            .map(|(own, (_, other))| (other.as_str(), *own))
            .collect();
        let plug = |connector: &Option<String>| {
            (connector.as_deref())
                .and_then(|c| plug_of.get(c))
                .map(|p| (*p).to_owned())
        };
        for landing in &mut built.lands {
            landing.plug = plug(&landing.connector);
        }
        for leg in built.legs.iter_mut().filter(|l| l.io.is_none()) {
            leg.plug = plug(&leg.connector);
        }
        runs.push(built);
    }

    // A body can own a field cable (and the gland it passes). When the
    // system lands its leads on another body, show the whole cable here,
    // including spare cores. Keep internal cables and harnesses separate.
    let field: BTreeSet<&str> = conductors
        .iter()
        .filter_map(|c| {
            let cable = c.cable.as_deref()?;
            if !bodies.iter().any(|body| body.path == c.owner) {
                return None;
            }
            c.ends()
                .into_iter()
                .any(|end| {
                    matches!(end.at, pf_ir::End::Io(_))
                        && end
                            .lands
                            .iter()
                            .any(|port| place(port).is_some_and(|on| on != c.owner))
                })
                .then_some(cable)
        })
        .collect();
    // A cable here, and a conductor or a pipe of the system's own in none.
    let mut loose: BTreeMap<String, Vec<&Conductor>> = BTreeMap::new();
    for conductor in conductors {
        let cable = conductor.cable.as_deref();
        let here = match cable {
            Some(path) => field.contains(path) || children.iter().any(|c| c.path == path),
            None => conductor.owner == system,
        };
        if here {
            let id = cable.map_or(conductor.id.clone(), str::to_owned);
            loose.entry(id).or_default().push(conductor);
        }
    }
    for (id, list) in loose {
        let mut lands = BTreeMap::new();
        let mut open: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for conductor in &list {
            for end in conductor.ends() {
                let key = end.key(&conductor.id);
                if end.at == pf_ir::End::Free {
                    continue;
                }
                if end.lands.is_empty() {
                    if let pf_ir::End::Io(field) = &end.at {
                        open.entry(io_of(field)).or_default().push(key.clone());
                    }
                    lost(
                        &id,
                        vec![conductor.id.clone()],
                        key.clone(),
                        format!(
                            "{}, end {}, lands on nothing",
                            conductor.designator, end.name
                        ),
                    );
                }
                for port in &end.lands {
                    land_port(&mut lands, &mut lost, &place, &id, port, key.clone());
                }
            }
        }
        let first = list[0];
        let (kind, designator) = match &first.cable {
            Some(cable) => (
                RunKind::Cable,
                cable
                    .rsplit_once('/')
                    .map_or(cable.as_str(), |(_, n)| n)
                    .to_owned(),
            ),
            None if first.by == "pipe" => (RunKind::Pipe, first.designator.clone()),
            None if first.by == pf_aspects::CORD => (RunKind::Cord, first.designator.clone()),
            None => (RunKind::Conductor, first.designator.clone()),
        };
        runs.push(made(
            id,
            kind,
            designator,
            list.iter().map(|c| c.id.clone()).collect(),
            lands,
            open,
        ));
    }
    runs.sort_by(|a, b| a.id.cmp(&b.id));
    let attached = attachments(design, &parts);
    (
        System {
            assembly: system.to_owned(),
            bodies,
            parts,
            runs,
            attached,
            joints: joints.into_iter().collect(),
        },
        findings,
    )
}

/// The parts joined at a port with nothing built between them.
fn attachments(design: &Design, parts: &[String]) -> Vec<Attached> {
    let part_of = |instance: &str| parts.iter().find(|p| within(instance, p));
    // Ports of the joining net's domain only: a transmitter's pins do not
    // make it larger than the tank its one process port sits on.
    let count = |part: &str, domain: &str| {
        (design.ports.iter())
            .filter(|p| within(&p.instance, part) && p.domain == domain)
            .count()
    };
    let built: BTreeSet<&str> = design.connections.iter().map(|c| c.net.as_str()).collect();
    let mut on: BTreeMap<&str, Vec<&pf_ir::Port>> = BTreeMap::new();
    for port in &design.ports {
        on.entry(port.net.as_str()).or_default().push(port);
    }
    let mut found = vec![];
    for (net, ports) in on {
        let [one, two] = ports[..] else {
            continue;
        };
        if built.contains(net) {
            continue;
        }
        let (Some(first), Some(second)) = (part_of(&one.instance), part_of(&two.instance)) else {
            continue;
        };
        if first == second {
            continue;
        }
        let ((part, port), (to, at)) = if count(second, &two.domain) <= count(first, &one.domain) {
            ((second, two), (first, one))
        } else {
            ((first, one), (second, two))
        };
        found.push(Attached {
            part: part.clone(),
            port: port.id.clone(),
            to: to.clone(),
            at: at.id.clone(),
        });
    }
    found.sort();
    found
}

/// A run, with its landings in order and its legs folded from them.
fn made(
    id: String,
    kind: RunKind,
    designator: String,
    connections: Vec<String>,
    lands: Lands,
    open: BTreeMap<String, Vec<String>>,
) -> Run {
    let lands = landings(lands);
    let open: Vec<Open> = (open.into_iter())
        .map(|(io, ends)| Open {
            io,
            ends,
            plug: None,
        })
        .collect();
    let legs = fold(&lands, &open);
    let from = (connections.iter())
        .find_map(|id| {
            let end = format!("{id}#a");
            lands.iter().find(|l| l.ends.contains(&end))
        })
        .or(lands.first())
        .map(|l| l.on.clone());
    Run {
        id,
        kind,
        designator,
        connections,
        lands,
        from,
        open,
        legs,
    }
}

/// The io an io field belongs to: `spare` of `spare.p` or `rtd[0].p`.
fn io_of(field: &str) -> String {
    field.split(['.', '[']).next().unwrap_or(field).to_owned()
}

type Lands = BTreeMap<(String, Option<String>, Option<String>), Vec<String>>;

fn land_port(
    lands: &mut Lands,
    lost: &mut impl FnMut(&str, Vec<String>, String, String),
    place: &impl Fn(&str) -> Option<String>,
    run: &str,
    port: &str,
    key: String,
) {
    match place(port) {
        Some(on) => lands
            .entry((on, None, Some(port.to_owned())))
            .or_default()
            .push(key),
        None => {
            let (connection, end) = key.rsplit_once('#').unwrap_or((&key, ""));
            lost(
                run,
                vec![connection.to_owned(), port.to_owned()],
                key.clone(),
                format!("end {end} of {connection} lands on {port}, which is in no body or part of the system"),
            )
        }
    }
}

fn landings(lands: Lands) -> Vec<Landing> {
    lands
        .into_iter()
        .map(|((on, connector, port), mut ends)| {
            ends.sort();
            ends.dedup();
            Landing {
                on,
                connector,
                port,
                plug: None,
                ends,
            }
        })
        .collect()
}

fn local<'a>(path: &'a str, owner: &str) -> &'a str {
    path.strip_prefix(owner)
        .and_then(|p| p.strip_prefix('/'))
        .unwrap_or(path)
}

fn local_root(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, n)| n)
}

/// The places one run reaches in one body or part: the connectors it is
/// mated to there and the ports its leads land on.
fn place_json(on: &str, lands: &[&Landing]) -> Value {
    let connectors: Vec<&str> = (lands.iter())
        .filter_map(|l| l.connector.as_deref())
        .collect();
    let ports: Vec<&str> = lands.iter().filter_map(|l| l.port.as_deref()).collect();
    let mut place = json!({"on": on});
    if !connectors.is_empty() {
        place["connectors"] = json!(connectors);
    }
    if !ports.is_empty() {
        place["ports"] = json!(ports);
    }
    place
}

/// What a run is, in a cable list's words: the product where its part names
/// one, else what its sheet or its part calls it.
fn type_of(design: &Design, index: &Index<'_>, run: &Run) -> String {
    // A cord is the length its maker sells it in, or its family until a
    // length is known.
    let cord = (run.kind == RunKind::Cord)
        .then(|| design.connections.iter().find(|c| c.id == run.id))
        .flatten();
    if let Some(part) = cord.and_then(|c| pf_aspects::billed(design, c)) {
        let said = |key: &str| part.get(key)?.as_str().map(str::to_owned);
        let named = said("mpn")
            .or_else(|| said("designation"))
            .or_else(|| said("kind"));
        return [said("manufacturer"), named]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
    }
    let Some(instance) = index.instance(&run.id) else {
        return match run.kind {
            RunKind::Pipe => "pipe".into(),
            RunKind::Cord => "cord".into(),
            _ => "conductor".into(),
        };
    };
    let part = aspect::<Part>(instance, "part").ok().flatten();
    let said = |key: &str| part.as_ref()?.0.get(key)?.as_str().map(str::to_owned);
    if let Some(mpn) = said("mpn") {
        return [said("manufacturer"), Some(mpn)]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
    }
    // A generic cable says how many conductors of which size: its part
    // lists its conductors, each with its gauge.
    let conductors = part
        .as_ref()
        .and_then(|p| p.0.get("spec"))
        .and_then(|s| s.get("conductors"))
        .and_then(Value::as_object);
    let count = conductors.map(|c| c.len() as u64);
    let gauges: Vec<&Value> = conductors
        .into_iter()
        .flat_map(|c| c.values())
        .filter_map(|c| c.get("gauge"))
        .collect();
    let gauge = gauges
        .first()
        .filter(|first| gauges.iter().all(|g| g == *first));
    let size =
        gauge.and_then(|g| Some(format!("{} {}", g.get("value")?, g.get("unit")?.as_str()?)));
    if let (true, Some(count), Some(size)) =
        (part.as_ref().is_some_and(|p| p.is("cable")), count, size)
    {
        return format!("cable {count} × {size}");
    }
    let shown = instance
        .aspects
        .get("presentation")
        .and_then(|p| p.get("kind"))
        .and_then(Value::as_str);
    shown
        .map(str::to_owned)
        .or_else(|| said("kind"))
        .unwrap_or_else(|| format!("{:?}", run.kind).to_lowercase())
}

/// The cable list of a system: one row per harness, per cable and per
/// network cord at its top level, with its designator, its type, where it runs from and to, how many
/// conductors it has, and its length where its sheet states one or a tool
/// derived one.
///
/// A run runs from where it leaves ([`Run::from`]) to every other body or
/// part it lands on.
pub fn cable_list(design: &Design, system: &System) -> Value {
    let index = design.index();
    let rows = (system.runs.iter())
        .filter(|run| matches!(run.kind, RunKind::Harness | RunKind::Cable | RunKind::Cord))
        .map(|run| {
            let from = run.from.clone();
            let mut by: BTreeMap<&str, Vec<&Landing>> = BTreeMap::new();
            for landing in &run.lands {
                by.entry(&landing.on).or_default().push(landing);
            }
            let mut row = json!({
                "designator": run.designator,
                "run": run.id,
                "kind": run.kind,
                "type": type_of(design, &index, run),
                "from": from.as_deref().map(|on| place_json(on, &by[on])),
                "to": by.iter().filter(|(on, _)| Some(**on) != from.as_deref())
                    .map(|(on, lands)| place_json(on, lands)).collect::<Vec<_>>(),
                "conductors": run.connections.len(),
            });
            let length = match index.instance(&run.id) {
                Some(instance) => instance.attributes.get("length"),
                None => (design.connections.iter())
                    .find(|c| c.id == run.id)
                    .and_then(|c| c.attributes.get("length")),
            };
            if let Some(length) = length {
                row["length"] = length.clone();
            }
            row
        })
        .collect();
    Value::Array(rows)
}
