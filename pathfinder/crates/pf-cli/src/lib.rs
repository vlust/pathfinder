pub mod lsp;
use pf_assemblies::{
    aspect, conductors, mates, potentials, terminations, unverified, AspectError, Assembly,
    Conductor, Finding, Mate, Part, Potential, Termination,
};
use pf_cabinet::{Arrangement, Layout, LayoutError};
use pf_eval::Diagnostic;
use pf_harness::{Formboard, FormboardError, Harness};
use pf_ir::{Boundary, Design, IrError, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// What every consumer derives from a design, written beside the records so
/// that a viewer which cannot run a derivation still has its answer. It is
/// recomputed on every build and ignored when a saved design is loaded, so it
/// can never become input that contradicts the records it came from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Derived {
    /// Ports joined transitively through nets.
    pub nodes: Vec<Node>,
    /// Each node cut at the parts that separate it, a fuse: what a net class
    /// belongs to.
    pub potentials: Vec<Potential>,
    /// Where each module's io is reached, inside and outside.
    pub boundaries: Vec<Boundary>,
    /// Every instance that says it is a conductor, with what each of its
    /// two ends lands on.
    pub conductors: Vec<Conductor>,
    /// Mated connector pairs, as the wiring has them.
    pub mates: Vec<Mate>,
    /// Every coil, and the contacts energising it closes and opens: the step
    /// a trace takes from an output to the load it switches.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actuations: Vec<pf_assemblies::Actuation>,
    /// How every conductor end is finished, stated or derived, with its ends
    /// resolved and the assembly that builds it, whose bill its parts are on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub terminations: Vec<Termination>,
    /// Each cabinet, board or skid that has a layout, with its positions
    /// resolved and the lengths its wires have to cover.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub arrangements: Vec<Arrangement>,
    /// Each harness that has a formboard, with the route of everything in it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub harnesses: Vec<Harness>,
    /// What every check engine present concluded. With none present, that is
    /// each stated requirement, reported as not verified.
    pub findings: Vec<Finding>,
    /// What the sheets warned about while they evaluated.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Diagnostic>,
}

/// A build's one output: the design and what was derived from it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Built {
    #[serde(flatten)]
    pub design: Design,
    /// The layout files read beside the sheets, as authored. They are input
    /// like the records are, so a saved build derives the same answers.
    #[serde(skip_serializing_if = "Layouts::is_empty")]
    pub layouts: Layouts,
    pub derived: Derived,
}

/// What a build read that is not in the design, by the module type each
/// file lies beside: a harness sheet's formboard, and the layout of any
/// other assembly's sheet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layouts {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub formboards: BTreeMap<String, Formboard>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub placements: BTreeMap<String, Layout>,
    /// The library parts the layouts name, as their libraries defined them
    /// when the build read them: a rail, a duct, an end bracket. Kept with
    /// the build, so a saved one bills and draws the same parts.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, Value>,
    /// The wiring each sheet's assemblies were built with, as `pf lock`
    /// wrote it: input, like a layout, so a saved build is held to it too.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub locks: BTreeMap<String, pf_wiring::Lock>,
    /// Attribute values from outside the source, by the file they came from:
    /// a measured length, a parameter database. Kept with the build.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: BTreeMap<String, Input>,
}

/// One file of attribute values from outside the source: what supplied them,
/// and the values, by instance path and attribute name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub source: String,
    pub values: BTreeMap<String, BTreeMap<String, Value>>,
}

impl Input {
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }
}

