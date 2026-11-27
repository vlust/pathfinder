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
use crate::tables::{
    Input, Island, Line, Open, Output, PlantFile, Report, Simulated, Size, Solver, View, ViewPort,
    ViewSlot,
};
use crate::trace::{self, Link};
use crate::{units, Compiled, Electrical, Error, Options};

/// How many frames the bus keeps.
const RING: u32 = 4096;

/// A tube's effective viscosity, in Pa·s: its turbulent loss linearised, so
/// that an 8 m DN10 hose drops about half a bar at 0.6 kg/s of liquid
/// oxygen. Assumed, not measured.
const VISCOSITY: f64 = 2.5e-3;
/// The effective bulk modulus of a tube's contents, in Pa: a liquid's
/// (1 GPa and more) softened by hose wall elasticity. Assumed. A tube's
/// compliance is its volume's mass per pascal at this modulus; it is what
/// holds a trapped pressure. Rumoca's implicit solver steps the plant at
/// the same cost whether this is 1 MPa or 1 GPa, so it needs no softening
/// for integrability: the methalox tests ran with both.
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
    }
    for slot in view.nodes.values() {
        named.entry(slot).or_insert(None);
    }
    let mut slots = BTreeMap::new();
    for (name, role) in named {
        let Some(slot) = bus.0.get(name) else {
            continue;
        };
        let quantity = match (slot.unit.as_str(), role) {
            ("Pa" | "bar", _) => "pressure",
            ("K", _) => "temperature",
            ("kg/s", _) => "mass flow",
            ("W", _) => "heat flow",
            ("V", _) => "voltage",
            ("A", _) => "current",
            ("ohm", _) => "resistance",
            (_, Some("level")) => "level",
            (_, Some("position")) => "position",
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
                simulated: domain == Domain::Fluidic,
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
                    Some(record) if record.read_by() != link.kind => {
                        return Err(Error::Binding(format!(
                            "{} ({}): channel {} is {:?} and reaches {component} ({}) circuit {parameter}, which its model makes a {:?} circuit",
                            link.device, ty_of(&link.device), link.channel, link.kind, ty_of(component), record.read_by()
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
        for parameter in model.circuits.keys() {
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
    let mut tags: BTreeMap<String, String> = BTreeMap::new();
    let mut carried: Vec<(&Link, &Circuit, String)> = vec![];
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
        carried.push((&links[at[0]], record, tag));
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
    let network = |domain: Domain| match domain {
        Domain::Fluidic => &fluid,
        Domain::Electrical => &wiring,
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
    // Per placed behaviour, each overridden variable to its modifier.
    let mut overrides: BTreeMap<usize, BTreeMap<String, String>> = BTreeMap::new();
    for (table, start) in [(&options.params, false), (&options.start, true)] {
        for (key, values) in table {
            let path = resolve(key)?;
            for (variable, value) in values {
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

    // --- Plant.mo ----------------------------------------------------------------------------
    let routes = routed(built);
    let mut declarations: Vec<String> = vec![];
    let mut equations: Vec<String> = vec![];
    let mut inputs: Vec<Input> = vec![];
    let mut outputs: Vec<Output> = vec![];
    let mut bus = Bus::default();
    let mut view = View::default();
    let mut report_lines: BTreeMap<usize, Line> = BTreeMap::new();
    for (i, p) in placed.iter().enumerate() {
        if !p.simulated || (p.domain == Domain::Electrical && !electrical) {
            continue;
        }
        let instance = index.instance(&p.path).expect("a placed instance exists");
        let mut modifiers = vec![];
        let overridden = overrides.get(&i).cloned().unwrap_or_default();
        for (parameter, value) in &p.behaviour.params {
            if overridden.contains_key(parameter) {
                continue;
            }
            let at = format!("{} {}", p.at(), parameter);
            let value = match Param::parse(value, &at)? {
                Param::Number(n) => n,
                Param::Attribute { name, scale } => {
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
                    n * scale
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
                        Error::Binding(format!("{}: a medium has no {property}", p.at()))
                    })?
                }
            };
            modifiers.push(format!("{parameter} = {}", number(value)));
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
            bus.add(
                &slot,
                Kind::Real,
                role_unit(role),
                0.0,
                format!("{} {role}, as the model has it", p.path),
            );
            outputs.push(Output {
                variable: format!("{}.{variable}", p.name),
                slot: slot.clone(),
                gain: 1.0,
            });
            view_instance.show.insert(role.clone(), slot);
        }
        // Every input is bound: by the other domain of the part, by a
        // device's channel, by a circuit's channel, or by hand.
        let device = devices.get(&p.path);
        for input in &p.class.inputs {
            let producer = placed.iter().find(|o| {
                o.path == p.path
                    && o.domain != p.domain
                    && o.simulated
                    && (o.domain != Domain::Electrical || electrical)
                    && o.class.outputs.contains(input)
            });
            if let Some(producer) = producer {
                equations.push(format!("  {}.{input} = {}.{input};", p.name, producer.name));
                continue;
            }
            let channel_set =
                device.is_some_and(|d| d.channels.keys().any(|c| format!("{c}_set") == *input));
            let driven = model
                .circuits
                .values()
                .any(|c| matches!(c, Circuit::Drive { variable } if variable == input));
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
            bus.add(&slot, Kind::Real, unit_of(model, input), 0.0, doc);
            let name = names.unique(format!("{}__{input}", mangle(&p.path, root)));
            declarations.push(format!("  input Real {name}(start = 0.0);"));
            equations.push(format!("  {}.{input} = {name};", p.name));
            inputs.push(Input {
                slot,
                input: name,
                initial: 0.0,
            });
        }
        for output in &p.class.outputs {
            let slot = format!("model/{}.{output}", p.path);
            let unit = if output.ends_with("_actual") {
                let channel = output.trim_end_matches("_actual");
                device
                    .and_then(|d| d.channels.get(channel))
                    .and_then(|c| ChannelKind::of(&c.interface))
                    .map(|k| k.unit())
                    .unwrap_or("")
            } else {
                unit_of(model, output)
            };
            bus.add(
                &slot,
                Kind::Real,
                unit,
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

    // Elements: tubes always, wires on simulated islands.
    let mut tubes = 0;
    let mut element_names: BTreeMap<(Domain, usize), String> = BTreeMap::new();
    for (e, element) in fluid.elements.iter().enumerate() {
        let (owner, name) = (element.id.rsplit_once("/connection:")).unwrap_or((root, &element.id));
        let modelica = names.unique(element_name(owner, name, root, "tube"));
        let line = lines_set.find(element.a_cluster);
        let rho = media.get(&line).map_or(WATER, |m| m.1.rho);
        let l = element
            .attributes
            .get("length")
            .and_then(units::quantity)
            .map(|(l, _)| l);
        let d = element
            .attributes
            .get("dn")
            .and_then(units::quantity)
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
                        "pipe {} states no length or no DN; it is simulated as 100 mm of DN6",
                        element.id
                    ),
                ));
                (
                    l.filter(|l| *l > 0.0).unwrap_or(0.1),
                    d.filter(|d| *d > 0.0).unwrap_or(6e-3),
                )
            }
        };
        let g_total = std::f64::consts::PI * d.powi(4) * rho / (128.0 * VISCOSITY * l);
        let g = 2.0 * g_total;
        let volume = std::f64::consts::PI / 4.0 * d * d * l;
        let c = volume * rho / BULK;
        declarations.push(format!(
            "  PF.Fluid.Tube {modelica}(G = {}, C = {}) \"{}\";",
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
        }
    };
    let mut connects = 0;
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
                "{} meet at one junction, {}, and are of different kinds ({}); a heat port joins only a heat port",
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
        // one, else the junction's potential, and the flow of a single
        // element end landing there.
        let net = network(*domain);
        let (potential_var, flow_var) = live[0].1.variables();
        let (potential_unit, flow_unit) = live[0].1.units();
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
                        live[0].1,
                        -1.0,
                    )
                }
            };
            let (pv, fv) = kind.variables();
            let potential_slot = format!("model/{port}.{pv}");
            let source = base.clone().unwrap_or_else(|| live[0].0.clone());
            bus.add(
                &potential_slot,
                Kind::Real,
                potential_unit,
                0.0,
                format!("{port} {potential_var}"),
            );
            outputs.push(Output {
                variable: format!("{source}.{pv}"),
                slot: potential_slot.clone(),
                gain: 1.0,
            });
            let flow_slot = base.map(|base| {
                let slot = format!("model/{port}.{fv}");
                bus.add(
                    &slot,
                    Kind::Real,
                    flow_unit,
                    0.0,
                    format!("{port} {flow_var} into the part"),
                );
                outputs.push(Output {
                    variable: format!("{base}.{fv}"),
                    slot: slot.clone(),
                    gain,
                });
                slot
            });
            view.ports.insert(
                port.clone(),
                ViewPort {
                    potential: potential_slot,
                    flow: flow_slot,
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
        let kind = if matches!(link.kind, ChannelKind::DigitalOut | ChannelKind::DigitalIn) {
            Kind::Bool
        } else {
            Kind::Real
        };
        if link.kind.is_driven() {
            bus.add(
                &channel_slot(link, "set"),
                Kind::Bool,
                "",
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
    let mut measured: BTreeMap<String, (bool, [f64; 2])> = BTreeMap::new();
    for (link, circuit, tag) in &carried {
        let component = link.component.as_deref().expect("a carried link reaches");
        let variable = circuit.variable();
        let at = format!("{component} ({})", ty_of(component));
        let abstracted = !placed.iter().any(|p| {
            p.path == component && p.domain == Domain::Electrical && p.simulated && electrical
        });
        let model_slot = format!("model/{component}.{variable}");
        let view_instance = view.instances.entry(component.to_owned()).or_default();
        view_instance.tag = Some(tag.clone());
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
                view_instance.signals.insert("set".into(), set);
                view_instance.signals.insert("actual".into(), actual);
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
                let range = binding::range(lo, hi, &at)?;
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
                view_instance.signals.insert("actual".into(), actual);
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
                view_instance.signals.insert("actual".into(), actual);
                if abstracted && !device_simulated(&link.device) {
                    io.push(Row {
                        from: model_slot,
                        to: channel_slot(link, "actual"),
                        via: Transform::KelvinToPt100,
                    });
                }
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
                view_instance.signals.insert("actual".into(), actual);
                let world = format!("world/{component}.{variable}");
                view_instance
                    .world
                    .insert(variable.to_owned(), world.clone());
                bus.add(
                    &world,
                    Kind::Real,
                    "",
                    0.0,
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

    view.slots = view_slots(&view, &bus, &measured);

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
        .filter(|p| p.simulated && (p.domain == Domain::Fluidic || electrical))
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
    let report = Report {
        electrical: options.electrical,
        simulated: simulated_parts,
        open,
        left_out,
        channels: links.clone(),
        islands,
        lines: report_lines.into_values().collect(),
        findings,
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
