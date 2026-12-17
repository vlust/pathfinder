//! What a build reads beside the sheets: each assembly's layout or
//! formboard, a board's KiCad file, the parts a layout names, wiring locks,
//! and attribute values from outside the source. Which file a sheet may have is decided by its
//! kind, in [`AssemblyCrate::of`].
use std::collections::BTreeMap;

use pf_aspects::{aspect, Assembly, AssemblyKind};
use pf_cabinet::{Layout, LayoutError};
use pf_eval::{cache, Diagnostic};
use pf_harness::{Formboard, FormboardError};
use pf_ir::Design;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::BuildError;

/// What a build read that is not in the design, by the module type each
/// file lies beside: a harness sheet's formboard, and the layout of any
/// other assembly's sheet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
pub struct Layouts {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub formboards: BTreeMap<String, Formboard>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub placements: BTreeMap<String, Layout>,
    /// The library parts the layouts name, as their libraries defined them
    /// when the build read them: a rail, a duct, an end bracket. Kept with
    /// the build, so a saved one bills and draws the same parts.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub parts: BTreeMap<String, Value>,
    /// The wiring each sheet's assemblies were built with, as `pf lock`
    /// wrote it: input, like a layout, so a saved build is held to it too.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub locks: BTreeMap<String, pf_wiring::Lock>,
    /// Attribute values from outside the source, by the file they came from:
    /// a measured length, a parameter database. Kept with the build.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub inputs: BTreeMap<String, Input>,
    /// The placement hints beside each sheet that has them: the flow its
    /// Schematic is arranged in ([`crate::flow`]). Input, like a layout.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub flows: BTreeMap<String, crate::flow::Flow>,
    /// The text of the KiCad board each board sheet has
    /// ([`pf_board::layout_file`]), as `pcb layout` and whoever placed and
    /// routed it left it. Input, like a layout: a saved build reads the same
    /// copper and the same embedded models again.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub boards: BTreeMap<String, String>,
    /// Each solid's front view, by its file, each with the frame it was
    /// seen in: a part type's, or a library part's that is mounting
    /// hardware, a rail, a duct, an end bracket. The visible edges of its
    /// maker's model and its silhouette, seen as the part stands on its
    /// carrier ([`pf_scene::front`]). Input, like a layout: what the model
    /// was when the build read it, so a saved build draws the same outline.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub views: BTreeMap<String, Vec<SolidView>>,
    /// The same solids' models as triangles, by [`pf_aspects::Solid::key`],
    /// which a rack's scene stands them in. Read with the build and not
    /// kept with it: a saved build draws them as boxes, and its scene says
    /// so.
    #[serde(skip)]
    #[ts(skip)]
    pub models: BTreeMap<String, pf_scene::Model>,
    /// Each made part whose model is older than the file it is made from,
    /// as the build found the files. Input, like the views.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub behind: Vec<Behind>,
    /// The other types the function that made each lead the design uses
    /// makes, by the lead's type: what a build names where a lead its part
    /// fixes does not reach. Input, like the parts the layouts name: as
    /// their libraries defined them when the build read them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub variants: BTreeMap<String, Vec<Variant>>,
}

/// A type the function that made a lead makes: what a sheet calls it, and
/// its part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Variant {
    pub name: String,
    pub part: Value,
}