/// Apply input values. An attribute the source wrote stays: authored beats
/// input, and a disagreement is a finding. One no source wrote, or a tool
/// derived, takes the input's value, recorded as input. An instance the
/// design does not have is a warning, since one file may serve several
/// configurations.
fn apply_inputs(
    design: &mut Design,
    inputs: &BTreeMap<String, Input>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<(String, String, String)> {
    let mut disagree = vec![];
    for (file, input) in inputs {
        for (path, values) in &input.values {
            let Some(instance) = design.instances.iter_mut().find(|i| i.path == *path) else {
                absent(
                    diagnostics,
                    file.clone(),
                    &[format!("{path} is not in this build")],
                );
                continue;
            };
            for (attribute, value) in values {
                let authored = instance.attributes.contains_key(attribute)
                    && !instance.provenance.contains_key(attribute);
                if authored {
                    if instance.attributes[attribute] != *value {
                        disagree.push((path.clone(), attribute.clone(), format!(
                            "{attribute} is {} in the source and {} in {} ({file}); the source's stands",
                            instance.attributes[attribute], value, input.source)));
                    }
                    continue;
                }
                instance.attributes.insert(attribute.clone(), value.clone());
                instance.provenance.insert(
                    attribute.clone(),
                    pf_ir::Provenance::Input {
                        source: input.source.clone(),
                    },
                );
            }
        }
    }
    disagree
}

impl Layouts {
    pub fn is_empty(&self) -> bool {
        self.formboards.is_empty()
            && self.placements.is_empty()
            && self.parts.is_empty()
            && self.locks.is_empty()
            && self.inputs.is_empty()
    }
}

fn beside(sheet: &str, suffix: &str) -> String {
    format!("{}{suffix}", sheet.strip_suffix(".star").unwrap_or(sheet))
}

/// The formboard file of a sheet: `harness.star` has `harness.formboard.json`.
pub fn formboard_name(sheet: &str) -> String {
    beside(sheet, pf_harness::FILE_SUFFIX)
}

/// The layout file of a sheet: `cabinet.star` has `cabinet.layout.json`.
pub fn layout_name(sheet: &str) -> String {
    beside(sheet, pf_cabinet::FILE_SUFFIX)
}

/// The wiring lock of a sheet: `cabinet.star` has `cabinet.wiring.lock.json`.
pub fn lock_name(sheet: &str) -> String {
    beside(sheet, pf_wiring::LOCK_SUFFIX)
}

#[derive(Debug)]
pub enum BuildError {
    Ir(IrError),
    Aspect(AspectError),
    /// A formboard that does not fit its harness, with the file's name.
    Formboard(String, FormboardError),
    /// A layout that does not fit its assembly, with the file's name.
    Layout(String, LayoutError),
    /// A wiring policy this build could not apply.
    Wiring(pf_wiring::WiringError),
    /// A wiring lock that cannot be read, with the file's name.
    Lock(String, String),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuildError::Ir(error) => error.fmt(f),
            BuildError::Aspect(error) => error.fmt(f),
            BuildError::Formboard(file, error) => write!(f, "{file}: {error}"),
            BuildError::Layout(file, error) => write!(f, "{file}: {error}"),
            BuildError::Wiring(error) => error.fmt(f),
            BuildError::Lock(file, error) => write!(f, "{file}: {error}"),
        }
    }
}

impl std::error::Error for BuildError {}

/// Read the layout file beside each sheet that has one: a formboard for a
/// sheet built as a harness, a layout for any other assembly. A sheet
/// without one is not an error.
pub fn layouts(evaluated: &pf_eval::Evaluation) -> Result<Layouts, BuildError> {
    let mut layouts = Layouts::default();
    let design = &evaluated.design;
    let beside = |instance: &pf_ir::Instance, suffix: &str| {
        let (sheet, path) = evaluated.sheets.get_key_value(instance.ty.as_ref()?)?;
        let name = beside(&path.file_name()?.to_string_lossy(), suffix);
        let file = path.with_file_name(name);
        file.is_file().then(|| (sheet.clone(), file))
    };
    let read = |file: &std::path::Path| std::fs::read_to_string(file).map_err(|e| e.to_string());
    for harness in pf_harness::harnesses(design) {
        let Some((sheet, file)) = beside(harness, pf_harness::FILE_SUFFIX) else {
            continue;
        };
        if let std::collections::btree_map::Entry::Vacant(slot) = layouts.formboards.entry(sheet) {
            let board = read(&file)
                .map_err(FormboardError)
                .and_then(|text| Formboard::parse(&text))
                .map_err(|error| BuildError::Formboard(file.display().to_string(), error))?;
            slot.insert(board);
        }
    }
    for assembly in pf_cabinet::assemblies(design) {
        let Some((sheet, file)) = beside(assembly, pf_cabinet::FILE_SUFFIX) else {
            continue;
        };
        if let std::collections::btree_map::Entry::Vacant(slot) = layouts.placements.entry(sheet) {
            let layout = read(&file)
                .map_err(LayoutError)
                .and_then(|text| Layout::parse(&text))
                .map_err(|error| BuildError::Layout(file.display().to_string(), error))?;
            // A part the layout names is looked up the way a load() in the
            // sheet beside it would find it.
            let parts = pf_eval::library_values(&file, &layout.references(), &Default::default())
                .map_err(|error| {
                BuildError::Layout(file.display().to_string(), LayoutError(error.to_string()))
            })?;
            layouts.parts.extend(parts);
            slot.insert(layout);
        }
    }
    for module in design
        .instances
        .iter()
        .filter(|i| i.kind == pf_ir::InstanceKind::Module)
    {
        let Some((sheet, file)) = beside(module, pf_wiring::LOCK_SUFFIX) else {
            continue;
        };
        if let std::collections::btree_map::Entry::Vacant(slot) = layouts.locks.entry(sheet) {
            let lock = read(&file)
                .and_then(|text| pf_wiring::Lock::parse(&text))
                .map_err(|error| BuildError::Lock(file.display().to_string(), error))?;
            slot.insert(lock);
        }
    }
    Ok(layouts)
}

