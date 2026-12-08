//! Signals and channels, and what each pin carries.
//!
//! A field part's type states its signals and a device's type its channels:
//! circuits of the type's record with a role, `Signal(...)` and
//! `Channel(...)` in `@pf/components.star`. A module that is a device states
//! its channels over its own nets, its `device` aspect. The kernel knows
//! none of it; everything here is derived from those and the nodes, and
//! recomputed on every build.
//!
//! **A signal** is one per circuit a part's type states as one, named by
//! the part's tag, or its name where it has none, and `tag.parameter` where
//! the type states several. Two parts whose signals have one name is a
//! finding.
//!
//! **What a pin carries.** A node is one piece of metal, and a rail is one
//! node with every return on it, so a pin is read by its place in the
//! node, not by the node. Within a node, ports are joined by spans: a
//! connection (a conductor, a mate), a part's own net (a connector contact's
//! face and back, a terminal's bridged points), and a net on which nothing is
//! built, which joins its ports as one. A signal's own pin carries its own
//! field. Any other pin is read in two steps:
//!
//! 1. *On the way.* A signal shown by a channel runs, field by field, from
//!    its pin to the channel's: every pin that, taken away, cuts the one
//!    from the other is on its way, the channel's pin with it. A pin on the
//!    way of one field of one signal carries it; on the way of several, it
//!    carries nothing. Two transmitters fed by one device's supply points
//!    so each read their own `p` up to that point, and the rail behind,
//!    on nobody's way, reads nothing.
//! 2. *Alone.* A pin on nobody's way is read by its sides: take it away,
//!    and if the signal pins left on exactly one side are all of one field
//!    of one signal, it carries that field. A valve's return wire so reads
//!    the valve's return through a splice and a harness up to the rail
//!    where the other returns meet, and the rail's own pins read nothing.
//!    Where two sides each hold one signal, as on a supply between two
//!    transmitters no channel reads, nothing says where one ends, and it
//!    carries nothing.
//!
//! A connection is read the same way, a vertex of the spans in its turn.
//!
//! **What a channel shows.** A channel and a signal line up when they state
//! one interface and each field of the signal is on the node of the
//! channel's field of the same name. The interface fixes the fields, so
//! both have the same ones, and every one has to line up. A channel shows
//! the signal that lines up with it when that signal lines up with no
//! other channel; several on either side is a finding, and nobody shows
//! anything.
//!
//! **A signal that arrives and does not line up.** A signal arrives at a
//! channel's field when, taking away the part or module that states the
//! channel, it is the only one carried towards that field from outside, as
//! a pin is read. It is a finding when it lines up with no channel of that
//! part or module: on another interface, or on some fields only. A free
//! channel on a shared supply is none: nothing arrives at a point nobody
//! wired, and a signal that arrives at one channel's point and lines up with
//! another channel of the same part, whose point is the same metal inside
//! it, is read.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use pf_ir::{within, Design, InstanceKind, Node, Port};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{aspect, AspectError, Conductor, Finding, Outcome};

/// What a circuit of a type is to the part: the part's function, or one of
/// a device's channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Signal,
    Channel,
}

/// One circuit a component type states, `Pins(...)`, `Signal(...)` or
/// `Channel(...)`: an entry of its record's `circuits`, by parameter.
#[derive(Debug, Clone, PartialEq, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Circuit {
    /// The interface's name, as its library exports it.
    pub interface: String,
    /// Where the interface is declared: what tells it apart.
    pub declared: String,
    /// Each field of the interface, in its order, to the marking of its pin.
    pub fields: Vec<(String, String)>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub role: Option<Role>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub doc: Option<String>,
}

/// Each component type's circuits, by type name and parameter.
pub fn circuits(design: &Design) -> Result<BTreeMap<&str, BTreeMap<String, Circuit>>, AspectError> {
    let mut found = BTreeMap::new();
    for (name, record) in &design.types {
        let Some(circuits) = record.get("circuits") else {
            continue;
        };
        let parsed = BTreeMap::<String, Circuit>::deserialize(circuits)
            .map_err(|error| AspectError::new(format!("type {name}: circuits"), error))?;
        found.insert(name.as_str(), parsed);
    }
    Ok(found)
}

