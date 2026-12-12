//! What a project can use, read from the code: each library, its files, and
//! the types each file defines, with their kind and the first line of their
//! doc. `pf library` prints it.
//!
//! A file is evaluated the way a `load()` would evaluate it, and each public
//! name is read for what it is: a constructor that can describe itself
//! (`describe = True`, as every `ComponentType` and `CableType` constructor
//! can) is a component, a conductor or a cable; a `Module(...)` is a module;
//! an `interface(...)` an interface; a `Termination(...)` type a
//! termination; a record with a `kind` a part; a function that makes types,
//! `makes(CABLE, din_cable)`, a function under the type its types are
//! under, with its parameters and its docstring's example as its usage;
//! any other public
//! function with a doc is a function a sheet calls. A sheet in a library,
//! one that declares `config` or `io`, is itself a module.
//! Anything else, a helper with no doc or a table, is not listed.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use starlark::docs::{DocFunction, DocItem, DocMember, DocString};
use starlark::syntax::ast::{AssignTargetP, AstLiteral, AstStmt, Expr, ParameterP, Stmt};
use starlark::syntax::{AstModule, Dialect};
use std::collections::BTreeMap;

use starlark::values::dict::DictRef;
use starlark::values::{OwnedFrozenValue, ValueLike};

use crate::build::Build;
use crate::interfaces::InterfaceValue;
use crate::modules::ModuleCallable;
use crate::terminations::TerminationType;
use crate::{absolute, docs, library_roots, module_docstring, standard_root};
use crate::{EvalError, EvaluateOptions, ModuleRoots, Store};

/// What a library type is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "LibraryTypeKind")]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Component,
    Conductor,
    Cable,
    Module,
    Interface,
    Part,
    Termination,
    Function,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Component => "component",
            Kind::Conductor => "conductor",
            Kind::Cable => "cable",
            Kind::Module => "module",
            Kind::Interface => "interface",
            Kind::Part => "part",
            Kind::Termination => "termination",
            Kind::Function => "function",
        }
    }
}

/// One type a file defines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "LibraryType")]
pub struct Defined {
    pub name: String,
    pub kind: Kind,
    /// The first line of its doc; none when it has no doc.
    pub doc: Option<String>,
    /// The line of its file that defines it, counted from 1; none for a
    /// sheet, which is the whole file.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub line: Option<u32>,
    /// What a design that uses it calls it: a component's or a cable's
    /// type name, `hardware.IC4`, or a module's sheet, `@hardware/X.star`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub id: Option<String>,
    /// What a constructor says it makes: its type record and the aspects
    /// each part it makes carries, as `describe = True` returns them. A
    /// part, `Part(...)`, is its own `part` aspect, with no type record.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub record: Option<serde_json::Value>,
    /// The functions that made it, the most general first: the helper or
    /// generic its constructor was made by, then a helper that called that
    /// one. The types one function made are listed together; a library
    /// writes nothing for it (`made_by()`). Empty for a type stated at a
    /// file's top level.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    #[ts(optional, as = "Option<_>")]
    pub made_by: Vec<Generic>,
    /// How a sheet uses it, written from what it evaluated to: its
    /// `load(...)` line and one call passing exactly what it requires
    /// (see [`crate::usage`]); a function's, the example its docstring
    /// gives. None for what a sheet does not call.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub usage: Option<String>,
    /// A sheet in the library's `tests/` that uses it, as a sheet loads
    /// it: a module's worked example.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub example: Option<String>,
}

/// A function that made library types.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "LibraryGeneric")]
pub struct Generic {
    pub name: String,
    /// The file its body is in, as a sheet loads it: `@parts/abb.star`.
    pub file: String,
    /// The line of that file that defines it, counted from 1; none for a
    /// function defined inside another.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub line: Option<u32>,
}

/// One file of a library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "LibraryFile")]
pub struct File {
    /// Its path inside the library.
    pub path: String,
    pub defines: Vec<Defined>,
    /// Why it could not be read, when it could not.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<String>,
    /// The line of this file the error is at, counted from 1, when it is
    /// at one: the call that wrote what was refused, not a line of the
    /// library it called.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub line: Option<u32>,
    /// The choices it exports, `CHIP_0603 = Choice("chip size", "0603")`:
    /// each one's text and the name a sheet passes, for a usage to write.
    #[serde(skip)]
    #[ts(skip)]
    pub choices: Vec<(String, String)>,
    /// Every name it exports, whatever it is: a usage loads a net class
    /// such as `Pe` from where it is.
    #[serde(skip)]
    #[ts(skip)]
    pub names: Vec<String>,
}

/// One library: `@pf`, a named one from `pathfinder.json`, or the
/// project's own `//lib`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Library {
    pub name: String,
    /// Where it is on this machine: what `pf library` prints, and nothing
    /// a page or a build carries.
    #[serde(skip)]
    pub root: PathBuf,
    pub files: Vec<File>,
}

