//! Starlark modules evaluated into the kernel's three records. Each hardware
//! instantiation has a fresh heap; owned arguments and IO handles cross
//! instance boundaries.
//!
//! # Naming
//!
//! A net, interface instance, io or config assigned to a top-level variable
//! takes that variable's name; an explicit name wins; an interface instance
//! prefixes its generated child nets with its own name; a net with no name
//! from either source is an error, and so is a duplicate name in one module.
//! The name is read from the statement itself, `x = call(...)` at the top
//! level, so a net made inside a function or a loop takes an explicit name.
//! A component or module instantiation takes an explicit `name`, because its
//! children need their paths when it is created.
//!
//! # Io
//!
//! A module's io field is a net. If the parent passes one, the field is that
//! net; if not, the module creates one, owned by the parent and named after
//! the child and the field (`plant/net:CAB-1.x10.loop_p`), because the parent
//! is what joins it to anything outside. The root owns its own. What a module
//! declared its io as, by interface name and whether it may be left unbound,
//! is recorded beside the nets under `pf.io`; that is all of interface typing
//! that reaches the design.
//!
//! A port given nothing gets a fresh single-port net. `NotConnected()` marks
//! a port left open on purpose, recorded under `pf.not_connected`.
//!
//! # What a sheet can call
//!
//! The evaluator's own builtins are few, and each documents itself on hover:
//! `net`, `interface`, `array`, `conforms`, `io`, `config`, `Module`,
//! `Interface`, `Component`, `aspect`, `NotConnected`, `File`, `check`,
//! `warn`, `error`, and the units a quantity is written in (`mm`, `kohm`,
//! `nF`, `V`, `percent`: [`units`]). Everything
//! else is the standard library, `@pf/...`, whose prelude gives every sheet
//! `Net`, `Line`, the kinds, `Presentation`, `require` and `Part`. Every
//! public name of both carries a doc comment with its parameters and an
//! example, and a test holds them to it ([`docs`]).
//!
//! # Two sheets
//!
//! A sheet is two files. The schematic, `cabinet.star`, makes the parts that
//! have ports and the nets, and puts each port on its net: it alone says
//! what is connected, so it can make the whole net list. Its layout sheet
//! beside it, `cabinet.layout.star`, says how that is built and connects
//! nothing: the conductors, cables and tubes between the ports a net joins,
//! the terminations on their ends, the panel and enclosure, the policies,
//! the kind call, what the outside reaches (`expose`) and where a lead lands
//! (`land`). Stated in a schematic, each of these stops at its line and
//! names the layout sheet. The layout sheet is evaluated in the schematic's
//! scope once for each instance, right after it; what it can call and see
//! is [`layout`]'s.
//!
//! # Loading
//!
//! A path is resolved like this: `parts/Probe.star` from the directory of
//! the file that names it; `//lib/x.star` from the root sheet's directory;
//! `@pf/x.star` from the standard library the binary carries ([`standard`]); `@name/x.star` from the library
//! of that name in the nearest `pathfinder.json` above the root sheet,
//! `{"libraries": {"hardware": "libraries/hardware"}}`, relative to the
//! manifest, or a commit of a git repository that is fetched once into a
//! cache ([`sources`]). `pf` is reserved. Cycles and paths that
//! escape the project and standard roots are refused. An embedder can set
//! the roots and libraries with [`EvaluateOptions`].
//!
//! `load()` imports functions, types and values. A loaded file is evaluated
//! once per build; it may make a `Module(...)` constructor but cannot make
//! hardware at load time. A helper called from a sheet records what it makes
//! under the calling instance, and a relative `Module(...)` path resolves
//! where the constructor was made.
//!
//! # Documentation
//!
//! A module's documentation is its leading string literal, exactly as in
//! Starlark and Python, and every instance of the sheet carries it through
//! its type; a component's is its type's `doc`. Nothing else becomes
//! documentation: not comments, not a later string, not a loaded library's
//! docstring. Continuation lines lose their common indentation, blank lines
//! separate paragraphs, and an empty doc is an error. Wording for one
//! instance belongs in its `purpose`.
//!
//! # Errors
//!
//! An evaluation error names its file and span; a failure inside a library
//! is reported at the line of the sheet that made the call, and an aspect
//! its owner refuses once the design exists at the line that stated it. A
//! warning (`warn`) is kept with the build. [`evaluate`] reads a file and
//! [`evaluate_source`] a string with dependencies resolved from its name;
//! both return an [`Evaluation`]: the design, the warnings, and the file each
//! module type came from. The root instance is named after its file, and a
//! module's type is its sheet's path from the project root, or `@pf/...`.

mod build;
pub mod cache;
pub mod catalogue;
pub mod docs;
mod globals;
mod interfaces;
pub mod kicad;
pub mod layout;
mod locations;
mod modules;
pub mod navigation;
pub mod sources;
pub mod standard;
mod terminations;
pub mod timing;
mod units;
mod usage;
pub use units::base_unit;
pub use usage::{ends as usage_ends, makes_spans};
mod values;

use anyhow::{anyhow, ensure};
use build::Build;
use interfaces::{Argument, BundleValue, InterfaceSpec, IoValue, TypeSpec};
use modules::ModuleValue;
use pf_ir::{Attributes, Design};
use serde::{Deserialize, Serialize};
use starlark::{
    any::ProvidesStaticType,
    environment::{FrozenModule, Globals, GlobalsBuilder, Module},
    eval::{Evaluator, FileLoader},
    syntax::{
        ast::{AssignTargetP, AstExpr, AstLiteral, AstStmt, Expr, Stmt},
        AstModule, Dialect,
    },
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path, PathBuf},
};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warning,
}

/// Something a sheet said about itself while it evaluated, and where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Diagnostic {
    pub level: Level,
    pub at: String,
    pub message: String,
}

