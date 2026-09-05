//! Single-file Starlark evaluation into Pathfinder's graph IR.

mod globals;
mod values;

use std::{cell::RefCell, fs, path::Path};

use pf_graph::{Attributes, Builder, Design, Diagnostic, Level};
use starlark::{
    any::ProvidesStaticType,
    environment::{GlobalsBuilder, Module},
    eval::Evaluator,
    syntax::{AstModule, Dialect},
};
use thiserror::Error;

use values::NetValue;

#[derive(Debug, Error)]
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
        let at = error
            .span()
            .map(ToString::to_string)
            .unwrap_or_else(|| filename.into());
        Self::new(at, error.without_diagnostic().to_string())
    }
}

struct PendingSegment {
    a: NetValue,
    b: NetValue,
    kind: String,
    attrs: Attributes,
    at: String,
    owner: Option<String>,
}

struct State {
    builder: Builder,
    segments: Vec<PendingSegment>,
    filename: String,
}

#[derive(ProvidesStaticType)]
struct Store(RefCell<State>);

pub fn evaluate(path: &Path) -> Result<Design, EvalError> {
    let filename = path.to_string_lossy();
    let source = fs::read_to_string(path).map_err(|error| {
        EvalError::new(filename.as_ref(), format!("cannot read source: {error}"))
    })?;
    evaluate_source(&filename, &source)
}

/// Evaluate a fresh source file. No module cache or graph state survives a call.
pub fn evaluate_source(filename: &str, source: &str) -> Result<Design, EvalError> {
    let root = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| EvalError::new(filename, "source needs a valid file name"))?;
    // Store a relative source name in the IR so invocation from another working
    // directory does not change an otherwise identical design.
    let module_name = Path::new(filename).file_name().unwrap().to_string_lossy();
    let builder = Builder::new(root, &module_name)
        .map_err(|error| EvalError::new(filename, error.to_string()))?;
    let ast = AstModule::parse(filename, source.into(), &Dialect::Standard)
        .map_err(|error| EvalError::starlark(error, filename))?;
    if let Some(load) = ast.loads().first() {
        return Err(EvalError::new(
            load.span.to_string(),
            "load() is not implemented yet; module loading is planned for phase 3",
        ));
    }
    let globals = GlobalsBuilder::standard()
        .with(globals::definitions)
        .build();
    let store = Store(RefCell::new(State {
        builder,
        segments: vec![],
        filename: module_name.into_owned(),
    }));
    Module::with_temp_heap(|module| {
        let mut eval = Evaluator::new(&module);
        eval.extra = Some(&store);
        eval.eval_module(ast, &globals).map(|_| ())
    })
    .map_err(|error| EvalError::starlark(error, filename))?;
    let State {
        mut builder,
        segments,
        ..
    } = store.0.into_inner();
    // A segment attached to a Component belongs to that component. Standalone
    // declarations belong to the current (root, in phase 2) module.
    for segment in segments.into_iter().filter(|s| s.owner.is_none()) {
        builder
            .segment(&segment.a.id, &segment.b.id, &segment.kind, segment.attrs)
            .map_err(|error| EvalError::new(segment.at, error.to_string()))?;
    }
    builder
        .finish()
        .map_err(|error| EvalError::new(filename, error.to_string()))
}
