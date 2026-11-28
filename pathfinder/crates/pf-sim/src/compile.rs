//! The compile: a built design and its bindings into `Plant` and its tables.

use std::collections::{BTreeMap, BTreeSet};

use pf_aspects::{Conductor, Finding, Outcome};
use pf_build::Built;
use pf_bus::{Kind, Layout, Row, Slot, Transform};
use pf_ir::{Instance, InstanceKind};
use serde_json::Value;

use crate::binding::{self, Behaviour, ChannelKind, Circuit, Device, Domain, Medium, Model, Param};
use crate::graph::{self, Network, UnionFind};
use crate::library::{self, Class, Connector};
use crate::mechanism::{self, Pose};
use crate::tables::{
    Anchored, Coordinate, Input, Island, LeftOut, Line, Open, Output, PlantFile, Report, Simulated,
    Size, Solver, View, ViewFrame, ViewMechanical, ViewPort, ViewSlot,
};
use crate::trace::{self, Link};
use crate::{units, Compiled, Electrical, Error, Options};

/// How many frames the bus keeps.
const RING: u32 = 4096;

/// A tube's effective viscosity, in Pa·s, where its medium states none: its
/// turbulent loss linearised, so that an 8 m DN10 hose drops about half a
/// bar at 0.6 kg/s of liquid oxygen. Assumed, not measured. A medium that
/// states its viscosity (`mu`, a hydraulic oil's) is laminar Poiseuille
/// flow at that viscosity instead, which an oil line at its flows is.
const VISCOSITY: f64 = 2.5e-3;
/// The effective bulk modulus of a tube's contents, in Pa, where its
/// medium states none: a liquid's (1 GPa and more) softened by hose wall
/// elasticity. Assumed. A tube's compliance is its volume's mass per pascal
/// at this modulus; it is what holds a trapped pressure. Rumoca's implicit
/// solver steps the plant at the same cost whether this is 1 MPa or 1 GPa,
/// so it needs no softening for integrability: the methalox tests ran with
/// both. A medium that states its bulk modulus (`K`) is held at it: the
/// cryogens state none, so the methalox numbers stay these.
const BULK: f64 = 1e8;
/// The density a tube on a line with no medium is given, in kg/m³.
const WATER: f64 = 1000.0;
/// What a 4–20 mA channel reads at most and at least, in ampere (NAMUR
/// NE 43: 3.8 to 20.5 mA).
const LOOP_MIN: f64 = 0.0038;
const LOOP_MAX: f64 = 0.0205;

/// A behaviour placed in the plant.
struct Placed<'a> {
    path: String,
    ty: String,
    domain: Domain,
    behaviour: &'a Behaviour,
    class: &'a Class,
    /// Its name in `Plant`.
    name: String,
    /// Whether the plant simulates it.
    simulated: bool,
}

impl Placed<'_> {
    fn at(&self) -> String {
        format!("{} ({})", self.path, self.ty)
    }
}

/// What sits on a cluster: a behaviour's connector, an element's end, or a
/// ground.
#[derive(Debug, Clone, PartialEq)]
enum Terminal {
    Connector {
        placed: usize,
        connector: String,
        port: String,
        kind: Connector,
    },
    End {
        element: usize,
        end: &'static str,
    },
    Ground(usize),
    /// What holds a mechanical junction nothing positions.
    Anchor(usize),
}

/// Modelica names, unique, in the order they are asked for.
#[derive(Default)]
struct Names(BTreeSet<String>);

impl Names {
    fn unique(&mut self, wanted: String) -> String {
        let mut name = wanted.clone();
        let mut n = 2;
        while !self.0.insert(name.clone()) {
            name = format!("{wanted}_{n}");
            n += 1;
        }
        name
    }
}

/// A path below the root as a Modelica identifier: levels joined by `__`,
/// every other character not a letter or digit made `_`.
pub fn mangle(path: &str, root: &str) -> String {
    let below = match path.strip_prefix(root) {
        Some(rest) if root.is_empty() || rest.is_empty() || rest.starts_with('/') => {
            rest.trim_start_matches('/')
        }
        _ => path,
    };
    let name = below
        .split('/')
        .map(|level| {
            level
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("__");
    if name.starts_with(|c: char| c.is_ascii_digit()) || name.is_empty() {
        format!("x{name}")
    } else {
        name
    }
}

/// A tube's or a wire's name: its owner's, its own, and what it is.
fn element_name(owner: &str, name: &str, root: &str, what: &str) -> String {
    let own = mangle(name, "");
    if owner == root {
        format!("{own}_{what}")
    } else {
        format!("{}__{own}_{what}", mangle(owner, root))
    }
}

fn finding(
    index: &pf_ir::Index<'_>,
    check: &str,
    id: &str,
    subjects: Vec<String>,
    message: String,
) -> Finding {
    Finding::new(index, check, id, Outcome::Insufficient, subjects, message)
}

fn number(value: f64) -> String {
    format!("{value:?}")
}

/// The length of each conductor a harness routes, in metres.
fn routed(built: &Built) -> BTreeMap<String, f64> {
    let mut lengths = BTreeMap::new();
    let Ok(harnesses) = serde_json::to_value(&built.derived.harnesses) else {
        return lengths;
    };
    for harness in harnesses.as_array().into_iter().flatten() {
        for route in harness["routes"].as_array().into_iter().flatten() {
            let Some(length) = route["length"].as_f64() else {
                continue;
            };
            for conductor in route["conductors"].as_array().into_iter().flatten() {
                if let Some(id) = conductor.as_str() {
                    lengths.insert(id.to_owned(), length * 1e-3);
                }
            }
        }
    }
    lengths
}

/// A conductor's length in metres: its attribute, else its harness route.
fn length(conductor: &graph::Element, routed: &BTreeMap<String, f64>) -> Option<f64> {
    conductor
        .attributes
        .get("length")
        .and_then(units::quantity)
        .map(|(l, _)| l)
        .or_else(|| routed.get(&conductor.id).copied())
}

/// The slot unit a coupling variable of `part` is in.
fn unit_of(model: &Model, variable: &str) -> &'static str {
    for circuit in model.circuits.values() {
        if circuit.variable() == variable {
            return match circuit {
                Circuit::Measure { lo, .. } => match units::quantity(lo).map(|(_, u)| u) {
                    Some(u) if u == "bar" => "Pa",
                    _ => "",
                },
                Circuit::Pt100 { .. } => "K",
                _ => "",
            };
        }
    }
    ""
}

/// The slot unit of a model variable: the SI unit its class states, where
/// pf-sim knows it, else what its circuit makes of it.
fn variable_unit(model: &Model, class: &Class, variable: &str) -> String {
    match class.units.get(variable) {
        // The unit its value is in: a motor's speed `n` is in rpm.
        Some(unit) if units::scale(unit).is_some() => unit.clone(),
        _ => unit_of(model, variable).to_owned(),
    }
}

fn role_unit(role: &str) -> &'static str {
    match role {
        "pressure" => "Pa",
        "temperature" => "K",
        "flow" => "kg/s",
        _ => "",
    }
}

/// What each slot the view names is a reading of. A quantity is known by
/// the unit the bus states, else by the display role that names the slot; a
/// pressure is absolute, as the library states every pressure, unless it is
/// a transmitter's gauge reading.
fn view_slots(
    view: &View,
    bus: &Bus,
    measured: &BTreeMap<String, (bool, [f64; 2])>,
    densities: &BTreeMap<String, f64>,
) -> BTreeMap<String, ViewSlot> {
    let mut named: BTreeMap<&str, Option<&str>> = BTreeMap::new();
    for instance in view.instances.values() {
        for (role, slot) in &instance.show {
            named.insert(slot, Some(role));
        }
        for slot in instance.signals.values().chain(instance.world.values()) {
            named.entry(slot).or_insert(None);
        }
    }
    for port in view.ports.values() {
        named.entry(&port.potential).or_insert(None);
        if let Some(flow) = &port.flow {
            named.entry(flow).or_insert(None);
        }
        for slot in port.values.values() {
            named.entry(slot).or_insert(None);
        }
    }
    for slot in view.nodes.values() {
        named.entry(slot).or_insert(None);
    }
    let mut slots = BTreeMap::new();
    for (name, role) in named {
        let Some(slot) = bus.0.get(name) else {
            continue;
        };
        let quantity = match (units::base(&slot.unit), role) {
            ("Pa", _) => "pressure",
            ("K", _) => "temperature",
            ("kg/s", _) => "mass flow",
            ("m3/s", _) => "volume flow",
            ("W", Some("power")) => "power",
            ("W", _) if name.ends_with(".Q") => "heat flow",
            ("W", _) => "power",
            ("V", _) => "voltage",
            ("A", _) => "current",
            ("ohm", _) => "resistance",
            ("m", _) => "length",
            ("rad", _) => "angle",
            ("m/s", _) => "speed",
            ("rad/s", _) => "angular speed",
            ("N", _) => "force",
            ("N.m", _) => "torque",
            ("Hz", _) => "frequency",
            (_, Some("level")) => "level",
            (_, Some("position")) => "position",
            (_, Some("spool")) => "spool",
            // A Command's signal with no unit, a spool's -1 to 1 or a
            // drive's reference 0 to 1: its range says which.
            ("", _) if name.starts_with("sig/") && measured.contains_key(name) => "command",
            _ if slot.kind == Kind::Bool => "state",
            (_, Some("on")) => "state",
            _ if name.starts_with("world/") => "state",
            _ => continue,
        };
        let (gauge, range) = match measured.get(name) {
            Some((gauge, range)) => (*gauge, Some(*range)),
            None => (false, None),
        };
        let reference =
            (quantity == "pressure").then(|| if gauge { "gauge" } else { "absolute" }.to_owned());
        slots.insert(
            name.to_owned(),
            ViewSlot {
                quantity: quantity.to_owned(),
                reference,
                range,
                density: (quantity == "mass flow")
                    .then(|| densities.get(name).copied())
                    .flatten(),
            },
        );
    }
    slots
}

/// The bus being laid out: slots by name, each written once.
#[derive(Default)]
struct Bus(BTreeMap<String, Slot>);