impl Diagnostic {
    /// Name the file it is at as the project names it, `station/cabinet.star`
    /// or `@hardware/cables.star`, rather than by the path it was read by,
    /// whether a schematic or a layout sheet, the root or a module's. Where
    /// it was raised inside a library, the library's file is named the same
    /// way; inside the standard library it is left out, since std's own
    /// messages are written to the sheet's author.
    fn name_files(&mut self, roots: &ModuleRoots) {
        let named = |at: &str| -> Option<String> {
            // `file:line:column`: the file is what comes before the first
            // `:` that a digit follows.
            let split = (at.char_indices())
                .find(|(i, c)| *c == ':' && at[i + 1..].starts_with(|d: char| d.is_ascii_digit()))
                .map(|(i, _)| i)?;
            let file = absolute(Path::new(&at[..split]));
            cache::is_file(&file).then(|| format!("{}{}", roots.label(&file), &at[split..]))
        };
        if let Some(at) = named(&self.at) {
            self.at = at;
        }
        let raised = " (raised at ";
        if let (Some(start), true) = (self.message.rfind(raised), self.message.ends_with(')')) {
            let inside = &self.message[start + raised.len()..self.message.len() - 1];
            if let Some(at) = named(inside) {
                self.message = if at.starts_with("@pf/") {
                    self.message[..start].to_owned()
                } else {
                    format!("{}{raised}{at})", &self.message[..start])
                };
            }
        }
    }

    /// Where a name the sheet uses and never binds is said to be not found,
    /// and a library the project loads exports it, say which `load` line
    /// brings it in: `Fitted` is in `@pf/components.star`, which a sheet
    /// loads it from like any other file.
    fn name_loads(&mut self, roots: &ModuleRoots) {
        let Some(name) = (self.message.strip_prefix("Variable `"))
            .and_then(|rest| rest.split_once("` not found"))
            .map(|(name, _)| name.to_owned())
        else {
            return;
        };
        let lines = exporting(roots, &name)
            .into_iter()
            .map(|label| format!("load(\"{label}\", \"{name}\")"))
            .collect::<Vec<_>>();
        // A guess at a near name is no help where the name is exported.
        if !lines.is_empty() {
            self.message = format!(
                "Variable `{name}` not found; {} brings it in",
                lines.join(" or ")
            );
        }
    }
}

#[derive(Debug, Clone, Error)]
#[error("{}: {}", diagnostic.at, diagnostic.message)]
pub struct EvalError {
    pub diagnostic: Diagnostic,
}
impl EvalError {
    fn new(at: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            diagnostic: Diagnostic {
                level: Level::Error,
                at: at.into(),
                message: message.into(),
            },
        }
    }
    /// A failure inside a library's module, reported where the sheet
    /// called it: a module checks what it was given, so its `fail` is the
    /// caller's to read at their own line. The module's line it failed at
    /// stays in the message, in place of a helper's it called there.
    fn at_call(self, call: &str) -> Self {
        let Diagnostic { at, message, .. } = self.diagnostic;
        let message = match message.rfind(" (raised at ") {
            Some(start) if message.ends_with(')') => message[..start].to_owned(),
            _ => message,
        };
        Self::new(call, format!("{message} (raised at {at})"))
    }
    fn starlark(error: starlark::Error, filename: &str) -> Self {
        if let starlark::ErrorKind::Other(inner) | starlark::ErrorKind::Native(inner) = error.kind()
        {
            if let Some(error) = inner.downcast_ref::<EvalError>() {
                return error.clone();
            }
        }
        let message = error.without_diagnostic().to_string();
        let Some(span) = error.span() else {
            return Self::new(filename, message);
        };
        // A failure inside a loaded function is the caller's mistake far more
        // often than the library's: report it where this file made the call,
        // and keep where it was raised in the message.
        let caller = error
            .call_stack()
            .frames
            .iter()
            .rev()
            .filter_map(|frame| frame.location.as_ref())
            .find(|location| location.filename() == filename);
        match caller {
            Some(call) if span.filename() != filename => {
                Self::new(call.to_string(), format!("{message} (raised at {span})"))
            }
            _ => Self::new(span.to_string(), message),
        }
    }
}

/// An evaluated design and what its sheets warned about on the way. It reads
/// as the design it carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Evaluation {
    pub design: Design,
    pub diagnostics: Vec<Diagnostic>,
    /// The file each module type was evaluated from, by the type's name. A
    /// tool that keeps a file of its own beside a sheet, a formboard or a
    /// layout, finds it from here.
    pub sheets: BTreeMap<String, PathBuf>,
    /// The layout sheet each module type was built by, by the type's name,
    /// for the types that have one ([`layout`]).
    pub layouts: BTreeMap<String, PathBuf>,
    /// Every instance's path, then every net's id, each in the order the
    /// sheets made them, which the design, ordered by identity, does not
    /// keep: a tool that writes the design out as source lists its nets and
    /// parts as the sheet does.
    pub order: Vec<String>,
    /// Where each instance is written, by its path: the statement in the
    /// sheet of the module it is in that makes it.
    pub written: BTreeMap<String, Written>,
}

/// Lines of a sheet: its file, and the first and last line of a statement,
/// counted from 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Written {
    pub file: PathBuf,
    pub from: u32,
    pub to: u32,
}

impl std::ops::Deref for Evaluation {
    type Target = Design;
    fn deref(&self) -> &Design {
        &self.design
    }
}

/// Resolver roots may be supplied by applications embedding the evaluator.
#[derive(Debug, Clone, Default)]
pub struct EvaluateOptions {
    pub project_root: Option<PathBuf>,
    pub std_root: Option<PathBuf>,
    /// Named shared libraries, overriding the nearest pathfinder.json manifest.
    pub libraries: BTreeMap<String, PathBuf>,
    /// JSON overrides: root config names or root-relative instance/path.config names.
    pub config: Attributes,
}
struct State {
    locations: locations::Locations,
    build: Build,
    diagnostics: Vec<Diagnostic>,
    /// Where a sheet stated each module's aspect, by "instance: aspect", so
    /// that an owner which refuses one after evaluation can say which line.
    aspect_sites: BTreeMap<String, String>,
    sheets: BTreeMap<String, PathBuf>,
    layouts: BTreeMap<String, PathBuf>,
    written: BTreeMap<String, Written>,
}
struct Context {
    path: PathBuf,
    label: String,
    library: bool,
    args: BTreeMap<String, Argument>,
    declared: BTreeSet<String>,
    exports: BTreeMap<String, IoValue>,
    /// Where a top-level statement assigns the result of a call to one
    /// variable, and that variable's name: what naming by assignment reads.
    assignments: BTreeMap<String, String>,
    called_at: String,
    /// What its layout sheet exposes, each with the line that says so.
    exposed: Vec<(build::Exposed, String)>,
}
#[derive(ProvidesStaticType)]
struct Store {
    state: RefCell<State>,
    contexts: RefCell<Vec<Context>>,
    interface_names: RefCell<BTreeMap<String, String>>,
    /// The name each termination type was assigned to, by its key.
    termination_names: RefCell<BTreeMap<String, String>>,
    globals: Globals,
    /// `@pf/prelude.star`, whose names every other file starts with.
    prelude: RefCell<Option<FrozenModule>>,
    /// Loaded files, by path. A file loaded for its definitions makes no
    /// hardware, so one evaluation of it serves every `load()` of a build.
    loaded: RefCell<BTreeMap<PathBuf, FrozenModule>>,
    roots: ModuleRoots,
    config_overrides: RefCell<Attributes>,
}

