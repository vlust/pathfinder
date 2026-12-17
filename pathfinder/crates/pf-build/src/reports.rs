//! The reports read from one build: the verdict `pf check` prints, the
//! netlist, the cut list, the connection table, the bill of materials and
//! the cable list.
use std::collections::BTreeMap;

use pf_aspects::{aspect, Assembly, Outcome, Part};
use pf_ir::Node;

use crate::Built;

/// What a build made, in words: its counts, what its checks concluded and
/// every finding that failed, and against a previous build what was added,
/// removed and changed. A failed finding is the design's, not the build's:
/// the build still writes what it made, so the viewer shows where the
/// design fails, and says so here, so "0 errors" is never read as a design
/// that passes. What could not conclude is counted; `pf check` lists it.
pub fn summary(built: &Built, previous: Option<&Built>) -> String {
    let design = &built.design;
    let mut text = format!(
        "built {} instances, {} ports, {} nets, {} connections, {} nodes, 0 errors\n",
        design.instances.len(),
        design.ports.len(),
        design.nets.len(),
        design.connections.len(),
        built.derived.nodes.len()
    );
    text += &checks(built, &[Outcome::Fail]);
    let unresolved = (built.derived.findings.iter())
        .filter(|f| f.outcome == Outcome::Insufficient)
        .count();
    if unresolved > 0 {
        text += &format!("  pf check lists the {unresolved} that could not conclude\n");
    }
    if let Some(previous) = previous {
        let delta = pf_ir::diff(&previous.design, design);
        let counts = |changes: &pf_ir::Changes| {
            format!(
                "+{} / -{} / ~{}",
                changes.added.len(),
                changes.removed.len(),
                changes.changed.len()
            )
        };
        text += &format!(
            "diff: {} instances; {} ports; {} connections\n",
            counts(&delta.instances),
            counts(&delta.ports),
            counts(&delta.connections)
        );
    }
    text
}

/// What the checks concluded, in words: one line for the design, one for
/// the verdict, and one for every finding that failed or could not
/// conclude. A rule that could not be applied has not been passed, so a
/// design with open questions is never reported as a validated one.
pub fn verdict(built: &Built) -> String {
    format!(
        "checked {}: {} instances, 0 errors\n{}",
        built.design.root,
        built.design.instances.len(),
        checks(
            built,
            &[Outcome::Fail, Outcome::Advisory, Outcome::Insufficient]
        )
    )
}

/// The verdict and its counts on one line, then a line for every finding
/// whose outcome is one of `listed`. A finding about many ports names the
/// first two and counts the rest; its message says what they share.
fn checks(built: &Built, listed: &[Outcome]) -> String {
    let findings = &built.derived.findings;
    let count = |outcome| findings.iter().filter(|f| f.outcome == outcome).count();
    let (failed, unresolved) = (count(Outcome::Fail), count(Outcome::Insufficient));
    let verdict = if failed > 0 {
        "checks failed"
    } else if unresolved > 0 {
        "not validated: some checks could not conclude"
    } else if count(Outcome::Advisory) > 0 {
        "review advisories"
    } else if count(Outcome::Pass) == 0 {
        "no engineering checks applied"
    } else {
        "all applicable checks passed"
    };
    let mut text = format!(
        "{}: {} passed, {failed} failed, {unresolved} insufficient, {} not applicable\n",
        verdict,
        count(Outcome::Pass),
        count(Outcome::NotApplicable),
    );
    if count(Outcome::Advisory) > 0 {
        text.push_str(&format!("  {} advisories\n", count(Outcome::Advisory)));
    }
    for finding in findings.iter().filter(|f| listed.contains(&f.outcome)) {
        let subjects = match &finding.subjects[..] {
            many @ [_, _, _, _, ..] => {
                format!("{} and {} more", many[..2].join(" "), many.len() - 2)
            }
            few => few.join(" "),
        };
        text += &format!("  {:?} {subjects} — {}\n", finding.outcome, finding.message);
    }
    text
}

/// Flat connectivity, including isolated nets, in one domain.
pub fn netlist<'a>(built: &'a Built, domain: &str) -> Vec<&'a Node> {
    built
        .derived
        .nodes
        .iter()
        .filter(|node| node.domain == domain)
        .collect()
}

fn part(instance: &pf_ir::Instance) -> Option<Part> {
    aspect::<Part>(instance, "part").ok().flatten()
}

/// What to cut: every purchased instance with an authored length, and the
/// run its harness gives it.
pub fn cutlist(built: &Built) -> serde_json::Value {
    pf_harness::cutlist(&built.design, &built.derived.harnesses)
}

/// The connection table: what has to be joined, and the conductors that
/// join it, each with the run of its harness it takes.
pub fn connections(built: &Built) -> serde_json::Value {
    let derived = &built.derived;
    pf_harness::connections(&built.design, &derived.conductors, &derived.harnesses)
}