/// Every library a project in `project` can load from, in the order a
/// reader looks for them: `@pf`, the named libraries, then `//lib`.
///
/// Read once and kept ([`crate::cache`]) with every file the reading
/// looked at: asked again, the libraries are read back as long as each of
/// those files holds what it held, and read again from their sources once
/// any changed, was made or went.
pub fn libraries(project: &Path) -> Result<Vec<Library>, EvalError> {
    let project = absolute(project);
    kept(b"libraries", &project, || read_libraries(&project))
}

/// Evaluate without the JSON cache when the caller records the dependencies
/// of a compiled database of its own.
pub fn read_libraries(project: &Path) -> Result<Vec<Library>, EvalError> {
    let (store, named) = store(project)?;
    let mut found = vec![("@pf".to_owned(), standard_root()?)];
    found.extend(
        named
            .into_iter()
            .map(|(name, root)| (format!("@{name}"), root)),
    );
    let own = project.join("lib");
    if crate::cache::is_dir(&own) {
        found.push(("//lib".to_owned(), own));
    }
    Ok(found
        .into_iter()
        .map(|(name, root)| library_at(&store, name, root))
        .collect())
}

/// The types one function made: those the functions `made_by` names made,
/// as `made_by()` recorded them for one of its types, outermost first, each
/// `{"name": ..., "file": ...}`. Read from the files those functions are in,
/// as a sheet at `origin` loads them, so a build can name a sibling of a
/// type the sheet uses, a longer lead. Empty for a type no function made.
pub fn siblings(origin: &Path, made_by: &serde_json::Value) -> Result<Vec<Defined>, EvalError> {
    let chain: Vec<(String, String)> = (made_by.as_array().into_iter().flatten())
        .filter_map(|f| {
            Some((
                f["name"].as_str()?.to_owned(),
                f["file"].as_str()?.to_owned(),
            ))
        })
        .collect();
    if chain.is_empty() {
        return Ok(vec![]);
    }
    let origin = absolute(origin);
    let roots = ModuleRoots {
        project_root: origin.parent().unwrap_or(&origin).to_owned(),
        std_root: standard_root()?,
        libraries: library_roots(&origin, &EvaluateOptions::default())?,
    };
    let build =
        Build::new("library", "library").map_err(|e| EvalError::new("library", e.to_string()))?;
    let store = Store::new(build, roots, Default::default(), &origin.to_string_lossy())?;
    // The functions as the catalogue records them: the most general first.
    let wanted: Vec<(String, String)> = chain.iter().rev().cloned().collect();
    let mut files: Vec<&str> = chain.iter().map(|(_, file)| file.as_str()).collect();
    files.dedup();
    let mut found = vec![];
    for file in files {
        let path = (store.roots.resolve_from_any_root(file, &origin))
            .map_err(|e| EvalError::new(file, e.to_string()))?;
        let root = path.parent().unwrap_or(&path).to_owned();
        found.extend(read(&store, &root, &path).defines.into_iter().filter(|d| {
            let made: Vec<(String, String)> = (d.made_by.iter())
                .map(|g| (g.name.clone(), g.file.clone()))
                .collect();
            made == wanted
        }));
    }
    Ok(found)
}

/// The one library whose directory is `root`, read as a project that uses
/// it reads it: by the name its own `pathfinder.json` gives it, as
/// `{"libraries": {"pf-library": "."}}` in the library's directory.
pub fn library(root: &Path) -> Result<Library, EvalError> {
    let root = absolute(root);
    let mut one = kept(b"library", &root, || read_library(&root).map(|l| vec![l]))?;
    Ok(one.remove(0))
}

fn read_library(root: &Path) -> Result<Library, EvalError> {
    let root = root.to_owned();
    let (store, named) = store(&root)?;
    let same = |path: &Path| path.canonicalize().ok() == root.canonicalize().ok();
    let name = (named.iter())
        .find(|(_, path)| same(path))
        .map(|(name, _)| format!("@{name}"))
        .ok_or_else(|| {
            EvalError::new(
                root.display().to_string(),
                "no pathfinder.json names this directory as a library: a library names \
                 itself in its own, {\"libraries\": {\"<name>\": \".\"}}",
            )
        })?;
    Ok(library_at(&store, name, root))
}

/// The library `which` names, as a project in `project` loads it: by its
/// name, `parts` or `@parts`, `@pf`, or `//lib`, the project's own; or,
/// where the project loads none by that name, the library whose directory
/// `which` is, by the name its own `pathfinder.json` gives it. Where it is
/// neither, the error lists what the project loads.
pub fn named(project: &Path, which: &str) -> Result<Library, EvalError> {
    let loaded = libraries(project)?;
    let key = which.trim_end_matches('/');
    let wanted = |name: &str| name == key || name.strip_prefix('@') == Some(key);
    if let Some(library) = loaded.iter().position(|l| wanted(&l.name)) {
        return Ok(loaded.into_iter().nth(library).expect("found above"));
    }
    let dir = Path::new(which);
    let names: Vec<&str> = loaded.iter().map(|l| l.name.as_str()).collect();
    if !crate::cache::is_dir(dir) {
        return Err(EvalError::new(
            which,
            format!(
                "the project in {} loads no library by that name, and it is no directory: it loads {}",
                absolute(project).display(),
                names.join(", ")
            ),
        ));
    }
    library(dir).map_err(|e| {
        let example = (names.iter()).find(|n| **n != "@pf").unwrap_or(&"@pf");
        EvalError::new(
            e.diagnostic.at.clone(),
            format!(
                "{}; the project here loads {}: name one, as `pf library check {example}`",
                e.diagnostic.message,
                names.join(", "),
            ),
        )
    })
}