/// One channel a module states over its nets, `Channel(...)` on its sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct StatedChannel {
    /// Its name, where it is not over an io: then it is the io's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    pub interface: String,
    pub declared: String,
    /// Each field of the interface, in its order, to the net it is.
    pub fields: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub doc: Option<String>,
}

/// The `device` aspect: the channels a module states, one per `Channel(...)`
/// on its sheet, in its order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(transparent)]
pub struct Device(pub Vec<StatedChannel>);

impl TryFrom<&Value> for Device {
    type Error = AspectError;
    fn try_from(value: &Value) -> Result<Self, AspectError> {
        crate::parse("device", value)
    }
}

/// A module's channels by name: the one each states, or the io it is over.
/// An error names the one channel, `device#n`, so it is reported on the line
/// that stated it.
pub fn module_channels(
    instance: &pf_ir::Instance,
) -> Result<Vec<(String, StatedChannel)>, AspectError> {
    let Some(Device(stated)) = aspect::<Device>(instance, "device")? else {
        return Ok(vec![]);
    };
    if instance.kind != InstanceKind::Module {
        return Err(AspectError::new(
            "device",
            "a component's channels are its type's: Channel(...) in its pins",
        )
        .on(&instance.path));
    }
    let mut named: Vec<(String, StatedChannel)> = vec![];
    for (n, channel) in stated.into_iter().enumerate() {
        let fail = |message: String| {
            Err(AspectError::new(format!("device#{n}"), message).on(&instance.path))
        };
        let name = match &channel.name {
            Some(name) => name.clone(),
            None => match over_io(instance, &channel.fields) {
                Some(io) => io,
                None => {
                    return fail(format!(
                        "this {} is no io of the module, so the channel needs a name: Channel(..., name = \"...\")",
                        channel.interface
                    ))
                }
            },
        };
        if named.iter().any(|(other, _)| *other == name) {
            return fail(format!("two channels of this module are called {name:?}"));
        }
        named.push((name, channel));
    }
    Ok(named)
}

/// The io a channel's fields are, field by field: `loop` where `loop.p` and
/// `loop.n` name the channel's nets.
fn over_io(instance: &pf_ir::Instance, fields: &[(String, String)]) -> Option<String> {
    let (first, net) = fields.first()?;
    let suffix = format!(".{first}");
    instance.io.iter().find_map(|(key, on)| {
        let io = key.strip_suffix(&suffix).filter(|_| on == net)?;
        (fields.iter())
            .all(|(field, net)| instance.io.get(&format!("{io}.{field}")) == Some(net))
            .then(|| io.to_owned())
    })
}

/// One field of a signal or a channel: the pin it is on, or for a module's
/// channel the net, and the node either is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct Field {
    pub field: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub port: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub net: Option<String>,
    pub node: String,
}

/// A part's signal, with the channel that shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct Signal {
    /// `<instance>#<parameter>`.
    pub id: String,
    /// What a reader calls it: the part's tag, `tag.parameter` where its
    /// type states several.
    pub name: String,
    pub interface: String,
    /// The part that states it, and the parameter of its type.
    pub instance: String,
    pub parameter: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub doc: Option<String>,
    /// In the interface's order.
    pub fields: Vec<Field>,
    /// The channel that shows it, by id.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub channel: Option<String>,
    #[serde(skip)]
    declared: String,
}

/// A device's or a module's channel, with the signal it shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct Channel {
    /// `<instance>#<name>`.
    pub id: String,
    /// The part or module that states it.
    pub instance: String,
    pub name: String,
    pub interface: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub doc: Option<String>,
    /// In the interface's order: a part's pins, or a module's nets.
    pub fields: Vec<Field>,
    /// The signal it shows, by id.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub signal: Option<String>,
    #[serde(skip)]
    declared: String,
}

/// What a pin or a connection carries: one field of one signal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct Carried {
    /// The signal, by id.
    pub signal: String,
    pub field: String,
}

/// Every signal and channel of a design, and what each pin and connection
/// carries.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Signals {
    pub signals: Vec<Signal>,
    pub channels: Vec<Channel>,
    /// By port id and by connection id; what carries nothing is not listed.
    pub carried: BTreeMap<String, Carried>,
}

/// A field of a signal: the signal's index and the field's.
type Mark = (usize, usize);