/// Each harness's termination tables, one per connector, as `pf-harness`
/// derives them.
pub fn termination_tables(built: &Built) -> serde_json::Value {
    let derived = &built.derived;
    serde_json::Value::Array(
        (derived.harnesses.iter())
            .map(|harness| {
                serde_json::json!({"harness": harness.assembly, "connectors":
                    pf_harness::terminations(&built.design, &derived.conductors, &derived.terminations, harness)})
            })
            .collect(),
    )
}

/// Each harness's label list.
pub fn label_lists(built: &Built) -> serde_json::Value {
    serde_json::Value::Array(
        (built.derived.harnesses.iter())
            .map(|harness| serde_json::json!({"harness": harness.assembly, "labels": pf_harness::label_list(harness)}))
            .collect(),
    )
}

// A nested harness is prepared on its own bench. Match the bill's
// ownership rule even for a cut on a wire, which has no instance.
fn cut_owner<'a>(index: &pf_ir::Index<'a>, row: &serde_json::Value) -> Option<&'a str> {
    let path = row
        .get("assembly")
        .or_else(|| row.get("instance"))
        .or_else(|| row.get("connection"))?
        .as_str()?;
    let mut at = index
        .instance(path)
        .or_else(|| index.instance(path.rsplit_once('/')?.0))?;
    while !at.aspects.contains_key("assembly") {
        at = index.instance(at.parent.as_deref()?)?;
    }
    Some(&at.path)
}

/// What a bench builds each assembly from, in the order it prints: for a
/// harness the cut list, a termination table per connector, the label list
/// and the bill. Single-sided connectors, splices and loose ends accompany
/// the connector report. A cabinet has its placement plan, wire list,
/// terminal strips and bill. Each assembly names the sheet it comes from.
pub fn bench(built: &Built) -> serde_json::Value {
    serde_json::Value::Array(bench_entries(built))
}

pub(crate) fn bench_entries(built: &Built) -> Vec<serde_json::Value> {
    let design = &built.design;
    let derived = &built.derived;
    let index = design.index();
    let bill = bom(built);
    let bill_of = |path: &str| {
        (bill.as_array().into_iter().flatten())
            .find(|group| group["assembly"] == path)
            .map(|group| group["items"].clone())
            .unwrap_or_else(|| serde_json::json!([]))
    };
    let about = |path: &str| {
        let instance = index.instance(path);
        // The text of a finding can contain logical names. Carry only the
        // failed check and its affected hardware into the work instructions.
        let mut failed = BTreeMap::<_, Vec<_>>::new();
        for finding in derived
            .findings
            .iter()
            .filter(|f| f.outcome == Outcome::Fail)
        {
            for id in finding.coverage.iter().filter(|id| pf_ir::within(id, path)) {
                failed.entry(id).or_default().push(&finding.check);
            }
        }
        serde_json::json!({"assembly": path, "failed": failed,
        "name": instance.and_then(|i| i.aspects.get("assembly")).and_then(|a| a.get("name")),
        "sheet": instance.and_then(|i| {
            let sheet = i.ty.as_deref()?;
            if i.aspects.contains_key("pf.location") {
                pf_eval::layout::layout_sheet_of(std::path::Path::new(sheet))
            } else {
                Some(sheet.into())
            }
        })})
    };
    let mut cuts = BTreeMap::<_, Vec<_>>::new();
    if let serde_json::Value::Array(rows) = cutlist(built) {
        for row in rows {
            if let Some(owner) = cut_owner(&index, &row) {
                cuts.entry(owner).or_default().push(row);
            }
        }
    }
    let mut out = vec![];
    // A harness without a formboard still has cuts and connector ends.
    // A cabinet without a panel can have wiring, but no placement plan.
    for instance in crate::taken(design, crate::AssemblyCrate::Harness) {
        let path = instance.path.as_str();
        let board = derived.harnesses.iter().find(|h| h.assembly == path);
        let labels = board.map_or(&[][..], |h| h.labels.as_slice());
        let mut entry = about(path);
        entry["kind"] = "harness".into();
        entry["cutlist"] = serde_json::Value::Array(cuts.remove(path).unwrap_or_default());
        let tables = pf_harness::work_tables(
            design,
            &derived.conductors,
            &derived.terminations,
            path,
            labels,
        );
        entry["terminations"] = tables.connectors;
        entry["other"] = tables.other;
        entry["leads"] = tables.leads;
        entry["labels"] = serde_json::json!(labels);
        entry["drawing"] = drawing(built, path, &entry["layout"]);
        entry["has_layout"] = board.is_some().into();
        entry["bill"] = bill_of(path);
        out.push(entry);
    }
    for instance in crate::taken(design, crate::AssemblyCrate::Cabinet) {
        let path = instance.path.as_str();
        let arrangement = derived.arrangements.iter().find(|a| a.assembly == path);
        let mut entry = about(path);
        entry["kind"] = "cabinet".into();
        entry["wires"] =
            pf_cabinet::tables::wires(design, &derived.conductors, &derived.terminations, path);
        if let Some(layout) = arrangement {
            entry["strips"] = pf_cabinet::tables::strips(design, &derived.conductors, layout);
            entry["layout"] = pf_cabinet::tables::placement(design, layout);
        }
        entry["drawing"] = drawing(built, path, &entry["layout"]);
        entry["has_layout"] = arrangement.is_some().into();
        entry["bill"] = bill_of(path);
        out.push(entry);
    }
    for rack in &derived.racks {
        let path = rack.assembly.as_str();
        let mut entry = about(path);
        entry["kind"] = "rack".into();
        entry["wires"] =
            pf_cabinet::tables::wires(design, &derived.conductors, &derived.terminations, path);
        entry["strips"] = pf_cabinet::rack::strips(design, &derived.conductors, rack);
        entry["bill"] = bill_of(path);
        out.push(entry);
    }
    out
}