fn absolute(path: &Path) -> PathBuf {
    let path = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()
            .expect("working directory")
            .join(path)
    };
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                result.pop();
            }
            other => result.push(other.as_os_str()),
        }
    }
    result
}
/// The directory `@pf/` names: the standard library this binary carries,
/// unpacked, or the one `PF_STD` names ([`standard`]).
pub fn standard_root() -> Result<PathBuf, EvalError> {
    standard::root()
}

/// The nearest project manifest, shared by sibling examples in a repository.
pub fn library_manifest(path: &Path) -> Option<PathBuf> {
    absolute(path)
        .parent()?
        .ancestors()
        .map(|parent| parent.join("pathfinder.json"))
        .find(|candidate| cache::is_file(candidate))
}

pub fn library_roots(
    path: &Path,
    options: &EvaluateOptions,
) -> Result<BTreeMap<String, PathBuf>, EvalError> {
    let mut libraries = BTreeMap::new();
    if let Some(manifest) = library_manifest(path) {
        let refused = |refused: sources::Refused| EvalError::new(refused.at, refused.message);
        for (name, source) in sources::named(&manifest).map_err(refused)? {
            // An explicit working copy also avoids fetching the replaced revision.
            if options.libraries.contains_key(&name) {
                continue;
            }
            let root = sources::root(&name, &source, &manifest).map_err(refused)?;
            libraries.insert(name, absolute(&root));
        }
    }
    libraries.extend(
        options
            .libraries
            .iter()
            .map(|(name, root)| (name.clone(), absolute(root))),
    );
    for name in libraries.keys() {
        if name == "pf"
            || name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        {
            return Err(EvalError::new(
                path.display().to_string(),
                format!("invalid or reserved library name {name:?}"),
            ));
        }
    }
    Ok(libraries)
}
pub fn evaluate(path: &Path) -> Result<Evaluation, EvalError> {
    evaluate_with_options(path, &EvaluateOptions::default())
}
pub fn evaluate_with_options(
    path: &Path,
    options: &EvaluateOptions,
) -> Result<Evaluation, EvalError> {
    let source = cache::read_to_string(path).map_err(|e| {
        EvalError::new(
            path.display().to_string(),
            format!("cannot read source: {e}"),
        )
    })?;
    run(&path.to_string_lossy(), &source, options)
}
pub fn evaluate_source(filename: &str, source: &str) -> Result<Evaluation, EvalError> {
    run(filename, source, &EvaluateOptions::default())
}

/// What a file outside Starlark names in a library, as JSON data. A layout
/// file says `"@hardware/phoenix.star:NS_35_7_5_PERF"` for the rail it is
/// built on: a `load()` path and the name the file exports, resolved from
/// `origin`, the sheet the file lies beside, exactly as a `load()` in that
/// sheet would be. A file is evaluated once however many names it gives.
pub fn library_values(
    origin: &Path,
    references: &BTreeSet<String>,
    options: &EvaluateOptions,
) -> Result<BTreeMap<String, serde_json::Value>, EvalError> {
    let origin = absolute(origin);
    let mut values = BTreeMap::new();
    if references.is_empty() {
        return Ok(values);
    }
    let roots = ModuleRoots {
        project_root: absolute(
            options
                .project_root
                .as_deref()
                .unwrap_or_else(|| origin.parent().unwrap_or(&origin)),
        ),
        std_root: absolute(&match &options.std_root {
            Some(root) => root.clone(),
            None => standard_root()?,
        }),
        libraries: library_roots(&origin, options)?,
    };
    let build =
        Build::new("library", "library").map_err(|e| EvalError::new("library", e.to_string()))?;
    let store = Store::new(build, roots, Attributes::new(), &origin.to_string_lossy())?;
    for reference in references {
        let (module, name) = reference.rsplit_once(':').ok_or_else(|| {
            EvalError::new(
                reference,
                "a library reference is a load path and a name, \"@library/file.star:NAME\"",
            )
        })?;
        let path = store
            .roots
            .resolve_from_any_root(module, &origin)
            .map_err(|e| EvalError::new(reference, e.to_string()))?;
        let loaded = store.load_library(&path, reference)?;
        let value = loaded.get(name).map_err(|_| {
            let mut names: Vec<_> = loaded
                .names()
                .map(|n| n.as_str().to_owned())
                .filter(|n| !n.starts_with('_'))
                .collect();
            names.sort();
            EvalError::new(
                reference,
                format!("{module} has no {name:?}; it has {}", names.join(", ")),
            )
        })?;
        // A part's type is its part record, as a sheet's `part_of` reads
        // it: the rail or duct a layout file names.
        let value = if value.value().get_type() == "function" {
            let source = format!(
                "load(\"@pf/components.star\", \"part_of\")\nload({module:?}, _named = {name:?})\n\
                 part = part_of(_named, {reference:?})\n"
            );
            let snippet = store.roots.project_root.join("_pf_library_value.star");
            store
                .evaluate_library_source(&snippet, source, reference)?
                .get("part")
                .map_err(|_| EvalError::new(reference, format!("{name} is no part's type")))?
        } else {
            value
        };
        let json = globals::metadata(value.value(), 0, false)
            .map_err(|e| EvalError::new(reference, format!("{name} is not data: {e}")))?;
        values.insert(reference.clone(), json);
    }
    Ok(values)
}

/// The file whose names every other file starts with, when std has one.
const PRELUDE: &str = "prelude.star";