impl Bus {
    fn add(&mut self, name: &str, kind: Kind, unit: &str, initial: f64, doc: String) {
        self.0.entry(name.to_owned()).or_insert(Slot {
            name: name.to_owned(),
            kind,
            unit: unit.to_owned(),
            initial,
            doc,
        });
    }

    /// Slots in section order, `sim`, `sig`, `ch`, `model`, `world`, each
    /// sorted by name.
    fn layout(self) -> Layout {
        let order = ["sim/", "sig/", "ch/", "model/", "world/"];
        let mut slots: Vec<Slot> = self.0.into_values().collect();
        slots.sort_by_key(|s| {
            (
                order
                    .iter()
                    .position(|p| s.name.starts_with(p))
                    .unwrap_or(order.len()),
                s.name.clone(),
            )
        });
        Layout { slots, ring: RING }
    }
}

fn channel_slot(link: &Link, field: &str) -> String {
    format!("ch/{}.{}.{field}", link.device, link.channel)
}

/// Compile a built design into a plant.
pub fn compile(built: &Built, options: &Options) -> Result<Compiled, Error> {
    let design = &built.design;
    let index = design.index();
    let root = design.root.as_str();
    let classes = library::classes();
    let mut findings: Vec<Finding> = vec![];
    let electrical = options.electrical != Electrical::Off;

    // --- The bindings ---------------------------------------------------------------------
    let mut components: Vec<&Instance> = design
        .instances
        .iter()
        .filter(|i| i.kind == InstanceKind::Component)
        .collect();
    components.sort_by(|a, b| a.path.cmp(&b.path));
    let mut models: BTreeMap<String, Model> = BTreeMap::new();
    let mut devices: BTreeMap<String, Device> = BTreeMap::new();
    for instance in &components {
        if let Some(model) = binding::aspect::<Model>(instance, "model")? {
            models.insert(instance.path.clone(), model);
        }
        if let Some(device) = binding::aspect::<Device>(instance, "device")? {
            devices.insert(instance.path.clone(), device);
        }
    }
    let ty_of = |path: &str| {
        index
            .instance(path)
            .and_then(|i| i.ty.clone())
            .unwrap_or_else(|| "no type".into())
    };
    let ports_by_id: BTreeMap<&str, &pf_ir::Port> =
        design.ports.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut placed: Vec<Placed> = vec![];
    let mut names = Names::default();
    for (path, model) in &models {
        let ty = ty_of(path);
        let at = format!("{path} ({ty})");
        for domain in Domain::ALL {
            let Some(behaviour) = model.behaviour(domain) else {
                continue;
            };
            let class = classes.get(&behaviour.class).ok_or_else(|| {
                Error::Binding(format!(
                    "{at}: its {} behaviour names {}, which the PF library does not have",
                    domain.as_str(),
                    behaviour.class
                ))
            })?;
            behaviour.check(class, &at)?;
            if domain == Domain::Function && !class.connectors.is_empty() {
                return Err(Error::Binding(format!(
                    "{at}: its function names {}, which has connectors ({}); a function sits in no network, and a behaviour with connectors is one of its domains'",
                    behaviour.class,
                    class.connectors.keys().cloned().collect::<Vec<_>>().join(", ")
                )));
            }
            for (connector, marking) in &behaviour.ports {
                let kind = class.connectors[connector];
                let id = format!("{path}:{marking}");
                match ports_by_id.get(id.as_str()) {
                    Some(port) if port.domain == kind.domain() => {}
                    _ => {
                        return Err(Error::Binding(format!(
                        "{at}: {} puts {connector} on {marking}, which is not one of its {} ports",
                        behaviour.class,
                        kind.domain()
                    )))
                    }
                }
            }
            placed.push(Placed {
                path: path.clone(),
                ty: ty.clone(),
                domain,
                behaviour,
                class,
                name: names.unique(format!("{}_{}", mangle(path, root), domain.suffix())),
                simulated: domain.always(),
            });
        }
        let declared = trace::type_circuits(design, &ty);
        for (parameter, circuit) in &model.circuits {
            if !declared.contains_key(parameter) {
                return Err(Error::Binding(format!(
                    "{at}: its model states circuit {parameter}, which the type does not declare; it declares {}",
                    if declared.is_empty() { "none".into() } else { declared.keys().cloned().collect::<Vec<_>>().join(", ") }
                )));
            }
            let variable = circuit.variable();
            let known = Domain::ALL.iter().any(|d| {
                model
                    .behaviour(*d)
                    .and_then(|b| classes.get(&b.class))
                    .is_some_and(|c| c.variables.contains(variable))
            });
            if !known {
                return Err(Error::Binding(format!(
                    "{at}: circuit {parameter} carries {variable}, which none of its behaviours declares"
                )));
            }
        }
    }
    for (path, device) in &devices {
        let at = format!("{path} ({})", ty_of(path));
        let Some(behaviour) = models.get(path).and_then(|m| m.electrical.as_ref()) else {
            continue;
        };
        let class = &classes[&behaviour.class];
        for (name, channel) in &device.channels {
            let Some(kind) = ChannelKind::of(&channel.interface) else {
                continue;
            };
            let set = format!("{name}_set");
            let actual = format!("{name}_actual");
            if kind.is_driven() && !class.inputs.contains(&set) {
                return Err(Error::Binding(format!(
                    "{at}: {} has no input {set} for its channel {name}",
                    behaviour.class
                )));
            }
            if !class.outputs.contains(&actual) {
                return Err(Error::Binding(format!(
                    "{at}: {} has no output {actual} for its channel {name}",
                    behaviour.class
                )));
            }
        }
    }

    // --- Channels to circuits ---------------------------------------------------------------
    let links = trace::links(design, &built.derived.nodes, &devices)?;
    let mut reached: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (i, link) in links.iter().enumerate() {
        let subject = format!("{}.{}", link.device, link.channel);
        match (&link.component, &link.circuit) {
            (Some(component), Some(parameter)) => {
                let record = models
                    .get(component)
                    .and_then(|m| m.circuits.get(parameter));
                match record {
                    Some(record) if record.read_by() != Some(link.kind) => {
                        return Err(Error::Binding(format!(
                            "{} ({}): channel {} is {:?} and reaches {component} ({}) circuit {parameter}, which its model makes a {} circuit{}",
                            link.device, ty_of(&link.device), link.channel, link.kind, ty_of(component), record.word(),
                            record.read_by().map_or(", which no channel reads".to_owned(), |k| format!(", read by {k:?}"))
                        )))
                    }
                    Some(_) => reached
                        .entry((component.clone(), parameter.clone()))
                        .or_default()
                        .push(i),
                    None => findings.push(finding(
                        &index,
                        "sim.unmodelled-circuit",
                        &subject,
                        vec![link.device.clone(), component.clone()],
                        format!(
                            "channel {subject} reaches {component} ({}) circuit {parameter}, which states no model: the channel reads nothing",
                            ty_of(component)
                        ),
                    )),
                }
            }
            _ if !link.ambiguous.is_empty() => findings.push(finding(
                &index,
                "sim.ambiguous-channel",
                &subject,
                vec![link.device.clone()],
                format!(
                    "channel {subject} reaches {} alike; it needs more fields to tell them apart",
                    link.ambiguous.join(", ")
                ),
            )),
            _ => findings.push(finding(
                &index,
                "sim.unreached-channel",
                &subject,
                vec![link.device.clone()],
                format!("channel {subject} reaches no component circuit"),
            )),
        }
    }
    for (path, model) in &models {
        for (parameter, circuit) in &model.circuits {
            if circuit.read_by().is_none() {
                continue;
            }
            match reached.get(&(path.clone(), parameter.clone())) {
                None => findings.push(finding(
                    &index,
                    "sim.unreached-circuit",
                    &format!("{path}.{parameter}"),
                    vec![path.clone()],
                    format!(
                        "{path} ({}) circuit {parameter} is reached by no device channel",
                        ty_of(path)
                    ),
                )),
                Some(many) if many.len() > 1 => findings.push(finding(
                    &index,
                    "sim.shared-circuit",
                    &format!("{path}.{parameter}"),
                    vec![path.clone()],
                    format!(
                        "{path} circuit {parameter} is reached by {} channels; the first drives it",
                        many.len()
                    ),
                )),
                _ => {}
            }
        }
    }
    // The links that carry a modelled circuit, with their component's tag.
    // A component is one signal by its tag; one whose channels reach
    // several of its circuits, a drive's reference, run and ready, is one
    // signal per circuit, `<tag>.<circuit>`.
    let mut tags: BTreeMap<String, String> = BTreeMap::new();
    let mut carried: Vec<(&Link, &Circuit, String, String)> = vec![];
    let mut reached_of: BTreeMap<&str, usize> = BTreeMap::new();
    for (component, _) in reached.keys() {
        *reached_of.entry(component.as_str()).or_default() += 1;
    }
    for ((component, parameter), at) in &reached {
        let instance = index
            .instance(component)
            .expect("a traced component exists");
        let tag = trace::tag(instance);
        if let Some(other) = tags.get(&tag).filter(|other| *other != component) {
            return Err(Error::Binding(format!(
                "two components are signal {tag}: {other} ({}) and {component} ({}); give one of them another tag",
                ty_of(other),
                ty_of(component)
            )));
        }
        tags.insert(tag.clone(), component.clone());
        let record = &models[component].circuits[parameter];
        let signal = if reached_of[component.as_str()] > 1 {
            format!("{tag}.{parameter}")
        } else {
            tag.clone()
        };
        carried.push((&links[at[0]], record, signal, tag));
    }

    // --- Networks ---------------------------------------------------------------------------
    let conductors: &[Conductor] = &built.derived.conductors;
    let bound = |domain: Domain| {
        let mut bound: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for p in placed.iter().filter(|p| p.domain == domain) {
            bound
                .entry(p.path.clone())
                .or_default()
                .extend(p.behaviour.ports.values().cloned());
        }
        bound
    };
    let fluid = graph::network(
        design,
        conductors,
        "fluidic",
        &bound(Domain::Fluidic),
        |_| true,
    );
    let wiring = if electrical {
        graph::network(
            design,
            conductors,
            "electrical",
            &bound(Domain::Electrical),
            |_| options.electrical == Electrical::Resistive,
        )
    } else {
        Network::default()
    };
    // A fixing is built by nothing: every mount on it is one junction.
    let frames = graph::network(
        design,
        conductors,
        "mechanical",
        &bound(Domain::Mechanical),
        |_| false,
    );
    for net in [&fluid, &wiring, &frames] {
        for (port, ends) in &net.ambiguous {
            let mut subjects = vec![port.clone()];
            subjects.extend(ends.iter().cloned());
            findings.push(finding(
                &index,
                "sim.ambiguous-join",
                port,
                subjects,
                format!(
                    "{port} is on a net whose connections end at {}, and none of them reaches it: it is simulated at {}. State the joint where it is, a manifold or a tee on the pipe's end, or a conductor to it",
                    ends.join(" and "),
                    ends[0]
                ),
            ));
        }
    }
    let nowhere = Network::default();
    let network = |domain: Domain| match domain {
        Domain::Fluidic => &fluid,
        Domain::Electrical => &wiring,
        Domain::Mechanical => &frames,
        Domain::Function => &nowhere,
    };
    // Every connector on its cluster.
    let mut on: BTreeMap<(Domain, usize), Vec<Terminal>> = BTreeMap::new();
    for (i, p) in placed.iter().enumerate() {
        if p.domain == Domain::Electrical && !electrical {
            continue;
        }
        for (connector, marking) in &p.behaviour.ports {
            let port = format!("{}:{marking}", p.path);
            let cluster = network(p.domain).cluster_of[&port];
            on.entry((p.domain, cluster))
                .or_default()
                .push(Terminal::Connector {
                    placed: i,
                    connector: connector.clone(),
                    port,
                    kind: p.class.connectors[connector],
                });
        }
    }
    // --- Electrical islands ------------------------------------------------------------------
    let mut islands: Vec<Island> = vec![];
    let mut grounds: Vec<(usize, String)> = vec![];
    let mut left_out: Vec<Simulated> = vec![];
    let mut live_wires: BTreeSet<usize> = BTreeSet::new();
    if electrical {
        let mut sets = joined(&wiring, &placed, Domain::Electrical);
        let mut members: BTreeMap<usize, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
        for (i, p) in placed.iter().enumerate() {
            if p.domain != Domain::Electrical {
                continue;
            }
            let Some(marking) = p.behaviour.ports.values().next() else {
                left_out.push(simulated(p));
                continue;
            };
            let root = sets.find(wiring.cluster_of[&format!("{}:{marking}", p.path)]);
            members.entry(root).or_default().0.push(i);
        }
        for (e, element) in wiring.elements.iter().enumerate() {
            let root = sets.find(element.a_cluster);
            members.entry(root).or_default().1.push(e);
        }
        for (_, (parts, wires)) in members {
            let device = parts.iter().any(|&i| devices.contains_key(&placed[i].path));
            let circuit = parts.iter().any(|&i| {
                models
                    .get(&placed[i].path)
                    .is_some_and(|m| !m.circuits.is_empty())
            });
            if !(device && circuit) || parts.is_empty() {
                for &i in &parts {
                    left_out.push(simulated(&placed[i]));
                }
                continue;
            }
            // The ground goes on the first port, by id, any behaviour on the
            // island has a connector on.
            let placed_ref = &placed;
            let ground_port = parts
                .iter()
                .flat_map(|&i| {
                    let p = &placed_ref[i];
                    p.behaviour
                        .ports
                        .values()
                        .map(move |m| format!("{}:{m}", p.path))
                })
                .min()
                .expect("a part on an island has a connector");
            for &i in &parts {
                placed[i].simulated = true;
            }
            live_wires.extend(wires.iter().copied());
            let cluster = wiring.cluster_of[&ground_port];
            let g = grounds.len();
            grounds.push((cluster, ground_port.clone()));
            on.entry((Domain::Electrical, cluster))
                .or_default()
                .push(Terminal::Ground(g));
            let mut paths: Vec<String> = parts.iter().map(|&i| placed[i].path.clone()).collect();
            paths.sort();
            paths.dedup();
            islands.push(Island {
                ground: ground_port,
                parts: paths,
                wires: wires.len(),
            });
        }
    }
    for (e, _) in wiring.elements.iter().enumerate() {
        if !live_wires.contains(&e) {
            continue;
        }
        for end in ["a", "b"] {
            let element = &wiring.elements[e];
            let cluster = if end == "a" {
                element.a_cluster
            } else {
                element.b_cluster
            };
            on.entry((Domain::Electrical, cluster))
                .or_default()
                .push(Terminal::End { element: e, end });
        }
    }
    for (e, element) in fluid.elements.iter().enumerate() {
        for (end, cluster) in [("a", element.a_cluster), ("b", element.b_cluster)] {
            on.entry((Domain::Fluidic, cluster))
                .or_default()
                .push(Terminal::End { element: e, end });
        }
    }

    // --- Fluid lines and their media ------------------------------------------------------------
    let mut lines_set = joined(&fluid, &placed, Domain::Fluidic);
    let mut media: BTreeMap<usize, (String, &Medium)> = BTreeMap::new();
    for p in placed.iter().filter(|p| p.domain == Domain::Fluidic) {
        let Some(medium) = models[&p.path].medium.as_ref() else {
            continue;
        };
        let Some(marking) = p.behaviour.ports.values().next() else {
            continue;
        };
        let line = lines_set.find(fluid.cluster_of[&format!("{}:{marking}", p.path)]);
        if let Some((other, theirs)) = media.get(&line) {
            if theirs.name != medium.name {
                return Err(Error::Network(format!(
                    "{other} puts {} on a line and {} ({}) puts {} on the same line; a line carries one medium",
                    theirs.name, p.path, p.ty, medium.name
                )));
            }
            continue;
        }
        media.insert(line, (p.path.clone(), medium));
    }
    let line_of = |sets: &mut UnionFind, p: &Placed| {
        p.behaviour
            .ports
            .values()
            .next()
            .map(|m| sets.find(fluid.cluster_of[&format!("{}:{m}", p.path)]))
    };

    // A line's pressure level: each junction where a connector states its
    // pressure (a reservoir's, a supply's, a chamber's) or a tube's volume
    // integrates it. A line with none has no level, and a junction where
    // two connectors each state it is over-determined; Rumoca refuses both.
    {
        let mut levelled: BTreeSet<usize> = BTreeSet::new();
        let mut lines_seen: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for ((domain, cluster), terminals) in &on {
            if *domain != Domain::Fluidic {
                continue;
            }
            let line = lines_set.find(*cluster);
            let mut stating = vec![];
            for t in terminals {
                match t {
                    Terminal::Connector {
                        placed: i,
                        connector,
                        kind: Connector::Fluid,
                        ..
                    } => {
                        let p = &placed[*i];
                        lines_seen.entry(line).or_default().push(p.path.clone());
                        if p.class
                            .positions
                            .get(connector)
                            .is_some_and(|v| v.contains("p"))
                        {
                            stating.push(format!("{} ({}).{connector}", p.path, p.behaviour.class));
                        }
                    }
                    Terminal::End { .. } => {
                        levelled.insert(line);
                    }
                    _ => {}
                }
            }
            if !stating.is_empty() {
                levelled.insert(line);
            }
            if stating.len() > 1 {
                let port = fluid.clusters[*cluster][0].clone();
                findings.push(finding(
                    &index,
                    "sim.line-overdetermined",
                    &port,
                    fluid.clusters[*cluster].clone(),
                    format!(
                        "{} each state the pressure at one junction, {port}: the line is over-determined; put a tube between them or leave one out",
                        stating.join(" and ")
                    ),
                ));
            }
        }
        for (line, parts) in lines_seen {
            if levelled.contains(&line) {
                continue;
            }
            let mut parts = parts;
            parts.sort();
            parts.dedup();
            findings.push(finding(
                &index,
                "sim.line-no-level",
                &format!("line:{}", parts[0]),
                parts.clone(),
                format!(
                    "the line of {} has no pressure level: no reservoir, supply or vent states it and no tube's volume holds it",
                    parts.join(", ")
                ),
            ));
        }
    }

    // --- Options: start values and parameters by tag or path --------------------------------
    let resolve = |key: &str| -> Result<String, Error> {
        if index.instance(key).is_some() {
            return Ok(key.to_owned());
        }
        let found: Vec<&&Instance> = components
            .iter()
            .filter(|i| i.attributes.get("tag").and_then(Value::as_str) == Some(key))
            .collect();
        match found.as_slice() {
            [one] => Ok(one.path.clone()),
            [] => Err(Error::Option(format!(
                "{key} is neither an instance path nor a tag of the design"
            ))),
            many => Err(Error::Option(format!(
                "{key} is the tag of {}; name one by its path",
                many.iter()
                    .map(|i| i.path.as_str())
                    .collect::<Vec<_>>()
                    .join(" and ")
            ))),
        }
    };
    // Per placed behaviour, each overridden variable to its modifier; the
    // coordinates a run states for the pose solve, and the parameters it
    // overrides, by value.
    let mut overrides: BTreeMap<usize, BTreeMap<String, String>> = BTreeMap::new();
    let mut stated: BTreeMap<usize, BTreeMap<String, f64>> = BTreeMap::new();
    let mut overridden_params: BTreeMap<usize, BTreeMap<String, f64>> = BTreeMap::new();
    for (table, start) in [(&options.params, false), (&options.start, true)] {
        for (key, values) in table {
            let path = resolve(key)?;
            for (variable, value) in values {
                let coordinate = start.then(|| {
                    placed.iter().position(|p| {
                        p.path == path && mechanism::coordinate(&p.behaviour.class, variable)
                    })
                });
                if let Some(Some(i)) = coordinate {
                    stated
                        .entry(i)
                        .or_default()
                        .insert(variable.clone(), *value);
                    continue;
                }
                let target = placed.iter().position(|p| {
                    p.path == path
                        && (if start {
                            p.class.variables.contains(variable)
                        } else {
                            p.class.parameters.contains(variable)
                        })
                });
                let Some(i) = target else {
                    return Err(Error::Option(format!(
                        "{path} ({}): none of its behaviours has a {} {variable}",
                        ty_of(&path),
                        if start { "variable" } else { "parameter" }
                    )));
                };
                if !start {
                    overridden_params
                        .entry(i)
                        .or_default()
                        .insert(variable.clone(), *value);
                }
                overrides.entry(i).or_default().insert(
                    format!("{variable}{}", if start { "(start)" } else { "" }),
                    if start {
                        format!("{variable}(start = {})", number(*value))
                    } else {
                        format!("{variable} = {}", number(*value))
                    },
                );
            }
        }
    }

    // --- Parameter values -------------------------------------------------------------------
    // Each behaviour's parameters as its binding states them, in SI, and its
    // start values; a run's overrides are applied where they are written.
    let mut values: Vec<BTreeMap<String, f64>> = vec![];
    let mut starts: Vec<BTreeMap<String, f64>> = vec![];
    for p in &placed {
        let instance = index.instance(&p.path).expect("a placed instance exists");
        let mut own = BTreeMap::new();
        for (parameter, value) in &p.behaviour.params {
            let at = format!("{} {}", p.at(), parameter);
            let value = match Param::parse(value, &at)? {
                Param::Number(n) => n,
                Param::Attribute { name, scale, plus } => {
                    let attribute = instance.attributes.get(&name).ok_or_else(|| {
                        Error::Binding(format!(
                            "{}: {} reads its attribute {name}, which it does not have",
                            p.at(),
                            parameter
                        ))
                    })?;
                    let (n, _) = units::quantity(attribute).ok_or_else(|| {
                        Error::Binding(format!(
                            "{}: its attribute {name} is not a number or a quantity in a unit pf-sim knows",
                            p.at()
                        ))
                    })?;
                    n * scale + plus
                }
                Param::Medium(property) => {
                    let line = line_of(&mut lines_set, p);
                    let medium = line.and_then(|l| media.get(&l)).ok_or_else(|| {
                        Error::Binding(format!(
                            "{}: {parameter} reads the medium's {property}, and no supply on its line states a medium",
                            p.at()
                        ))
                    })?;
                    medium.1.property(&property).ok_or_else(|| {
                        Error::Binding(format!(
                            "{}: {parameter} reads the medium's {property}, which {} ({}) does not state",
                            p.at(),
                            medium.1.name,
                            medium.0
                        ))
                    })?
                }
            };
            own.insert(parameter.clone(), value);
        }
        values.push(own);
        let mut start = BTreeMap::new();
        for (variable, value) in &p.behaviour.start {
            let at = format!("{} start {variable}", p.at());
            let value = match Param::parse(value, &at)? {
                Param::Number(n) => n,
                Param::Attribute { name, scale, plus } => match instance.attributes.get(&name) {
                    // An attribute the instance leaves out states nothing.
                    None => continue,
                    Some(attribute) => {
                        units::quantity(attribute)
                            .ok_or_else(|| {
                                Error::Binding(format!(
                                    "{}: its attribute {name} is not a number or a quantity in a unit pf-sim knows",
                                    p.at()
                                ))
                            })?
                            .0
                            * scale
                            + plus
                    }
                },
                Param::Medium(_) => {
                    return Err(Error::Binding(format!(
                        "{at}: a start value is a number, a quantity or an attribute"
                    )))
                }
            };
            start.insert(variable.clone(), value);
        }
        starts.push(start);
    }

    // --- Mechanisms -----------------------------------------------------------------------------
    // Which junctions nothing positions, and where every body starts.
    let mechanical: Vec<usize> = (0..placed.len())
        .filter(|&i| placed[i].domain == Domain::Mechanical)
        .collect();
    let parts: Vec<mechanism::Part> = mechanical
        .iter()
        .map(|&i| {
            let p = &placed[i];
            let mut params = values[i].clone();
            params.extend(overridden_params.get(&i).cloned().unwrap_or_default());
            let (drawn, _): (BTreeMap<String, f64>, BTreeMap<String, f64>) = starts[i]
                .iter()
                .map(|(k, v)| (k.clone(), *v))
                .partition(|(k, _)| mechanism::coordinate(&p.behaviour.class, k));
            mechanism::Part {
                at: p.at(),
                class: p.class,
                on: p
                    .behaviour
                    .ports
                    .iter()
                    .map(|(c, m)| (c.clone(), frames.cluster_of[&format!("{}:{m}", p.path)]))
                    .collect(),
                params,
                stated: stated.get(&i).cloned().unwrap_or_default(),
                drawn,
            }
        })
        .collect();
    let anchored = mechanism::unpositioned(&parts, frames.clusters.len());
    for (cluster, ports) in frames.clusters.iter().enumerate() {
        let shafts: Vec<String> = on
            .get(&(Domain::Mechanical, cluster))
            .into_iter()
            .flatten()
            .filter_map(|t| match t {
                Terminal::Connector {
                    placed: i,
                    connector,
                    kind: Connector::Shaft,
                    ..
                } => Some((
                    placed[*i].class.positions.contains_key(connector),
                    placed[*i].at(),
                )),
                _ => None,
            })
            .fold(None, |acc: Option<(bool, Vec<String>)>, (held, at)| {
                let (any, mut list) = acc.unwrap_or((false, vec![]));
                list.push(at);
                Some((any || held, list))
            })
            .filter(|(held, _)| !held)
            .map(|(_, list)| list)
            .unwrap_or_default();
        if !shafts.is_empty() {
            return Err(Error::Network(format!(
                "{} meet on a shaft at {} that nothing turns or holds: no inertia states its speed",
                shafts.join(", "),
                ports[0]
            )));
        }
    }
    let solution = mechanism::solve(&parts, frames.clusters.len(), &anchored)?;
    let mut anchors: Vec<(usize, String, Pose)> = vec![];
    for &cluster in &anchored {
        let port = frames.clusters[cluster][0].clone();
        let pose = solution.poses.get(&cluster).copied().unwrap_or_default();
        let k = anchors.len();
        on.entry((Domain::Mechanical, cluster))
            .or_default()
            .push(Terminal::Anchor(k));
        let on_it: Vec<String> = frames.clusters[cluster].clone();
        findings.push(finding(
            &index,
            "sim.anchored",
            &format!("anchor:{port}"),
            on_it.clone(),
            format!(
                "{} is fixed to nothing that positions it: a cylinder, a pivot or a sensor has no mass to place a frame. The plant holds it to the world at x {:.3} m, y {:.3} m, so it takes whatever force its parts put on it",
                on_it.join(", "),
                pose.x,
                pose.y
            ),
        ));
        anchors.push((cluster, port, pose));
    }
    let mut pose_modifiers: BTreeMap<usize, Vec<(String, f64)>> = BTreeMap::new();
    let mut pose_starts: BTreeMap<usize, Vec<(String, f64)>> = BTreeMap::new();
    for (k, &i) in mechanical.iter().enumerate() {
        if let Some(m) = solution.modifiers.get(&k) {
            pose_modifiers.insert(i, m.clone());
        }
        if let Some(m) = solution.starts.get(&k) {
            pose_starts.insert(i, m.clone());
        }
    }

    // --- Chambers that hold the start pose ---------------------------------------------------
    // A cylinder shut in by its closed valve holds the arm where it starts
    // only if its oil is already at the pressure that carries the load:
    // from ambient it would sag while the oil compresses. Where the solve
    // found the force each cylinder holds, its loaded chamber starts at the
    // pressure that gives it and the other at ambient, and so does every
    // tube and transmitter on the loaded chamber's side up to the valve.
    let mut tube_p0: BTreeMap<usize, f64> = BTreeMap::new();
    let mut holding_report: Vec<(String, String, f64)> = vec![];
    for (&k, &force) in &solution.holding {
        let i = mechanical[k];
        let path = placed[i].path.clone();
        let stroke_at = solution.coordinates.get(&k).map(|(_, s)| *s);
        let Some(j) = (0..placed.len())
            .find(|&j| placed[j].path == path && placed[j].behaviour.class == "PF.Fluid.Cylinder")
        else {
            continue;
        };
        let param = |name: &str| {
            values[j]
                .get(name)
                .or_else(|| placed[j].class.defaults.get(name))
                .copied()
                .unwrap_or(0.0)
        };
        let (bore, rod, stroke, p_amb) =
            (param("bore"), param("rod"), param("stroke"), param("p_amb"));
        let area_a = std::f64::consts::PI / 4.0 * bore * bore;
        let area_b = std::f64::consts::PI / 4.0 * (bore * bore - rod * rod);
        // On an end stop the stop carries the load, not the oil.
        let s = stroke_at.unwrap_or(stroke / 2.0);
        if (s <= 1e-4 && force > 0.0) || (s >= stroke - 1e-4 && force < 0.0) || area_b <= 0.0 {
            continue;
        }
        let (side, port, pressure) = if force >= 0.0 {
            ("pA0", "A", p_amb + force / area_a)
        } else {
            ("pB0", "B", p_amb - force / area_b)
        };
        if overrides.get(&j).is_some_and(|o| o.contains_key(side)) || values[j].contains_key(side) {
            continue;
        }
        pose_modifiers
            .entry(j)
            .or_default()
            .push((side.to_owned(), pressure));
        holding_report.push((
            path.clone(),
            side.trim_end_matches('0').to_owned(),
            pressure,
        ));
        // The loaded side, out along its tubes to whatever is not a tube.
        let Some(marking) = placed[j].behaviour.ports.get(port) else {
            continue;
        };
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        let mut todo = vec![fluid.cluster_of[&format!("{path}:{marking}")]];
        while let Some(cluster) = todo.pop() {
            if !seen.insert(cluster) {
                continue;
            }
            for (e, element) in fluid.elements.iter().enumerate() {
                let other = if element.a_cluster == cluster {
                    element.b_cluster
                } else if element.b_cluster == cluster {
                    element.a_cluster
                } else {
                    continue;
                };
                tube_p0.insert(e, pressure);
                todo.push(other);
            }
        }
        for (t, other) in placed.iter().enumerate() {
            if other.behaviour.class != "PF.Fluid.PressureTransmitter" {
                continue;
            }
            let on = other
                .behaviour
                .ports
                .values()
                .any(|m| seen.contains(&fluid.cluster_of[&format!("{}:{m}", other.path)]));
            if on {
                pose_starts
                    .entry(t)
                    .or_default()
                    .push(("p_s".into(), pressure));
            }
        }
    }

    // --- Power, traced -------------------------------------------------------------------------
    // Each fed input to what feeds it: the feeding part's variable and a
    // sign, or nothing where the power does not arrive.
    let power = trace::power(design, &built.derived.nodes, &models);
    let mut fed_inputs: BTreeMap<(String, String), Option<(String, f64)>> = BTreeMap::new();
    for traced in &power {
        let Some(Circuit::Fed { variable }) =
            models[&traced.component].circuits.get(&traced.circuit)
        else {
            continue;
        };
        let subject = format!("{}.{}", traced.component, traced.circuit);
        let at = format!("{} ({})", traced.component, ty_of(&traced.component));
        let source = match (&traced.from, &traced.feed) {
            (Some(from), Some(feed)) if traced.fed => {
                let Some(Circuit::Feed { variable: carried }) = models[from].circuits.get(feed)
                else {
                    unreachable!("a feed is a Feed circuit")
                };
                let producer = placed
                    .iter()
                    .find(|o| o.path == *from && o.simulated && o.class.outputs.contains(carried));
                match producer {
                    Some(o) => {
                        if traced.reversed {
                            findings.push(finding(
                                &index,
                                "sim.phase-order",
                                &subject,
                                vec![traced.component.clone(), from.clone()],
                                format!(
                                    "{at} circuit {} is fed by {from} with its phases swapped ({}): it turns the other way",
                                    traced.circuit,
                                    traced
                                        .phases
                                        .iter()
                                        .map(|(p, f)| format!("{p} on {}", f.as_deref().unwrap_or("nothing")))
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                ),
                            ));
                        }
                        Some((
                            format!("{}.{carried}", o.name),
                            if traced.reversed { -1.0 } else { 1.0 },
                        ))
                    }
                    None => {
                        findings.push(finding(
                            &index,
                            "sim.unmodelled-feed",
                            &subject,
                            vec![traced.component.clone(), from.clone()],
                            format!(
                                "{at} circuit {} is reached by {from} ({}) circuit {feed}, which no behaviour of it puts {carried} out on: it is not fed",
                                traced.circuit,
                                ty_of(from)
                            ),
                        ));
                        None
                    }
                }
            }
            (Some(from), _) => {
                let missing: Vec<String> = (traced.phases.iter())
                    .filter(|(_, f)| f.is_none())
                    .map(|(p, _)| p.clone())
                    .collect();
                let doubled = missing.is_empty();
                findings.push(finding(
                    &index,
                    "sim.phase-missing",
                    &subject,
                    vec![traced.component.clone(), from.clone()],
                    if doubled {
                        format!(
                            "{at} circuit {}: two of its phases land on one phase of {from}; it is not fed, and does not turn",
                            traced.circuit
                        )
                    } else {
                        format!(
                            "{at} circuit {}: phase {} does not arrive from {from}; it is not fed, and does not turn",
                            traced.circuit,
                            missing.join(" and ")
                        )
                    },
                ));
                None
            }
            _ => {
                findings.push(finding(
                    &index,
                    "sim.unfed",
                    &subject,
                    vec![traced.component.clone()],
                    format!(
                        "{at} circuit {} is reached by no part's power: it is not fed",
                        traced.circuit
                    ),
                ));
                None
            }
        };
        fed_inputs.insert((traced.component.clone(), variable.clone()), source);
    }

    // A start a binding states on an input is where the world holds that
    // input when the run begins: an emergency stop's contact rests closed.
    let input_starts: BTreeMap<(String, String), f64> = placed
        .iter()
        .enumerate()
        .flat_map(|(i, p)| {
            starts[i]
                .iter()
                .filter(|(v, _)| p.class.inputs.contains(*v))
                .map(|(v, n)| ((p.path.clone(), v.clone()), *n))
                .collect::<Vec<_>>()
        })
        .collect();

    // --- Plant.mo ----------------------------------------------------------------------------
    let routes = routed(built);
    let mut declarations: Vec<String> = vec![];
    let mut equations: Vec<String> = vec![];
    let mut inputs: Vec<Input> = vec![];
    let mut outputs: Vec<Output> = vec![];
    let mut bus = Bus::default();
    let mut view = View::default();
    let mut report_lines: BTreeMap<usize, Line> = BTreeMap::new();
    let mut stroke_ranges: BTreeMap<String, [f64; 2]> = BTreeMap::new();
    for (i, p) in placed.iter().enumerate() {
        if !p.simulated || (p.domain == Domain::Electrical && !electrical) {
            continue;
        }
        let mut modifiers = vec![];
        let overridden = overrides.get(&i).cloned().unwrap_or_default();
        for (parameter, value) in &values[i] {
            if overridden.contains_key(parameter) {
                continue;
            }
            modifiers.push(format!("{parameter} = {}", number(*value)));
        }
        for (parameter, value) in pose_modifiers.get(&i).into_iter().flatten() {
            if overridden.contains_key(parameter) || values[i].contains_key(parameter) {
                continue;
            }
            modifiers.push(format!("{parameter} = {}", number(*value)));
        }
        let derived_starts = pose_starts.get(&i).into_iter().flatten().cloned();
        for (variable, value) in starts[i].clone().into_iter().chain(derived_starts) {
            if overridden.contains_key(&format!("{variable}(start)"))
                || mechanism::coordinate(&p.behaviour.class, &variable)
                || p.class.inputs.contains(&variable)
            {
                continue;
            }
            modifiers.push(format!("{variable}(start = {})", number(value)));
        }
        modifiers.extend(overridden.into_values());
        let modifiers = if modifiers.is_empty() {
            String::new()
        } else {
            format!("({})", modifiers.join(", "))
        };
        declarations.push(format!(
            "  {} {}{modifiers} \"{}\";",
            p.behaviour.class, p.name, p.path
        ));
        if p.domain == Domain::Fluidic {
            if let Some(line) = line_of(&mut lines_set, p) {
                let entry = report_lines.entry(line).or_insert_with(|| Line {
                    medium: media.get(&line).map(|m| m.1.name.clone()),
                    from: media.get(&line).map(|m| m.0.clone()),
                    parts: vec![],
                    tubes: 0,
                });
                entry.parts.push(p.path.clone());
            }
        }
        let model = &models[&p.path];
        let view_instance = view.instances.entry(p.path.clone()).or_default();
        for (role, variable) in &p.behaviour.show {
            let slot = format!("model/{}.{variable}", p.path);
            let unit = match variable_unit(model, p.class, variable) {
                u if u.is_empty() => role_unit(role).to_owned(),
                u => u,
            };
            bus.add(
                &slot,
                Kind::Real,
                &unit,
                0.0,
                format!("{} {role}, as the model has it", p.path),
            );
            outputs.push(Output {
                variable: format!("{}.{variable}", p.name),
                slot: slot.clone(),
                gain: 1.0,
            });
            // A stroke is shown against the stroke its part has, so a
            // drawing can say how far out the rod is.
            if role == "stroke" {
                if let Some(stroke) = values[i].get("stroke").filter(|s| **s > 0.0) {
                    stroke_ranges.insert(slot.clone(), [0.0, *stroke]);
                }
            }
            view_instance.show.insert(role.clone(), slot);
        }
        // Every input is bound: by the other domain of the part, by a
        // device's channel, by a circuit's channel, or by hand.
        let device = devices.get(&p.path);
        for input in &p.class.inputs {
            let source = p.behaviour.inputs.get(input).unwrap_or(input);
            let producer = placed.iter().find(|o| {
                o.path == p.path
                    && o.domain != p.domain
                    && o.simulated
                    && (o.domain != Domain::Electrical || electrical)
                    && o.class.outputs.contains(source)
            });
            if let Some(producer) = producer {
                equations.push(format!(
                    "  {}.{input} = {}.{source};",
                    p.name, producer.name
                ));
                continue;
            }
            if let Some(feed) = fed_inputs.get(&(p.path.clone(), input.clone())) {
                equations.push(match feed {
                    Some((variable, sign)) if *sign < 0.0 => {
                        format!("  {}.{input} = -{variable};", p.name)
                    }
                    Some((variable, _)) => format!("  {}.{input} = {variable};", p.name),
                    None => format!("  {}.{input} = 0.0;", p.name),
                });
                continue;
            }
            let channel_set =
                device.is_some_and(|d| d.channels.keys().any(|c| format!("{c}_set") == *input));
            let driven = model.circuits.values().any(|c| {
                matches!(c, Circuit::Drive { .. } | Circuit::Command { .. })
                    && c.variable() == input
            });
            let (slot, doc) = if channel_set || driven {
                (
                    format!("model/{}.{input}", p.path),
                    format!("{} {input}, as the model is driven", p.path),
                )
            } else {
                let slot = format!("world/{}.{input}", p.path);
                view_instance.world.insert(input.clone(), slot.clone());
                (slot, format!("{} {input}, set by hand", p.path))
            };
            let initial = input_starts
                .get(&(p.path.clone(), input.clone()))
                .copied()
                .unwrap_or(0.0);
            bus.add(
                &slot,
                Kind::Real,
                &variable_unit(model, p.class, input),
                initial,
                doc,
            );
            let name = names.unique(format!("{}__{input}", mangle(&p.path, root)));
            declarations.push(format!("  input Real {name}(start = {});", number(initial)));
            equations.push(format!("  {}.{input} = {name};", p.name));
            inputs.push(Input {
                slot,
                input: name,
                initial,
            });
        }
        for output in &p.class.outputs {
            let slot = format!("model/{}.{output}", p.path);
            let unit = if output.ends_with("_actual") {
                let channel = output.trim_end_matches("_actual");
                device
                    .and_then(|d| d.channels.get(channel))
                    .and_then(|c| ChannelKind::of(&c.interface))
                    .map(|k| k.unit().to_owned())
                    .unwrap_or_default()
            } else {
                variable_unit(model, p.class, output)
            };
            bus.add(
                &slot,
                Kind::Real,
                &unit,
                0.0,
                format!("{} {output}, as the model has it", p.path),
            );
            outputs.push(Output {
                variable: format!("{}.{output}", p.name),
                slot,
                gain: 1.0,
            });
        }
    }

    // The mechanism as a screen draws it: each part's frames, and each
    // body's pose on the bus.
    for (i, p) in placed.iter().enumerate() {
        if p.domain != Domain::Mechanical {
            continue;
        }
        let mut params = values[i].clone();
        params.extend(pose_modifiers.get(&i).cloned().unwrap_or_default());
        let drawn: BTreeMap<String, ViewFrame> = p
            .behaviour
            .ports
            .iter()
            .filter(|(c, _)| p.class.connectors[*c] == Connector::Frame)
            .map(|(c, m)| {
                let port = format!("{}:{m}", p.path);
                // Where the solve put the fixing it is on, so a screen can
                // draw the start pose before the first frame, and a sheet
                // with no run at all.
                let start = frames
                    .cluster_of
                    .get(&port)
                    .and_then(|cluster| solution.poses.get(cluster))
                    .map(|pose| [pose.x, pose.y, pose.phi]);
                (
                    c.clone(),
                    ViewFrame {
                        port,
                        at: mechanism::frame_at(p.class, &params, c),
                        start,
                    },
                )
            })
            .collect();
        let mut pose = BTreeMap::new();
        for variable in mechanism::pose_variables(p.class) {
            if !p.class.variables.contains(variable) {
                continue;
            }
            let slot = format!("model/{}.{variable}", p.path);
            let unit = if variable == "phi" { "rad" } else { "m" };
            bus.add(
                &slot,
                Kind::Real,
                unit,
                0.0,
                format!("{} {variable}, its pose", p.path),
            );
            outputs.push(Output {
                variable: format!("{}.{variable}", p.name),
                slot: slot.clone(),
                gain: 1.0,
            });
            pose.insert(variable.to_owned(), slot);
        }
        view.mechanism.insert(
            p.path.clone(),
            ViewMechanical {
                kind: mechanism::role(p.class).to_owned(),
                class: p.behaviour.class.clone(),
                frames: drawn,
                pose,
            },
        );
    }

    // Elements: tubes always, wires on simulated islands.
    let mut tubes = 0;
    let mut element_names: BTreeMap<(Domain, usize), String> = BTreeMap::new();
    for (e, element) in fluid.elements.iter().enumerate() {
        let (owner, name) = (element.id.rsplit_once("/connection:")).unwrap_or((root, &element.id));
        let modelica = names.unique(element_name(owner, name, root, "tube"));
        let line = lines_set.find(element.a_cluster);
        let medium = media.get(&line).map(|m| m.1);
        let rho = medium.map_or(WATER, |m| m.rho);
        let viscosity = medium.and_then(|m| m.mu).unwrap_or(VISCOSITY);
        let bulk = medium.and_then(|m| m.K).unwrap_or(BULK);
        let l = element
            .attributes
            .get("length")
            .and_then(units::quantity)
            .map(|(l, _)| l);
        // Its bore where its type states one, a hose's, else its DN.
        let d = ["bore", "dn"]
            .iter()
            .find_map(|a| element.attributes.get(*a).and_then(units::quantity))
            .map(|(d, _)| d);
        let (l, d) = match (l, d) {
            (Some(l), Some(d)) if l > 0.0 && d > 0.0 => (l, d),
            _ => {
                findings.push(finding(
                    &index,
                    "sim.tube-size",
                    &element.id,
                    vec![element.id.clone()],
                    format!(
                        "pipe {} states no length or no bore or DN; it is simulated as 100 mm of DN6",
                        element.id
                    ),
                ));
                (
                    l.filter(|l| *l > 0.0).unwrap_or(0.1),
                    d.filter(|d| *d > 0.0).unwrap_or(6e-3),
                )
            }
        };
        let g_total = std::f64::consts::PI * d.powi(4) * rho / (128.0 * viscosity * l);
        let g = 2.0 * g_total;
        let volume = std::f64::consts::PI / 4.0 * d * d * l;
        let c = volume * rho / bulk;
        let start = tube_p0
            .get(&e)
            .map(|p| format!(", p0 = {}", number(*p)))
            .unwrap_or_default();
        declarations.push(format!(
            "  PF.Fluid.Tube {modelica}(G = {}, C = {}{start}) \"{}\";",
            number(g),
            number(c),
            element.id
        ));
        let entry = report_lines.entry(line).or_insert_with(|| Line {
            medium: media.get(&line).map(|m| m.1.name.clone()),
            from: media.get(&line).map(|m| m.0.clone()),
            parts: vec![],
            tubes: 0,
        });
        entry.tubes += 1;
        tubes += 1;
        element_names.insert((Domain::Fluidic, e), modelica);
    }
    let mut wires = 0;
    for &e in &live_wires {
        let element = &wiring.elements[e];
        let (owner, name) = element
            .id
            .rsplit_once("/connection:")
            .unwrap_or((root, &element.id));
        let modelica = names.unique(element_name(owner, name, root, "wire"));
        let gauge = element.attributes.get("gauge").and_then(units::quantity);
        let r = match (length(element, &routes), gauge) {
            (Some(l), Some((area, _))) if area > 0.0 => units::copper(l, area),
            (l, g) => {
                let missing = match (l, g) {
                    (None, None) => "no length and no gauge",
                    (None, _) => "no length",
                    _ => "no gauge",
                };
                findings.push(finding(
                    &index,
                    "sim.wire-size",
                    &element.id,
                    vec![element.id.clone()],
                    format!(
                        "conductor {} has {missing}; it is simulated as ideal",
                        element.id
                    ),
                ));
                0.0
            }
        };
        declarations.push(format!(
            "  PF.Electrical.Wire {modelica}(R = {}) \"{}\";",
            number(r),
            element.id
        ));
        wires += 1;
        element_names.insert((Domain::Electrical, e), modelica);
    }
    for (g, (_, port)) in grounds.iter().enumerate() {
        let name = names.unique(format!("ground_{}", g + 1));
        declarations.push(format!("  PF.Electrical.Ground {name} \"at {port}\";"));
        element_names.insert((Domain::Electrical, usize::MAX - g), name);
    }

    // Connect sets, and every simulated port's values.
    let anchor_names: Vec<String> = anchors
        .iter()
        .enumerate()
        .map(|(k, _)| names.unique(format!("anchor_{}", k + 1)))
        .collect();
    for ((_, port, pose), name) in anchors.iter().zip(&anchor_names) {
        declarations.push(format!(
            "  PF.Mechanical.Anchor {name}(x0 = {}, y0 = {}, phi0 = {}) \"at {port}\";",
            number(pose.x),
            number(pose.y),
            number(pose.phi)
        ));
    }
    let terminal_name = |t: &Terminal, domain: Domain| -> Option<(String, Connector)> {
        match t {
            Terminal::Connector {
                placed: i,
                connector,
                kind,
                ..
            } => placed[*i]
                .simulated
                .then(|| (format!("{}.{connector}", placed[*i].name), *kind)),
            Terminal::End { element, end } => element_names.get(&(domain, *element)).map(|n| {
                (
                    format!("{n}.{end}"),
                    if domain == Domain::Fluidic {
                        Connector::Fluid
                    } else {
                        Connector::Pin
                    },
                )
            }),
            Terminal::Ground(g) => element_names
                .get(&(Domain::Electrical, usize::MAX - g))
                .map(|n| (format!("{n}.p"), Connector::Pin)),
            Terminal::Anchor(k) => Some((format!("{}.frame", anchor_names[*k]), Connector::Frame)),
        }
    };
    let mut connects = 0;
    let mut densities: BTreeMap<String, f64> = BTreeMap::new();
    for ((domain, cluster), terminals) in &on {
        let live: Vec<(String, Connector)> = terminals
            .iter()
            .filter_map(|t| terminal_name(t, *domain))
            .collect();
        if live.is_empty() {
            continue;
        }
        let kinds: BTreeSet<Connector> = live.iter().map(|(_, k)| *k).collect();
        if kinds.len() > 1 {
            return Err(Error::Network(format!(
                "{} meet at one junction, {}, and are of different kinds ({}); a connector joins only one of its own kind: a heat port a heat port, a frame a frame, a shaft a shaft",
                live.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", "),
                network(*domain).clusters[*cluster][0],
                kinds.iter().map(|k| format!("{k:?}")).collect::<Vec<_>>().join(", ")
            )));
        }
        for (name, _) in &live[1..] {
            equations.push(format!("  connect({}, {name});", live[0].0));
            connects += 1;
        }
        // Each port of the cluster: its own connector's values where it has
        // one, else the junction's potentials, and the flows of a single
        // element end landing there.
        let net = network(*domain);
        let junction = live[0].1;
        for port in &net.clusters[*cluster] {
            let own = terminals.iter().find_map(|t| match t {
                Terminal::Connector {
                    placed: i,
                    connector,
                    port: at,
                    kind,
                } if at == port && placed[*i].simulated => {
                    Some((format!("{}.{connector}", placed[*i].name), *kind))
                }
                _ => None,
            });
            let (base, kind, gain) = match own {
                Some((base, kind)) => (Some(base), kind, 1.0),
                None => {
                    let ends: Vec<String> = terminals
                        .iter()
                        .filter_map(|t| match t {
                            Terminal::End { element, end } => {
                                let e = &net.elements[*element];
                                let lands = if *end == "a" { &e.a } else { &e.b };
                                (lands.len() == 1 && lands[0] == *port)
                                    .then(|| terminal_name(t, *domain).map(|(n, _)| n))
                                    .flatten()
                            }
                            _ => None,
                        })
                        .collect();
                    (
                        if ends.len() == 1 {
                            Some(ends[0].clone())
                        } else {
                            None
                        },
                        junction,
                        -1.0,
                    )
                }
            };
            let source = base.clone().unwrap_or_else(|| live[0].0.clone());
            let mut slots: BTreeMap<String, String> = BTreeMap::new();
            let mut first_potential = None;
            for (variable, unit) in kind.potentials() {
                let slot = format!("model/{port}.{variable}");
                bus.add(&slot, Kind::Real, unit, 0.0, format!("{port} {variable}"));
                outputs.push(Output {
                    variable: format!("{source}.{variable}"),
                    slot: slot.clone(),
                    gain: 1.0,
                });
                first_potential.get_or_insert_with(|| slot.clone());
                slots.insert((*variable).to_owned(), slot);
            }
            let mut first_flow = None;
            // A liquid held at its bulk modulus has one density on its line.
            let density = (*domain == Domain::Fluidic)
                .then(|| media.get(&lines_set.find(*cluster)))
                .flatten()
                .filter(|m| m.1.K.is_some())
                .map(|m| m.1.rho);
            if let Some(base) = &base {
                for (variable, unit) in kind.flows() {
                    let slot = format!("model/{port}.{variable}");
                    if let Some(rho) = density {
                        densities.insert(slot.clone(), rho);
                    }
                    bus.add(
                        &slot,
                        Kind::Real,
                        unit,
                        0.0,
                        format!("{port} {variable} into the part"),
                    );
                    outputs.push(Output {
                        variable: format!("{base}.{variable}"),
                        slot: slot.clone(),
                        gain,
                    });
                    first_flow.get_or_insert_with(|| slot.clone());
                    slots.insert((*variable).to_owned(), slot);
                }
            }
            let several = kind.potentials().len() + kind.flows().len() > 2;
            view.ports.insert(
                port.clone(),
                ViewPort {
                    potential: first_potential.expect("a connector has a potential"),
                    flow: first_flow,
                    values: if several { slots } else { BTreeMap::new() },
                },
            );
        }
    }
    for node in &built.derived.nodes {
        if let Some(port) = node.ports.iter().find(|p| view.ports.contains_key(*p)) {
            view.nodes
                .insert(node.id.clone(), view.ports[port].potential.clone());
        }
    }

    // --- io.json and signals.json ---------------------------------------------------------
    let mut io: Vec<Row> = vec![];
    let mut signals: Vec<Row> = vec![];
    bus.add("sim/time", Kind::Real, "s", 0.0, "simulation time".into());
    bus.add("sim/run", Kind::Bool, "", 1.0, "1 running, 0 paused".into());
    bus.add(
        "sim/pace",
        Kind::Real,
        "",
        1.0,
        "real-time factor; 0 as fast as possible".into(),
    );
    for link in &links {
        let kind = if link.kind.is_binary() {
            Kind::Bool
        } else {
            Kind::Real
        };
        if link.kind.is_driven() {
            bus.add(
                &channel_slot(link, "set"),
                kind.clone(),
                link.kind.unit(),
                0.0,
                format!("{} channel {} set", link.device, link.channel),
            );
        }
        bus.add(
            &channel_slot(link, "actual"),
            kind,
            link.kind.unit(),
            0.0,
            format!(
                "{} channel {} as the device reads it",
                link.device, link.channel
            ),
        );
    }
    let device_simulated = |path: &str| {
        electrical
            && placed
                .iter()
                .any(|p| p.path == path && p.domain == Domain::Electrical && p.simulated)
    };
    for link in &links {
        if !device_simulated(&link.device) {
            continue;
        }
        if link.kind.is_driven() {
            io.push(Row {
                from: channel_slot(link, "set"),
                to: format!("model/{}.{}_set", link.device, link.channel),
                via: Transform::Copy,
            });
        }
        io.push(Row {
            from: format!("model/{}.{}_actual", link.device, link.channel),
            to: channel_slot(link, "actual"),
            via: Transform::Copy,
        });
    }
    // The signals a transmitter scales: whether each is gauge, and its range.
    let mut measured: BTreeMap<String, (bool, [f64; 2])> = stroke_ranges
        .into_iter()
        .map(|(slot, range)| (slot, (false, range)))
        .collect();
    for (link, circuit, signal, plain) in &carried {
        let tag = signal;
        let component = link.component.as_deref().expect("a carried link reaches");
        let variable = circuit.variable();
        let at = format!("{component} ({})", ty_of(component));
        let abstracted = !placed.iter().any(|p| {
            p.path == component && p.domain == Domain::Electrical && p.simulated && electrical
        });
        let model_slot = format!("model/{component}.{variable}");
        let view_instance = view.instances.entry(component.to_owned()).or_default();
        view_instance.tag = Some(plain.clone());
        // The fields a screen finds a signal by: `set` and `actual`, or
        // `<circuit>.set` where the part is several signals.
        let field = |f: &str| {
            if signal == plain {
                f.to_owned()
            } else {
                format!("{}.{f}", &signal[plain.len() + 1..])
            }
        };
        match circuit {
            Circuit::Drive { .. } => {
                let set = format!("sig/{tag}.set");
                let actual = format!("sig/{tag}.actual");
                bus.add(&set, Kind::Bool, "", 0.0, format!("{tag} commanded"));
                bus.add(&actual, Kind::Bool, "", 0.0, format!("{tag} read back"));
                signals.push(Row {
                    from: set.clone(),
                    to: channel_slot(link, "set"),
                    via: Transform::Copy,
                });
                signals.push(Row {
                    from: channel_slot(link, "actual"),
                    to: actual.clone(),
                    via: Transform::Copy,
                });
                view_instance.signals.insert(field("set"), set);
                view_instance.signals.insert(field("actual"), actual);
                if abstracted {
                    bus.add(
                        &model_slot,
                        Kind::Real,
                        "",
                        0.0,
                        format!("{component} {variable}"),
                    );
                    io.push(Row {
                        from: channel_slot(link, "set"),
                        to: model_slot.clone(),
                        via: Transform::Copy,
                    });
                    if !device_simulated(&link.device) {
                        io.push(Row {
                            from: model_slot,
                            to: channel_slot(link, "actual"),
                            via: Transform::Copy,
                        });
                    }
                }
            }
            Circuit::Measure { lo, hi, .. } => {
                let range = binding::range(lo, hi, index.instance(component), &at)?;
                let actual = format!("sig/{tag}.actual");
                // The reading is of the variable the part's model measures,
                // against what that variable is measured against.
                let gauge = placed
                    .iter()
                    .any(|o| o.path == component && o.class.gauge.contains(variable));
                measured.insert(
                    actual.clone(),
                    (gauge, [range.lo / range.factor, range.hi / range.factor]),
                );
                bus.add(
                    &actual,
                    Kind::Real,
                    &range.unit,
                    0.0,
                    format!("{tag}, as its loop reads"),
                );
                let gain = (range.hi - range.lo) / range.factor / 0.016;
                signals.push(Row {
                    from: channel_slot(link, "actual"),
                    to: actual.clone(),
                    via: Transform::Linear {
                        gain,
                        offset: range.lo / range.factor - 0.004 * gain,
                        min: None,
                        max: None,
                    },
                });
                view_instance.signals.insert(field("actual"), actual);
                if abstracted && !device_simulated(&link.device) {
                    let gain = 0.016 / (range.hi - range.lo);
                    io.push(Row {
                        from: model_slot,
                        to: channel_slot(link, "actual"),
                        via: Transform::Linear {
                            gain,
                            offset: 0.004 - range.lo * gain,
                            min: Some(LOOP_MIN),
                            max: Some(LOOP_MAX),
                        },
                    });
                }
            }
            Circuit::Pt100 { .. } => {
                let actual = format!("sig/{tag}.actual");
                bus.add(
                    &actual,
                    Kind::Real,
                    "K",
                    0.0,
                    format!("{tag}, as its RTD reads"),
                );
                signals.push(Row {
                    from: channel_slot(link, "actual"),
                    to: actual.clone(),
                    via: Transform::Pt100ToKelvin,
                });
                view_instance.signals.insert(field("actual"), actual);
                if abstracted && !device_simulated(&link.device) {
                    io.push(Row {
                        from: model_slot,
                        to: channel_slot(link, "actual"),
                        via: Transform::KelvinToPt100,
                    });
                }
            }
            Circuit::Command {
                lo, hi, v_lo, v_hi, ..
            } => {
                let range = binding::range(lo, hi, index.instance(component), &at)?;
                let volts = binding::range(v_lo, v_hi, None, &at)?;
                if volts.unit != "V" {
                    return Err(Error::Binding(format!(
                        "{at}: a Command's v_lo and v_hi are voltages, V(...)"
                    )));
                }
                let set = format!("sig/{tag}.set");
                let actual = format!("sig/{tag}.actual");
                for (slot, what) in [(&set, "commanded"), (&actual, "read back")] {
                    bus.add(
                        slot,
                        Kind::Real,
                        &range.unit,
                        0.0,
                        format!("{tag} {what}, as its command input reads"),
                    );
                }
                // Signal to volts and back, each end in the signal's unit:
                // the output stage clamps to its span.
                let (s_lo, s_hi) = (range.lo / range.factor, range.hi / range.factor);
                let gain = (volts.hi - volts.lo) / (s_hi - s_lo);
                let (v_min, v_max) = (volts.lo.min(volts.hi), volts.lo.max(volts.hi));
                signals.push(Row {
                    from: set.clone(),
                    to: channel_slot(link, "set"),
                    via: Transform::Linear {
                        gain,
                        offset: volts.lo - s_lo * gain,
                        min: Some(v_min),
                        max: Some(v_max),
                    },
                });
                signals.push(Row {
                    from: channel_slot(link, "actual"),
                    to: actual.clone(),
                    via: Transform::Linear {
                        gain: 1.0 / gain,
                        offset: s_lo - volts.lo / gain,
                        min: None,
                        max: None,
                    },
                });
                measured.insert(set.clone(), (false, [s_lo, s_hi]));
                measured.insert(actual.clone(), (false, [s_lo, s_hi]));
                view_instance.signals.insert(field("set"), set);
                view_instance.signals.insert(field("actual"), actual);
                if abstracted {
                    // The model's variable from the channel's volts, in SI,
                    // within what the output's span can command.
                    let k = (range.hi - range.lo) / (volts.hi - volts.lo);
                    io.push(Row {
                        from: channel_slot(link, "set"),
                        to: model_slot.clone(),
                        via: Transform::Linear {
                            gain: k,
                            offset: range.lo - volts.lo * k,
                            min: Some(range.lo.min(range.hi)),
                            max: Some(range.lo.max(range.hi)),
                        },
                    });
                    if !device_simulated(&link.device) {
                        io.push(Row {
                            from: channel_slot(link, "set"),
                            to: channel_slot(link, "actual"),
                            via: Transform::Linear {
                                gain: 1.0,
                                offset: 0.0,
                                min: Some(v_min),
                                max: Some(v_max),
                            },
                        });
                    }
                }
            }
            Circuit::Status { .. } => {
                let actual = format!("sig/{tag}.actual");
                bus.add(
                    &actual,
                    Kind::Bool,
                    "",
                    0.0,
                    format!("{tag}, as its input reads"),
                );
                signals.push(Row {
                    from: channel_slot(link, "actual"),
                    to: actual.clone(),
                    via: Transform::Copy,
                });
                view_instance.signals.insert(field("actual"), actual);
                if abstracted && !device_simulated(&link.device) {
                    io.push(Row {
                        from: model_slot,
                        to: channel_slot(link, "actual"),
                        via: Transform::Above { level: 0.5 },
                    });
                }
            }
            Circuit::Feed { .. } | Circuit::Fed { .. } => {
                unreachable!("no channel reads a power circuit: refused where it reaches one")
            }
            Circuit::Contact { .. } => {
                let actual = format!("sig/{tag}.actual");
                bus.add(
                    &actual,
                    Kind::Bool,
                    "",
                    0.0,
                    format!("{tag}, as its input reads"),
                );
                signals.push(Row {
                    from: channel_slot(link, "actual"),
                    to: actual.clone(),
                    via: Transform::Copy,
                });
                view_instance.signals.insert(field("actual"), actual);
                let world = format!("world/{component}.{variable}");
                view_instance
                    .world
                    .insert(variable.to_owned(), world.clone());
                bus.add(
                    &world,
                    Kind::Real,
                    "",
                    input_starts
                        .get(&(component.to_string(), variable.to_string()))
                        .copied()
                        .unwrap_or(0.0),
                    format!("{component} {variable}, set by hand"),
                );
                if abstracted && !device_simulated(&link.device) {
                    io.push(Row {
                        from: world,
                        to: channel_slot(link, "actual"),
                        via: Transform::Copy,
                    });
                }
            }
        }
    }
    // Every tagged instance on the screen shows its tag.
    for instance in &components {
        let Some(tag) = instance.attributes.get("tag").and_then(Value::as_str) else {
            continue;
        };
        if let Some(v) = view.instances.get_mut(&instance.path) {
            v.tag.get_or_insert_with(|| tag.to_owned());
        }
    }

    view.slots = view_slots(&view, &bus, &measured, &densities);

    // --- Report ------------------------------------------------------------------------------
    let live_cluster = |domain: Domain, cluster: usize| {
        on.get(&(domain, cluster))
            .is_some_and(|ts| ts.iter().any(|t| terminal_name(t, domain).is_some()))
    };
    // Parts with no behaviour in a domain that join nothing there: open
    // where they sit on a simulated net, absent where they do not. A part
    // whose ports its own nets all join passes through and is not listed,
    // and nor is a connector (a mating face whose type joins face to back),
    // whose shell joins nothing by design.
    let mut open = vec![];
    for instance in &components {
        let joins = |ty: &str| {
            design
                .types
                .get(ty)
                .is_some_and(|t| t.get("nets").is_some())
        };
        if instance.aspects.contains_key("mating") && instance.ty.as_deref().is_some_and(joins) {
            continue;
        }
        for domain in Domain::ALL {
            if placed
                .iter()
                .any(|p| p.path == instance.path && p.domain == domain)
            {
                continue;
            }
            let joined: BTreeSet<&str> = design
                .nets
                .iter()
                .filter(|n| n.owner == instance.path && n.domain == domain.as_str())
                .flat_map(|n| n.ports.iter().map(String::as_str))
                .collect();
            let unjoined: Vec<&pf_ir::Port> = (design.ports.iter())
                .filter(|port| {
                    port.instance == instance.path
                        && port.domain == domain.as_str()
                        && !joined.contains(port.id.as_str())
                })
                .collect();
            if unjoined.is_empty() {
                continue;
            }
            let net = network(domain);
            let live = unjoined.iter().any(|port| {
                (net.cluster_of.get(&port.id)).is_some_and(|&c| live_cluster(domain, c))
            });
            let reason = if domain == Domain::Electrical && !electrical {
                "no electrical model"
            } else if live {
                "open on a simulated net"
            } else {
                "on no simulated net"
            };
            open.push(Open {
                instance: instance.path.clone(),
                domain: domain.as_str().into(),
                ty: instance.ty.clone().unwrap_or_default(),
                reason: reason.into(),
            });
        }
    }
    let simulated_parts: Vec<Simulated> = placed
        .iter()
        .filter(|p| p.simulated && (p.domain.always() || electrical))
        .map(simulated)
        .collect();
    let size = Size {
        behaviours: simulated_parts.len(),
        tubes,
        wires,
        connects,
        inputs: inputs.len(),
        outputs: outputs.len(),
    };
    let mut leaves_out: Vec<LeftOut> = depth_leaves_out(options.electrical)
        .into_iter()
        .map(|what| LeftOut {
            of: "depth".into(),
            instances: vec![],
            what: what.into(),
        })
        .collect();
    if !power.is_empty() {
        leaves_out.push(LeftOut {
            of: "depth".into(),
            instances: vec![],
            what: "The power circuit, mains to drive to motor, is traced along the wiring, not simulated, at every depth: no currents, no voltage drop, no harmonics, no protection tripping. A motor is fed its drive's frequency where all three phases arrive.".into(),
        });
    }
    let mut by_class: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for p in &simulated_parts {
        by_class
            .entry(p.class.as_str())
            .or_default()
            .push(p.instance.clone());
    }
    for (class, instances) in by_class {
        for what in &classes[class].leaves_out {
            leaves_out.push(LeftOut {
                of: class.to_owned(),
                instances: instances.clone(),
                what: what.clone(),
            });
        }
    }
    let mut pose = vec![];
    for (k, &i) in mechanical.iter().enumerate() {
        let Some((variable, value)) = solution.coordinates.get(&k) else {
            continue;
        };
        let part = &parts[k];
        let stated = if part.stated.contains_key(variable) {
            "run"
        } else if part
            .drawn
            .get(variable)
            .is_some_and(|d| (d - value).abs() < 1e-9)
        {
            "drawn"
        } else {
            "solved"
        };
        pose.push(Coordinate {
            instance: placed[i].path.clone(),
            variable: variable.clone(),
            value: *value,
            stated: stated.into(),
        });
    }
    for (instance, variable, value) in holding_report {
        pose.push(Coordinate {
            instance,
            variable,
            value,
            stated: "statics".into(),
        });
    }
    let report = Report {
        electrical: options.electrical,
        simulated: simulated_parts,
        open,
        left_out,
        channels: links.clone(),
        islands,
        lines: report_lines.into_values().collect(),
        findings,
        power: power.clone(),
        anchors: anchors
            .iter()
            .map(|(cluster, port, pose)| Anchored {
                at: port.clone(),
                ports: frames.clusters[*cluster].clone(),
                x: pose.x,
                y: pose.y,
            })
            .collect(),
        pose,
        leaves_out,
        size,
    };

    let mode = options.electrical.as_str();
    let mut model = format!(
        "// Compiled by pf-sim from {root}, electrical {mode}. Every name below is\n\
         // derived from an instance path; the string beside it is the path.\n\
         model Plant \"{root}, electrical {mode}\"\n"
    );
    for line in &declarations {
        model += line;
        model.push('\n');
    }
    model += "equation\n";
    for line in &equations {
        model += line;
        model.push('\n');
    }
    model += "end Plant;\n";

    let mut written = BTreeSet::new();
    outputs.retain(|o| written.insert(o.slot.clone()));
    let plant = PlantFile {
        model: "Plant".into(),
        files: vec!["Plant.mo".into(), "PF.mo".into()],
        electrical: options.electrical,
        dt: options.dt,
        solver: Solver {
            name: "auto".into(),
            t_end: 10.0,
        },
        inputs,
        outputs,
    };
    Ok(Compiled {
        model,
        bus: bus.layout(),
        plant,
        io,
        signals,
        view,
        report,
    })
}