/// The physical renderers use the same index as the viewer. Keep only the
/// records for this job, with anonymous junctions for joining the two sides
/// of a contact. No sheet sources, logical names or other assemblies.
fn drawing(built: &Built, path: &str, layout: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    let design = &built.design;
    let inside = |owner: &str| pf_ir::within(owner, path);
    let mut types = BTreeMap::new();
    let mut instances = Vec::new();
    for i in design.instances.iter().filter(|i| inside(&i.path)) {
        if let Some(ty) = &i.ty {
            if let Some(record) = design.types.get(ty) {
                types.entry(ty).or_insert_with(|| {
                    json!({"representations": record.get("representations"), "landing": record.get("landing")})
                });
            }
        }
        let aspects: BTreeMap<_, _> = i
            .aspects
            .iter()
            .filter(|(k, _)| {
                matches!(
                    k.as_str(),
                    "part" | "pf.not_connected" | "solid" | "presentation" | "assembly"
                )
            })
            .collect();
        instances.push(json!({"path": i.path, "parent": i.parent, "kind": i.kind, "type": i.ty, "aspects": aspects}));
    }
    // Projected solids can outweigh the whole job. Only the models used
    // by this panel (including mounting hardware) belong in its document.
    fn models<'a>(value: &'a serde_json::Value, files: &mut std::collections::BTreeSet<&'a str>) {
        use serde_json::Value;
        match value {
            Value::Object(object) => {
                if let Some(name) = object.get("solid").and_then(|v| v["file"].as_str()) {
                    files.insert(name);
                }
                for v in object.values() {
                    models(v, files);
                }
            }
            Value::Array(values) => {
                for v in values {
                    models(v, files);
                }
            }
            _ => {}
        }
    }
    let mut files = std::collections::BTreeSet::new();
    if !built.layouts.views.is_empty() && !layout.is_null() {
        for instance in &instances {
            models(instance, &mut files);
        }
        models(layout, &mut files);
    }
    let views: BTreeMap<_, _> = files
        .into_iter()
        .filter_map(|file| built.layouts.views.get_key_value(file))
        .collect();
    let mut keys = BTreeMap::new();
    let mut key = |id: &str| {
        let next = keys.len();
        keys.entry(id.to_owned()).or_insert(next).to_string()
    };
    let nets: Vec<_> = design
        .nets
        .iter()
        .filter(|n| inside(&n.owner))
        .map(|n| json!({"id": key(&n.id), "owner": n.owner, "domain": n.domain, "ports": n.ports}))
        .collect();
    // A harness can supply the lug for a stud in the parent assembly.
    // The formboard needs the far port to identify that piece of hardware.
    let terminations: Vec<_> = built
        .derived
        .terminations
        .iter()
        .filter(|t| t.assembly == path && t.form == "lug")
        .collect();
    let studs: std::collections::BTreeSet<_> =
        terminations.iter().filter_map(|t| t.at.as_ref()).collect();
    let ports: Vec<_> = design
        .ports
        .iter()
        .filter(|p| inside(&p.instance) || studs.contains(&p.id))
        .map(|p| {
            let mut port = p.clone();
            port.net = key(&port.net);
            port
        })
        .collect();
    // A loose end may itself be placed on a formboard.
    let connections: Vec<_> = design
        .connections
        .iter()
        .filter(|c| inside(&c.owner) && c.by == "conductor")
        .map(|c| {
            json!({"id": c.id, "owner": c.owner, "by": c.by, "type": c.ty,
            "designator": c.designator, "net": key(&c.net), "cable": c.cable})
        })
        .collect();
    let conductors: Vec<_> = built.derived.conductors.iter().filter(|c| inside(&c.owner)).map(|c|
        json!({"id": c.id, "owner": c.owner, "designator": c.designator, "by": c.by, "cable": c.cable,
            "attributes": {"colour": c.attributes.get("colour")},
            "a": {"lands": c.a.lands, "net": key(&c.a.net)}, "b": {"lands": c.b.lands, "net": key(&c.b.net)}})
    ).collect();
    let harnesses: Vec<_> = built
        .derived
        .harnesses
        .iter()
        .filter(|h| h.assembly == path)
        .collect();
    json!({"version": design.version, "root": path, "instances": instances, "ports": ports, "nets": nets,
        "types": types, "connections": connections, "layouts": {"views": views},
        "derived": {"conductors": conductors, "harnesses": harnesses, "terminations": terminations}})
}

