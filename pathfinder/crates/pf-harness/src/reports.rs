//! The two lists a harness is built from: what joins what, and what to cut.
use std::collections::BTreeMap;

use pf_assemblies::{aspect, Conductor, End, Part};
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
/// one row per conductor, from what one end lands on to what the other does,
/// and the run of its harness it takes where a formboard places it. A
/// conductor that is part of another, the wire inside a wire with ferrules,
/// is not a row of its own.
pub fn connections(design: &Design, conductors: &[Conductor], harnesses: &[Harness]) -> Value {
    let index = design.index();
    let ports: BTreeMap<&str, &Port> = design.ports.iter().map(|p| (p.id.as_str(), p)).collect();
    let endpoint = |id: &str| {
        let port = ports[id];
        json!({"port": port.id, "instance": port.instance, "pin": port.name})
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
        json!({"end": end.name, "net": end.net,
            "lands": end.lands.iter().map(|id| endpoint(id)).collect::<Vec<_>>()})
    };
    let routes = routes(harnesses);
    let conductors: Vec<_> = conductors
        .iter()
        .filter(|conductor| conductor.inside.is_none())
        .map(|conductor| {
            let instance = index.instance(&conductor.instance);
            let mut row = json!({"conductor": conductor.instance,
                "type": instance.and_then(|i| i.ty.as_deref()),
                "from": end(&conductor.a), "to": end(&conductor.b),
                "attributes": conductor.attributes});
            if let Some(route) = routes.get(conductor.instance.as_str()) {
                row["route"] = routed(route);
            }
            row
        })
        .collect();
    json!({"connections": connections, "conductors": conductors})
}

/// Material lengths explicitly authored on purchased instances: a cable, a
/// wire, a tube, a sleeve. A cable is cut once, so its cores, which repeat
/// its length, are not rows of their own. Beside each cut is the run its
/// harness's formboard gives it, where there is one; no allowance is
/// inferred from either.
pub fn cutlist(design: &Design, harnesses: &[Harness]) -> Value {
    let routes = routes(harnesses);
    let rows: Vec<_> = design
        .instances
        .iter()
        .filter_map(|instance| {
            let length = instance.attributes.get("length")?;
            let part = aspect::<Part>(instance, "part").ok().flatten()?;
            let mut row = json!({"instance": instance.path, "part": part, "length": length});
            if let Some(route) = routes.get(instance.path.as_str()) {
                row["route"] = routed(route);
            }
            Some(row)
        })
        .collect();
    json!(rows)
}