/// What a depth leaves out, whatever the design.
fn depth_leaves_out(electrical: Electrical) -> Vec<&'static str> {
    match electrical {
        Electrical::Off => vec![
            "No electrical model: every channel reaches the model through its circuit's scaling (a 4-20 mA loop is a linear map of its variable, a command a linear map of its volts, a contact a threshold), so no wire, supply, fuse or input resistance is simulated.",
        ],
        Electrical::Ideal => vec![
            "Every conductor is an ideal join: no voltage drop on a cable. Each electrical island is grounded at one point.",
        ],
        Electrical::Resistive => vec![
            "Every conductor is its copper resistance at 20 °C, from its gauge and length: no inductance, capacitance or screen. Each electrical island is grounded at one point.",
        ],
    }
}

/// Clusters joined into islands (electrical) or lines (fluidic): through
/// elements, and through every behaviour, which joins the clusters of all
/// its connectors.
fn joined(net: &Network, placed: &[Placed], domain: Domain) -> UnionFind {
    let mut sets = UnionFind::new(net.clusters.len());
    for element in &net.elements {
        sets.join(element.a_cluster, element.b_cluster);
    }
    for p in placed.iter().filter(|p| p.domain == domain) {
        let clusters: Vec<usize> = (p.behaviour.ports.values())
            .map(|m| net.cluster_of[&format!("{}:{m}", p.path)])
            .collect();
        for c in clusters.iter().skip(1) {
            sets.join(clusters[0], *c);
        }
    }
    sets
}

fn simulated(p: &Placed) -> Simulated {
    Simulated {
        instance: p.path.clone(),
        domain: p.domain.as_str().into(),
        class: p.behaviour.class.clone(),
        name: p.name.clone(),
    }
}
