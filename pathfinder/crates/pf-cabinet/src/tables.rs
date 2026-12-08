//! The two tables a cabinet is wired from at the bench: the wire list and
//! the terminal strip table.
//!
//! A strip is what a reader sees on a rail: terminal blocks standing side
//! by side, between whatever else the rail holds. The blocks of a module
//! built as a strip, `Strip(...)`, are that strip, `X3`. Of plain blocks,
//! its name is the part of their designators before the point, `X1` for
//! `X1.1` to `X1.4`, where they all share one.
use std::collections::BTreeMap;

use pf_aspects::{aspect, landings, Conductor, End, Part, Termination};
use pf_ir::{within, Design, Port};
use serde_json::{json, Value};

use crate::Arrangement;

fn finishes(terminations: &[Termination]) -> BTreeMap<&str, &Termination> {
    (terminations.iter())
        .flat_map(|t| t.ends.iter().map(move |end| (end.as_str(), t)))
        .collect()
}

/// Whether the module at `path` is built as a terminal strip.
fn strip(design: &Design, path: &str) -> bool {
    (design.instances.iter())
        .find(|i| i.path == path)
        .and_then(|i| i.aspects.get("assembly"))
        .and_then(|a| a.get("kind"))
        .and_then(Value::as_str)
        == Some("strip")
}

/// What a part is called on the workshop's documents: its path below the
/// assembly, each module it is in named before it as a drawing nests
/// designations, `M1-K1`, and a block of a strip as a terminal of it,
/// `X3:1`. Two modules of one type hold parts of the same names, and this
/// tells them apart.
fn local(design: &Design, path: &str, assembly: &str) -> String {
    let Some(below) = path.strip_prefix(&format!("{assembly}/")) else {
        return path.to_owned();
    };
    let mut name = String::new();
    let mut at = assembly.to_owned();
    for (level, part) in below.split('/').enumerate() {
        if level > 0 {
            name.push(if strip(design, &at) { ':' } else { '-' });
        }
        name.push_str(part);
        at = format!("{at}/{part}");
    }
    name
}

/// Where an end lands, as the bench reads it: the part, the port, and what
/// finishes the end there.
fn end(
    design: &Design,
    assembly: &str,
    conductor: &Conductor,
    end: &End,
    finished: &BTreeMap<&str, &Termination>,
) -> Value {
    let ports: Vec<&Port> = (end.lands.iter())
        .filter_map(|id| design.ports.iter().find(|p| &p.id == id))
        .collect();
    let finish = finished.get(end.key(&conductor.id).as_str());
    json!({
        "lands": ports.iter().map(|p| json!({"part": local(design, &p.instance, assembly), "port": p.name})).collect::<Vec<_>>(),
        "form": finish.map(|t| t.form.as_str()),
        "parts": finish.map(|t| t.parts.clone()).unwrap_or_default(),
    })
}

/// A designator's order as a reader counts: `W2` before `W10`.
fn natural(text: &str) -> Vec<(String, u64)> {
    let mut out = vec![];
    let mut rest = text;
    while !rest.is_empty() {
        let split = rest
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(rest.len());
        let (word, tail) = rest.split_at(split);
        let digits = tail
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(tail.len());
        let (number, tail) = tail.split_at(digits);
        out.push((word.to_owned(), number.parse().unwrap_or(0)));
        rest = tail;
    }
    out
}

/// The wire list: every conductor the cabinet's sheet states or its wiring
/// policy derives, in the order of their designators, with its colour, size
/// and length, and both ends with what finishes them.
pub fn wires(
    design: &Design,
    conductors: &[Conductor],
    terminations: &[Termination],
    assembly: &str,
) -> Value {
    let finished = finishes(terminations);
    let mut listed: Vec<&Conductor> = (conductors.iter())
        .filter(|c| c.by == "conductor" && within(&c.owner, assembly))
        .collect();
    listed.sort_by_key(|c| natural(&c.designator));
    let rows: Vec<Value> = (listed.into_iter())
        .map(|c| {
            json!({"conductor": c.designator,
                "colour": c.attributes.get("colour"),
                "gauge": c.attributes.get("gauge"),
                "length": c.attributes.get("length"),
                "from": end(design, assembly, c, &c.a, &finished),
                "to": end(design, assembly, c, &c.b, &finished)})
        })
        .collect();
    json!(rows)
}

fn terminal(design: &Design, path: &str) -> bool {
    let index = design.index();
    (index.instance(path))
        .and_then(|i| aspect::<Part>(i, "part").ok().flatten())
        .and_then(|p| p.kind().map(|k| k.ends_with("terminal-block")))
        .unwrap_or(false)
}