/// A layout file names something its assembly was built without. That is a
/// warning and not an error: the same file serves every configuration of
/// its sheet.
fn absent(diagnostics: &mut Vec<Diagnostic>, file: String, messages: &[String]) {
    diagnostics.extend(messages.iter().map(|message| Diagnostic {
        level: pf_eval::Level::Warning,
        at: file.clone(),
        message: message.clone(),
    }));
}

/// The layout an assembly is laid out by, with the parts it names resolved:
/// the file beside its sheet, which is what someone pinned, or else the
/// `Panel` its sheet states, solved. The file's name labels what it says.
fn layout_of(
    design: &Design,
    layouts: &Layouts,
    assembly: &pf_ir::Instance,
) -> Result<Option<(pf_cabinet::solve::Solved, String)>, BuildError> {
    let sheet = assembly.ty.as_deref().unwrap_or_default();
    if let Some(layout) = layouts.placements.get(sheet) {
        let pinned = (layout.clone(), layouts.parts.clone());
        return Ok(Some((pinned, layout_name(sheet))));
    }
    match pf_cabinet::solve::solve(design, &assembly.path) {
        None => Ok(None),
        Some(solved) => {
            let (layout, parts) =
                solved.map_err(|error| BuildError::Layout(sheet.to_owned(), error))?;
            Ok(Some(((layout, parts), sheet.to_owned())))
        }
    }
}

/// What the `Panel` an assembly's sheet states says about the layout it
/// got: every part on a rail when the panel was solved, the same rails in
/// the same order when a file pinned it.
fn panel_finding(
    design: &Design,
    assembly: &pf_ir::Instance,
    layout: &Layout,
    arranged: &Arrangement,
) -> Option<Finding> {
    let (nth, requirement) = pf_cabinet::solve::stated(assembly)?;
    let index = design.index();
    let path = &assembly.path;
    let local = |p: &str| p.strip_prefix(&format!("{path}/")).unwrap_or(p).to_owned();
    let (outcome, message) = if layout.source.as_deref() == Some(pf_cabinet::solve::SOLVED) {
        if arranged.unplaced.is_empty() {
            (
                pf_assemblies::Outcome::Pass,
                format!(
                    "every part of {} is on a rail of the panel its sheet states",
                    assembly.name()
                ),
            )
        } else {
            let left: Vec<_> = arranged.unplaced.iter().map(|p| local(p)).collect();
            (
                pf_assemblies::Outcome::Insufficient,
                format!(
                    "{} {} on no rail of the panel the sheet states, so {} not placed",
                    left.join(", "),
                    if left.len() == 1 { "is" } else { "are" },
                    if left.len() == 1 { "it is" } else { "they are" }
                ),
            )
        }
    } else {
        let stated = pf_cabinet::solve::rails_stated(path, &requirement).ok()?;
        let pinned = pf_cabinet::solve::rails_of(layout);
        match (0..stated.len().max(pinned.len())).find(|n| stated.get(*n) != pinned.get(*n)) {
            None => (
                pf_assemblies::Outcome::Pass,
                format!(
                    "the layout file places {} rails as the panel the sheet states",
                    stated.len()
                ),
            ),
            Some(n) => (
                pf_assemblies::Outcome::Fail,
                format!(
                "rail {} of the panel the sheet states holds {}, and the layout file's holds {}",
                n + 1,
                stated.get(n).map_or("nothing".into(), |r| r.join(", ")),
                pinned.get(n).map_or("nothing".into(), |r| r.join(", "))),
            ),
        }
    };
    Some(Finding::new(
        &index,
        pf_cabinet::solve::PANEL,
        format_args!("{path}#{nth}"),
        outcome,
        requirement.at.clone(),
        message,
    ))
}

