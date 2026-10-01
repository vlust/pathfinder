//! Starlark modules and graph evaluation. Each hardware instantiation has a
//! fresh heap; owned arguments and IO handles cross instance boundaries.

mod endpoints;
mod globals;
mod interfaces;
mod modules;
mod values;

use anyhow::{anyhow, ensure};
use interfaces::{Argument, BundleValue, InterfaceSpec, IoValue, TypeSpec};
use modules::ModuleValue;
use pf_graph::{Attributes, Builder, Connector, Design, Diagnostic, Face, Gender, Level};
use starlark::{
    any::ProvidesStaticType,
    environment::{FrozenModule, Globals, GlobalsBuilder, Module},
    eval::{Evaluator, FileLoader},
    syntax::{
        ast::{AstLiteral, AstStmt, Expr, Stmt},
        AstModule, Dialect,
    },
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};
use thiserror::Error;
use values::NetValue;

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
    fn starlark(error: starlark::Error, filename: &str) -> Self {
        if let starlark::ErrorKind::Other(inner) | starlark::ErrorKind::Native(inner) = error.kind()
        {
            if let Some(error) = inner.downcast_ref::<EvalError>() {
                return error.clone();
            }
        }
        Self::new(
            error
                .span()
                .map(ToString::to_string)
                .unwrap_or_else(|| filename.into()),
            error.without_diagnostic().to_string(),
        )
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
struct PendingSegment {
    a: NetValue,
    b: NetValue,
    kind: String,
    attrs: Attributes,
    at: String,
    author: String,
    owner: Option<String>,
}
struct RequiredIo {
    owner: String,
    name: String,
    nets: Vec<String>,
    at: String,
}
struct FaceEntry {
    connector: Connector,
    at: String,
}
struct State {
    builder: Builder,
    segments: Vec<PendingSegment>,
    required: Vec<RequiredIo>,
    faces: BTreeMap<String, Vec<FaceEntry>>,
    bundle_ordinals: BTreeMap<String, usize>,
}
struct Context {
    path: PathBuf,
    label: String,
    library: bool,
    args: BTreeMap<String, Argument>,
    declared: BTreeSet<String>,
    exports: BTreeMap<String, IoValue>,
    declaration_sites: BTreeSet<String>,
    called_at: String,
}
#[derive(ProvidesStaticType)]
struct Store {
    state: RefCell<State>,
    contexts: RefCell<Vec<Context>>,
    interface_names: RefCell<BTreeMap<String, String>>,
    globals: Globals,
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
pub fn evaluate(path: &Path) -> Result<Design, EvalError> {
    evaluate_with_options(path, &EvaluateOptions::default())
}
/// The bundled standard-library directory, also watched by CLI callers.
pub fn standard_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std")
}

/// The nearest project manifest, shared by sibling examples in a repository.
pub fn library_manifest(path: &Path) -> Option<PathBuf> {
    absolute(path)
        .parent()?
        .ancestors()
        .map(|parent| parent.join("pathfinder.json"))
        .find(|candidate| candidate.is_file())
}

pub fn library_roots(
    path: &Path,
    options: &EvaluateOptions,
) -> Result<BTreeMap<String, PathBuf>, EvalError> {
    let mut libraries = BTreeMap::new();
    if let Some(manifest) = library_manifest(path) {
        let read = || -> anyhow::Result<()> {
            let value: serde_json::Value = serde_json::from_str(&fs::read_to_string(&manifest)?)?;
            let object = value
                .as_object()
                .ok_or_else(|| anyhow!("manifest must be an object"))?;
            ensure!(
                object.keys().all(|key| key == "libraries"),
                "unknown manifest field"
            );
            if let Some(entries) = object.get("libraries") {
                for (name, directory) in entries
                    .as_object()
                    .ok_or_else(|| anyhow!("libraries must be an object"))?
                {
                    let directory = directory
                        .as_str()
                        .ok_or_else(|| anyhow!("library directory must be a string"))?;
                    libraries.insert(
                        name.clone(),
                        absolute(&manifest.parent().unwrap().join(directory)),
                    );
                }
            }
            Ok(())
        };
        let mut read = read;
        read()
            .map_err(|error| EvalError::new(manifest.display().to_string(), error.to_string()))?;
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
pub fn evaluate_with_options(path: &Path, options: &EvaluateOptions) -> Result<Design, EvalError> {
    let source = fs::read_to_string(path).map_err(|e| {
        EvalError::new(
            path.display().to_string(),
            format!("cannot read source: {e}"),
        )
    })?;
    run(&path.to_string_lossy(), &source, options)
}
pub fn evaluate_source(filename: &str, source: &str) -> Result<Design, EvalError> {
    run(filename, source, &EvaluateOptions::default())
}

fn run(filename: &str, source: &str, options: &EvaluateOptions) -> Result<Design, EvalError> {
    let path = absolute(Path::new(filename));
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
    let std_root = absolute(&options.std_root.clone().unwrap_or_else(standard_root));
    let label = path
        .strip_prefix(&project_root)
        .unwrap_or(&path)
        .to_string_lossy()
        .into_owned();
    let builder =
        Builder::new(root, &label).map_err(|e| EvalError::new(filename, e.to_string()))?;
    let globals = globals();
    let store = Store {
        state: RefCell::new(State {
            builder,
            segments: vec![],
            required: vec![],
            faces: BTreeMap::new(),
            bundle_ordinals: BTreeMap::new(),
        }),
        contexts: RefCell::new(vec![]),
        interface_names: RefCell::new(BTreeMap::new()),
        globals,
        roots: ModuleRoots {
            project_root,
            std_root,
            libraries: library_roots(&path, options)?,
        },
        config_overrides: RefCell::new(options.config.clone()),
    };
    store.evaluate_instance(&path, filename, source, BTreeMap::new(), filename)?;
    if let Some(name) = store.config_overrides.borrow().keys().next() {
        return Err(EvalError::new(
            filename,
            format!("unknown root config or instance config {name:?}"),
        ));
    }
    store.finish(filename)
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

fn declaration_sites(ast: &AstModule) -> BTreeSet<String> {
    fn visit(stmt: &AstStmt, ast: &AstModule, out: &mut BTreeSet<String>) {
        match &stmt.node {
            Stmt::Statements(stmts) => {
                for stmt in stmts {
                    visit(stmt, ast, out);
                }
            }
            Stmt::Assign(assign) => {
                if let Expr::Call(callee, _) = &assign.rhs.node {
                    if let Expr::Identifier(id) = &callee.node {
                        if matches!(id.ident.as_str(), "io" | "config") {
                            out.insert(ast.file_span(assign.rhs.span).to_string());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let mut result = BTreeSet::new();
    visit(ast.statement(), ast, &mut result);
    result
}
/// Every name a design can use without loading it, documented: the globals the
/// evaluator runs with, shared so an editor offers exactly what will evaluate.
pub fn globals() -> Globals {
    GlobalsBuilder::standard()
        .with(globals::definitions)
        .with(modules::definitions)
        .with(endpoints::definitions)
        .build()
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
            std_root: absolute(&standard_root()),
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
            self.libraries
                .get(name)
                .ok_or_else(|| {
                    anyhow!("unknown shared library {name:?}; declare it in pathfinder.json")
                })?
                .join(relative)
        } else if let Some(relative) = requested.strip_prefix("//") {
            self.project_root.join(relative)
        } else {
            ensure!(
                !Path::new(requested).is_absolute(),
                "use // for project-root paths"
            );
            origin.parent().unwrap().join(requested)
        };
        let resolved = candidate
            .canonicalize()
            .map_err(|e| anyhow!("cannot resolve {requested}: {e}"))?;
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

impl Store {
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
                self.load_library(&resolved, &load.span.to_string())?
            };
            modules.insert(load.module_id.into(), module);
        }
        Ok(Loader { modules })
    }
    fn load_library(&self, path: &Path, called_at: &str) -> Result<FrozenModule, EvalError> {
        let filename = path.to_string_lossy();
        let source = fs::read_to_string(path).map_err(|e| {
            EvalError::new(called_at, format!("cannot read {}: {e}", path.display()))
        })?;
        let ast = AstModule::parse(&filename, source, &Dialect::Standard)
            .map_err(|e| EvalError::starlark(e, &filename))?;
        self.push_context(Context {
            path: path.into(),
            label: self.label(path),
            library: true,
            args: BTreeMap::new(),
            declared: BTreeSet::new(),
            exports: BTreeMap::new(),
            declaration_sites: BTreeSet::new(),
            called_at: called_at.into(),
        })?;
        let result = (|| {
            let loader = self.loader(&ast, path)?;
            Module::with_temp_heap(|module| {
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
        let sites = declaration_sites(&ast);
        let doc = module_docstring(&ast);
        self.push_context(Context {
            path: path.into(),
            label: self.label(path),
            library: false,
            args,
            declared: BTreeSet::new(),
            exports: BTreeMap::new(),
            declaration_sites: sites,
            called_at: called_at.into(),
        })?;
        self.state.borrow_mut().builder.current_instance_mut().doc = doc;
        let result = (|| {
            let loader = self.loader(&ast, path)?;
            Module::with_temp_heap(|module| {
                let mut eval = Evaluator::new(&module);
                eval.extra = Some(self);
                eval.set_loader(&loader);
                eval.eval_module(ast, &self.globals)
                    .map(|_| ())
                    .map_err(|e| EvalError::starlark(e, filename))
            })?;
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
            self.flush_segments()?;
            Ok(ModuleValue {
                path: self.state.borrow().builder.current_instance().path.clone(),
                io: context.exports.clone(),
            })
        })();
        self.contexts.borrow_mut().pop();
        result
    }
    fn flush_segments(&self) -> Result<(), EvalError> {
        let mut state = self.state.borrow_mut();
        let owner = state.builder.current_instance().path.clone();
        for index in 0..state.segments.len() {
            let segment = &state.segments[index];
            if segment.author != owner || segment.owner.is_some() {
                continue;
            }
            let (a, b, kind, attrs, at) = (
                segment.a.id.clone(),
                segment.b.id.clone(),
                segment.kind.clone(),
                segment.attrs.clone(),
                segment.at.clone(),
            );
            state
                .builder
                .segment(&a, &b, &kind, attrs)
                .map_err(|e| EvalError::new(at, e.to_string()))?;
            state.segments[index].owner = Some(owner.clone());
        }
        Ok(())
    }
    fn next_bundle_name(&self) -> String {
        let mut state = self.state.borrow_mut();
        let owner = state.builder.current_instance().path.clone();
        let ordinal = state.bundle_ordinals.entry(owner).or_default();
        let name = format!("bundle_{ordinal}");
        *ordinal += 1;
        name
    }
    fn fresh_io(&self, ty: &TypeSpec, name: &str) -> anyhow::Result<IoValue> {
        match ty {
            TypeSpec::Net(domain) => {
                let id = self
                    .state
                    .borrow_mut()
                    .builder
                    .composed_net(*domain, name)?;
                Ok(IoValue::Net(NetValue {
                    id,
                    domain: *domain,
                }))
            }
            TypeSpec::Interface(spec) => self
                .construct_bundle(spec, name, BTreeMap::new())
                .map(IoValue::Bundle),
            TypeSpec::Array(element, len) => (0..*len)
                .map(|i| self.fresh_io(element, &format!("{name}[{i}]")))
                .collect::<anyhow::Result<Vec<_>>>()
                .map(IoValue::Array),
            TypeSpec::Scalar(_) => Err(anyhow!("io requires Net, Line, interface, or array")),
        }
    }
    fn construct_bundle(
        &self,
        spec: &InterfaceSpec,
        name: &str,
        mut fields: BTreeMap<String, IoValue>,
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
                fields.insert(
                    field.clone(),
                    // `name` is already a composed, escaped path: escape only the
                    // authored field, so Pathfinder's own separators stay readable.
                    self.fresh_io(ty, &format!("{name}.{}", globals::implicit_name(field)))?,
                );
            }
        }
        let bindings = fields
            .iter()
            .map(|(k, v)| (k.clone(), v.binding()))
            .collect();
        let id = self
            .state
            .borrow_mut()
            .builder
            .bundle(name, &spec.key, bindings)?;
        Ok(BundleValue {
            id,
            spec: spec.clone(),
            fields,
        })
    }
    fn finish(self, filename: &str) -> Result<Design, EvalError> {
        let State {
            mut builder,
            required,
            faces,
            ..
        } = self.state.into_inner();
        for (bundle, entries) in faces {
            if entries.len() != 2
                || entries
                    .iter()
                    .filter(|e| e.connector.gender == Gender::Male)
                    .count()
                    != 1
                || entries
                    .iter()
                    .filter(|e| e.connector.gender == Gender::Female)
                    .count()
                    != 1
            {
                return Err(EvalError::new(&entries[0].at, format!("connector face {bundle} requires exactly one male and one female; found {}", entries.len())));
            }
            builder
                .face(Face {
                    bundle,
                    connectors: entries.into_iter().map(|e| e.connector).collect(),
                })
                .map_err(|e| EvalError::new(filename, e.to_string()))?;
        }
        let mut design = builder
            .finish()
            .map_err(|e| EvalError::new(filename, e.to_string()))?;
        let names = self.interface_names.into_inner();
        for bundle in &mut design.bundles {
            if let Some(name) = names.get(&bundle.interface) {
                bundle.interface = name.clone();
            }
        }
        let nodes: BTreeMap<_, _> = design
            .nodes
            .iter()
            .flat_map(|n| n.nets.iter().map(move |id| (id.as_str(), n)))
            .collect();
        let ports: BTreeMap<_, _> = design.ports.iter().map(|p| (p.id.as_str(), p)).collect();
        for io in required {
            for net in &io.nets {
                let node = nodes[net.as_str()];
                let prefix = format!("{}/", io.owner);
                let external = node
                    .ports
                    .iter()
                    .any(|p| !ports[p.as_str()].instance.starts_with(&prefix));
                if !external {
                    return Err(EvalError::new(&io.at, format!("dangling required io {:?} on {}: {net} has no connection outside the module; supply it at the call or connect the exported handle", io.name, io.owner)));
                }
            }
        }
        Ok(design)
    }
}