fn run(filename: &str, source: &str, options: &EvaluateOptions) -> Result<Evaluation, EvalError> {
    let path = absolute(Path::new(filename));
    if layout::is_layout_sheet(&path) {
        return Err(EvalError::new(filename, layout::not_a_sheet(&path)));
    }
    let root = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| EvalError::new(filename, "source needs a valid file name"))?;
    let project_root = absolute(
        options
            .project_root
            .as_deref()
            .unwrap_or_else(|| path.parent().unwrap()),
    );
    let std_root = absolute(&match &options.std_root {
        Some(root) => root.clone(),
        None => standard_root()?,
    });
    let label = path
        .strip_prefix(&project_root)
        .unwrap_or(&path)
        .to_string_lossy()
        .into_owned();
    let build = Build::new(root, &label).map_err(|e| EvalError::new(filename, e.to_string()))?;
    let roots = ModuleRoots {
        project_root,
        std_root,
        libraries: library_roots(&path, options)?,
    };
    // What is said about the sheets leaves here naming each file as the
    // project does, whichever path it was read by.
    let names = roots.clone();
    let evaluated = (|| {
        let store = Store::new(build, roots, options.config.clone(), filename)?;
        store.evaluate_instance(&path, filename, source, BTreeMap::new(), filename)?;
        store.state.borrow_mut().build.close()?;
        if let Some(name) = store.config_overrides.borrow().keys().next() {
            return Err(EvalError::new(
                filename,
                format!("unknown root config or instance config {name:?}"),
            ));
        }
        store.finish(filename)
    })();
    match evaluated {
        Ok(mut evaluation) => {
            for diagnostic in &mut evaluation.diagnostics {
                diagnostic.name_files(&names);
            }
            Ok(evaluation)
        }
        Err(mut error) => {
            error.diagnostic.name_files(&names);
            error.diagnostic.name_loads(&names);
            Err(error)
        }
    }
}

/// Every top-level statement of the form `name = call(...)`, by where the
/// call is. A net, an interface instance, an io or a config made by that call
/// takes `name`; nothing made anywhere else is named for it.
fn assignments(ast: &AstModule) -> BTreeMap<String, String> {
    fn visit(stmt: &AstStmt, ast: &AstModule, out: &mut BTreeMap<String, String>) {
        match &stmt.node {
            Stmt::Statements(stmts) => {
                for stmt in stmts {
                    visit(stmt, ast, out);
                }
            }
            Stmt::Assign(assign) => {
                if let AssignTargetP::Identifier(name) = &assign.lhs.node {
                    calls(&assign.rhs, ast, &name.node.ident, out);
                }
            }
            _ => {}
        }
    }
    /// The call that is the whole value, or each branch of `a if c else b`,
    /// which is how a module declares an io it only sometimes has.
    fn calls(expr: &AstExpr, ast: &AstModule, name: &str, out: &mut BTreeMap<String, String>) {
        match &expr.node {
            Expr::Call(..) => {
                out.insert(ast.file_span(expr.span).to_string(), name.to_owned());
            }
            Expr::If(branches) => {
                calls(&branches.1, ast, name, out);
                calls(&branches.2, ast, name, out);
            }
            _ => {}
        }
    }
    let mut result = BTreeMap::new();
    visit(ast.statement(), ast, &mut result);
    result
}

/// Every name a design can use without loading it, documented: the globals the
/// evaluator runs with, shared so an editor offers exactly what will evaluate.
pub fn globals() -> Globals {
    GlobalsBuilder::standard()
        .with(globals::definitions)
        .with(modules::definitions)
        .with(layout::definitions)
        .with(locations::definitions)
        .with(units::definitions)
        .build()
}

/// A module's documentation is its own leading string literal, exactly as in
/// Starlark and Python. Nothing else in the file is adopted as documentation.
fn module_docstring(ast: &AstModule) -> Option<String> {
    let Stmt::Statements(stmts) = &ast.statement().node else {
        return None;
    };
    match &stmts.first()?.node {
        Stmt::Expression(expr) => match &expr.node {
            Expr::Literal(AstLiteral::String(text)) => clean_doc(&text.node),
            _ => None,
        },
        _ => None,
    }
}

/// Normalize authored prose: drop the common indentation of the continuation
/// lines so an indented triple-quoted string reads as written, and drop
/// surrounding blank lines. Interior blank lines and line breaks are kept.
pub(crate) fn clean_doc(raw: &str) -> Option<String> {
    let mut lines = raw.lines();
    let first = lines.next().unwrap_or_default().trim().to_owned();
    let rest: Vec<&str> = lines.collect();
    let indent = rest
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    let mut out = vec![first];
    for line in rest {
        out.push(if line.len() > indent {
            line[indent..].trim_end().to_owned()
        } else {
            String::new()
        });
    }
    while out.last().is_some_and(|line| line.is_empty()) {
        out.pop();
    }
    while out.first().is_some_and(|line| line.is_empty()) {
        out.remove(0);
    }
    (!out.is_empty()).then(|| out.join("\n"))
}