/// One file of attribute values from outside the source: what supplied them,
/// and the values, by instance path and attribute name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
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
/// derived, takes the input's value, recorded as input. A path names an
/// instance, or a connection by its id. One the design does not have is a
/// warning, since one file may serve several configurations.
pub(crate) fn apply_inputs(
    design: &mut Design,
    inputs: &BTreeMap<String, Input>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<(String, String, String)> {
    let mut disagree = vec![];
    for (file, input) in inputs {
        for (path, values) in &input.values {
            // An instance by its path, or a connection by its id.
            let found = match design.instances.iter_mut().find(|i| i.path == *path) {
                Some(i) => Some((&mut i.attributes, &mut i.provenance)),
                None => (design.connections.iter_mut())
                    .find(|c| c.id == *path)
                    .map(|c| (&mut c.attributes, &mut c.provenance)),
            };
            let Some((attributes, provenance)) = found else {
                absent(
                    diagnostics,
                    file.clone(),
                    &[format!("{path} is not in this build")],
                );
                continue;
            };
            for (attribute, value) in values {
                let authored =
                    attributes.contains_key(attribute) && !provenance.contains_key(attribute);
                if authored {
                    if attributes[attribute] != *value {
                        disagree.push((path.clone(), attribute.clone(), format!(
                            "{attribute} is {} in the source and {} in {} ({file}); the source's stands",
                            attributes[attribute], value, input.source)));
                    }
                    continue;
                }
                attributes.insert(attribute.clone(), value.clone());
                provenance.insert(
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
            && self.flows.is_empty()
            && self.boards.is_empty()
            && self.views.is_empty()
            && self.behind.is_empty()
    }
}

/// The crate that turns an assembly of one kind into what a workshop needs.
/// [`AssemblyCrate::of`] is the one table that says which kind each takes;
/// neither crate decides for itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssemblyCrate {
    /// `pf-harness`: a harness on its formboard.
    Harness,
    /// `pf-cabinet`: a cabinet on its panel.
    Cabinet,
    /// `pf-cabinet`'s `rack`: a 19-inch rack, from the elevation its sheet
    /// states, each plate in it laid out as a cabinet's.
    Rack,
    /// `pf-system`: a system's top level, as bodies and parts joined by
    /// runs.
    System,
    /// `pf-board`: a printed circuit board, from the KiCad board `pcb`
    /// made for it.
    Board,
}

impl AssemblyCrate {
    /// Which crate builds an assembly of `kind`, if any does yet.
    pub fn of(kind: AssemblyKind) -> Option<Self> {
        match kind {
            AssemblyKind::Harness => Some(Self::Harness),
            AssemblyKind::Cabinet => Some(Self::Cabinet),
            AssemblyKind::Rack => Some(Self::Rack),
            AssemblyKind::System => Some(Self::System),
            AssemblyKind::Board => Some(Self::Board),
            // A skid has no crate and no layout yet.
            _ => None,
        }
    }

    /// The file it reads beside an assembly's sheet, if it reads one. A
    /// board's is not beside the sheet but in its package
    /// ([`pf_board::layout_file`]).
    pub fn file_suffix(self) -> Option<&'static str> {
        match self {
            Self::Harness => Some(pf_harness::FILE_SUFFIX),
            Self::Cabinet => Some(pf_cabinet::FILE_SUFFIX),
            Self::Rack | Self::System | Self::Board => None,
        }
    }
}

/// The files a build reads beside a sheet, by their suffix: what a watch
/// has to watch besides the sheets.
pub const READS: [&str; 4] = [
    pf_harness::FILE_SUFFIX,
    pf_cabinet::FILE_SUFFIX,
    crate::flow::FILE_SUFFIX,
    ".kicad_pcb",
];

/// The kind a module states, if it states one.
pub(crate) fn kind_of(instance: &pf_ir::Instance) -> Option<AssemblyKind> {
    aspect::<Assembly>(instance, "assembly")
        .ok()
        .flatten()
        .map(|a| a.kind)
}

/// The assemblies `which` takes, in path order.
pub fn taken(design: &Design, which: AssemblyCrate) -> Vec<&pf_ir::Instance> {
    let mut found: Vec<_> = (design.instances.iter())
        .filter(|i| kind_of(i).and_then(AssemblyCrate::of) == Some(which))
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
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

/// A sheet can build several locations. A cabinet within the plant
/// has its own plant.CAB.layout.json and plant.CAB.wiring.lock.json.
/// Repeated instances of that plant still use the same files.
pub(crate) fn layout_sheet(instance: &pf_ir::Instance) -> String {
    let sheet = instance.ty.as_deref().unwrap_or_default();
    match instance
        .aspects
        .get("pf.location")
        .and_then(serde_json::Value::as_str)
    {
        Some(local) => beside(sheet, &format!(".{local}.star")),
        None => sheet.to_owned(),
    }
}

/// Read the layout file beside each sheet that has one: a formboard for a
/// sheet built as a harness, a layout for a cabinet. A sheet without one is
/// not an error; a file beside a sheet whose kind no crate lays out that way
/// is.
pub fn layouts(evaluated: &pf_eval::Evaluation) -> Result<Layouts, BuildError> {
    let mut layouts = Layouts::default();
    let design = &evaluated.design;
    let beside = |instance: &pf_ir::Instance, suffix: &str| {
        let path = evaluated.sheets.get(instance.ty.as_ref()?)?;
        let sheet = layout_sheet(instance);
        let name = beside(
            &std::path::Path::new(&sheet).file_name()?.to_string_lossy(),
            suffix,
        );
        let file = path.with_file_name(name);
        cache::is_file(&file).then_some((sheet, file))
    };
    for module in (design.instances.iter()).filter(|i| i.kind == pf_ir::InstanceKind::Module) {
        let kind = kind_of(module);
        let wanted = kind
            .and_then(AssemblyCrate::of)
            .and_then(AssemblyCrate::file_suffix);
        for suffix in [pf_harness::FILE_SUFFIX, pf_cabinet::FILE_SUFFIX] {
            let Some((sheet, file)) = beside(module, suffix).filter(|_| wanted != Some(suffix))
            else {
                continue;
            };
            let what = match kind {
                Some(kind) => {
                    format!("{sheet} builds a {kind}, and no crate reads a {suffix} for a {kind}")
                }
                None => format!("{sheet} states no kind, so no crate reads a {suffix} beside it"),
            };
            return Err(BuildError::Misplaced(file.display().to_string(), what));
        }
    }
    let read = |file: &std::path::Path| cache::read_to_string(file).map_err(|e| e.to_string());
    for harness in taken(design, AssemblyCrate::Harness) {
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
    for assembly in taken(design, AssemblyCrate::Cabinet) {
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
    // A board's KiCad file, in the package beside its sheet. A board with
    // none builds; it has no layout yet.
    for board in taken(design, AssemblyCrate::Board) {
        let Some((sheet, path)) =
            (board.ty.as_ref()).and_then(|ty| evaluated.sheets.get_key_value(ty))
        else {
            continue;
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let file = path.with_file_name(pf_board::layout_file(&name));
        if !cache::is_file(&file) || layouts.boards.contains_key(sheet) {
            continue;
        }
        let text = read(&file).map_err(|error| {
            BuildError::Board(
                file.display().to_string(),
                pf_board::layout::LayoutError {
                    line: 0,
                    message: error,
                },
            )
        })?;
        layouts.boards.insert(sheet.clone(), text);
    }
    // Any sheet may have hints for its Schematic: whatever its kind, its
    // drawing is derived.
    for module in (design.instances.iter()).filter(|i| i.kind == pf_ir::InstanceKind::Module) {
        let Some((sheet, file)) = beside(module, crate::flow::FILE_SUFFIX) else {
            continue;
        };
        if let std::collections::btree_map::Entry::Vacant(slot) = layouts.flows.entry(sheet.clone())
        {
            let children: std::collections::BTreeSet<&str> = (design.instances.iter())
                .filter(|i| i.parent.as_deref() == Some(module.path.as_str()))
                .map(|i| i.name())
                .collect();
            let name = file.display().to_string();
            let flow = read(&file)
                .and_then(|text| crate::flow::read(&name, &text, &sheet, &children))
                .map_err(BuildError::Flow)?;
            slot.insert(flow);
        }
    }
    // The types made with every lead whose part fixes its length, read where the
    // root sheet reads its libraries.
    let origin = (evaluated.sheets.iter())
        .find(|(ty, _)| !ty.starts_with('@'))
        .map(|(_, file)| file);
    for cable in (design.instances.iter()).filter(|i| {
        (i.aspects.get("part"))
            .is_some_and(|p| pf_aspects::part_is(p, "cable") && p.get("length").is_some())
    }) {
        let Some(ty) = cable.ty.as_deref() else {
            continue;
        };
        let made = design.types.get(ty).and_then(|t| t.get("made_by"));
        let (Some(origin), Some(made)) = (origin, made) else {
            continue;
        };
        if layouts.variants.contains_key(ty) {
            continue;
        }
        let siblings = pf_eval::catalogue::siblings(origin, made).unwrap_or_default();
        let variants = (siblings.into_iter())
            .filter(|d| d.id.as_deref() != Some(ty))
            .filter_map(|d| {
                let part = d.record?.pointer("/aspects/part")?.clone();
                Some(Variant { name: d.name, part })
            })
            .collect();
        layouts.variants.insert(ty.to_owned(), variants);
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
pub(crate) fn absent(diagnostics: &mut Vec<Diagnostic>, file: String, messages: &[String]) {
    diagnostics.extend(messages.iter().map(|message| Diagnostic {
        level: pf_eval::Level::Warning,
        at: file.clone(),
        message: message.clone(),
    }));
}

/// A model's front view, and the frame it was seen in: a solid's file is
/// stated with one frame in one place and another elsewhere, and each is
/// its own view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct SolidView {
    pub right: [f64; 3],
    pub up: [f64; 3],
    /// The model point at the part's origin, in mm.
    pub origin: [f64; 3],
    /// How much of the model it draws: `fine`, `calm` or `coarse`.
    pub detail: String,
    /// Not flattened: serde buffers a flattened field, and the exact
    /// numbers the workspace keeps do not read back from the buffer.
    pub view: pf_scene::FrontView,
}

/// A solid as a design states it: what states it, and the file a made
/// part is made from, where it is one.
type Stated = (pf_aspects::Solid, String, Option<String>);

/// A made part whose model is older than the file it is made from: made
/// again from its source, it would not be the model drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Behind {
    /// What states it: a part type, or a library part's designation.
    pub part: String,
    /// Its model and its source, as `load()` names them.
    pub model: String,
    pub source: String,
}

/// Every solid `value` states anywhere in it, with what states it: a part
/// type's `solid` aspect, or a `solid` a library's `Part` record carries,
/// a rail, a duct, an end bracket, a rack's panel.
fn stated_solids(value: &Value, by: &str, into: &mut Vec<Stated>) {
    match value {
        Value::Object(fields) => {
            let by = (fields.get("designation").or(fields.get("mpn")))
                .and_then(Value::as_str)
                .filter(|_| fields.contains_key("kind"))
                .unwrap_or(by);
            if let Some(solid) = fields.get("solid").filter(|s| s.get("file").is_some()) {
                if let Ok(solid) = pf_aspects::Solid::try_from(solid) {
                    let made = (fields.get("made"))
                        .and_then(|m| m.get("source"))
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                    into.push((solid, by.to_owned(), made));
                }
            }
            for (key, inner) in fields {
                if key != "solid" {
                    stated_solids(inner, by, into);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| stated_solids(item, by, into)),
        _ => {}
    }
}

/// The front view of every solid `design` and `parts` state, by its file,
/// from the model it names, found as `load()` would find it from `origin`;
/// where `models` is asked for, the model itself as triangles, by
/// [`pf_aspects::Solid::key`]; and each model that could not be read or
/// seen, as a warning at its file. What states such a solid is drawn as
/// its box.
///
/// A model is read and projected once per file and placing, and what that
/// gave is kept ([`pf_eval::cache`]), keyed by the file's bytes: a check
/// that names the same models again reads them back, and only a model
/// changed since is read again. Those not kept are seen side by side.
#[allow(clippy::type_complexity)]
pub(crate) fn views(
    design: &Design,
    parts: &BTreeMap<String, Value>,
    roots: &pf_eval::ModuleRoots,
    origin: &std::path::Path,
    models: bool,
) -> (
    BTreeMap<String, Vec<SolidView>>,
    BTreeMap<String, pf_scene::Model>,
    Vec<Behind>,
    Vec<Diagnostic>,
) {
    use rayon::prelude::*;
    let mut stated = vec![];
    for instance in &design.instances {
        let by = instance.ty.as_deref().unwrap_or(&instance.path);
        for value in instance.aspects.values() {
            stated_solids(value, by, &mut stated);
        }
        // A part type's own solid is an aspect of the instance.
        if let Ok(Some(solid)) = aspect::<pf_aspects::Solid>(instance, "solid") {
            let made = (instance.aspects.get("part"))
                .and_then(|p| p.get("made"))
                .and_then(|m| m.get("source"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            stated.push((solid, by.to_owned(), made));
        }
    }
    for (name, part) in parts {
        stated_solids(part, name, &mut stated);
    }
    let mut done = std::collections::BTreeSet::new();
    stated.retain(|(solid, _, _)| done.insert(solid.key()));
    // Each solid's model, seen in its frame, side by side; then said in
    // the order the design states them.
    let seen: Vec<_> = stated
        .par_iter()
        .map(|(solid, by, _)| {
            cache::recording(|| {
                let path = roots
                    .resolve(&solid.file, origin)
                    .map_err(|error| format!("{by} names a solid that is not found: {error}"))?;
                let view = see(solid, &path, models).map_err(|error| {
                    format!(
                        "{by}'s solid is not drawn, and what states it is drawn as a box: {error}"
                    )
                });
                Ok(view)
            })
        })
        .collect();
    let mut views: BTreeMap<String, Vec<SolidView>> = BTreeMap::new();
    let mut read = BTreeMap::new();
    let mut unread = vec![];
    let mut behind = vec![];
    for ((solid, by, made), (seen, reads)) in stated.into_iter().zip(seen) {
        reads.include();
        // A made part's model has to be as new as its source. Two files
        // a checkout writes together are a moment apart, not older.
        if let Some(source) = &made {
            let modified = |label: &str| {
                let path = roots.resolve(label, origin).ok()?;
                cache::modified(&path)
            };
            if let (Some(model), Some(made_from)) = (modified(&solid.file), modified(source)) {
                if made_from
                    .duration_since(model)
                    .is_ok_and(|d| d.as_secs_f64() > 2.0)
                {
                    behind.push(Behind {
                        part: by.clone(),
                        model: solid.file.clone(),
                        source: source.clone(),
                    });
                }
            }
        }
        let warn = |message: String| Diagnostic {
            level: pf_eval::Level::Warning,
            at: solid.file.clone(),
            message,
        };
        match seen {
            Ok(Ok((view, model))) => {
                views
                    .entry(solid.file.clone())
                    .or_default()
                    .push(SolidView {
                        right: solid.right,
                        up: solid.up,
                        origin: solid.origin,
                        detail: solid.detail.clone(),
                        view,
                    });
                if let Some(model) = model {
                    read.insert(solid.key(), model);
                }
            }
            Ok(Err(error)) | Err(error) => unread.push(warn(error)),
        }
    }
    (views, read, behind, unread)
}

/// What a solid's model shows from the front in the solid's frame, and,
/// where `model` is asked for, the model; or why it shows nothing. Kept
/// by the model file's bytes and the frame, and, in a process that builds
/// again and again, held in memory as well.
fn see(
    solid: &pf_aspects::Solid,
    path: &std::path::Path,
    model: bool,
) -> Result<(pf_scene::FrontView, Option<pf_scene::Model>), String> {
    use pf_eval::cache::Key;
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    type Held<T> = OnceLock<Mutex<HashMap<String, T>>>;
    static VIEWS: Held<Result<pf_scene::FrontView, String>> = OnceLock::new();
    static MODELS: Held<Result<pf_scene::Model, String>> = OnceLock::new();
    let (bytes, digest) = cache::read_hashed(path).map_err(|e| e.to_string())?;
    let placing: Vec<u8> = (solid.placing().iter())
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let view_key = Key::new(&[
        b"front",
        digest.as_bytes(),
        &placing,
        solid.detail.as_bytes(),
    ]);
    let model_key = Key::new(&[b"model", digest.as_bytes()]);
    fn held<T: Clone>(shelf: &'static Held<T>, key: &Key) -> Option<T> {
        let shelf = shelf.get_or_init(Default::default);
        shelf.lock().ok().and_then(|m| m.get(&key.hex()).cloned())
    }
    fn hold<T>(shelf: &'static Held<T>, key: &Key, value: T) {
        let shelf = shelf.get_or_init(Default::default);
        if let Ok(mut held) = shelf.lock() {
            held.insert(key.hex(), value);
        }
    }
    use pf_eval::timing::{skipped, span};
    let kept_view = held(&VIEWS, &view_key).or_else(|| {
        let kept = cache::get("views", &view_key)?;
        let view: Result<pf_scene::FrontView, String> = serde_json::from_slice(&kept).ok()?;
        hold(&VIEWS, &view_key, view.clone());
        Some(view)
    });
    let kept_model = || {
        held(&MODELS, &model_key).or_else(|| {
            let kept = cache::get("models", &model_key)?;
            let model = match kept.split_first()? {
                (0, error) => Err(String::from_utf8(error.to_vec()).ok()?),
                (_, model) => Ok(pf_scene::Model::from_bytes(model)?),
            };
            hold(&MODELS, &model_key, model.clone());
            Some(model)
        })
    };
    // The model, read from its file only where nothing kept it.
    let read = || {
        if let Some(model) = kept_model() {
            skipped("model read");
            return model;
        }
        {
            let _span = span("model read");
            let model = pf_scene::read_model(&solid.file, &bytes);
            let kept = match &model {
                Ok(model) => [&[1u8][..], &model.to_bytes()].concat(),
                Err(error) => [&[0u8][..], error.as_bytes()].concat(),
            };
            cache::put("models", &model_key, &kept);
            hold(&MODELS, &model_key, model.clone());
            model
        }
    };
    let view = match kept_view {
        Some(view) => {
            skipped("front view");
            view
        }
        None => {
            let view = read().and_then(|model| {
                let _span = span("front view");
                let detail = pf_scene::Detail::named(&solid.detail).unwrap_or_default();
                pf_scene::front(&model, &solid.placing(), &detail)
                    .ok_or_else(|| "the model has no faces".to_owned())
            });
            if let Ok(kept) = serde_json::to_vec(&view) {
                cache::put("views", &view_key, &kept);
            }
            hold(&VIEWS, &view_key, view.clone());
            view
        }
    }?;
    let model = match model {
        true => Some(read()?),
        false => None,
    };
    Ok((view, model))
}