/// Libraries as `read` reads them for the project in `project`, or as a
/// reading of the same project kept them, while every file that reading
/// looked at still holds what it held. Kept by the roots a project in
/// `project` reads from, so a library moved elsewhere, or another
/// standard library (`PF_STD`), is read anew.
fn kept(
    what: &[u8],
    project: &Path,
    read: impl FnOnce() -> Result<Vec<Library>, EvalError>,
) -> Result<Vec<Library>, EvalError> {
    use crate::cache::{self, Key, Reads};
    /// What a reading keeps beside its libraries: their roots, and what
    /// each file exported for usages, which the libraries' JSON leaves out.
    #[derive(Serialize, Deserialize)]
    struct Kept {
        reads: Reads,
        libraries: Vec<Library>,
        roots: Vec<PathBuf>,
        exports: Vec<Vec<Exports>>,
    }
    /// A file's choices and the names it exports.
    type Exports = (Vec<(String, String)>, Vec<String>);
    let roots = (
        standard_root()?,
        library_roots(&project.join("_"), &EvaluateOptions::default())?,
    );
    let key = Key::new(&[
        b"catalogue",
        what,
        project.to_string_lossy().as_bytes(),
        format!("{roots:?}").as_bytes(),
    ]);
    let read_back = crate::timing::span("libraries read back");
    if let Some(kept) = (cache::get("catalogue", &key))
        .and_then(|bytes| serde_json::from_slice::<Kept>(&bytes).ok())
        .filter(|kept| kept.reads.hold())
    {
        let mut libraries = kept.libraries;
        for ((library, root), exports) in libraries.iter_mut().zip(kept.roots).zip(kept.exports) {
            library.root = root;
            for (file, (choices, names)) in library.files.iter_mut().zip(exports) {
                file.choices = choices;
                file.names = names;
            }
        }
        return Ok(libraries);
    }
    drop(read_back);
    let _span = crate::timing::span("libraries read");
    let (libraries, reads) = cache::recording(read);
    let libraries = libraries?;
    let kept = Kept {
        reads,
        roots: libraries.iter().map(|l| l.root.clone()).collect(),
        exports: (libraries.iter())
            .map(|l| {
                (l.files.iter())
                    .map(|f| (f.choices.clone(), f.names.clone()))
                    .collect()
            })
            .collect(),
        libraries,
    };
    if let Ok(bytes) = serde_json::to_vec(&kept) {
        cache::put("catalogue", &key, &bytes);
    }
    Ok(kept.libraries)
}

/// A store that loads files as a project in `project` would, and the
/// libraries that project names.
fn store(project: &Path) -> Result<(Store, BTreeMap<String, PathBuf>), EvalError> {
    let named = library_roots(&project.join("_"), &EvaluateOptions::default())?;
    let roots = ModuleRoots {
        project_root: project.to_owned(),
        std_root: standard_root()?,
        libraries: named.clone(),
    };
    let build =
        Build::new("library", "library").map_err(|e| EvalError::new("library", e.to_string()))?;
    Ok((
        Store::new(build, roots, Default::default(), "library")?,
        named,
    ))
}

fn library_at(store: &Store, name: String, root: PathBuf) -> Library {
    let mut library = Library {
        files: files(&root)
            .into_iter()
            .map(|path| {
                let mut file = read(store, &root, &path);
                // A sheet in a library is used by its label.
                for defined in
                    (file.defines.iter_mut()).filter(|d| d.kind == Kind::Module && d.id.is_none())
                {
                    if name != "//lib"
                        && path
                            .file_stem()
                            .is_some_and(|stem| stem.to_string_lossy() == defined.name)
                    {
                        defined.id = Some(format!("{name}/{}", file.path));
                    }
                }
                file
            })
            .collect(),
        name,
        root,
    };
    usages(&mut library);
    library
}

