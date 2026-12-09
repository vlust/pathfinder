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
        checks(built, &[Outcome::Fail, Outcome::Insufficient])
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

/// What a bench builds each assembly from, in the order it prints: for a
/// harness the cut list, a termination table per connector, the label list
/// and the bill; for a cabinet the wire list, the terminal strip table and
/// the bill. The drawings, the board and the faces, are the viewer's
/// Layout. Each names the sheet it comes from.
pub fn bench(built: &Built) -> serde_json::Value {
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
        serde_json::json!({"assembly": path,
            "name": instance.and_then(|i| i.aspects.get("assembly")).and_then(|a| a.get("name")),
            "sheet": instance.and_then(|i| i.ty.as_deref())})
    };
    let cuts = cutlist(built);
    let mut out = vec![];
    for harness in &derived.harnesses {
        let path = harness.assembly.as_str();
        let mut entry = about(path);
        entry["kind"] = "harness".into();
        entry["cutlist"] = (cuts.as_array().into_iter().flatten())
            .filter(|row| {
                let at = row
                    .get("instance")
                    .or_else(|| row.get("connection"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                pf_ir::within(at, path)
            })
            .cloned()
            .collect();
        entry["terminations"] =
            pf_harness::terminations(design, &derived.conductors, &derived.terminations, harness);
        entry["labels"] = pf_harness::label_list(harness);
        entry["bill"] = bill_of(path);
        out.push(entry);
    }
    for arrangement in &derived.arrangements {
        let path = arrangement.assembly.as_str();
        let mut entry = about(path);
        entry["kind"] = "cabinet".into();
        entry["wires"] =
            pf_cabinet::tables::wires(design, &derived.conductors, &derived.terminations, path);
        entry["strips"] = pf_cabinet::tables::strips(design, &derived.conductors, arrangement);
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
    serde_json::Value::Array(out)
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
        let Some(part) = part(instance) else {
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
        let Some(part) = pf_aspects::billed(design, connection) else {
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
                let (made, bought): (Vec<_>, Vec<_>) = items
                    .into_iter()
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

/// What a project can use, as a tree: each library, its files, and per file
/// the types it defines with their kind and the first line of their doc. A
/// type with no doc says so, so the gaps show.
pub fn library(project: &std::path::Path) -> Result<String, pf_eval::EvalError> {
    let mut text = String::new();
    for library in crate::catalogue(project)? {
        text += &format!("{}  {}\n", library.name, library.root.display());
        let count = library.files.len();
        for (i, file) in library.files.iter().enumerate() {
            let last = i + 1 == count;
            let (branch, stem) = if last {
                ("└── ", "    ")
            } else {
                ("├── ", "│   ")
            };
            text += &format!("{branch}{}\n", file.path);
            if let Some(error) = &file.error {
                let line = file.line.map(|n| format!("line {n}: ")).unwrap_or_default();
                text += &format!("{stem}    cannot be read: {line}{error}\n");
            }
            let width = (file.defines.iter())
                .map(|d| d.name.len())
                .max()
                .unwrap_or(0);
            for defined in &file.defines {
                let doc = defined.doc.as_deref().unwrap_or("(no doc)");
                text += &format!(
                    "{stem}    {:width$}  {:9}  {doc}\n",
                    defined.name,
                    defined.kind.as_str()
                );
            }
        }
    }
    Ok(text)
}

/// What a reader searches a type by: its names, its doc, its maker and part
/// number, its kind and its datasheet link, in lower case.
fn searched(library: &str, file: &str, defined: &pf_eval::catalogue::Defined) -> String {
    let record = defined.record.as_ref();
    let field = |pointer: &str| {
        record
            .and_then(|r| r.pointer(pointer))
            .and_then(|v| v.as_str())
            .unwrap_or("")
    };
    [
        library,
        file,
        &defined.name,
        defined.id.as_deref().unwrap_or(""),
        defined.kind.as_str(),
        defined.doc.as_deref().unwrap_or(""),
        field("/aspects/part/manufacturer"),
        field("/aspects/part/mpn"),
        field("/aspects/part/kind"),
        field("/type/datasheet"),
        field("/type/doc"),
    ]
    .join(" ")
    .to_lowercase()
}

/// A type as `find` lists it, one line: where it is defined, its name,
/// kind, maker and part number, and its doc.
fn found(library: &str, file: &str, defined: &pf_eval::catalogue::Defined) -> String {
    let part = |key: &str| {
        (defined.record.as_ref())
            .and_then(|r| r["aspects"]["part"][key].as_str())
            .unwrap_or("")
            .to_owned()
    };
    let made = [part("manufacturer"), part("mpn")]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let at = match defined.line {
        Some(line) => format!("{library}/{file}:{line}"),
        None => format!("{library}/{file}"),
    };
    format!(
        "{at}  {}  {}{}  {}",
        defined.name,
        defined.kind.as_str(),
        if made.is_empty() {
            String::new()
        } else {
            format!("  {made}")
        },
        defined.doc.as_deref().unwrap_or("(no doc)")
    )
}

/// How many partial matches `find` lists when no type holds every word.
const PARTIAL: usize = 20;

/// The types of every library a project can load whose names, doc, maker,
/// part number, kind or datasheet hold every one of `words`, one a line as
/// [`found`] writes it. When none holds every word, the types that hold
/// the most of them, best first, each with the words it lacks, so a search
/// worded otherwise than the library still finds what is there; when none
/// holds any, a line that says so.
pub fn find(project: &std::path::Path, words: &[String]) -> Result<String, pf_eval::EvalError> {
    let words: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let mut every = String::new();
    let mut partial: Vec<(usize, String)> = vec![];
    for library in crate::catalogue(project)? {
        for file in &library.files {
            for defined in &file.defines {
                let haystack = searched(&library.name, &file.path, defined);
                let lacks: Vec<&str> = (words.iter())
                    .filter(|word| !haystack.contains(word.as_str()))
                    .map(String::as_str)
                    .collect();
                let line = found(&library.name, &file.path, defined);
                if lacks.is_empty() {
                    every += &format!("{line}\n");
                } else if lacks.len() < words.len() {
                    partial.push((
                        lacks.len(),
                        format!("{line}  (lacks {})\n", lacks.join(", ")),
                    ));
                }
            }
        }
    }
    if !every.is_empty() {
        return Ok(every);
    }
    if partial.is_empty() {
        return Ok(format!(
            "no type of the libraries this project loads holds {}\n",
            match &words[..] {
                [one] => format!("\"{one}\""),
                _ => format!("any of \"{}\"", words.join("\", \"")),
            }
        ));
    }
    // Fewest words lacking first; among those, in library order.
    partial.sort_by_key(|(lacks, _)| *lacks);
    let shown = partial.len().min(PARTIAL);
    let mut text = format!(
        "no type holds every word; {} of them{}:\n",
        match partial.len() {
            1 => "1 holds some".to_owned(),
            n => format!("{n} hold some"),
        },
        if partial.len() > shown {
            format!(", the {shown} that hold most")
        } else {
            String::new()
        }
    );
    for (_, line) in partial.into_iter().take(shown) {
        text += &line;
    }
    Ok(text)
}

/// One library checked as its explorer shows it: every file reads, and per
/// type what it was read from. A file that cannot be read fails the check;
/// a bought part with no datasheet and a value its source does not state
/// are listed, since each is a fact about the part to settle, not an error.
/// `which` is a library's name as the project in `project` loads it, or
/// a library's directory (see [`pf_eval::catalogue::named`]). Returns the
/// report and whether every file read.
pub fn check_library(
    project: &std::path::Path,
    which: &str,
) -> Result<(String, bool), pf_eval::EvalError> {
    let library = pf_eval::catalogue::named(project, which)?;
    let mut text = String::new();
    let (mut types, mut sheets, mut dated, mut unread, mut failed) = (0, 0, 0, 0, 0);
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
            let Some(record) = &defined.record else {
                continue;
            };
            types += 1;
            let at = format!(
                "{}/{}:{}",
                library.name,
                file.path,
                defined.line.unwrap_or(1)
            );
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
            if let Some(values) = ty["sourced"]["unread"].as_object() {
                for (value, why) in values {
                    unread += 1;
                    text += &format!(
                        "{at}: {}: its source does not state {value}: {}\n",
                        defined.name,
                        why.as_str().unwrap_or("")
                    );
                }
            }
        }
    }
    text += &format!(
        "{}: {} files, {types} types, {sheets} with a datasheet, {dated} with the day it was read, {unread} values unread{}\n",
        library.name,
        library.files.len(),
        if failed > 0 {
            format!(", {failed} files cannot be read")
        } else {
            String::new()
        }
    );
    Ok((text, failed == 0))
}