/// Where module paths point. `load()` and `Module()` resolve through this one
/// definition — in the evaluator and in the editor — so the two cannot
/// disagree about which file a path names.
#[derive(Debug, Clone)]
pub struct ModuleRoots {
    /// What `//` paths are relative to: the directory of the design entry file.
    pub project_root: PathBuf,
    /// The `@pf/` standard library.
    pub std_root: PathBuf,
    /// `@name/` shared libraries from pathfinder.json.
    pub libraries: BTreeMap<String, PathBuf>,
}
impl ModuleRoots {
    /// The roots for a file opened on its own, without the entry file a build
    /// would start from. Libraries come from the nearest pathfinder.json. Since
    /// `//` means the entry's directory and an editor does not know the entry,
    /// the project root is left to be found per path by `resolve_from_any_root`.
    pub fn for_file(path: &Path) -> Result<Self, EvalError> {
        let path = absolute(path);
        Ok(Self {
            project_root: path.parent().unwrap_or(&path).to_owned(),
            std_root: standard_root()?,
            libraries: library_roots(&path, &EvaluateOptions::default())?,
        })
    }
    /// The name a module is known by in diagnostics and in `load()` paths.
    pub fn label(&self, path: &Path) -> String {
        if let Ok(relative) = path.strip_prefix(&self.std_root) {
            format!("@pf/{}", relative.display())
        } else if let Some((name, relative)) = self.libraries.iter().find_map(|(name, root)| {
            path.strip_prefix(root)
                .ok()
                .map(|relative| (name, relative))
        }) {
            format!("@{name}/{}", relative.display())
        } else {
            path.strip_prefix(&self.project_root)
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned()
        }
    }
    pub fn resolve(&self, requested: &str, origin: &Path) -> anyhow::Result<PathBuf> {
        let candidate = if let Some(relative) = requested.strip_prefix("@pf/") {
            self.std_root.join(relative)
        } else if let Some(named) = requested.strip_prefix('@') {
            let (name, relative) = named
                .split_once('/')
                .ok_or_else(|| anyhow!("library import needs @name/path"))?;
            let file = self
                .libraries
                .get(name)
                .ok_or_else(|| {
                    anyhow!("unknown shared library {name:?}; declare it in pathfinder.json")
                })?
                .join(relative);
            // A family can grow from foo.star into foo/foo.star without
            // changing the public import. Prefer an explicit file.
            let module = Path::new(relative);
            if module.extension().is_some_and(|ext| ext == "star")
                && module.components().count() == 1
                && !cache::is_file(&file)
            {
                let package = file.with_extension("").join(relative);
                if cache::is_file(&package) {
                    package
                } else {
                    file
                }
            } else {
                file
            }
        } else if let Some(relative) = requested.strip_prefix("//") {
            self.project_root.join(relative)
        } else {
            ensure!(
                !Path::new(requested).is_absolute(),
                "use // for project-root paths"
            );
            origin.parent().unwrap().join(requested)
        };
        // Looked for, so that a file made where none was is seen.
        cache::looked_at(&candidate);
        let resolved =
            cache::resolve(&candidate).map_err(|e| anyhow!("cannot resolve {requested}: {e}"))?;
        let project = self
            .project_root
            .canonicalize()
            .unwrap_or_else(|_| self.project_root.clone());
        let std = self
            .std_root
            .canonicalize()
            .unwrap_or_else(|_| self.std_root.clone());
        ensure!(
            resolved.starts_with(project)
                || resolved.starts_with(std)
                || self.libraries.values().any(|root| root
                    .canonicalize()
                    .is_ok_and(|root| resolved.starts_with(root))),
            "module path escapes project and @pf roots: {requested}"
        );
        Ok(resolved)
    }
    /// The name a file has from anywhere: `requested` resolved from `origin`
    /// as `load()` would, checked to be a file, and named from the root it
    /// lies under: `@pf/...`, `@name/...`, or `//...` from the project root.
    /// [`ModuleRoots::resolve`] reads the name back from any origin.
    pub fn name_file(&self, requested: &str, origin: &Path) -> anyhow::Result<String> {
        let resolved = self.resolve(requested, origin)?;
        ensure!(cache::is_file(&resolved), "{requested} is not a file");
        let canonical = |root: &Path| root.canonicalize().unwrap_or_else(|_| root.to_owned());
        let relative = |root: &Path| {
            (resolved.strip_prefix(canonical(root)).ok())
                .map(|rest| rest.to_string_lossy().replace('\\', "/"))
        };
        if let Some(rest) = relative(&self.std_root) {
            return Ok(format!("@pf/{rest}"));
        }
        for (name, root) in &self.libraries {
            if let Some(rest) = relative(root) {
                return Ok(format!("@{name}/{rest}"));
            }
        }
        relative(&self.project_root)
            .map(|rest| format!("//{rest}"))
            .ok_or_else(|| anyhow!("{requested} is outside the project and its libraries"))
    }
    /// Resolve without knowing the entry file. A `//` path is tried against each
    /// directory from `origin` upward, nearest first, up to the pathfinder.json
    /// that scopes the project; the first that names an existing file wins.
    /// Every other form resolves exactly as `resolve` does.
    pub fn resolve_from_any_root(&self, requested: &str, origin: &Path) -> anyhow::Result<PathBuf> {
        if !requested.starts_with("//") {
            return self.resolve(requested, origin);
        }
        let origin = absolute(origin);
        let ceiling = library_manifest(&origin).and_then(|m| m.parent().map(Path::to_owned));
        let mut last = None;
        for root in origin.ancestors().skip(1) {
            let attempt = Self {
                project_root: root.to_owned(),
                ..self.clone()
            };
            match attempt.resolve(requested, &origin) {
                Ok(found) => return Ok(found),
                Err(error) => last = Some(error),
            }
            if ceiling.as_deref() == Some(root) {
                break;
            }
        }
        Err(last.unwrap_or_else(|| anyhow!("cannot resolve {requested}")))
    }
}

struct Loader {
    modules: BTreeMap<String, FrozenModule>,
}
impl FileLoader for Loader {
    fn load(&self, path: &str) -> starlark::Result<FrozenModule> {
        self.modules
            .get(path)
            .cloned()
            .ok_or_else(|| starlark::Error::new_other(anyhow!("unknown load {path}")))
    }
}

/// Every name a file may use without loading it: the builtins, and what the
/// standard library's prelude adds. An editor uses it to report as undefined
/// exactly what a build would.
pub fn ambient_names() -> Result<Vec<String>, EvalError> {
    let store = Store::for_names()?;
    let mut names: Vec<String> = store
        .globals
        .names()
        .map(|name| name.as_str().to_owned())
        .collect();
    if let Some(prelude) = store.prelude.borrow().as_ref() {
        names.extend(prelude.names().map(|name| name.as_str().to_owned()));
    }
    Ok(names)
}

impl Store {
    /// A store with only the prelude loaded, to ask what names it gives.
    fn for_names() -> Result<Self, EvalError> {
        let std_root = standard_root()?;
        let build =
            Build::new("names", "names").map_err(|e| EvalError::new("names", e.to_string()))?;
        let roots = ModuleRoots {
            project_root: std_root.clone(),
            std_root,
            libraries: BTreeMap::new(),
        };
        Store::new(build, roots, Attributes::new(), PRELUDE)
    }