/// Each type's usage, written from its record, and, for a module, the
/// sheet in the library's `tests/` that uses it. The interfaces a module's
/// io takes are loaded from where this library defines them.
fn usages(library: &mut Library) {
    let mut loads = crate::usage::Loads::default();
    for file in &library.files {
        let label = format!("{}/{}", library.name, file.path);
        for name in &file.names {
            loads.names.entry(name.clone()).or_insert(label.clone());
        }
        for (text, name) in &file.choices {
            loads
                .choices
                .entry(text.clone())
                .or_insert((label.clone(), name.clone()));
        }
    }
    let tests: Vec<(String, String)> = (crate::cache::list(library.root.join(TESTS)).into_iter())
        .flatten()
        .filter(|path| path.extension().is_some_and(|e| e == "star"))
        .filter_map(|path| {
            let label = format!(
                "{}/{TESTS}/{}",
                library.name,
                path.file_name()?.to_string_lossy()
            );
            Some((label, crate::cache::read_to_string(&path).ok()?))
        })
        .collect();
    for file in &mut library.files {
        let label = format!("{}/{}", library.name, file.path);
        for defined in &mut file.defines {
            if defined.usage.is_some() {
                continue;
            }
            defined.usage = match defined.kind {
                Kind::Function => (defined.record.as_ref()).and_then(|r| {
                    let maker = &r["maker"];
                    let name = &defined.name;
                    let call = maker["example"].as_str().map(str::to_owned).or_else(|| {
                        maker["signature"]
                            .as_str()
                            .map(|args| format!("{name}({args})"))
                    })?;
                    Some(format!("load(\"{label}\", \"{name}\")\n{call}"))
                }),
                _ => crate::usage::usage(&label, defined, &loads),
            };
            if defined.kind == Kind::Module {
                // A sheet is used by its label; one a file exports, by the
                // name a test loads from that file.
                let uses = |source: &String| match (&defined.id, defined.line) {
                    (Some(id), None) => source.contains(&format!("\"{id}\"")),
                    _ => {
                        source.contains(&format!("\"{label}\""))
                            && source.contains(&format!("\"{}\"", defined.name))
                    }
                };
                let mut found: Vec<&String> = (tests.iter())
                    .filter(|(_, source)| uses(source))
                    .map(|(test, _)| test)
                    .collect();
                found.sort();
                defined.example = found.first().map(|test| (*test).clone());
            }
        }
    }
}

/// The directory of a library whose sheets are designs that test it, not
/// types it offers: `pf library check` builds them, and the listing leaves
/// them out.
pub const TESTS: &str = "tests";