/// What one side of a pin holds: no signal pin, the pins of one field of
/// one signal, or more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seen {
    Nothing,
    One(Mark),
    Many,
}

impl Seen {
    fn add(self, mark: Mark) -> Self {
        match self {
            Seen::Nothing => Seen::One(mark),
            Seen::One(one) if one == mark => self,
            _ => Seen::Many,
        }
    }
}

/// The field one side alone holds, where exactly one side holds one.
fn alone(sides: &[Seen]) -> Option<Mark> {
    let ones: BTreeSet<Mark> = (sides.iter())
        .filter_map(|side| match side {
            Seen::One(mark) => Some(*mark),
            _ => None,
        })
        .collect();
    let mut ones = ones.into_iter();
    match (ones.next(), ones.next()) {
        (Some(one), None) => Some(one),
        _ => None,
    }
}

/// The ports and what joins them: a bipartite graph, ports first, then
/// spans. A span is a connection, a part's own net, or a net nothing is
/// built on.
struct Spans<'a> {
    ports: Vec<&'a Port>,
    at: HashMap<&'a str, usize>,
    /// Each span's id where it is a connection, and the ports it joins.
    spans: Vec<(Option<&'a str>, Vec<usize>)>,
    /// The spans each port is on.
    on: Vec<Vec<usize>>,
}

impl<'a> Spans<'a> {
    fn new(design: &'a Design, conductors: &'a [Conductor]) -> Self {
        let ports: Vec<&Port> = design.ports.iter().collect();
        let at: HashMap<&str, usize> = (ports.iter().enumerate())
            .map(|(i, port)| (port.id.as_str(), i))
            .collect();
        let index = design.index();
        let mut on_net: HashMap<&str, Vec<&Port>> = HashMap::new();
        for port in &design.ports {
            on_net.entry(port.net.as_str()).or_default().push(port);
        }
        let entries = crate::entries(design);
        let landed: HashMap<&str, &Conductor> =
            conductors.iter().map(|c| (c.id.as_str(), c)).collect();
        let built: HashSet<&str> = design.connections.iter().map(|c| c.net.as_str()).collect();
        let mut spans: Vec<(Option<&str>, Vec<usize>)> = vec![];
        let indices = |ids: &mut dyn Iterator<Item = &str>| -> Vec<usize> {
            let mut found: Vec<usize> = ids.filter_map(|id| at.get(id).copied()).collect();
            found.sort();
            found.dedup();
            found
        };
        for connection in &design.connections {
            let mut ends: Vec<String> = vec![];
            for (name, end) in [("a", &connection.a), ("b", &connection.b)] {
                match end {
                    pf_ir::End::Port(port) => ends.push(port.clone()),
                    pf_ir::End::Io(_) => ends.extend(
                        (landed.get(connection.id.as_str()))
                            .and_then(|c| c.end(name))
                            .map(|end| end.lands.clone())
                            .unwrap_or_default(),
                    ),
                    pf_ir::End::Free => {}
                }
            }
            spans.push((
                Some(connection.id.as_str()),
                indices(&mut ends.iter().map(String::as_str)),
            ));
        }
        for net in &design.nets {
            let joined = if index.is(&net.owner, InstanceKind::Component) {
                indices(&mut net.ports.iter().map(String::as_str))
            } else if built.contains(net.id.as_str()) {
                continue;
            } else {
                // Nothing is built on it: it joins its ports as one, and at
                // each io field it names, where a lead there would land.
                let here = on_net
                    .get(net.id.as_str())
                    .into_iter()
                    .flatten()
                    .map(|p| p.id.clone());
                let leads = (net.io.iter()).flat_map(|field| {
                    crate::conductor::lead(&net.owner, field, &on_net, &entries, &index)
                });
                let all: Vec<String> = here.chain(leads).collect();
                indices(&mut all.iter().map(String::as_str))
            };
            if joined.len() > 1 {
                spans.push((None, joined));
            }
        }
        let mut on = vec![vec![]; ports.len()];
        for (j, (_, joined)) in spans.iter().enumerate() {
            for &i in joined {
                on[i].push(j);
            }
        }
        Self {
            ports,
            at,
            spans,
            on,
        }
    }

    fn vertices(&self) -> usize {
        self.ports.len() + self.spans.len()
    }

