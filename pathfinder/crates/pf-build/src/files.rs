//! What a build reads beside the sheets: each assembly's layout or
//! formboard, a board's KiCad file, the parts a layout names, wiring locks,
//! and attribute values from outside the source. Which file a sheet may have is decided by its
//! kind, in [`AssemblyCrate::of`].
use std::collections::BTreeMap;

use pf_aspects::{aspect, Assembly, AssemblyKind};
use pf_cabinet::{Layout, LayoutError};
use pf_eval::Diagnostic;
use pf_harness::{Formboard, FormboardError};
use pf_ir::Design;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::BuildError;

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
    /// The placement hints beside each sheet that has them: the flow its
    /// Schematic is arranged in ([`crate::flow`]). Input, like a layout.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub flows: BTreeMap<String, crate::flow::Flow>,
    /// The text of the KiCad board each board sheet has
    /// ([`pf_board::layout_file`]), as `pcb layout` and whoever placed and
    /// routed it left it. Input, like a layout: a saved build reads the same
    /// copper and the same embedded models again.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub boards: BTreeMap<String, String>,
    /// Each part type's front view, by the type, for the types whose parts
    /// state a `solid`: the visible edges of its maker's model, seen as the
    /// part stands on its carrier ([`pf_scene::front`]). Input, like a
    /// layout: what the model was when the build read it, so a saved build
    /// draws the same outline.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub views: BTreeMap<String, pf_scene::FrontView>,
    /// The same types' models as triangles, which a rack's scene stands
    /// them in. Read with the build and not kept with it: a saved build
    /// draws them as boxes, and its scene says so.
    #[serde(skip)]
    pub models: BTreeMap<String, pf_scene::Model>,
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

/// Read the layout file beside each sheet that has one: a formboard for a
/// sheet built as a harness, a layout for a cabinet. A sheet without one is
/// not an error; a file beside a sheet whose kind no crate lays out that way
/// is.
pub fn layouts(evaluated: &pf_eval::Evaluation) -> Result<Layouts, BuildError> {
    let mut layouts = Layouts::default();
    let design = &evaluated.design;
    let beside = |instance: &pf_ir::Instance, suffix: &str| {
        let (sheet, path) = evaluated.sheets.get_key_value(instance.ty.as_ref()?)?;
        let name = beside(&path.file_name()?.to_string_lossy(), suffix);
        let file = path.with_file_name(name);
        file.is_file().then(|| (sheet.clone(), file))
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
    let read = |file: &std::path::Path| std::fs::read_to_string(file).map_err(|e| e.to_string());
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
        if !file.is_file() || layouts.boards.contains_key(sheet) {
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

/// The front view of each type of `design` whose parts state a solid, by the
/// type, from the model the solid names, found as `load()` would find it
/// from `origin`; the model itself as triangles, by the type; and each
/// model that could not be read or seen, as a warning at its file. A part
/// of such a type is drawn as its box.
///
/// A model is read and projected once per file, as it is on disk, and
/// placing: `pf watch` builds again on every change, and a model that did
/// not change is not read again.
#[allow(clippy::type_complexity)]
pub(crate) fn views(
    design: &Design,
    roots: &pf_eval::ModuleRoots,
    origin: &std::path::Path,
) -> (
    BTreeMap<String, pf_scene::FrontView>,
    BTreeMap<String, pf_scene::Model>,
    Vec<Diagnostic>,
) {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    type Seen = Result<(pf_scene::FrontView, pf_scene::Model), String>;
    static READ: OnceLock<Mutex<HashMap<String, Seen>>> = OnceLock::new();
    let read = READ.get_or_init(Default::default);
    let mut views = BTreeMap::new();
    let mut models = BTreeMap::new();
    let mut unread = vec![];
    let mut done = std::collections::BTreeSet::new();
    for instance in &design.instances {
        let Some(ty) = instance.ty.as_deref() else {
            continue;
        };
        if !done.insert(ty) {
            continue;
        }
        let Ok(Some(solid)) = aspect::<pf_aspects::Solid>(instance, "solid") else {
            continue;
        };
        let warn = |message: String| Diagnostic {
            level: pf_eval::Level::Warning,
            at: solid.file.clone(),
            message,
        };
        let path = match roots.resolve(&solid.file, origin) {
            Ok(path) => path,
            Err(error) => {
                unread.push(warn(format!(
                    "{ty} names a solid that is not found: {error}"
                )));
                continue;
            }
        };
        let stamp = std::fs::metadata(&path)
            .map(|m| format!("{:?} {}", m.modified().ok(), m.len()))
            .unwrap_or_default();
        let key = format!("{} {stamp} {:?}", path.display(), solid.placing());
        let cached = read.lock().ok().and_then(|cache| cache.get(&key).cloned());
        let seen = cached.unwrap_or_else(|| {
            let seen = std::fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|step| pf_scene::tessellate(&step))
                .and_then(|model| {
                    let view = pf_scene::front(&model, &solid.placing())
                        .ok_or_else(|| "the model has no faces".to_owned())?;
                    Ok((view, model))
                });
            if let Ok(mut cache) = read.lock() {
                cache.insert(key, seen.clone());
            }
            seen
        });
        match seen {
            Ok((view, model)) => {
                views.insert(ty.to_owned(), view);
                models.insert(ty.to_owned(), model);
            }
            Err(error) => unread.push(warn(format!(
                "{ty}'s solid is not drawn, and its parts are drawn as boxes: {error}"
            ))),
        }
    }
    (views, models, unread)
}