    /// A store ready to evaluate, with the prelude loaded. The prelude and
    /// what it loads see the builtins alone; every file after it starts with
    /// its names as well.
    fn new(
        build: Build,
        roots: ModuleRoots,
        config: Attributes,
        called_at: &str,
    ) -> Result<Self, EvalError> {
        let prelude = roots.std_root.join(PRELUDE);
        let store = Store {
            state: RefCell::new(State {
                locations: Default::default(),
                build,
                diagnostics: vec![],
                aspect_sites: BTreeMap::new(),
                sheets: BTreeMap::new(),
                layouts: BTreeMap::new(),
                written: BTreeMap::new(),
            }),
            contexts: RefCell::new(vec![]),
            interface_names: RefCell::new(BTreeMap::new()),
            termination_names: RefCell::new(BTreeMap::new()),
            globals: globals(),
            prelude: RefCell::new(None),
            loaded: RefCell::new(BTreeMap::new()),
            roots,
            config_overrides: RefCell::new(config),
        };
        if cache::is_file(&prelude) {
            let module = store.load_library(&prelude, called_at)?;
            *store.prelude.borrow_mut() = Some(module);
        }
        Ok(store)
    }
    fn require_instance(&self) -> anyhow::Result<()> {
        ensure!(!self.contexts.borrow().last().expect("active evaluation").library, "hardware declarations are not allowed at load() time; use Module(path) to instantiate hardware");
        Ok(())
    }
    fn label(&self, path: &Path) -> String {
        self.roots.label(path)
    }
    fn resolve(&self, requested: &str, origin: &Path) -> anyhow::Result<PathBuf> {
        self.roots.resolve(requested, origin)
    }
    fn push_context(&self, context: Context) -> Result<(), EvalError> {
        let mut contexts = self.contexts.borrow_mut();
        if contexts.iter().any(|c| c.path == context.path) {
            return Err(EvalError::new(
                context.called_at,
                format!("cyclic module dependency: {}", context.path.display()),
            ));
        }
        if contexts.len() >= 128 {
            return Err(EvalError::new(
                context.called_at,
                "module nesting exceeds 128 levels",
            ));
        }
        contexts.push(context);
        Ok(())
    }
    fn loader(&self, ast: &AstModule, path: &Path) -> Result<Loader, EvalError> {
        let mut modules = BTreeMap::new();
        for load in ast.loads() {
            let module = if load.module_id == "@pf/_builtins" {
                Module::with_temp_heap(|module| {
                    module.frozen_heap().add_reference(self.globals.heap());
                    for (name, value) in self.globals.iter() {
                        module.set(name, value.to_value());
                    }
                    module
                        .freeze()
                        .map_err(|e| EvalError::new(load.span.to_string(), format!("{e:?}")))
                })?
            } else {
                let resolved = self
                    .resolve(load.module_id, path)
                    .map_err(|e| EvalError::new(load.span.to_string(), e.to_string()))?;
                if layout::is_layout_sheet(&resolved) {
                    return Err(EvalError::new(
                        load.span.to_string(),
                        layout::not_a_sheet(&resolved),
                    ));
                }
                self.load_library(&resolved, &load.span.to_string())?
            };
            modules.insert(load.module_id.into(), module);
        }
        Ok(Loader { modules })
    }
    /// Give a file about to be evaluated the prelude's names, as if it had
    /// loaded each of them.
    fn start(&self, module: &Module) {
        if let Some(prelude) = self.prelude.borrow().as_ref() {
            for name in prelude.names() {
                if let Ok(value) = prelude.get(name.as_str()) {
                    // SAFETY: the module's own frozen heap is handed over to
                    // keep the prelude's alive, and the value is stored only
                    // in that module.
                    let value = unsafe { value.owned_frozen_value(module.frozen_heap()) };
                    module.set(name.as_str(), value.to_value());
                }
            }
        }
    }
    /// Keep every loaded file's heap alive for as long as `module`'s: a
    /// library's type passed to a module instance is a value of one.
    fn keep_loaded(&self, module: &Module) {
        let passes = self
            .contexts
            .borrow()
            .last()
            .is_some_and(|context| context.args.values().any(interfaces::Argument::defines));
        if passes {
            for loaded in self.loaded.borrow().values() {
                module.frozen_heap().add_reference(loaded.frozen_heap());
            }
            if let Some(prelude) = self.prelude.borrow().as_ref() {
                module.frozen_heap().add_reference(prelude.frozen_heap());
            }
        }
    }
    fn load_library(&self, path: &Path, called_at: &str) -> Result<FrozenModule, EvalError> {
        if let Some(module) = self.loaded.borrow().get(path) {
            return Ok(module.clone());
        }
        let module = self.evaluate_library(path, called_at)?;
        self.loaded
            .borrow_mut()
            .insert(path.to_owned(), module.clone());
        Ok(module)
    }
    fn evaluate_library(&self, path: &Path, called_at: &str) -> Result<FrozenModule, EvalError> {
        let source = cache::read_to_string(path).map_err(|e| {
            EvalError::new(called_at, format!("cannot read {}: {e}", path.display()))
        })?;
        self.evaluate_library_source(path, source, called_at)
    }
    /// Evaluate `source` as the library file `path` would be: its loads
    /// resolved from there, and no hardware made.
    fn evaluate_library_source(
        &self,
        path: &Path,
        source: String,
        called_at: &str,
    ) -> Result<FrozenModule, EvalError> {
        let filename = path.to_string_lossy();
        let ast = AstModule::parse(&filename, source, &Dialect::Standard)
            .map_err(|e| EvalError::starlark(e, &filename))?;
        self.push_context(Context {
            path: path.into(),
            label: self.label(path),
            library: true,
            args: BTreeMap::new(),
            declared: BTreeSet::new(),
            exports: BTreeMap::new(),
            assignments: BTreeMap::new(),
            called_at: called_at.into(),
            exposed: vec![],
        })?;
        // A file loaded for its definitions is neither sheet's, even when a
        // layout sheet loads it.
        let _definitions = layout::Guard::enter(None);
        let result = (|| {
            let loader = self.loader(&ast, path)?;
            Module::with_temp_heap(|module| {
                self.start(&module);
                {
                    let mut eval = Evaluator::new(&module);
                    eval.extra = Some(self);
                    eval.set_loader(&loader);
                    eval.eval_module(ast, &self.globals)
                        .map_err(|e| EvalError::starlark(e, &filename))?;
                }
                module
                    .freeze()
                    .map_err(|e| EvalError::new(filename.as_ref(), format!("{e:?}")))
            })
        })();
        self.contexts.borrow_mut().pop();
        result
    }
    fn evaluate_instance(
        &self,
        path: &Path,
        filename: &str,
        source: &str,
        args: BTreeMap<String, Argument>,
        called_at: &str,
    ) -> Result<ModuleValue, EvalError> {
        let ast = AstModule::parse(filename, source.into(), &Dialect::Standard)
            .map_err(|e| EvalError::starlark(e, filename))?;
        let label = self.label(path);
        self.push_context(Context {
            path: path.into(),
            label: label.clone(),
            library: false,
            args,
            declared: BTreeSet::new(),
            exports: BTreeMap::new(),
            assignments: assignments(&ast),
            called_at: called_at.into(),
            exposed: vec![],
        })?;
        let result = (|| {
            // A module instance's type is the file it was made from, and the
            // record of that type is what the file says about itself.
            let mut record = match module_docstring(&ast) {
                Some(doc) => serde_json::json!({ "doc": doc }),
                None => serde_json::json!({}),
            };
            // A sheet with a layout sheet beside it names it: what nothing
            // builds in a module is said by whether it has one.
            if layout::layout_sheet_of(path).is_some_and(|p| cache::is_file(&p)) {
                if let Some(stem) = label.strip_suffix(".star") {
                    record["layout"] = format!("{stem}{}", layout::SUFFIX).into();
                }
            }
            {
                let mut state = self.state.borrow_mut();
                state.build.current_mut().ty = Some(label.clone());
                state.sheets.insert(label.clone(), path.to_owned());
                state
                    .build
                    .declare_type(&label, record)
                    .map_err(|e| EvalError::new(called_at, e.to_string()))?;
            }
            // A layout sheet beside the schematic is evaluated in its
            // scope, once the schematic is done: its names are frozen for
            // it, which is what makes them read only there.
            layout::orphans(path.parent().unwrap_or(path))?;
            let layout = layout::layout_sheet_of(path).filter(|p| cache::is_file(p));
            let bound = layout::bindings(&ast, false);
            let loader = self.loader(&ast, path)?;
            let (mut parts, scope) = Module::with_temp_heap(|module| {
                self.start(&module);
                self.keep_loaded(&module);
                {
                    let mut eval = Evaluator::new(&module);
                    eval.extra = Some(self);
                    eval.set_loader(&loader);
                    eval.eval_module(ast, &self.globals)
                        .map_err(|e| EvalError::starlark(e, filename))?;
                }
                // What a layout sheet above reaches through this module.
                let parts: BTreeMap<String, modules::Reached> = (bound.keys())
                    .filter_map(|name| {
                        Some((name.clone(), modules::Reached::of(module.get(name)?)?))
                    })
                    .collect();
                if layout.is_none() {
                    return Ok((parts, None));
                }
                module
                    .freeze()
                    .map(|scope| (parts, Some(scope)))
                    .map_err(|e| EvalError::new(filename, format!("{e:?}")))
            })?;
            // An assembly is one component to the layout above it: what it
            // exposes is all that is reached through it.
            let mut assembly = None;
            if let (Some(layout), Some(scope)) = (&layout, &scope) {
                let (boundary, own) = self.evaluate_layout(layout, &label, scope, &bound)?;
                // What the layout sheet itself binds, its conductors and
                // cables, is reached as the schematic's parts are.
                parts.extend(own);
                if let Some((ports, conductors)) = boundary {
                    let name = self.state.borrow().build.current().name().to_owned();
                    parts = (parts.iter())
                        .filter_map(|(part_name, part)| {
                            Some((part_name.clone(), part.exposed(&name, &ports, &conductors)?))
                        })
                        .collect();
                    assembly = Some(name);
                }
            }
            let contexts = self.contexts.borrow();
            let context = contexts.last().unwrap();
            if let Some(name) = context
                .args
                .keys()
                .find(|name| !context.declared.contains(*name))
            {
                return Err(EvalError::new(
                    called_at,
                    format!("unknown io/config argument {name:?} for {}", context.label),
                ));
            }
            Ok(ModuleValue {
                path: self.state.borrow().build.current().path.clone(),
                io: context.exports.clone(),
                parts,
                assembly,
            })
        })();
        self.contexts.borrow_mut().pop();
        result
    }
    /// Evaluate `layout`, the layout sheet of the instance being evaluated,
    /// in its schematic's scope: `scope`, the schematic frozen, whose own
    /// top-level names are `bound`. `schematic` names it in messages.
    /// Returns the ports and the conductors it exposes, and the parts it
    /// binds at its top level.
    #[allow(clippy::type_complexity)]
    fn evaluate_layout(
        &self,
        layout: &Path,
        schematic: &str,
        scope: &FrozenModule,
        bound: &BTreeMap<String, String>,
    ) -> Result<
        (
            Option<(Vec<String>, Vec<String>)>,
            BTreeMap<String, modules::Reached>,
        ),
        EvalError,
    > {
        let filename = layout.to_string_lossy();
        let source = cache::read_to_string(layout)
            .map_err(|e| EvalError::new(filename.as_ref(), format!("cannot read source: {e}")))?;
        let ast = AstModule::parse(&filename, source, &Dialect::Standard)
            .map_err(|e| EvalError::starlark(e, &filename))?;
        layout::rebinds(&ast, bound, schematic)?;
        let own = layout::bindings(&ast, false);
        {
            let mut state = self.state.borrow_mut();
            let ty = state.build.current().ty.clone().unwrap_or_default();
            state.layouts.insert(ty, layout.to_owned());
        }
        {
            let mut contexts = self.contexts.borrow_mut();
            let context = contexts.last_mut().expect("an instance is open");
            context.assignments.extend(assignments(&ast));
        }
        let guard = layout::Guard::enter(Some(layout::Reading {
            schematic: schematic.to_owned(),
        }));
        let result = self.loader(&ast, layout).and_then(|loader| {
            Module::with_temp_heap(|module| {
                self.start(&module);
                for name in bound.keys() {
                    if let Ok((value, _)) = scope.get_any_visibility(name) {
                        // SAFETY: the value is kept alive by the reference
                        // to its heap that this adds to the module's own.
                        let value = unsafe { value.owned_frozen_value(module.frozen_heap()) };
                        module.set(name, value.to_value());
                    }
                }
                {
                    let mut eval = Evaluator::new(&module);
                    eval.extra = Some(self);
                    eval.set_loader(&loader);
                    eval.eval_module(ast, &self.globals)
                        .map_err(|e| EvalError::starlark(e, &filename))?;
                }
                Ok((own.keys())
                    .filter_map(|name| {
                        Some((name.clone(), modules::Reached::of(module.get(name)?)?))
                    })
                    .collect::<BTreeMap<_, _>>())
            })
        });
        drop(guard);
        let exposed = {
            let mut contexts = self.contexts.borrow_mut();
            let context = contexts.last_mut().expect("an instance is open");
            std::mem::take(&mut context.exposed)
        };
        let own = result?;
        let mut state = self.state.borrow_mut();
        if let Some((at, message)) = state.build.unfilled() {
            return Err(EvalError::new(at, message));
        }
        (state.build.finish_layout())
            .map_err(|e| EvalError::new(filename.as_ref(), e.to_string()))?;
        // A layout can simply distribute a function's parts. Only the
        // assembly declaration or an explicit interface closes a product.
        let boundary =
            if !exposed.is_empty() || state.build.current().aspects.contains_key("assembly") {
                Some(state.build.expose(&exposed, &format!("{filename}:1:1"))?)
            } else {
                None
            };
        Ok((boundary, own))
    }
    /// What a call made while a layout sheet is evaluated may not do: make
    /// a net or put a port on one. `refusal` says why, given the schematic
    /// the layout sheet belongs to.
    fn schematic_only(&self, refusal: impl FnOnce(&str) -> String) -> anyhow::Result<()> {
        if let Some(reading) = layout::reading() {
            anyhow::bail!(refusal(&reading.schematic));
        }
        Ok(())
    }
    /// What a call made while a schematic is evaluated may not do: state
    /// how its parts are built. `refusal` says where it goes instead, given
    /// the layout sheet beside the schematic, by its file name.
    fn layout_only(&self, refusal: impl FnOnce(&str) -> String) -> anyhow::Result<()> {
        if layout::reading().is_none() {
            let sheet = (self.contexts.borrow().last())
                .and_then(|c| layout::layout_sheet_of(&c.path))
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_else(|| "its layout sheet".into());
            anyhow::bail!(refusal(&sheet));
        }
        Ok(())
    }
    /// The variable the call being evaluated is assigned to, when the call is
    /// the whole right-hand side of a top-level assignment in the module.
    fn assigned_name(&self, eval: &Evaluator) -> Option<String> {
        let at = eval.call_stack_top_location()?.to_string();
        self.contexts.borrow().last()?.assignments.get(&at).cloned()
    }
    /// Make the nets of a connection nobody supplied. `name` is already a
    /// composed, escaped path. An io's nets belong to whoever instantiated
    /// the module; anything else's belong to the module itself.
    fn fresh_io(&self, ty: &TypeSpec, name: &str, io: bool) -> anyhow::Result<IoValue> {
        match ty {
            TypeSpec::Net(domain, _) => {
                let mut state = self.state.borrow_mut();
                let net = if io {
                    state.build.io_net(domain, name)?
                } else {
                    state.build.composed_net(domain, name)?
                };
                Ok(IoValue::Net(net))
            }
            TypeSpec::Interface(spec) => self
                .construct_bundle(spec, Some(name), BTreeMap::new(), io)
                .map(IoValue::Bundle),
            TypeSpec::Array(element, len) => (0..*len)
                .map(|i| self.fresh_io(element, &format!("{name}[{i}]"), io))
                .collect::<anyhow::Result<Vec<_>>>()
                .map(IoValue::Array),
            TypeSpec::Scalar(_) => Err(anyhow!("io requires Net, Line, interface, or array")),
        }
    }
    fn construct_bundle(
        &self,
        spec: &InterfaceSpec,
        name: Option<&str>,
        mut fields: BTreeMap<String, IoValue>,
        io: bool,
    ) -> anyhow::Result<BundleValue> {
        for field in fields.keys() {
            ensure!(
                spec.fields.contains_key(field),
                "unknown interface field {field}"
            );
        }
        for (field, ty) in &spec.fields {
            if let Some(value) = fields.get(field) {
                ensure!(
                    ty.matches_io(value),
                    "interface field {field} expects {}",
                    ty.label(self)
                );
            } else {
                let name = name.ok_or_else(|| {
                    anyhow!("an interface instance needs a name for the nets it makes: assign it to a top-level variable or pass one; field {field} was given no net")
                })?;
                fields.insert(
                    field.clone(),
                    // `name` is already a composed, escaped path: escape only the
                    // authored field, so Pathfinder's own separators stay readable.
                    self.fresh_io(ty, &format!("{name}.{}", pf_ir::escape(field)), io)?,
                );
            }
        }
        Ok(BundleValue {
            spec: spec.clone(),
            fields,
            interface: self.interface_names.borrow().get(&spec.key).cloned(),
        })
    }
    fn finish(self, filename: &str) -> Result<Evaluation, EvalError> {
        let State {
            locations,
            build,
            diagnostics,
            aspect_sites,
            sheets,
            layouts,
            mut written,
        } = self.state.into_inner();
        let mut design = build.design;
        locations.resolve(&mut design, &mut written, build.exposing)?;
        let order = (design.instances.iter().map(|i| i.path.clone()))
            .chain(design.nets.iter().map(|n| n.id.clone()))
            .collect();
        design.canonicalize();
        design
            .validate()
            .map_err(|e| EvalError::new(filename, e.to_string()))?;
        // The kernel reads no aspect. The crate that owns the shared ones
        // does, so a sheet that writes one it cannot read is told here.
        // It can only say so once the whole design exists, so the line the
        // aspect was stated on is looked up from when it was.
        pf_aspects::check(&design).map_err(|e| {
            let at = aspect_sites.get(&e.at).map_or(filename, String::as_str);
            EvalError::new(at, e.to_string())
        })?;
        Ok(Evaluation {
            design,
            diagnostics,
            sheets,
            layouts,
            order,
            written,
        })
    }
}

