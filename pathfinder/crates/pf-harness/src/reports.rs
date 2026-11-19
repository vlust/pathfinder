//! The two lists a harness is built from: what joins what, and what to cut.
use std::collections::BTreeMap;

use pf_aspects::{aspect, Conductor, End, Part};
use pf_ir::{Design, InstanceKind, Port};
use serde_json::{json, Value};

use crate::{Harness, Route};

/// Each route by its carrier and by every conductor the carrier is made of.
fn routes(harnesses: &[Harness]) -> BTreeMap<&str, &Route> {
    let mut found = BTreeMap::new();
    for route in harnesses.iter().flat_map(|harness| &harness.routes) {
        found.insert(route.carrier.as_str(), route);
        for conductor in &route.conductors {
            found.insert(conductor.as_str(), route);
        }
    }
    found
}

fn routed(route: &Route) -> Value {
    let mut stated = json!({"segments": route.segments});
    if let Some(length) = route.length {
        stated["length"] = json!({"value": length, "unit": "mm"});
    }
    stated
}

/// The connection table. `connections` is what has to be joined: each
/// module net and the ports on it, with a fan-out left explicit, because a
/// shared net does not say how it is wired. `conductors` is what joins them:
/// one row per conductor or pipe, from what one end lands on to what the
/// other does, and the run of its harness it takes where a formboard places
/// it.
pub fn connections(design: &Design, conductors: &[Conductor], harnesses: &[Harness]) -> Value {
    let index = design.index();
    let ports: BTreeMap<&str, &Port> = design.ports.iter().map(|p| (p.id.as_str(), p)).collect();
    let endpoint = |id: &str| {
        let port = ports[id];
        json!({"port": port.id, "instance": port.instance, "name": port.name})
    };
    let mut on_net: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for port in &design.ports {
        on_net.entry(&port.net).or_default().push(&port.id);
    }
    let connections: Vec<_> = design
        .nets
        .iter()
        .filter(|net| net.domain == "electrical" && !index.is(&net.owner, InstanceKind::Component))
        .map(|net| {
            let endpoints: Vec<_> = on_net
                .get(net.id.as_str())
                .into_iter()
                .flatten()
                .map(|id| endpoint(id))
                .collect();
            json!({"net": net.id, "circuit": net.name,
                "status": match endpoints.len() {
                    0 | 1 => "unconnected",
                    2 => "point_to_point",
                    _ => "junction_requires_routing",
                },
                "endpoints": endpoints})
        })
        .collect();
    let end = |end: &End| {
        json!({"end": end.name, "at": end.at, "net": end.net,
            "lands": end.lands.iter().map(|id| endpoint(id)).collect::<Vec<_>>()})
    };
    let types: BTreeMap<&str, Option<&str>> = (design.connections.iter())
        .map(|c| (c.id.as_str(), c.ty.as_deref()))
        .collect();
    let routes = routes(harnesses);
    let conductors: Vec<_> = conductors
        .iter()
        .map(|conductor| {
            let mut row = json!({"conductor": conductor.id,
                "designator": conductor.designator, "by": conductor.by,
                "type": types.get(conductor.id.as_str()).copied().flatten(),
                "from": end(&conductor.a), "to": end(&conductor.b),
                "attributes": conductor.attributes});
            if let Some(cable) = &conductor.cable {
                row["cable"] = json!(cable);
            }
            if let Some(route) = routes.get(conductor.id.as_str()) {
                row["route"] = routed(route);
            }
            row
        })
        .collect();
    json!({"connections": connections, "conductors": conductors})
}

/// Material lengths on purchased things: a cable, a sleeve, and every
/// conductor and pipe that is not one of a cable's. A cable is cut once, so
/// its conductors, which repeat its length, are not rows of their own.
/// Beside each cut is the run its harness's formboard gives it, where there
/// is one; no allowance is inferred from either. A cordset is bought made at
/// its length, its part `moulded`: nobody cuts it, so it is on the bill and
/// never here.
pub fn cutlist(design: &Design, harnesses: &[Harness]) -> Value {
    let routes = routes(harnesses);
    let route = |row: &mut Value, id: &str| {
        if let Some(route) = routes.get(id) {
            row["route"] = routed(route);
        }
    };
    let mut rows: Vec<_> = design
        .instances
        .iter()
        .filter_map(|instance| {
            let length = instance.attributes.get("length")?;
            let part = aspect::<Part>(instance, "part").ok().flatten()?;
            if part.0.get("moulded") == Some(&json!(true)) {
                return None;
            }
            let mut row = json!({"instance": instance.path, "part": part, "length": length});
            route(&mut row, &instance.path);
            Some(row)
        })
        .collect();
    for connection in design.connections.iter().filter(|c| c.cable.is_none()) {
        let (Some(length), Some(part)) = (
            connection.attributes.get("length"),
            connection.aspects.get("part"),
        ) else {
            continue;
        };
        let mut row = json!({"connection": connection.id,
            "designator": connection.designator.as_deref().unwrap_or(connection.name()),
            "part": part, "length": length});
        route(&mut row, &connection.id);
        rows.push(row);
    }
    json!(rows)
}
