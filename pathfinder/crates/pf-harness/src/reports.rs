//! The lists a harness is built from: what joins what, what to cut, how
//! each connector is terminated, and the labels.
use std::collections::BTreeMap;

use pf_aspects::{aspect, landings, Conductor, End, Part, Termination};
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
    if let Some(extra) = route.allowance {
        stated["allowance"] = json!({"value": extra, "unit": "mm"});
    }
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
/// its length, its part `moulded`, and so is a network cord: nobody cuts
/// either, so each is on the bill and never here.
pub fn cutlist(design: &Design, harnesses: &[Harness]) -> Value {
    let routes = crate::cut_routes(design, harnesses);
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
    for connection in
        (design.connections.iter()).filter(|c| c.cable.is_none() && c.by != pf_aspects::CORD)
    {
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
    for harness in harnesses {
        for (id, part) in &harness.covers {
            if let Some(length) = harness.segments.get(id).and_then(|s| s.length) {
                rows.push(json!({"assembly":harness.assembly,"section":id,
                    "designator":format!("{id} cover"),"part":part,"length":{"value":length,"unit":"mm"}}));
            }
        }
    }
    json!(rows)
}

/// What finishes each conductor end, by the end's key: the termination's
/// form and parts.
pub fn finishes(terminations: &[Termination]) -> BTreeMap<&str, &Termination> {
    (terminations.iter())
        .flat_map(|t| t.ends.iter().map(move |end| (end.as_str(), t)))
        .collect()
}

/// One termination table per connector of a harness, as a bench works
/// through it: each cavity behind the face, in the connector's order, with
/// the conductor that lands in it, its colour and size, the strip length
/// the connector's landing states, and the contact or ferrule on its end.
/// A cavity marked spare lists what fills it, a spare contact and a sealing
/// plug; one with nothing and no mark is listed empty, so the gap shows.
pub fn terminations(
    design: &Design,
    conductors: &[Conductor],
    terminations: &[Termination],
    harness: &Harness,
) -> Value {
    work_tables(
        design,
        conductors,
        terminations,
        &harness.assembly,
        &harness.labels,
    )
    .connectors
}

/// Tables for one harness, whether or not its formboard has been laid out.
pub struct WorkTables {
    pub connectors: Value,
    pub other: Value,
    /// Free ends and leads landed outside the harness, keyed as a termination is.
    pub leads: Value,
}

/// Keep the mating connectors of the termination report separate from
/// single-sided connectors and other places the bench must land a wire
/// (a splice, an earth stud). Use the same end records for both.
pub fn work_tables(
    design: &Design,
    conductors: &[Conductor],
    terminations: &[Termination],
    path: &str,
    labels: &[crate::Label],
) -> WorkTables {
    let local = |p: &str| p.strip_prefix(&format!("{path}/")).unwrap_or(p).to_owned();
    let index = design.index();
    let ports: BTreeMap<_, _> = design.ports.iter().map(|p| (p.id.as_str(), p)).collect();
    let types: BTreeMap<_, _> = design
        .connections
        .iter()
        .map(|c| (c.id.as_str(), c.ty.as_deref()))
        .collect();
    let markers: BTreeMap<_, _> = labels
        .iter()
        .map(|label| (label.on.as_str(), &label.text))
        .collect();
    let finished = finishes(terminations);
    let stated = landings(design).unwrap_or_default();
    let mut leads = BTreeMap::new();
    let mut landing: BTreeMap<&str, Vec<(&Conductor, &End)>> = BTreeMap::new();
    for conductor in conductors
        .iter()
        .filter(|c| super::builder(&index, c) == Some(path))
    {
        for end in conductor.ends() {
            if !end.lands.iter().any(|id| {
                ports
                    .get(id.as_str())
                    .is_some_and(|p| pf_ir::within(&p.instance, path))
            }) {
                let key = end.key(&conductor.id);
                let finish = finished.get(key.as_str());
                leads.insert(
                    key,
                    json!({"free": end.at == pf_ir::End::Free,
                    "form": finish.map(|t| &t.form), "parts": finish.map(|t| &t.parts)}),
                );
            }
            for port in &end.lands {
                landing
                    .entry(port.as_str())
                    .or_default()
                    .push((conductor, end));
            }
        }
    }
    let mut other = Vec::new();
    let tables: Vec<_> = (design.instances.iter())
        .filter(|i| super::owner(&index, &i.path) == Some(path))
        .filter_map(|instance| {
            let mating = instance.aspects.get("mating").unwrap_or(&Value::Null);
            let generic = mating.is_null()
                && aspect::<Part>(instance, "part")
                    .ok()
                    .flatten()
                    .is_some_and(|p| p.is("connector"));
            let face: Vec<&str> = (mating
                .get("face")
                .and_then(Value::as_array)
                .into_iter()
                .flatten())
            .filter_map(Value::as_str)
            .collect();
            let spare: Vec<&str> = (instance
                .aspects
                .get("pf.not_connected")
                .and_then(Value::as_array))
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
            let fitted: Vec<&Value> = (instance.aspects.get("pf.parts").and_then(Value::as_array))
                .into_iter()
                .flatten()
                .collect();
            let landings = instance.ty.as_deref().and_then(|t| stated.get(t));
            // In the connector's order of cavities; a port behind it that is
            // no cavity, a backshell's screen, after them.
            let order: Vec<&str> = (mating
                .get("cavities")
                .and_then(Value::as_array)
                .into_iter()
                .flatten())
            .filter_map(Value::as_str)
            .collect();
            let mut behind: Vec<&Port> = (design.ports.iter())
                .filter(|port| {
                    port.instance == instance.path
                        && !face.contains(&port.name.as_str())
                        && (!mating.is_null()
                            || (port.domain == "electrical"
                                && (generic || landing.contains_key(port.id.as_str()))))
                })
                .collect();
            if mating.is_null() && behind.is_empty() {
                return None;
            }
            if mating.is_null() {
                behind.sort_by(|a, b| super::natural(&a.name, &b.name));
            }
            behind.sort_by_key(|port| {
                let cavity = port.name.strip_prefix("back.").unwrap_or(&port.name);
                order
                    .iter()
                    .position(|c| *c == cavity)
                    .unwrap_or(order.len())
            });
            let rows: Vec<Value> = (behind.into_iter())
                .flat_map(|port| {
                    let cavity = port
                        .name
                        .strip_prefix("back.")
                        .unwrap_or(&port.name)
                        .to_owned();
                    let strip = landings
                        .and_then(|l| l.get(&port.name))
                        .and_then(|l| l.strip.clone());
                    let ends = landing.get(port.id.as_str()).cloned().unwrap_or_default();
                    let mut rows: Vec<Value> = ends
                        .iter()
                        .map(|(conductor, end)| {
                            let key = end.key(&conductor.id);
                            let finish = finished.get(key.as_str());
                            let opposite = if end.name == "a" {
                                &conductor.b
                            } else {
                                &conductor.a
                            };
                            let destinations: Vec<_> = opposite
                                .lands
                                .iter()
                                .filter_map(|id| ports.get(id.as_str()))
                                .map(|p| json!({"port":p.id,"instance":p.instance,"name":p.name}))
                                .collect();
                            json!({"cavity": cavity, "conductor": conductor.designator,
                                "connection":conductor.id, "end":end.name, "cable":conductor.cable,
                                "type":types.get(conductor.id.as_str()),
                                "length":conductor.attributes.get("length"),
                                "pair":conductor.attributes.get("pair"),
                                "layers":conductor.attributes.get("layers"),
                                "marker":markers.get(key.as_str()), "destinations":destinations,
                                "colour": conductor.attributes.get("colour"),
                                "gauge": conductor.attributes.get("gauge"),
                                "strip": strip,
                                "form": finish.map(|t| t.form.as_str()),
                                "parts": finish.map(|t| t.parts.clone()).unwrap_or_default()})
                        })
                        .collect();
                    if rows.is_empty() {
                        let parts: Vec<&Value> = (fitted.iter())
                            .filter(|f| {
                                f.get("at").and_then(Value::as_str) == Some(port.name.as_str())
                            })
                            .filter_map(|f| f.get("part"))
                            .collect();
                        rows.push(
                            json!({"cavity": cavity, "spare": spare.contains(&port.name.as_str()),
                            "strip": strip, "parts": parts}),
                        );
                    }
                    rows
                })
                .collect();
            let table = json!({"connector": instance.path, "designator": local(&instance.path),
                "part": instance.aspects.get("part"), "rows": rows});
            if mating.is_null() {
                other.push(table);
                None
            } else {
                Some(table)
            }
        })
        .collect();
    WorkTables {
        connectors: Value::Array(tables),
        other: Value::Array(other),
        leads: json!(leads),
    }
}

/// A harness's label list: every label's text, the marker it is printed
/// on, the end it goes on and the board node it is at.
pub fn label_list(harness: &Harness) -> Value {
    json!(harness.labels)
}