/// The terminal strip table: each strip on the rails, left to right, each
/// block's points with the wires that land on each and where their other
/// ends go, and the parts fitted to a point directly, a bridge.
pub fn strips(design: &Design, conductors: &[Conductor], arrangement: &Arrangement) -> Value {
    let assembly = arrangement.assembly.as_str();
    let index = design.index();
    let mut landing: BTreeMap<&str, Vec<(&Conductor, &End)>> = BTreeMap::new();
    for conductor in conductors.iter().filter(|c| within(&c.owner, assembly)) {
        for end in conductor.ends() {
            for port in &end.lands {
                landing
                    .entry(port.as_str())
                    .or_default()
                    .push((conductor, end));
            }
        }
    }
    let mut on_net: BTreeMap<&str, Vec<&Port>> = BTreeMap::new();
    for port in &design.ports {
        on_net.entry(&port.net).or_default().push(port);
    }
    let stated = landings(design).unwrap_or_default();
    // Whether a block's point takes a wire: its type states a landing there.
    let takes = |path: &str, port: &str| {
        (index.instance(path))
            .and_then(|i| i.ty.as_deref())
            .and_then(|t| stated.get(t))
            .is_some_and(|table| table.contains_key(port))
    };
    let other = |conductor: &Conductor, end: &End| {
        let far = if end.name == "a" {
            &conductor.b
        } else {
            &conductor.a
        };
        (far.lands.iter())
            .filter_map(|id| design.ports.iter().find(|p| &p.id == id))
            .map(|p| format!("{}:{}", local(design, &p.instance, assembly), p.name))
            .collect::<Vec<_>>()
    };
    let mut strips = vec![];
    for (rail, used) in &arrangement.rails {
        let mut run: Vec<&str> = vec![];
        let mut flush = |run: &mut Vec<&str>| {
            if run.is_empty() {
                return;
            }
            let names: Vec<String> = run.iter().map(|p| local(design, p, assembly)).collect();
            let prefix = names[0].rsplit_once('.').map(|(s, _)| s.to_owned());
            // The blocks of one strip are that strip.
            let of = |path: &str| path.rsplit_once('/').map(|(module, _)| module.to_owned());
            let module = of(run[0]).filter(|module| {
                strip(design, module) && run.iter().all(|p| of(p).as_ref() == Some(module))
            });
            let name = match &prefix {
                _ if module.is_some() => {
                    local(design, module.as_deref().unwrap_or_default(), assembly)
                }
                Some(p)
                    if names
                        .iter()
                        .all(|n| n.rsplit_once('.').map(|(s, _)| s) == Some(p.as_str())) =>
                {
                    p.clone()
                }
                _ if names.len() == 1 => names[0].clone(),
                _ => format!("{} to {}", names[0], names[names.len() - 1]),
            };
            let blocks: Vec<Value> = run
                .iter()
                .map(|path| {
                    let points: Vec<Value> = (design.ports.iter())
                        .filter(|p| p.instance == *path)
                        .map(|port| {
                            let wires: Vec<Value> = (landing
                                .get(port.id.as_str())
                                .into_iter()
                                .flatten())
                            .map(|(c, e)| json!({"conductor": c.designator, "to": other(c, e)}))
                            .collect();
                            // What sits on the point with no wire: a bridge, or
                            // the contacts a rail joins. A free point of another
                            // block on the same net is not fitted here.
                            let fitted: Vec<String> = (on_net
                                .get(port.net.as_str())
                                .into_iter()
                                .flatten())
                            .filter(|p| p.instance != *path && !landing.contains_key(p.id.as_str()))
                            .filter(|p| {
                                within(&p.instance, assembly) && !terminal(design, &p.instance)
                            })
                            .map(|p| format!("{}:{}", local(design, &p.instance, assembly), p.name))
                            .collect();
                            (
                                port,
                                json!({"point": port.name, "wires": wires, "fitted": fitted}),
                            )
                        })
                        // A point that takes no wire and has nothing on it, a
                        // bridge slot left empty, is not a line of the table.
                        .filter(|(port, point)| {
                            takes(path, &port.name)
                                || point["wires"].as_array().is_some_and(|w| !w.is_empty())
                                || point["fitted"].as_array().is_some_and(|f| !f.is_empty())
                        })
                        .map(|(_, point)| point)
                        .collect();
                    let purpose = (index.instance(path))
                        .and_then(|i| i.aspects.get("presentation"))
                        .and_then(|p| p.get("purpose"))
                        .cloned();
                    json!({"block": local(design, path, assembly), "purpose": purpose, "points": points})
                })
                .collect();
            strips.push(json!({"strip": name, "rail": rail, "blocks": blocks}));
            run.clear();
        };
        for held in &used.holds {
            if terminal(design, held) {
                run.push(held);
            } else {
                flush(&mut run);
            }
        }
        flush(&mut run);
    }
    json!(strips)
}