/// Check a design against the kernel's invariants and derive everything a
/// consumer reads from it, with no layout files.
pub fn derive(design: Design, diagnostics: Vec<Diagnostic>) -> Result<Built, BuildError> {
    derive_with(design, diagnostics, Layouts::default())
}

/// Check a design against the kernel's invariants and derive everything a
/// consumer reads from it. An evaluated design and a loaded one take this
/// same path.
pub fn derive_with(
    mut design: Design,
    mut diagnostics: Vec<Diagnostic>,
    layouts: Layouts,
) -> Result<Built, BuildError> {
    design.canonicalize();
    pf_assemblies::check(&design).map_err(BuildError::Aspect)?;
    // Wires a sheet left to its assembly's policy come first: everything
    // after reads them as it reads authored ones. A saved build is wired
    // again from its sheet's potentials, never from its own answer.
    pf_wiring::restore(&mut design);
    // Where a cabinet has a measured layout, a derived wire lands on the
    // nearest free point; the layout is read against the sheet as written.
    let mut positions = std::collections::BTreeMap::new();
    let unwired = conductors(&design).map_err(BuildError::Aspect)?;
    for assembly in pf_cabinet::assemblies(&design) {
        if let Some(((layout, parts), _)) = layout_of(&design, &layouts, assembly)? {
            if let Ok((arranged, _)) =
                pf_cabinet::arrange(&design, &unwired, &assembly.path, &layout, &parts)
            {
                if arranged.measured {
                    positions.extend(
                        arranged
                            .placed
                            .into_iter()
                            .map(|(path, placed)| (path, placed.at)),
                    );
                }
            }
        }
    }
    // Each module of a sheet with a lock is held to it.
    let mut locks = std::collections::BTreeMap::new();
    for module in design
        .instances
        .iter()
        .filter(|i| i.kind == pf_ir::InstanceKind::Module)
    {
        let sheet = module.ty.as_deref().unwrap_or_default();
        if let Some(lock) = layouts.locks.get(sheet) {
            locks.insert(module.path.clone(), (lock_name(sheet), lock.clone()));
        }
    }
    let wiring =
        pf_wiring::realize_locked(&mut design, &positions, &locks).map_err(BuildError::Wiring)?;
    let pf_ir::Derived { nodes, boundaries } = design.derive().map_err(BuildError::Ir)?;
    let mut findings = wiring;
    // Every landing nobody terminated is terminated by its policy, where it
    // has one; what is still unfinished is a finding.
    let wired = conductors(&design).map_err(BuildError::Aspect)?;
    findings.extend(
        pf_wiring::terminate_locked(&mut design, &wired, &locks).map_err(BuildError::Wiring)?,
    );
    // Each assembly with a layout is read against it. A wire the sheet gives
    // no length takes the one its layout estimates, so that value is
    // forgotten first and written again: a saved build carries it, and it is
    // never its own input. The conductors are then read with it in place.
    // Values from outside the source come in once the wires exist, so an
    // as-built length can reach a derived wire, and before any tool derives
    // one: input beats derived.
    let disagree = apply_inputs(&mut design, &layouts.inputs, &mut diagnostics);
    {
        let index = design.index();
        findings.extend(disagree.into_iter().map(|(path, attribute, message)| {
            Finding::new(
                &index,
                "attribute-source",
                format_args!("{path}#{attribute}"),
                pf_assemblies::Outcome::Fail,
                vec![path.clone()],
                message,
            )
        }));
    }
    design.clear_derived(pf_cabinet::TOOL);
    let stated = conductors(&design).map_err(BuildError::Aspect)?;
    let mut arrangements = vec![];
    for assembly in pf_cabinet::assemblies(&design) {
        if let Some(((layout, parts), file)) = layout_of(&design, &layouts, assembly)? {
            let (arranged, found) =
                pf_cabinet::arrange(&design, &stated, &assembly.path, &layout, &parts)
                    .map_err(|error| BuildError::Layout(file.clone(), error))?;
            absent(&mut diagnostics, file, &arranged.absent);
            findings.extend(panel_finding(&design, assembly, &layout, &arranged));
            arrangements.push(arranged);
            findings.extend(found);
        }
    }
    pf_cabinet::annotate(&mut design, &arrangements);
    let conductors = conductors(&design).map_err(BuildError::Aspect)?;
    // What the sheets require comes first, in the order they stated it: the
    // requirements an engine here verifies, and the rest as not verified.
    // They are read once every length is in place, so a limit is held
    // against a derived length as it is against an authored one.
    // A panel is a requirement pf-cabinet answers, with the layout.
    let implemented: Vec<&str> = (pf_checks::IMPLEMENTED.iter().copied())
        .chain([pf_cabinet::solve::PANEL])
        .collect();
    let mut required = unverified(&design, &implemented).map_err(BuildError::Aspect)?;
    required.extend(pf_checks::requirements(&design, &nodes).map_err(BuildError::Aspect)?);
    required.sort_by_key(|finding| {
        let stated = finding.id.split_once(':').map_or("", |(_, stated)| stated);
        let (module, nth) = stated.rsplit_once('#').unwrap_or((stated, "0"));
        (module.to_owned(), nth.parse::<usize>().unwrap_or(0))
    });
    required.append(&mut findings);
    let mut findings = required;
    // A potential carries one class; two is the first thing a wiring
    // policy could not resolve.
    let (potentials, classes) = potentials(&design, &nodes).map_err(BuildError::Aspect)?;
    findings.extend(classes);
    // Mated housings as products, then the wire in each of their contacts.
    let mates = mates(&design).map_err(BuildError::Aspect)?;
    findings.extend(pf_checks::mating(&design, &mates).map_err(BuildError::Aspect)?);
    findings.extend(pf_checks::contacts(&design, &conductors).map_err(BuildError::Aspect)?);
    // Each harness is read against the formboard beside its sheet. One
    // without a board is not an error: where its wires run is not recorded,
    // and a finding says so.
    let mut harnesses = vec![];
    for harness in pf_harness::harnesses(&design) {
        let sheet = harness.ty.as_deref().unwrap_or_default();
        let file = formboard_name(sheet);
        match layouts.formboards.get(sheet) {
            Some(board) => {
                let (routed, found) = pf_harness::route(&design, &conductors, &harness.path, board)
                    .map_err(|error| BuildError::Formboard(file.clone(), error))?;
                absent(&mut diagnostics, file, &routed.absent);
                harnesses.push(routed);
                findings.extend(found);
            }
            None => findings.extend(pf_harness::unrouted(
                &design,
                &conductors,
                &harness.path,
                &file,
            )),
        }
    }
    let (terminations, stated) = terminations(&design, &conductors).map_err(BuildError::Aspect)?;
    findings.extend(stated);
    let derived = Derived {
        nodes,
        potentials,
        boundaries,
        conductors,
        mates,
        actuations: pf_assemblies::actuations(&design).map_err(BuildError::Aspect)?,
        terminations,
        arrangements,
        harnesses,
        findings,
        diagnostics,
    };
    Ok(Built {
        design,
        layouts,
        derived,
    })
}

