//! The conductors and pipes of a design: every connection something is built
//! from, with what each end lands on. The one derivation every tool that asks
//! "what is cut, laid and landed here" reads.
//!
//! A conductor is the data on a connection, and so is a pipe: both ends are
//! on the connection's net already, so this only says where each end lands.
//! Two mated ports are a connection too, built by `mate`, but nothing is
//! cut for them; they are [`crate::mates`]' to report.
use std::collections::HashMap;

use pf_ir::{Attributes, Connection, Design, Port};
use serde::Serialize;

use crate::AspectError;

/// What a connection is built by when it is laid: an electrical conductor
/// or a pipe, cut to length, or a network cord, bought in one.
pub const BUILT: [&str; 3] = ["conductor", "pipe", crate::network::CORD];

/// One end of a conductor: where it is, and what it lands on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "ConductorEnd")]
pub struct End {
    /// `a` or `b`.
    pub name: String,
    /// The end as the connection states it: a port, an io field, or free.
    pub at: pf_ir::End,
    /// The net the conductor builds; both ends are on it.
    pub net: String,
    /// The ports this end lands on: its own port; for a flying lead, the ports
    /// outside the connection's owner on the net its io field names, where it
    /// is reached; none for a free end. Several is a junction someone has to
    /// decide.
    pub lands: Vec<String>,
}

impl End {
    /// The key a termination or a lock names this end by:
    /// `<connection id>#a`.
    pub fn key(&self, conductor: &str) -> String {
        format!("{conductor}#{}", self.name)
    }
}

/// A conductor or a pipe of a design, with both ends resolved.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Conductor {
    /// The connection's id.
    pub id: String,
    /// The module that states it.
    pub owner: String,
    /// What is printed on it: its designator, or its name.
    pub designator: String,
    /// `conductor` or `pipe`.
    pub by: String,
    /// The cable it is one of several in.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cable: Option<String>,
    pub a: End,
    pub b: End,
    /// The connection's attributes.
    pub attributes: Attributes,
}

impl Conductor {
    pub fn ends(&self) -> [&End; 2] {
        [&self.a, &self.b]
    }

    /// The end called `name`, `a` or `b`.
    pub fn end(&self, name: &str) -> Option<&End> {
        self.ends().into_iter().find(|end| end.name == name)
    }
}

/// The aspect a connection records the ends a sheet leaves free on purpose
/// under, by end name; the evaluator writes it.
pub const NOT_CONNECTED: &str = "pf.not_connected";

/// The aspect a connection records the ends that leave its assembly on a
/// net no io of it is under, by end name: a field cable's far ends,
/// `expose(w)`. They are the outside's, and nothing is said of them where
/// the cable is built; the evaluator writes it.
pub const LEAVES: &str = "pf.leaves";

fn end(
    connection: &Connection,
    name: &str,
    at: &pf_ir::End,
    on: &HashMap<&str, Vec<&Port>>,
    entries: &[(String, String)],
    landed: &HashMap<String, String>,
    index: &pf_ir::Index<'_>,
) -> End {
    let key = format!("{}#{name}", connection.id);
    let lands = match at {
        pf_ir::End::Port(pin) => vec![pin.clone()],
        // A lead lands where the sheet above says, else where its net is
        // reached outside.
        pf_ir::End::Io(_) if landed.contains_key(&key) => vec![landed[&key].clone()],
        pf_ir::End::Io(field) => lead(&connection.owner, field, on, entries, index),
        pf_ir::End::Free => vec![],
    };
    End {
        name: name.into(),
        at: at.clone(),
        net: connection.net.clone(),
        lands,
    }
}

/// Where a lead leaving `owner` at its io `field` lands: the ports outside
/// the owner on the net the field names. A module the lead reaches with
/// several ports on the net is entered at one: the port its sheet first
/// passes the field into. Its other ports are its own wiring's to reach.
pub(crate) fn lead(
    owner: &str,
    field: &str,
    on: &HashMap<&str, Vec<&Port>>,
    entries: &[(String, String)],
    index: &pf_ir::Index<'_>,
) -> Vec<String> {
    let outside: Vec<&Port> = (index.instance(owner))
        .and_then(|owner| owner.io.get(field))
        .and_then(|net| on.get(net.as_str()))
        .into_iter()
        .flatten()
        .filter(|port| !pf_ir::within(&port.instance, owner))
        .copied()
        .collect();
    let entered: Vec<(&str, &str)> = (entries.iter())
        .filter(|(_, port)| outside.iter().any(|p| p.id == **port))
        .map(|(module, port)| (module.as_str(), port.as_str()))
        .collect();
    (outside.iter())
        .filter(|port| {
            entered
                .iter()
                .all(|(module, entry)| !pf_ir::within(&port.instance, module) || port.id == *entry)
        })
        .map(|port| port.id.clone())
        .collect()
}

/// The aspect a module records, by io field, the port inside where the
/// field enters it, when its sheet passes the field into several ports: the
/// first one, in the sheet's order. The evaluator writes it.
pub const ENTRIES: &str = "pf.entries";

/// Every module's entry ports, as (module, port).
pub fn entries(design: &Design) -> Vec<(String, String)> {
    (design.instances.iter())
        .filter_map(|i| Some((i, i.aspects.get(ENTRIES)?.as_object()?)))
        .flat_map(|(i, entries)| {
            (entries.values().filter_map(serde_json::Value::as_str))
                .map(|port| (i.path.clone(), port.to_owned()))
        })
        .collect()
}

/// The aspect a module records, by lead end, `<connection id>#b`, the port
/// a lead of an assembly inside it lands on, where its layout sheet says:
/// the two assemblies are siblings, and neither sees the other. The
/// evaluator writes it.
pub const LANDS: &str = "pf.lands";

/// Every lead end a sheet says where it lands, with the port.
pub fn landed(design: &Design) -> HashMap<String, String> {
    (design.instances.iter())
        .filter_map(|i| i.aspects.get(LANDS)?.as_object())
        .flat_map(|lands| {
            (lands.iter()).filter_map(|(end, port)| Some((end.clone(), port.as_str()?.to_owned())))
        })
        .collect()
}

/// Every conductor and pipe of a design, in id order, with what each end
/// lands on. The viewer, `pf connections`, the harness and cabinet crates
/// and the checks all read this. A design that validates has nothing here to
/// refuse; the result is a `Result` so a consumer reads it like the others.
pub fn conductors(design: &Design) -> Result<Vec<Conductor>, AspectError> {
    let mut on: HashMap<&str, Vec<&Port>> = HashMap::new();
    for port in &design.ports {
        on.entry(port.net.as_str()).or_default().push(port);
    }
    let entries = entries(design);
    let landed = landed(design);
    let index = design.index();
    let mut found: Vec<Conductor> = (design.connections.iter())
        .filter(|c| BUILT.contains(&c.by.as_str()))
        .map(|c| Conductor {
            id: c.id.clone(),
            owner: c.owner.clone(),
            designator: c.designator.clone().unwrap_or_else(|| c.name().to_owned()),
            by: c.by.clone(),
            cable: c.cable.clone(),
            a: end(c, "a", &c.a, &on, &entries, &landed, &index),
            b: end(c, "b", &c.b, &on, &entries, &landed, &index),
            attributes: c.attributes.clone(),
        })
        .collect();
    found.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(found)
}