/// The files of the libraries a project loads that bind `name` at their top
/// level, publicly, each as a `load()` names it: `@pf/...` first, then each
/// named library, then the project's own `//lib`. A file is parsed, not
/// evaluated, so a library that does not load still answers.
fn exporting(roots: &ModuleRoots, name: &str) -> Vec<String> {
    if name.starts_with('_') {
        return vec![];
    }
    let mut found = vec![];
    let mut libraries = vec![(roots.std_root.clone(), "@pf".to_owned())];
    libraries.extend(
        (roots.libraries.iter()).map(|(library, root)| (root.clone(), format!("@{library}"))),
    );
    libraries.push((roots.project_root.join("lib"), "//lib".to_owned()));
    for (root, label) in libraries {
        let mut files = vec![];
        let mut pending = vec![root.clone()];
        while let Some(dir) = pending.pop() {
            for path in cache::list(&dir).into_iter().flatten() {
                if cache::is_dir(&path) {
                    pending.push(path);
                } else if path.extension().is_some_and(|e| e == "star") {
                    files.push(path);
                }
            }
        }
        files.sort();
        for file in files {
            let Ok(source) = cache::read_to_string(&file) else {
                continue;
            };
            let Ok(ast) = AstModule::parse(&file.to_string_lossy(), source, &Dialect::Standard)
            else {
                continue;
            };
            if binds(&ast, name) {
                let relative = file.strip_prefix(&root).unwrap_or(&file);
                found.push(format!("{label}/{}", relative.display()));
            }
        }
    }
    found
}

/// Whether a file binds `name` at its top level, by assignment or `def`.
fn binds(ast: &AstModule, name: &str) -> bool {
    let Stmt::Statements(stmts) = &ast.statement().node else {
        return false;
    };
    stmts.iter().any(|stmt| match &stmt.node {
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
}