/// Connectivity in a state: what is joined with the conditional nets that
/// hold under `assume`, in one domain. With no assumptions, as shipped.
pub fn netlist_under(
    built: &Built,
    domain: &str,
    assume: &pf_assemblies::Assumptions,
) -> Result<Vec<Node>, BuildError> {
    Ok(pf_assemblies::nodes_under(&built.design, assume)
        .map_err(BuildError::Aspect)?
        .into_iter()
        .filter(|node| node.domain == domain)
        .collect())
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

/// Count each instance's part once under its nearest assembly (or the root).
/// Full part metadata is the grouping key, preserving distinct generic specs.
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
    // Termination parts are on the bill of whoever builds the termination,
    // and are no instance. Each says which termination it is, and where it
    // ends up: on the ends of which conductors, at which contact of which
    // component, so a build sheet can say where every one is fitted.
    let port_instance: BTreeMap<&str, &str> = (design.ports.iter())
        .map(|port| (port.id.as_str(), port.instance.as_str()))
        .collect();
    // The one point each conductor end lands on, where it lands on one.
    let mut landing: BTreeMap<String, &str> = BTreeMap::new();
    for conductor in &built.derived.conductors {
        for end in [&conductor.a, &conductor.b] {
            if let [point] = &end.lands[..] {
                landing.insert(
                    format!("{}:{}", conductor.instance, end.name),
                    point.as_str(),
                );
            }
        }
    }
    // By assembly, then by part: each finished end's label and where it is.
    type Fitted = Vec<(String, serde_json::Value)>;
    let mut finished: BTreeMap<&str, BTreeMap<String, Fitted>> = BTreeMap::new();
    for termination in &built.derived.terminations {
        let label = match &termination.at {
            Some(at) => format!("{} at {at}", termination.ends.join(" + ")),
            None => termination.ends.join(" + "),
        };
        let mut conductors: Vec<&str> = (termination.ends.iter())
            .filter_map(|end| port_instance.get(end.as_str()).copied())
            .collect();
        conductors.dedup();
        let mut fitted = serde_json::json!({"ends": termination.ends, "conductors": conductors});
        // A termination made before its ends were landed, a field cable's
        // ferrules, names no contact; where every end lands on the same one,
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
    for assembly in finished.keys() {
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
        .filter(|(_, lines)| !lines.is_empty())
        .collect();
    for assembly in mounted.keys() {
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
                        let length = instances[path].attributes.get("length")?;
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
                })).chain(mounted.get(assembly).into_iter().flatten().map(|line| {
                    let mut item = serde_json::json!({"part": line.part, "quantity": line.at.len(), "mounted": line.at});
                    if !line.lengths.is_empty() {
                        item["lengths"] = serde_json::json!(line.lengths);
                        item["total_length"] = serde_json::json!({"value": line.lengths.iter().sum::<f64>(), "unit": "mm"});
                    }
                    item
                })).collect();
                serde_json::json!({"assembly": assembly, "items": items})
            })
            .collect(),
    )
}