    fn neighbours(&self, vertex: usize) -> Vec<usize> {
        let n = self.ports.len();
        if vertex < n {
            self.on[vertex].iter().map(|j| n + j).collect()
        } else {
            self.spans[vertex - n].1.clone()
        }
    }

    /// What each side of `entries` holds once `removed` is taken away: one
    /// side per part of what is left that a neighbour of an entry is in.
    fn sides(
        &self,
        removed: &dyn Fn(usize) -> bool,
        entries: &[usize],
        marks: &[Vec<Mark>],
    ) -> Vec<Seen> {
        let mut visited = vec![false; self.vertices()];
        let mut sides = vec![];
        for &entry in entries {
            for start in self.neighbours(entry) {
                if removed(start) || visited[start] {
                    continue;
                }
                visited[start] = true;
                let mut seen = Seen::Nothing;
                let mut queue = vec![start];
                while let Some(vertex) = queue.pop() {
                    if vertex < self.ports.len() {
                        for &mark in &marks[vertex] {
                            seen = seen.add(mark);
                        }
                    }
                    for next in self.neighbours(vertex) {
                        if !removed(next) && !visited[next] {
                            visited[next] = true;
                            queue.push(next);
                        }
                    }
                }
                sides.push(seen);
            }
        }
        sides
    }

    /// The vertices on the way from `from` to `to`: those that, taken
    /// away, leave `from` reaching none of `to` but themselves, with `from`
    /// and the first of `to` it reaches. Nothing where it reaches none.
    fn way(&self, from: usize, to: &[usize]) -> Vec<usize> {
        let target: HashSet<usize> = to.iter().copied().collect();
        let reach = |removed: Option<usize>| -> (Option<usize>, Vec<Option<usize>>) {
            let mut parent: Vec<Option<usize>> = vec![None; self.vertices()];
            let mut visited = vec![false; self.vertices()];
            visited[from] = true;
            let mut queue = std::collections::VecDeque::from([from]);
            while let Some(vertex) = queue.pop_front() {
                if target.contains(&vertex) && Some(vertex) != removed {
                    return (Some(vertex), parent);
                }
                for next in self.neighbours(vertex) {
                    if Some(next) != removed && !visited[next] {
                        visited[next] = true;
                        parent[next] = Some(vertex);
                        queue.push_back(next);
                    }
                }
            }
            (None, parent)
        };
        let (Some(end), parent) = reach(None) else {
            return vec![];
        };
        let mut path = vec![end];
        while let Some(previous) = parent[*path.last().expect("not empty")] {
            path.push(previous);
        }
        (path.into_iter())
            .filter(|&v| v == from || reach(Some(v)).0.is_none())
            .collect()
    }
}

/// A path as a reader of this design names it: below the root.
fn local<'p>(design: &Design, path: &'p str) -> &'p str {
    path.strip_prefix(&design.root)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(path)
}