/// Every `.star` file under `root`, sorted, but its tests and the layout
/// sheets beside a module's sheet: a layout sheet names its sheet's parts
/// and is read with it, never alone. One with no sheet beside it is read,
/// and fails where it names what nothing gives it.
fn files(root: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    let mut pending = vec![root.to_owned()];
    let tests = root.join(TESTS);
    // Build output changes when we publish the catalogue itself.
    let output = root.join("out");
    let git = root.join(".git");
    while let Some(dir) = pending.pop() {
        let Ok(entries) = crate::cache::list(&dir) else {
            continue;
        };
        for path in entries {
            if path == tests || path == output || path == git {
                continue;
            }
            if crate::cache::is_dir(&path) {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "star")
                && !(crate::layout::schematic_of(&path))
                    .is_some_and(|sheet| crate::cache::is_file(&sheet))
            {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The first line of a doc, its summary: the first paragraph on one line,
/// or none for a doc that says nothing.
fn first_line(doc: &str) -> Option<String> {
    let summary: Vec<&str> = (doc.lines().map(str::trim))
        .skip_while(|line| line.is_empty())
        .take_while(|line| !line.is_empty())
        .collect();
    (!summary.is_empty()).then(|| summary.join(" "))
}

fn read(store: &Store, root: &Path, path: &Path) -> File {
    let relative = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned();
    let failed = |error: String| File {
        path: relative.clone(),
        defines: vec![],
        error: Some(error),
        line: None,
        choices: vec![],
        names: vec![],
    };
    // Where an evaluation stopped, named as the project names files: a
    // line of this file, or else the place, said in the message.
    let stopped = |error: EvalError| {
        let mut diagnostic = error.diagnostic;
        diagnostic.name_files(&store.roots);
        diagnostic.name_loads(&store.roots);
        let label = store.roots.label(path);
        let line = (diagnostic.at.strip_prefix(&label))
            .and_then(|rest| rest.strip_prefix(':'))
            .and_then(|rest| rest.split(':').next())
            .and_then(|line| line.parse().ok());
        let message = match line {
            Some(_) => diagnostic.message,
            None if diagnostic.at == label || diagnostic.at.is_empty() => diagnostic.message,
            None => format!("{} (at {})", diagnostic.message, diagnostic.at),
        };
        File {
            line,
            ..failed(message)
        }
    };
    let source = match crate::cache::read_to_string(path) {
        Ok(source) => source,
        Err(error) => return failed(error.to_string()),
    };
    let ast = match AstModule::parse(&path.to_string_lossy(), source, &Dialect::Standard) {
        Ok(ast) => ast,
        Err(error) => return stopped(EvalError::starlark(error, &path.to_string_lossy())),
    };
    // A sheet is a module type of its own, used as Module("@lib/sheet.star").
    if declares(&ast) {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        return File {
            path: relative.clone(),
            defines: vec![Defined {
                name: stem.into_owned(),
                kind: Kind::Module,
                doc: module_docstring(&ast).as_deref().and_then(first_line),
                line: None,
                id: None,
                record: Some(sheet_record(store, path)),
                made_by: vec![],
                usage: None,
                example: None,
            }],
            error: None,
            line: None,
            choices: vec![],
            names: vec![],
        };
    }
    let above = docs::assigned(&ast);
    let module = match store.load_library(path, &relative) {
        Ok(module) => module,
        Err(error) => return stopped(error),
    };
    let mut defines = vec![];
    let mut choices = vec![];
    let mut names: Vec<String> = module
        .names()
        .map(|n| n.as_str().to_owned())
        .filter(|n| !n.starts_with('_'))
        .collect();
    names.sort();
    // A name the file only loaded is the other file's, not this one's.
    let own: Vec<(&String, u32)> = (names.iter())
        .filter_map(|n| assigned_at(&ast, n).map(|line| (n, line)))
        .collect();
    let exported: Vec<String> = own.iter().map(|(name, _)| (*name).clone()).collect();
    for (name, line) in own {
        let Ok(value) = module.get(name) else {
            continue;
        };
        let written = above.get(name.as_str()).and_then(|doc| first_line(doc));
        let choice = (value.value().to_json_value().ok())
            .filter(|choice| choice["pf"] == "choice")
            .and_then(|choice| Some(choice["text"].as_str()?.to_owned()));
        if let Some(text) = choice {
            choices.push((text, name.clone()));
            continue;
        }
        if let Some((kind, doc)) = classify(&value) {
            if kind == Kind::Function && doc.is_none() && written.is_none() {
                continue;
            }
            defines.push(Defined {
                name: name.clone(),
                kind,
                doc: doc.or(written),
                line: Some(line),
                id: None,
                // A part is its own record: what each one is, as the bill
                // carries it.
                record: match kind {
                    Kind::Function => match value.value().documentation() {
                        DocItem::Member(DocMember::Function(doc)) => Some(serde_json::json!({
                            "maker": function_doc(&doc, Some((&ast, name))),
                        })),
                        _ => None,
                    },
                    Kind::Part => (value.value().to_json_value().ok())
                        .map(|part| serde_json::json!({"aspects": {"part": part}})),
                    // A module a file exports: the sheet it makes, and what
                    // that sheet takes.
                    Kind::Module => (value.value().downcast_ref::<ModuleCallable>())
                        .map(|module| sheet_record(store, &module.path)),
                    _ => None,
                },
                made_by: vec![],
                usage: None,
                example: None,
            });
        }
    }
    // A constructor is a component, a conductor or a cable by what it says
    // it makes, and its doc is its type's.
    let constructors: Vec<&str> = (defines.iter())
        .filter(|d| d.kind == Kind::Component)
        .map(|d| d.name.as_str())
        .collect();
    let mut said = described(store, path, &constructors);
    // A function that makes types says so when asked, and gives the
    // function whose doc and parameters the listing shows.
    let makers: Vec<&str> = (said.iter())
        .filter(|(_, described)| described["pf"] == "maker")
        .map(|(name, _)| name.as_str())
        .collect();
    let functions = functions(store, path, &makers);
    let examples = def_docstrings(&ast);
    let mut defs = Defs::default();
    defines.retain_mut(|defined| {
        if defined.kind != Kind::Component {
            return true;
        }
        let Some(described) = said.get_mut(&defined.name) else {
            return false;
        };
        if described["pf"] == "maker" {
            let function = functions.get(&defined.name).cloned().unwrap_or_default();
            let mut lineage = described["lineage"].clone();
            if let Some(names) = lineage.as_array_mut() {
                names.push(defined.name.clone().into());
            }
            defined.kind = Kind::Function;
            defined.doc = (function["doc"].as_str())
                .and_then(first_line)
                .or(defined.doc.take());
            defined.record = Some(serde_json::json!({
                "type": {"parent": described["parent"], "lineage": lineage},
                "maker": {
                    "kinds": described["kinds"],
                    "example": examples.get(&defined.name).and_then(|doc| example(doc)),
                    "doc": function["doc"],
                    "parameters": function["parameters"],
                },
            }));
            return true;
        }
        // A cable's type record carries the function that made it too, for a
        // build; the listing says it once, as its maker.
        if let Some(ty) = described.get_mut("type").and_then(|t| t.as_object_mut()) {
            ty.remove("made_by");
        }
        if let Some(made) = described.as_object_mut().and_then(|d| d.remove("made_by")) {
            let made: Vec<(String, String)> = (made.as_array().into_iter().flatten())
                .filter_map(|f| {
                    Some((
                        f["name"].as_str()?.to_owned(),
                        f["file"].as_str()?.to_owned(),
                    ))
                })
                .collect();
            defined.made_by = (made.into_iter().rev())
                .map(|(name, file)| Generic {
                    line: defs.line(store, &file, &name),
                    name,
                    file,
                })
                .collect();
        }
        let cable = (described.as_object_mut())
            .and_then(|d| d.remove("makes"))
            .is_some_and(|m| m == "cable");
        let by = described["type"]["by"].as_str();
        defined.kind = if cable {
            Kind::Cable
        } else if matches!(by, Some("conductor" | "pipe")) {
            Kind::Conductor
        } else {
            Kind::Component
        };
        defined.doc = described["type"]["doc"]
            .as_str()
            .and_then(first_line)
            .or(defined.doc.take());
        defined.id = (described["name"].as_str())
            .or(described["type"]["name"].as_str())
            .map(str::to_owned);
        defined.record = Some(described.clone());
        true
    });
    if exported.iter().any(|name| name == "catalogue_variants") {
        if let Err(message) = variants(store, path, &mut defines) {
            return failed(format!("catalogue_variants: {message}"));
        }
    }
    File {
        path: relative,
        defines,
        error: None,
        line: None,
        choices,
        names: exported,
    }
}

/// A family enumerates its own combinations at catalogue build time only.
/// Each part has an exact number, a type id and a reference to a shared
/// pin map and drawing. The factory takes (name, mpn, **connections).
fn variants(store: &Store, path: &Path, defines: &mut Vec<Defined>) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Family {
        factory: String,
        family: String,
        profiles: BTreeMap<String, serde_json::Value>,
        variants: Vec<Variant>,
    }
    #[derive(Deserialize)]
    struct Variant {
        id: String,
        profile: String,
        part: serde_json::Value,
    }
    let label = store.roots.label(path);
    let source =
        format!("load({label:?}, \"catalogue_variants\")\nlisting = catalogue_variants()\n");
    let snippet = store.roots.project_root.join("_pf_library_variants.star");
    let module = store
        .evaluate_library_source(&snippet, source, "pf library")
        .map_err(|e| e.diagnostic.message)?;
    let listing = module.get("listing").map_err(|e| e.to_string())?;
    let family: Family =
        serde_json::from_value(listing.value().to_json_value().map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let factory = family.factory;
    let maker = defines
        .iter_mut()
        .find(|d| d.name == factory && d.kind == Kind::Function)
        .ok_or_else(|| format!("{factory} must be a documented public function in this file"))?;
    let line = maker.line;
    let generic = Generic {
        name: factory.clone(),
        file: label.clone(),
        line,
    };
    let mut names = std::collections::BTreeSet::new();
    let mut numbers = std::collections::BTreeSet::new();
    let mut rows = vec![];
    for Variant { id, profile, part } in family.variants {
        let mpn = part["mpn"]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or("missing mpn")?;
        if !names.insert(id.clone()) || !numbers.insert(mpn.to_owned()) {
            return Err(format!("duplicate variant {id} or part number {mpn}"));
        }
        let profile_type = family
            .profiles
            .get(&profile)
            .and_then(|v| v.get("type"))
            .ok_or_else(|| format!("{mpn}: missing profile {profile}"))?;
        let mut lineage = profile_type["lineage"].clone();
        if let Some(last) = lineage.as_array_mut().and_then(|v| v.last_mut()) {
            *last = id.clone().into();
        }
        let usage = format!("load({label:?}, {factory:?})\n{factory}(\"J1\", {mpn:?})");
        rows.push(Defined {
            name: id.rsplit('.').next().unwrap().to_owned(), kind:Kind::Component,
            doc:Some(format!("{} · {profile}", family.family)), line, id:Some(id.clone()),
            made_by:vec![generic.clone()], usage:Some(usage), example:None,
            record:Some(serde_json::json!({
                "variant":{"family":family.family, "factory":factory,"profile":profile},
                "type":{"name":id,"lineage":lineage,"parent":profile_type["parent"],"datasheet":part["datasheet"]},
                "aspects":{"part":part}
            })),
        });
    }
    maker.record.as_mut().ok_or("missing factory record")?["profiles"] =
        serde_json::json!(family.profiles);
    defines.extend(rows);
    Ok(())
}

/// The line each function is defined at, by the file its body is in, read
/// once a file.
#[derive(Default)]
struct Defs(BTreeMap<String, Option<AstModule>>);

impl Defs {
    fn line(&mut self, store: &Store, file: &str, name: &str) -> Option<u32> {
        let ast = self.0.entry(file.to_owned()).or_insert_with(|| {
            let roots = &store.roots;
            let path = if let Some(rest) = file.strip_prefix("@pf/") {
                roots.std_root.join(rest)
            } else if let Some((name, rest)) =
                file.strip_prefix('@').and_then(|f| f.split_once('/'))
            {
                roots.libraries.get(name)?.join(rest)
            } else {
                roots.project_root.join(file)
            };
            let source = crate::cache::read_to_string(&path).ok()?;
            AstModule::parse(file, source, &Dialect::Standard).ok()
        });
        assigned_at(ast.as_ref()?, name)
    }
}

/// A single definition can be the root of the syntax tree itself.
fn statements(ast: &AstModule) -> &[AstStmt] {
    match &ast.statement().node {
        Stmt::Statements(stmts) => stmts,
        _ => std::slice::from_ref(ast.statement()),
    }
}

/// Whether a file declares `config` or `io` at its top level: a sheet.
fn declares(ast: &AstModule) -> bool {
    let stmts = statements(ast);
    stmts.iter().any(|stmt| match &stmt.node {
        Stmt::Assign(assign) => match &assign.rhs.node {
            Expr::Call(callee, _) => matches!(&callee.node,
                Expr::Identifier(name) if name.node.ident == "config" || name.node.ident == "io"),
            _ => false,
        },
        _ => false,
    })
}

/// A module's sheet as the project names it, and what it takes.
fn sheet_record(store: &Store, sheet: &Path) -> serde_json::Value {
    let parameters = (crate::cache::read_to_string(sheet).ok())
        .and_then(|source| AstModule::parse("sheet", source, &Dialect::Standard).ok())
        .map(|ast| parameters(&ast))
        .unwrap_or_default();
    serde_json::json!({ "sheet": store.label(sheet), "parameters": parameters })
}

/// What a sheet takes, as it declares it at its top level: each `config`
/// and `io` by its name, `config` or `io`, what it is written to take (its
/// arguments as the sheet writes them), the condition it is declared under
/// where it is `io(T) if flag else None`, and the doc above it.
fn parameters(ast: &AstModule) -> Vec<serde_json::Value> {
    let stmts = statements(ast);
    let docs = docs::assigned(ast);
    let text = |span| ast.file_span(span).source_span().to_owned();
    let mut found = vec![];
    for stmt in stmts.iter() {
        let Stmt::Assign(assign) = &stmt.node else {
            continue;
        };
        let AssignTargetP::Identifier(name) = &assign.lhs.node else {
            continue;
        };
        let (call, when) = match &assign.rhs.node {
            Expr::If(branches) => (&branches.1, Some(text(branches.0.span))),
            _ => (&assign.rhs, None),
        };
        let Expr::Call(callee, args) = &call.node else {
            continue;
        };
        let Expr::Identifier(what) = &callee.node else {
            continue;
        };
        if what.node.ident != "config" && what.node.ident != "io" {
            continue;
        }
        let takes: Vec<String> = (args.args.iter()).map(|a| text(a.span)).collect();
        let mut parameter = serde_json::json!({
            "name": name.node.ident,
            "declared": what.node.ident,
            "takes": takes.join(", "),
        });
        if let Some(when) = when {
            parameter["when"] = when.into();
        }
        if let Some(doc) = docs.get(&name.node.ident) {
            parameter["doc"] = doc.split_whitespace().collect::<Vec<_>>().join(" ").into();
        }
        found.push(parameter);
    }
    found
}

/// The line, counted from 1, where a file first assigns or defines `name`
/// at its top level; none when it does not.
fn assigned_at(ast: &AstModule, name: &str) -> Option<u32> {
    let stmts = statements(ast);
    stmts
        .iter()
        .find(|stmt| match &stmt.node {
            Stmt::Assign(assign) => {
                let mut found = false;
                assign
                    .lhs
                    .visit_lvalue(|ident| found |= ident.ident == name);
                found
            }
            Stmt::Def(def) => def.name.ident == name,
            _ => false,
        })
        .map(|stmt| ast.file_span(stmt.span).resolve_span().begin.line as u32 + 1)
}

/// What a value is, as a library type, and the first line of its own doc.
fn classify(value: &OwnedFrozenValue) -> Option<(Kind, Option<String>)> {
    let live = value.value();
    if let Some(module) = live.downcast_ref::<ModuleCallable>() {
        let doc = crate::cache::read_to_string(&module.path)
            .ok()
            .and_then(|source| AstModule::parse("sheet", source, &Dialect::Standard).ok())
            .and_then(|ast| module_docstring(&ast))
            .as_deref()
            .and_then(first_line);
        return Some((Kind::Module, doc));
    }
    if live.downcast_ref::<InterfaceValue>().is_some() {
        return Some((Kind::Interface, None));
    }
    if let Some(termination) = live.downcast_ref::<TerminationType>() {
        let doc = (termination.doc.as_deref())
            .or_else(|| {
                termination
                    .parts
                    .first()
                    .and_then(|p| p.get("spec"))
                    .and_then(|s| s.as_str())
            })
            .and_then(first_line);
        return Some((Kind::Termination, doc));
    }
    if let DocItem::Member(DocMember::Function(function)) = live.documentation() {
        // A type constructor describes itself; any other function with a
        // doc is one a sheet calls, a helper without one is not listed.
        if function.find_param_with_name("describe").is_some() {
            return Some((Kind::Component, None));
        }
        let doc = function.docs.as_ref().and_then(|d| first_line(&d.summary));
        return Some((Kind::Function, doc));
    }
    let record = live.to_json_value().ok()?;
    let object = record.as_object()?;
    (object.get("kind").is_some_and(|k| k.is_string()) && !object.contains_key("pf")).then(|| {
        let doc = object
            .get("doc")
            .and_then(|d| d.as_str())
            .and_then(first_line);
        (Kind::Part, doc)
    })
}

/// What each type constructor a file defines says it makes, by name:
/// evaluated as a small file beside the project that loads them and calls
/// each with `describe = True`, which makes nothing.
fn described(store: &Store, path: &Path, names: &[&str]) -> BTreeMap<String, serde_json::Value> {
    if names.is_empty() {
        return BTreeMap::new();
    }
    let label = store.roots.label(path);
    let aliases: Vec<String> = (names.iter().enumerate())
        .map(|(i, name)| format!("_{i} = {name:?}"))
        .collect();
    let calls: Vec<String> = (names.iter().enumerate())
        .map(|(i, name)| format!("{name:?}: _{i}(None, describe = True)"))
        .collect();
    let source = format!(
        "load({label:?}, {})\ndescribed = {{{}}}\n",
        aliases.join(", "),
        calls.join(", ")
    );
    let snippet = store.roots.project_root.join("_pf_library_describe.star");
    let Ok(module) = store.evaluate_library_source(&snippet, source, "pf library") else {
        return BTreeMap::new();
    };
    module
        .get("described")
        .ok()
        .and_then(|value| value.value().to_json_value().ok())
        .and_then(|json| serde_json::from_value(json).ok())
        .unwrap_or_default()
}

/// The docstring of each function a file defines at its top level, by
/// name, as written: a type-making function's usage is its example.
fn def_docstrings(ast: &AstModule) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let stmts = statements(ast);
    for stmt in stmts {
        let Stmt::Def(def) = &stmt.node else {
            continue;
        };
        let first = match &def.body.node {
            Stmt::Statements(body) => body.first(),
            _ => Some(&*def.body),
        };
        if let Some(Stmt::Expression(expr)) = first.map(|s| &s.node) {
            if let Expr::Literal(AstLiteral::String(text)) = &expr.node {
                found.insert(def.name.ident.clone(), text.node.clone());
            }
        }
    }
    found
}

/// The code of a docstring's `Examples:` section, its first block: what a
/// function's usage is. None where the docstring gives none.
fn example(doc: &str) -> Option<String> {
    let after = doc.split("Examples:").nth(1)?;
    let block = after.split("```").nth(1)?;
    let code = block.strip_prefix("python").unwrap_or(block);
    let lines: Vec<&str> = code.lines().collect();
    // As the docstring indents it, less the indent all its lines share.
    let indent = (lines.iter())
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()?;
    let code: Vec<&str> = (lines.iter())
        .map(|l| l.get(indent..).unwrap_or("").trim_end())
        .collect();
    let code = code.join("\n").trim().to_owned();
    (!code.is_empty()).then_some(code)
}

/// The function each `makes(...)` a file defines wraps, by name: its doc
/// and its parameters, each with its doc and default, as its docstring
/// states them. Evaluated as `described` is, asking each for its function.
fn functions(store: &Store, path: &Path, names: &[&str]) -> BTreeMap<String, serde_json::Value> {
    let mut found = BTreeMap::new();
    if names.is_empty() {
        return found;
    }
    let label = store.roots.label(path);
    let aliases: Vec<String> = (names.iter().enumerate())
        .map(|(i, name)| format!("_{i} = {name:?}"))
        .collect();
    let calls: Vec<String> = (names.iter().enumerate())
        .map(|(i, name)| format!("{name:?}: _{i}(None, describe = \"function\")"))
        .collect();
    let source = format!(
        "load({label:?}, {})\nfunctions = {{{}}}\n",
        aliases.join(", "),
        calls.join(", ")
    );
    let snippet = store.roots.project_root.join("_pf_library_functions.star");
    let Ok(module) = store.evaluate_library_source(&snippet, source, "pf library") else {
        return found;
    };
    let Ok(functions) = module.get("functions") else {
        return found;
    };
    let Some(dict) = DictRef::from_value(functions.value()) else {
        return found;
    };
    for (name, function) in dict.iter() {
        let (Some(name), DocItem::Member(DocMember::Function(doc))) =
            (name.unpack_str(), function.documentation())
        else {
            continue;
        };
        found.insert(name.to_owned(), function_doc(&doc, None));
    }
    found
}

/// Keep the call syntax alongside the parameter table. A positional rest
/// argument, a keyword-only marker and a keyword rest argument differ.
fn function_doc(doc: &DocFunction, source: Option<(&AstModule, &str)>) -> serde_json::Value {
    let said = |docs: &Option<DocString>| {
        docs.as_ref().map(|d| match &d.details {
            Some(details) => format!("{}\n\n{details}", d.summary),
            None => d.summary.clone(),
        })
    };
    let p = &doc.params;
    let mut parameters: Vec<_> = p
        .pos_only
        .iter()
        .chain(&p.pos_or_named)
        .chain(&p.args)
        .chain(&p.named_only)
        .chain(&p.kwargs)
        .map(|param| {
            serde_json::json!({
                "name": param.name,
                "doc": said(&param.docs).map(|s| s.replace("\n\n", " ")),
                "default": param.default_value,
            })
        })
        .collect();
    // Starlark normalizes *items to *args and evaluates default expressions.
    // Read the original spelling, including keyword-only markers, from the AST.
    let signature = source.and_then(|(ast, name)| {
        let stmts = statements(ast);
        let def = stmts.iter().find_map(|s| match &s.node {
            Stmt::Def(d) if d.name.node.ident == name => Some(d),
            _ => None,
        })?;
        let text = |span| ast.file_span(span).source_span().to_owned();
        for (row, param) in parameters
            .iter_mut()
            .zip(def.params.iter().filter(|p| p.node.ident().is_some()))
        {
            match &param.node {
                ParameterP::Args(..) | ParameterP::KwArgs(..) => {
                    row["name"] = text(param.span).into()
                }
                ParameterP::Normal(_, _, Some(value)) => row["default"] = text(value.span).into(),
                _ => {}
            }
        }
        Some(
            def.params
                .iter()
                .map(|p| text(p.span))
                .collect::<Vec<_>>()
                .join(", "),
        )
    });
    // The doc's own text, without the parameters it lists apart.
    let doc_text = said(&doc.docs).map(|text| {
        text.split("\nArgs:")
            .next()
            .unwrap_or_default()
            .trim_end()
            .to_owned()
    });
    serde_json::json!({"doc": doc_text, "parameters": parameters, "signature": signature})
}