const TEMPLATE: &str = include_str!("../../../viewer/index.html");
const APP: &str = include_str!("../../../viewer/app.js");
const MODEL: &str = include_str!("../../../viewer/model.js");
const UI: &str = include_str!("../../../viewer/ui.js");
const INSPECTOR: &str = include_str!("../../../viewer/inspector.js");
const SCHEMATIC: &str = include_str!("../../../viewer/schematic.js");
const LOOM: &str = include_str!("../../../viewer/loom.js");
const LAYOUT: &str = include_str!("../../../viewer/layout.js");
const PANEL: &str = include_str!("../../../viewer/panel.js");
const VALIDATION: &str = include_str!("../../../viewer/validation.js");
const BOM: &str = include_str!("../../../viewer/bom.js");
const ELK_LICENSE: &str = include_str!("../../../viewer/ELK-LICENSE.md");
const ELK: &str = include_str!("../../../viewer/elk.bundled.js");

/// Inline data as inert JSON, escaping HTML raw-text terminators. No network
/// access or file fetches are needed when the generated page opens from disk.
pub fn render_html(design: &Built) -> Result<String, serde_json::Error> {
    render_html_against(design, None)
}

fn inline_json(value: &impl serde::Serialize) -> Result<String, serde_json::Error> {
    Ok(serde_json::to_string(value)?
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029"))
}

pub fn render_html_against(
    design: &Built,
    previous: Option<&Built>,
) -> Result<String, serde_json::Error> {
    // Replace template tokens in a single pass: authored token-like text must
    // never be interpreted as a second template substitution.
    let json = inline_json(design)?;
    let comparison = inline_json(&previous)?;
    let replacements = [
        ("__PF_DESIGN_JSON__", json.as_str()),
        ("__PF_PREVIOUS_JSON__", comparison.as_str()),
        ("__PF_ELK_JS__", ELK),
        ("__PF_ELK_LICENSE__", ELK_LICENSE),
        ("__PF_MODEL_JS__", MODEL),
        ("__PF_UI_JS__", UI),
        ("__PF_INSPECTOR_JS__", INSPECTOR),
        ("__PF_SCHEMATIC_JS__", SCHEMATIC),
        ("__PF_LOOM_JS__", LOOM),
        ("__PF_PANEL_JS__", PANEL),
        ("__PF_LAYOUT_JS__", LAYOUT),
        ("__PF_BOM_JS__", BOM),
        ("__PF_VALIDATION_JS__", VALIDATION),
        ("__PF_APP_JS__", APP),
    ];
    Ok(TEMPLATE
        .split_inclusive('\n')
        .map(|line| {
            for (token, value) in replacements {
                if line.contains(token) {
                    return line.replacen(token, value, 1);
                }
            }
            line.to_owned()
        })
        .collect())
}