/// `a`, `a and b`, `a, b and c`.
fn listing(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Every signal and channel, which channel shows which signal, what each
/// pin and connection carries, and a finding for each signal name two parts
/// share, each channel or signal that lines up with several, and each
/// signal that arrives at a channel and lines up with none of its part's.
pub fn signals(
    design: &Design,
    nodes: &[Node],
    conductors: &[Conductor],
) -> Result<(Signals, Vec<Finding>), AspectError> {
    let index = design.index();
    let node_of_port: HashMap<&str, &str> = (nodes.iter())
        .flat_map(|node| {
            node.ports
                .iter()
                .map(move |port| (port.as_str(), node.id.as_str()))
        })
        .collect();
    let node_of_net: HashMap<&str, &str> = (nodes.iter())
        .flat_map(|node| {
            node.nets
                .iter()
                .map(move |net| (net.as_str(), node.id.as_str()))
        })
        .collect();
    let types = circuits(design)?;
    let mut signals: Vec<Signal> = vec![];
    let mut channels: Vec<Channel> = vec![];
    for instance in &design.instances {
        for (name, stated) in module_channels(instance)? {
            let fields = (stated.fields.iter())
                .map(|(field, net)| Field {
                    field: field.clone(),
                    port: None,
                    net: Some(net.clone()),
                    node: node_of_net
                        .get(net.as_str())
                        .map_or_else(String::new, |node| (*node).to_owned()),
                })
                .collect();
            channels.push(Channel {
                id: format!("{}#{name}", instance.path),
                instance: instance.path.clone(),
                name,
                interface: stated.interface,
                doc: stated.doc,
                fields,
                signal: None,
                declared: stated.declared,
            });
        }
        if instance.kind != InstanceKind::Component {
            continue;
        }
        let Some(circuits) = instance.ty.as_deref().and_then(|ty| types.get(ty)) else {
            continue;
        };
        let several = circuits
            .values()
            .filter(|c| c.role == Some(Role::Signal))
            .count()
            > 1;
        for (parameter, circuit) in circuits {
            let Some(role) = circuit.role else { continue };
            let mut fields = vec![];
            for (field, marking) in &circuit.fields {
                let port = format!("{}:{marking}", instance.path);
                let Some(node) = node_of_port.get(port.as_str()) else {
                    return Err(AspectError::new(
                        format!("circuits: {parameter}"),
                        format!("field {field} lands on {marking}, which the part has no port for"),
                    )
                    .on(&instance.path));
                };
                fields.push(Field {
                    field: field.clone(),
                    port: Some(port),
                    net: None,
                    node: (*node).to_owned(),
                });
            }
            let id = format!("{}#{parameter}", instance.path);
            match role {
                Role::Signal => {
                    let named = (instance.attributes.get("tag").and_then(Value::as_str))
                        .unwrap_or_else(|| instance.name());
                    signals.push(Signal {
                        id,
                        name: if several {
                            format!("{named}.{parameter}")
                        } else {
                            named.to_owned()
                        },
                        interface: circuit.interface.clone(),
                        instance: instance.path.clone(),
                        parameter: parameter.clone(),
                        doc: circuit.doc.clone(),
                        fields,
                        channel: None,
                        declared: circuit.declared.clone(),
                    })
                }
                Role::Channel => channels.push(Channel {
                    id,
                    instance: instance.path.clone(),
                    name: parameter.clone(),
                    interface: circuit.interface.clone(),
                    doc: circuit.doc.clone(),
                    fields,
                    signal: None,
                    declared: circuit.declared.clone(),
                }),
            }
        }
    }
    signals.sort_by(|a, b| a.id.cmp(&b.id));
    channels.sort_by(|a, b| a.id.cmp(&b.id));
    let mut findings = vec![];

    // One name, two parts.
    let mut by_name: BTreeMap<&str, Vec<&Signal>> = BTreeMap::new();
    for signal in &signals {
        by_name
            .entry(signal.name.as_str())
            .or_default()
            .push(signal);
    }
    for (name, same) in &by_name {
        if same.len() < 2 {
            continue;
        }
        let parts: Vec<String> = same
            .iter()
            .map(|s| local(design, &s.instance).to_owned())
            .collect();
        findings.push(Finding::new(
            &index,
            "signal-name",
            name,
            Outcome::Fail,
            same.iter().map(|s| s.instance.clone()).collect(),
            format!(
                "{} parts state a signal named {name}: {}; give one of them another tag",
                same.len(),
                listing(&parts)
            ),
        ));
    }

    // What lines up with what, field by field on one node.
    let lines_up = |s: &Signal, c: &Channel| {
        s.declared == c.declared
            && s.fields.len() == c.fields.len()
            && (s.fields.iter()).all(|f| {
                c.fields
                    .iter()
                    .any(|g| g.field == f.field && g.node == f.node)
            })
    };
    let mut of_channel: Vec<Vec<usize>> = vec![vec![]; channels.len()];
    let mut of_signal: Vec<Vec<usize>> = vec![vec![]; signals.len()];
    for (c, channel) in channels.iter().enumerate() {
        for (s, signal) in signals.iter().enumerate() {
            if lines_up(signal, channel) {
                of_channel[c].push(s);
                of_signal[s].push(c);
            }
        }
    }
    let label = |c: &Channel| format!("{} {}", local(design, &c.instance), c.name);
    for (c, lined) in of_channel.iter().enumerate() {
        match lined[..] {
            [s] if of_signal[s] == [c] => {
                channels[c].signal = Some(signals[s].id.clone());
                signals[s].channel = Some(channels[c].id.clone());
            }
            [_, _, ..] => {
                let names: Vec<String> = lined.iter().map(|&s| signals[s].name.clone()).collect();
                findings.push(Finding::new(
                    &index,
                    "signal-several",
                    &channels[c].id,
                    Outcome::Fail,
                    std::iter::once(channels[c].instance.clone())
                        .chain(lined.iter().map(|&s| signals[s].instance.clone()))
                        .collect(),
                    format!(
                        "{} lines up with {} alike: every field of each is on the channel's, so it shows none",
                        label(&channels[c]),
                        listing(&names)
                    ),
                ));
            }
            _ => {}
        }
    }
    for (s, lined) in of_signal.iter().enumerate() {
        if lined.len() < 2 {
            continue;
        }
        let names: Vec<String> = lined.iter().map(|&c| label(&channels[c])).collect();
        findings.push(Finding::new(
            &index,
            "signal-several",
            &signals[s].id,
            Outcome::Fail,
            std::iter::once(signals[s].instance.clone())
                .chain(lined.iter().map(|&c| channels[c].instance.clone()))
                .collect(),
            format!(
                "{} lines up with {} alike, so none of them shows it",
                signals[s].name,
                listing(&names)
            ),
        ));
    }

    // What each pin and connection carries.
    let graph = Spans::new(design, conductors);
    let mut marks: Vec<Vec<Mark>> = vec![vec![]; graph.ports.len()];
    for (s, signal) in signals.iter().enumerate() {
        for (f, field) in signal.fields.iter().enumerate() {
            if let Some(&i) = field.port.as_deref().and_then(|port| graph.at.get(port)) {
                marks[i].push((s, f));
            }
        }
    }
    let busy: HashSet<&str> = (signals.iter())
        .flat_map(|s| s.fields.iter().map(|f| f.node.as_str()))
        .collect();
    let in_busy = |i: usize| {
        node_of_port
            .get(graph.ports[i].id.as_str())
            .is_some_and(|node| busy.contains(node))
    };
    let carry = |mark: Mark| Carried {
        signal: signals[mark.0].id.clone(),
        field: signals[mark.0].fields[mark.1].field.clone(),
    };
    let mut on_net: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, port) in graph.ports.iter().enumerate() {
        on_net.entry(port.net.as_str()).or_default().push(i);
    }
    // The pins a channel's field is at: its own, or its net's inside the
    // module.
    let at_field = |channel: &Channel, field: &Field| -> Vec<usize> {
        match (&field.port, &field.net) {
            (Some(port), _) => graph.at.get(port.as_str()).copied().into_iter().collect(),
            (None, Some(net)) => (on_net.get(net.as_str()).into_iter().flatten())
                .copied()
                .filter(|&i| within(&graph.ports[i].instance, &channel.instance))
                .collect(),
            (None, None) => vec![],
        }
    };
    // Each signal's way to the channel that shows it, field by field.
    let mut on_way: Vec<Seen> = vec![Seen::Nothing; graph.vertices()];
    for (s, signal) in signals.iter().enumerate() {
        let Some(c) =
            (signal.channel.as_ref()).and_then(|id| channels.iter().position(|c| &c.id == id))
        else {
            continue;
        };
        for (f, field) in signal.fields.iter().enumerate() {
            let Some(&from) = field.port.as_deref().and_then(|port| graph.at.get(port)) else {
                continue;
            };
            let Some(to) = channels[c].fields.iter().find(|g| g.field == field.field) else {
                continue;
            };
            for v in graph.way(from, &at_field(&channels[c], to)) {
                on_way[v] = on_way[v].add((s, f));
            }
        }
    }
    let read = |v: usize, sides: &dyn Fn() -> Vec<Seen>| match on_way[v] {
        Seen::One(mark) => Some(mark),
        Seen::Many => None,
        Seen::Nothing => alone(&sides()),
    };
    let mut carried = BTreeMap::new();
    for i in (0..graph.ports.len()).filter(|&i| in_busy(i)) {
        let found = match marks[i][..] {
            [own] => Some(own),
            [] => read(i, &|| graph.sides(&|v| v == i, &[i], &marks)),
            _ => None,
        };
        if let Some(mark) = found {
            carried.insert(graph.ports[i].id.clone(), carry(mark));
        }
    }
    let n = graph.ports.len();
    for (j, (id, joined)) in graph.spans.iter().enumerate() {
        let Some(id) = id else { continue };
        if !joined.iter().any(|&i| in_busy(i)) {
            continue;
        }
        if let Some(mark) = read(n + j, &|| graph.sides(&|v| v == n + j, &[n + j], &marks)) {
            carried.insert((*id).to_owned(), carry(mark));
        }
    }

    // What arrives at each channel from outside its part or module, and
    // lines up with none of its channels.
    let mut stating: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (c, channel) in channels.iter().enumerate() {
        stating
            .entry(channel.instance.as_str())
            .or_default()
            .push(c);
    }
    for (owner, owned) in &stating {
        let inside_port: Vec<bool> = graph
            .ports
            .iter()
            .map(|p| within(&p.instance, owner))
            .collect();
        let inside_span: Vec<bool> = (graph.spans.iter())
            .map(|(_, joined)| joined.iter().all(|&i| inside_port[i]))
            .collect();
        let inside = |v: usize| {
            if v < n {
                inside_port[v]
            } else {
                inside_span[v - n]
            }
        };
        let read_here: HashSet<usize> = owned
            .iter()
            .flat_map(|&c| of_channel[c].iter().copied())
            .collect();
        for &c in owned {
            let channel = &channels[c];
            // Each signal arriving here, with the fields it arrives on: its
            // own field, and the channel's it arrives at.
            let mut arriving: BTreeMap<usize, Vec<(usize, usize, Option<String>)>> =
                BTreeMap::new();
            for (g, field) in channel.fields.iter().enumerate() {
                let entries = at_field(channel, field);
                if let Some((s, f)) = alone(&graph.sides(&inside, &entries, &marks)) {
                    let at = field.port.clone().or_else(|| field.net.clone());
                    arriving.entry(s).or_default().push((f, g, at));
                }
            }
            for (s, fields) in arriving {
                if read_here.contains(&s) {
                    continue;
                }
                let signal = &signals[s];
                let subjects = [signal.instance.clone(), channel.instance.clone()]
                    .into_iter()
                    .chain(fields.iter().filter_map(|(_, _, at)| at.clone()))
                    .collect();
                let id = format!("{}+{}", channel.id, signal.id);
                if signal.declared != channel.declared {
                    findings.push(Finding::new(
                        &index,
                        "signal-interface",
                        id,
                        Outcome::Fail,
                        subjects,
                        format!(
                            "{}, a {}, arrives at {}, which takes {}",
                            signal.name,
                            signal.interface,
                            label(channel),
                            channel.interface
                        ),
                    ));
                    continue;
                }
                let on: Vec<String> = (signal.fields.iter())
                    .filter(|f| {
                        channel
                            .fields
                            .iter()
                            .any(|g| g.field == f.field && g.node == f.node)
                    })
                    .map(|f| f.field.clone())
                    .collect();
                let off: Vec<String> = (signal.fields.iter())
                    .filter(|f| !on.contains(&f.field))
                    .map(|f| f.field.clone())
                    .collect();
                let crossed: Vec<String> = (fields.iter())
                    .filter(|(f, g, _)| signal.fields[*f].field != channel.fields[*g].field)
                    .map(|(f, g, _)| {
                        format!(
                            "its {} arrives at the channel's {}",
                            signal.fields[*f].field, channel.fields[*g].field
                        )
                    })
                    .collect();
                let lined = if on.is_empty() {
                    "lines up on no field".to_owned()
                } else {
                    format!("lines up on {} and not on {}", listing(&on), listing(&off))
                };
                findings.push(Finding::new(
                    &index,
                    "signal-partly",
                    id,
                    Outcome::Fail,
                    subjects,
                    format!(
                        "{} arrives at {} and {lined}{}",
                        signal.name,
                        label(channel),
                        if crossed.is_empty() {
                            String::new()
                        } else {
                            format!(": {}", crossed.join(", "))
                        }
                    ),
                ));
            }
        }
    }
    Ok((
        Signals {
            signals,
            channels,
            carried,
        },
        findings,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pf_ir::{Connection, End, Instance, Net};

    /// Parts A, B and C, and a terminal T whose points 1, 2 and 3 are one
    /// metal: A on T:1, B on T:2 and C on T:3, each by a wire.
    fn star() -> Design {
        let mut design = Design::new("plant");
        let add_net = |design: &mut Design, owner: &str, name: &str, ports: &[&str]| {
            design.nets.push(Net {
                id: format!("{owner}/net:{name}"),
                owner: owner.into(),
                domain: "electrical".into(),
                class: None,
                name: name.into(),
                origin: None,
                ports: ports.iter().map(|p| format!("{owner}:{p}")).collect(),
                io: vec![],
            });
        };
        for (part, pins) in [
            ("A", &["1"][..]),
            ("B", &["1"]),
            ("C", &["1"]),
            ("T", &["1", "2", "3"]),
        ] {
            let path = format!("plant/{part}");
            design
                .instances
                .push(Instance::new(&path, Some("plant"), InstanceKind::Component));
            for pin in pins {
                design.ports.push(Port {
                    id: format!("{path}:{pin}"),
                    instance: path.clone(),
                    name: (*pin).into(),
                    domain: "electrical".into(),
                    net: "plant/net:x".into(),
                });
            }
        }
        add_net(&mut design, "plant", "x", &[]);
        add_net(&mut design, "plant/T", "1", &["1", "2", "3"]);
        for (wire, from, to) in [
            ("W1", "A:1", "T:1"),
            ("W2", "T:2", "B:1"),
            ("W3", "T:3", "C:1"),
        ] {
            design.connections.push(Connection::new(
                "plant",
                wire,
                "plant/net:x",
                "conductor",
                End::Port(format!("plant/{from}")),
                End::Port(format!("plant/{to}")),
            ));
        }
        design
    }

    fn port(graph: &Spans, id: &str) -> usize {
        graph.at[format!("plant/{id}").as_str()]
    }

    #[test]
    fn the_way_from_a_pin_to_another_is_what_cuts_them_apart_and_not_a_branch() {
        let design = star();
        let graph = Spans::new(&design, &[]);
        let names = |vertices: Vec<usize>| -> BTreeSet<String> {
            (vertices.into_iter())
                .map(|v| match v.checked_sub(graph.ports.len()) {
                    None => graph.ports[v].id.clone(),
                    Some(j) => graph.spans[j].0.unwrap_or("T's own net").to_owned(),
                })
                .collect()
        };
        let way = graph.way(port(&graph, "A:1"), &[port(&graph, "B:1")]);
        let expected: BTreeSet<String> = [
            "plant/A:1",
            "plant/connection:W1",
            "plant/T:1",
            "T's own net",
            "plant/T:2",
            "plant/connection:W2",
            "plant/B:1",
        ]
        .map(String::from)
        .into();
        assert_eq!(names(way), expected);
        // Of two targets, the first reached ends the way; one nobody
        // reaches has none.
        let way = graph.way(
            port(&graph, "A:1"),
            &[port(&graph, "B:1"), port(&graph, "C:1")],
        );
        assert_eq!(
            names(way),
            [
                "plant/A:1",
                "plant/connection:W1",
                "plant/T:1",
                "T's own net"
            ]
            .map(String::from)
            .into()
        );
    }

    #[test]
    fn a_pin_is_read_by_the_one_side_that_holds_one_field_alone() {
        let design = star();
        let graph = Spans::new(&design, &[]);
        let mut marks = vec![vec![]; graph.ports.len()];
        marks[port(&graph, "A:1")].push((0, 0));
        marks[port(&graph, "B:1")].push((1, 0));
        marks[port(&graph, "C:1")].push((2, 0));
        let read = |id: &str, marks: &[Vec<Mark>]| {
            let i = port(&graph, id);
            alone(&graph.sides(&|v| v == i, &[i], marks))
        };
        // T:1 has A alone on one side, and B with C on the other.
        assert_eq!(read("T:1", &marks), Some((0, 0)));
        assert_eq!(read("T:3", &marks), Some((2, 0)));
        // With C gone, T:1 has A on one side and B on the other: nothing
        // says which it is.
        marks[port(&graph, "C:1")].clear();
        assert_eq!(read("T:1", &marks), None);
        assert_eq!(
            alone(&[Seen::One((0, 0)), Seen::Nothing, Seen::Many]),
            Some((0, 0))
        );
        assert_eq!(alone(&[Seen::One((0, 0)), Seen::One((0, 0))]), Some((0, 0)));
        assert_eq!(Seen::Nothing.add((0, 1)).add((0, 1)), Seen::One((0, 1)));
        assert_eq!(Seen::One((0, 1)).add((0, 0)), Seen::Many);
    }
}