/// The cable list of each system: one row per harness and per cable at its
/// top level, as `pf-system` writes it.
pub fn cables(built: &Built) -> serde_json::Value {
    serde_json::Value::Array(
        (built.derived.systems.iter())
            .map(|system| {
                serde_json::json!({"system": system.assembly,
                    "rows": pf_system::cable_list(&built.design, system)})
            })
            .collect(),
    )
}

/// Count each instance's part once under its nearest assembly (or the root).
/// Full part metadata is the grouping key, preserving distinct generic specs.
/// A part that states how it is `made` is under the assembly's `made`, not
/// its `items`: it is made from its source, not bought.
/// Whether a part is ordered on its own: not one delivered with another
/// part, such as the leads a panel connector comes with, which its
/// `included_with` names.
fn bought_apart(part: &serde_json::Value) -> bool {
    part.get("included_with").is_none()
}

pub fn bom(built: &Built) -> serde_json::Value {
    let design = &built.design;
    let instances: BTreeMap<_, _> = design
        .instances
        .iter()
        .map(|i| (i.path.as_str(), i))
        .collect();
    let assembly = |instance: &pf_ir::Instance| {
        aspect::<Assembly>(instance, "assembly")
            .ok()
            .flatten()
            .is_some()
    };
    let mut groups: BTreeMap<&str, BTreeMap<String, Vec<&str>>> = BTreeMap::new();
    for instance in &design.instances {
        if assembly(instance) {
            groups.entry(&instance.path).or_default();
        }
        let Some(part) = part(instance).filter(|p| !p.0.contains_key("included_with")) else {
            continue;
        };
        let mut owner = instance;
        while !assembly(owner) {
            let Some(parent) = &owner.parent else {
                break;
            };
            owner = instances[parent.as_str()];
        }
        groups
            .entry(&owner.path)
            .or_default()
            .entry(serde_json::to_string(&part).expect("JSON part metadata"))
            .or_default()
            .push(&instance.path);
    }
    // A conductor, a pipe or a cord on its own is bought by its part too,
    // and is on the bill of the assembly that states it; a cord as the part
    // of the length it takes. One of a cable's is the cable's.
    let mut lengths: BTreeMap<&str, &serde_json::Value> = (design.instances.iter())
        .filter_map(|i| Some((i.path.as_str(), i.attributes.get("length")?)))
        .collect();
    for connection in design.connections.iter().filter(|c| c.cable.is_none()) {
        let Some(part) = pf_aspects::billed(design, connection).filter(bought_apart) else {
            continue;
        };
        let mut owner = instances[connection.owner.as_str()];
        while !assembly(owner) {
            let Some(parent) = &owner.parent else {
                break;
            };
            owner = instances[parent.as_str()];
        }
        if let Some(length) = connection.attributes.get("length") {
            lengths.insert(&connection.id, length);
        }
        groups
            .entry(&owner.path)
            .or_default()
            .entry(serde_json::to_string(&part).expect("JSON part metadata"))
            .or_default()
            .push(&connection.id);
    }
    // Termination parts are on the bill of whoever builds the termination,
    // and are no instance. Each says which termination it is, and where it
    // ends up: on the ends of which conductors, at which port of which
    // component, so a build sheet can say where every one is fitted.
    let port_instance: BTreeMap<&str, &str> = (design.ports.iter())
        .map(|port| (port.id.as_str(), port.instance.as_str()))
        .collect();
    // The one point each conductor end lands on, where it lands on one.
    let mut landing: BTreeMap<String, &str> = BTreeMap::new();
    for conductor in &built.derived.conductors {
        for end in conductor.ends() {
            if let [point] = &end.lands[..] {
                landing.insert(end.key(&conductor.id), point.as_str());
            }
        }
    }
    // By assembly, then by part: each finished end's label and where it is.
    type Fitted = Vec<(String, serde_json::Value)>;
    let mut finished: BTreeMap<&str, BTreeMap<String, Fitted>> = BTreeMap::new();
    let mut fitted_parts: BTreeMap<&str, BTreeMap<String, Fitted>> = BTreeMap::new();
    for termination in &built.derived.terminations {
        let label = match &termination.at {
            Some(at) => format!("{} at {at}", termination.ends.join(" + ")),
            None => termination.ends.join(" + "),
        };
        let mut conductors: Vec<&str> = (termination.ends.iter())
            .filter_map(|end| end.rsplit_once('#').map(|(conductor, _)| conductor))
            .collect();
        conductors.dedup();
        let mut fitted = serde_json::json!({"ends": termination.ends, "conductors": conductors});
        // A termination made before its ends were landed, a field cable's
        // ferrules, names no port; where every end lands on the same one,
        // that is where it ends up.
        let landed = || {
            let mut points = termination
                .ends
                .iter()
                .map(|end| landing.get(end.as_str()).copied());
            let first = points.next().flatten()?;
            points.all(|point| point == Some(first)).then_some(first)
        };
        if let Some(at) = termination.at.as_deref().or_else(landed) {
            fitted["at"] = serde_json::json!(at);
            if let Some(component) = port_instance.get(at) {
                fitted["component"] = serde_json::json!(component);
            }
        }
        for part in &termination.parts {
            finished
                .entry(&termination.assembly)
                .or_default()
                .entry(serde_json::to_string(part).expect("JSON part metadata"))
                .or_default()
                .push((label.clone(), fitted.clone()));
        }
    }
    // Parts bought with a component and fitted to it: a connector's housing
    // and backshell, a spare cavity's contact and sealing plug. Each is on
    // the bill of the component's assembly, with where it goes.
    for instance in &design.instances {
        let Some(serde_json::Value::Array(parts)) = instance.aspects.get("pf.parts") else {
            continue;
        };
        let mut owner = instance;
        while !assembly(owner) {
            let Some(parent) = &owner.parent else {
                break;
            };
            owner = instances[parent.as_str()];
        }
        for fitted in parts {
            let Some(part) = fitted.get("part") else {
                continue;
            };
            let role = fitted
                .get("role")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("part");
            let mut at = serde_json::json!({"component": instance.path, "role": role});
            let label = match fitted.get("at").and_then(serde_json::Value::as_str) {
                Some(port) => {
                    at["at"] = serde_json::json!(format!("{}:{port}", instance.path));
                    format!("{role} at {}:{port}", instance.path)
                }
                None => format!("{role} of {}", instance.path),
            };
            fitted_parts
                .entry(owner.path.as_str())
                .or_default()
                .entry(serde_json::to_string(part).expect("JSON part metadata"))
                .or_default()
                .push((label, at));
        }
    }
    for assembly in finished.keys().chain(fitted_parts.keys()) {
        groups.entry(assembly).or_default();
    }
    // Mounting hardware is on the bill of the assembly whose layout places
    // it: each rail and duct by its cut length, each bracket where it sits.
    let mounted: BTreeMap<&str, Vec<pf_cabinet::Mounted>> = (built.derived.arrangements.iter())
        .map(|arrangement| {
            (
                arrangement.assembly.as_str(),
                pf_cabinet::mounted(arrangement),
            )
        })
        .chain(
            (built.derived.racks.iter())
                .map(|rack| (rack.assembly.as_str(), pf_cabinet::rack::mounted(rack))),
        )
        .filter(|(_, lines)| !lines.is_empty())
        .collect();
    for assembly in mounted.keys() {
        groups.entry(assembly).or_default();
    }
    // A harness's covers, each cut to its section's length.
    let mut covers: BTreeMap<&str, Vec<pf_cabinet::Mounted>> = BTreeMap::new();
    for harness in &built.derived.harnesses {
        for (id, cover) in &harness.covers {
            let length = harness.segments.get(id).and_then(|s| s.length);
            let lines = covers.entry(harness.assembly.as_str()).or_default();
            match lines.iter_mut().find(|line| &line.part == cover) {
                Some(line) => {
                    line.at.push(format!("section {id}"));
                    line.lengths.extend(length);
                }
                None => lines.push(pf_cabinet::Mounted {
                    part: cover.clone(),
                    at: vec![format!("section {id}")],
                    lengths: length.into_iter().collect(),
                }),
            }
        }
    }
    for assembly in covers.keys() {
        groups.entry(assembly).or_default();
    }
    // A harness's labels, by marker, each with its text and where it goes.
    let mut marked: BTreeMap<&str, BTreeMap<String, Fitted>> = BTreeMap::new();
    for harness in &built.derived.harnesses {
        for label in &harness.labels {
            marked
                .entry(harness.assembly.as_str())
                .or_default()
                .entry(serde_json::to_string(&label.part).expect("JSON part metadata"))
                .or_default()
                .push((
                    label.text.clone(),
                    serde_json::json!({"on": label.on, "at": label.at}),
                ));
        }
    }
    for assembly in marked.keys() {
        groups.entry(assembly).or_default();
    }
    serde_json::Value::Array(
        groups
            .into_iter()
            .map(|(assembly, parts)| {
                let items: Vec<_> = parts.into_iter().map(|(part, mut paths)| {
                    paths.sort();
                    let mut item = serde_json::json!({"part": serde_json::from_str::<serde_json::Value>(&part).unwrap(),
                        "quantity": paths.len(), "instances": paths});
                    let lengths: Option<Vec<f64>> = paths.iter().map(|path| {
                        let length = lengths.get(path)?;
                        (length.get("unit")?.as_str()? == "mm").then(|| length.get("value")?.as_f64()).flatten()
                    }).collect();
                    if let Some(lengths) = lengths {
                        let total = (lengths.iter().sum::<f64>() * 10.0).round() / 10.0;
                        item["total_length"] = serde_json::json!({"value": total, "unit": "mm"});
                    }
                    item
                }).chain(finished.get(assembly).into_iter().flatten().map(|(part, ends)| {
                    let (labels, fitted): (Vec<_>, Vec<_>) = ends.iter().cloned().unzip();
                    serde_json::json!({"part": serde_json::from_str::<serde_json::Value>(part).unwrap(),
                        "quantity": labels.len(), "terminations": labels, "fitted": fitted})
                })).chain(marked.get(assembly).into_iter().flatten().map(|(part, at)| {
                    let (labels, fitted): (Vec<_>, Vec<_>) = at.iter().cloned().unzip();
                    serde_json::json!({"part": serde_json::from_str::<serde_json::Value>(part).unwrap(),
                        "quantity": labels.len(), "labels": labels, "fitted": fitted})
                })).chain(fitted_parts.get(assembly).into_iter().flatten().map(|(part, at)| {
                    let (labels, fitted): (Vec<_>, Vec<_>) = at.iter().cloned().unzip();
                    serde_json::json!({"part": serde_json::from_str::<serde_json::Value>(part).unwrap(),
                        "quantity": labels.len(), "parts": labels, "fitted": fitted})
                })).chain(mounted.get(assembly).into_iter().flatten().chain(covers.get(assembly).into_iter().flatten()).map(|line| {
                    let mut item = serde_json::json!({"part": line.part, "quantity": line.at.len(), "mounted": line.at});
                    if !line.lengths.is_empty() {
                        item["lengths"] = serde_json::json!(line.lengths);
                        item["total_length"] = serde_json::json!({"value": line.lengths.iter().sum::<f64>(), "unit": "mm"});
                    }
                    item
                })).collect();
                // What is made rather than bought is its own list: a
                // workshop makes it from its source, and nobody orders it.
                // A placed generic is listed with the values its sheet gave
                // and marked not yet chosen: nobody can order it as it is.
                let items = items.into_iter().map(|mut item| {
                    let part = &item["part"];
                    if part.get("kinds").is_some() && !part["mpn"].is_string() && part.get("made").is_none() {
                        item["chosen"] = serde_json::json!(false);
                    }
                    item
                });
                let (made, bought): (Vec<_>, Vec<_>) = items
                    .partition(|item| item["part"].get("made").is_some());
                let mut bill = serde_json::json!({"assembly": assembly, "items": bought});
                if !made.is_empty() {
                    bill["made"] = serde_json::json!(made);
                }
                bill
            })
            .collect(),
    )
}

/// One library checked as its explorer shows it: every file reads, and per
/// type what it was read from. A file that cannot be read fails the check,
/// as a word it introduces that another type introduces under another
/// parent does; a bought part with no datasheet, a value its source does
/// not state and a gap, a value a type it is under requires that it neither
/// states nor names unread, are listed, since each is a fact about the
/// part to settle, not an error.
/// Then each sheet in its `tests/` is built as `pf check` builds it, the
/// small designs that show a library's modules serve: one that does not
/// build, or whose checks fail, fails the check, and what its checks could
/// not conclude is listed. `which` is a library's name as the project in
/// `project` loads it, or a library's directory (see
/// [`pf_eval::catalogue::named`]). Returns the report and whether every
/// file read and every test sheet passed.
pub fn check_library(
    project: &std::path::Path,
    which: &str,
) -> Result<(String, bool), pf_eval::EvalError> {
    let library = pf_eval::catalogue::named(project, which)?;
    let mut text = String::new();
    let (mut types, mut sheets, mut dated, mut unread, mut failed) = (0, 0, 0, 0, 0);
    let mut gaps = 0;
    let mut usages = vec![];
    // A word names one place in the tree across what the project loads with it.
    let mut loaded = pf_eval::catalogue::libraries(project)?;
    loaded.retain(|l| l.root != library.root);
    loaded.push(library.clone());
    let clashing: Vec<String> = (crate::database::clashes(&loaded).into_iter())
        .filter(|clash| clash.contains(&format!("at {}/", library.name)))
        .collect();
    for clash in &clashing {
        text += &format!("{clash}\n");
    }
    for file in &library.files {
        if let Some(error) = &file.error {
            failed += 1;
            let line = file.line.map(|n| format!(":{n}")).unwrap_or_default();
            text += &format!(
                "{}/{}{line}: cannot be read: {error}\n",
                library.name, file.path
            );
            continue;
        }
        for defined in &file.defines {
            // Generated variants share their constructor and pin profile. Avoid
            // building thousands of identical unconnected example assemblies.
            if defined
                .record
                .as_ref()
                .is_some_and(|r| r.get("variant").is_some())
            {
                continue;
            }
            let at = format!(
                "{}/{}:{}",
                library.name,
                file.path,
                defined.line.unwrap_or(1)
            );
            // A helper signature documents the call, but its argument names
            // are placeholders, not an executable example.
            if let Some(usage) = defined.usage.as_ref().filter(|_| {
                !defined
                    .record
                    .as_ref()
                    .is_some_and(|r| r["maker"]["signature"].is_string())
            }) {
                usages.push(Usage {
                    at: at.clone(),
                    name: defined.name.clone(),
                    text: usage.clone(),
                    layout: drawn_in_layout(defined),
                    ends: pf_eval::usage_ends(defined),
                });
            }
            // A module that takes any interface, any record or a list of
            // what it does not say has no call that could be written for it.
            if defined.usage.is_none() && defined.kind == pf_eval::catalogue::Kind::Module {
                gaps += 1;
                text += &format!(
                    "{at}: {}: no usage can be written for it: a value it requires takes any interface, any record or a list of what it does not say\n",
                    defined.name
                );
            }
            // A function that makes types shows how by the example its
            // docstring gives: without one, nothing says how to call it.
            let maker = defined.record.as_ref().and_then(|r| r.get("maker"));
            if maker.is_some_and(|m| m["kinds"].is_array() && m["example"].is_null()) {
                gaps += 1;
                text += &format!(
                    "{at}: {} makes types and its docstring gives no example: write one call of it under Examples:, a ```python block that evaluates as it is\n",
                    defined.name
                );
            }
            // A type a constructor makes; a part, `Part(...)`, is what
            // one carries.
            let Some(record) = (defined.record.as_ref()).filter(|r| r.get("type").is_some()) else {
                continue;
            };
            types += 1;
            let ty = &record["type"];
            let bought = record["aspects"]["part"]["mpn"].is_string();
            if ty["datasheet"].is_string() {
                sheets += 1;
            } else if bought {
                text += &format!(
                    "{at}: {} has a part number and no datasheet\n",
                    defined.name
                );
            }
            if ty["sourced"]["read"].is_string() {
                dated += 1;
            }
            let unstated = ty["sourced"]["unread"].as_object();
            if let Some(values) = unstated {
                for (value, why) in values {
                    unread += 1;
                    text += &format!(
                        "{at}: {}: its source does not state {value}: {}\n",
                        defined.name,
                        why.as_str().unwrap_or("")
                    );
                }
            }
            // What a type it is under requires of every part, neither stated nor
            // named unread: a gap, until its datasheet is read for it.
            if bought {
                let part = &record["aspects"]["part"];
                for (name, attribute) in ty["attributes"].as_object().into_iter().flatten() {
                    if attribute["sort"] == "value"
                        && attribute["required"] == true
                        && part.get(name).is_none()
                        && !unstated.is_some_and(|u| u.contains_key(name))
                    {
                        gaps += 1;
                        text += &format!(
                            "{at}: {}: states no {name}, which every {} states ({}): read it, or name it unread\n",
                            defined.name,
                            attribute["declared"].as_str().unwrap_or("type it is under"),
                            attribute["doc"].as_str().unwrap_or("")
                        );
                    }
                }
            }
        }
    }
    // Every usage evaluates as a sheet writes it.
    let refused = evaluate_usages(project, &usages);
    for (usage, error) in &refused {
        text += &format!(
            "{}: {}: its usage does not evaluate: {error}\n{}\n",
            usage.at,
            usage.name,
            usage
                .text
                .lines()
                .map(|l| format!("    {l}"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    let (tested, broken) =
        (test_sheets(&library.root).into_iter()).fold((0, 0), |(tested, broken), sheet| {
            let label = format!(
                "{}/{}",
                library.name,
                (sheet.strip_prefix(&library.root).unwrap_or(&sheet)).display()
            );
            let passed = match crate::load(&sheet, BTreeMap::new(), &[]) {
                Err(error) => {
                    text += &format!("{label}: does not build: {error}\n");
                    false
                }
                Ok(built) => {
                    let found = checks(
                        &built,
                        &[Outcome::Fail, Outcome::Advisory, Outcome::Insufficient],
                    );
                    text += &format!("{label}: {found}");
                    !built
                        .derived
                        .findings
                        .iter()
                        .any(|f| f.outcome == Outcome::Fail)
                }
            };
            (tested + 1, broken + usize::from(!passed))
        });
    text += &format!(
        "{}: {} files, {types} types, {sheets} with a datasheet, {dated} with the day it was read, {unread} values unread, {gaps} gaps, {}{}{}{}\n",
        library.name,
        library.files.len(),
        match refused.len() {
            0 => format!("{} usages evaluate", usages.len()),
            n => format!("{n} of {} usages do not evaluate", usages.len()),
        },
        if clashing.is_empty() {
            String::new()
        } else {
            format!(", {} words introduced twice", clashing.len())
        },
        if failed > 0 {
            format!(", {failed} files cannot be read")
        } else {
            String::new()
        },
        match (tested, broken) {
            (0, _) => String::new(),
            (n, 0) => format!(", {n} test sheets pass"),
            (n, broken) => format!(", {broken} of {n} test sheets fail"),
        }
    );
    Ok((
        text,
        failed == 0 && broken == 0 && clashing.is_empty() && refused.is_empty(),
    ))
}

/// One type's usage, where the type is defined.
struct Usage {
    at: String,
    name: String,
    text: String,
    /// Whether a layout sheet writes it: a conductor or a cable is a span
    /// between the ports a layout places.
    layout: bool,
    /// The schematic a layout usage stands on: the parts `a` and `b` its
    /// span joins.
    ends: Option<String>,
}

fn drawn_in_layout(defined: &pf_eval::catalogue::Defined) -> bool {
    use pf_eval::catalogue::Kind;
    match defined.kind {
        Kind::Conductor | Kind::Cable => true,
        // A cord, a cable assembly with its plugs, plugs into the jacks a
        // layout places.
        Kind::Component => {
            (defined.record.as_ref()).is_some_and(|r| r["type"].get("cord").is_some())
        }
        Kind::Function => defined.record.as_ref().is_some_and(pf_eval::makes_spans),
        _ => false,
    }
}

/// Whether `said` names the sheet `sheet`, `u2.star:`, as a whole name:
/// not the end of `u12.star:`.
fn names_sheet(said: &str, sheet: &str) -> bool {
    (said.match_indices(sheet))
        .any(|(at, _)| !said[..at].ends_with(|c: char| c.is_ascii_alphanumeric()))
}

/// The usages that do not evaluate, each with why. Each is a module sheet
/// of its own, exactly its text, in the project's `out/usages/` (a layout
/// sheet beside a harness for one a layout writes), and one root sheet
/// places them all: what stops the root names the sheet, which is taken
/// out, and the rest evaluated again.
fn evaluate_usages<'u>(project: &std::path::Path, usages: &'u [Usage]) -> Vec<(&'u Usage, String)> {
    let dir = std::path::absolute(project)
        .unwrap_or_else(|_| project.to_owned())
        .join("out")
        .join("usages");
    let _ = std::fs::remove_dir_all(&dir);
    if usages.is_empty() || std::fs::create_dir_all(&dir).is_err() {
        return vec![];
    }
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text);
    for (i, usage) in usages.iter().enumerate() {
        let written = if usage.layout {
            let schematic = usage
                .ends
                .as_deref()
                .unwrap_or("\"\"\"A usage a layout writes.\"\"\"\n");
            // Each usage's end parts are a type of their own.
            write(
                &format!("u{i}.star"),
                &schematic.replace("usage.End", &format!("usage.End{i}")),
            )
            .and_then(|()| {
                write(
                    &format!("u{i}.layout.star"),
                    &format!("{}\nHarness()\n", usage.text),
                )
            })
        } else {
            write(&format!("u{i}.star"), &format!("{}\n", usage.text))
        };
        if written.is_err() {
            return vec![];
        }
    }
    let mut left: Vec<usize> = (0..usages.len()).collect();
    let mut refused = vec![];
    while !left.is_empty() {
        let root: String = (left.iter())
            .map(|i| format!("Module(\"u{i}.star\")(name = \"U{i}\")\n"))
            .collect();
        if write("plant.star", &root).is_err() {
            break;
        }
        let Err(error) = pf_eval::evaluate(&dir.join("plant.star")) else {
            break;
        };
        let said = format!("{}: {}", error.diagnostic.at, error.diagnostic.message);
        // The usage's own sheet, or the root's line that places it, where
        // what failed is inside a module the usage calls.
        let named = (left.iter().copied()).find(|i| {
            names_sheet(&said, &format!("u{i}.star:"))
                || names_sheet(&said, &format!("u{i}.layout.star:"))
        });
        let placed = (error.diagnostic.at.split("plant.star:").nth(1))
            .and_then(|rest| rest.split(':').next()?.parse::<usize>().ok())
            .and_then(|line| left.get(line.checked_sub(1)?).copied());
        let sheet = named.or(placed);
        match sheet {
            Some(i) => {
                refused.push((&usages[i], said));
                left.retain(|j| *j != i);
            }
            // What names no usage's sheet stops them all: each is said to.
            None => {
                refused.extend(left.iter().map(|i| (&usages[*i], said.clone())));
                break;
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    refused
}

/// The root sheets of a library's `tests/`, sorted: each `.star` there but
/// a layout sheet, which its schematic brings.
fn test_sheets(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(root.join(pf_eval::catalogue::TESTS)) else {
        return vec![];
    };
    let mut sheets: Vec<_> = (entries.flatten())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "star"))
        .filter(|path| !path.to_string_lossy().ends_with(".layout.star"))
        .collect();
    sheets.sort();
    sheets
}

#[cfg(test)]
mod tests {
    use pf_ir::{Design, Instance, InstanceKind};
    use serde_json::json;

    #[test]
    fn nested_harness_cuts_belong_only_to_the_inner_assembly() {
        let mut design = Design::new("plant");
        for (path, parent) in [("plant/H", "plant"), ("plant/H/inner", "plant/H")] {
            let mut module = Instance::new(path, Some(parent), InstanceKind::Module);
            module
                .aspects
                .insert("assembly".into(), json!({"kind":"harness"}));
            design.instances.push(module);
        }
        design.instances.push(Instance::new(
            "plant/H/inner/W1",
            Some("plant/H/inner"),
            InstanceKind::Component,
        ));
        let index = design.index();
        for row in [
            json!({"instance":"plant/H/inner/W1"}),
            json!({"connection":"plant/H/inner/connection:W2"}),
            json!({"assembly":"plant/H/inner","section":"S1"}),
        ] {
            assert_eq!(super::cut_owner(&index, &row), Some("plant/H/inner"));
        }
    }
}
