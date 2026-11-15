//! `pf lsp`: a language server for Pathfinder designs.
//!
//! Navigation, hover and completion come from starlark-rust's own LSP; what it
//! cannot know is what a `load()` or `Module()` path means, because Starlark
//! leaves that to the host. This module supplies that meaning from the same
//! `ModuleRoots` the evaluator resolves with, so the editor jumps to exactly the
//! file a build would load. It also knows Pathfinder's globals, so they are
//! documented on hover instead of being reported as undefined.

use pf_eval::ModuleRoots;
use starlark::analysis::AstModuleLint;
use starlark::docs::DocModule;
use starlark::errors::EvalMessage;
use starlark::syntax::{AstModule, Dialect};
use starlark_lsp::error::eval_message_to_lsp_diagnostic;
use starlark_lsp::server::{stdio_server, LspContext, LspEvalResult, LspUri, StringLiteralResult};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn serve() -> anyhow::Result<()> {
    stdio_server(Context::new())?;
    Ok(())
}

/// Lints that flag what Pathfinder designs do on purpose. A shared interface
/// file loads names so that designs can load them from it, which reads as an
/// unused load; `_ok = None if cond else fail(...)` is how a module asserts,
/// which reads as an unused assignment; `_helper` is a private function, not an
/// ignored value. The eager-`all` nag is a micro-optimisation, not a mistake.
fn idiomatic(lint: &str, problem: &str) -> bool {
    match lint {
        "unused-load" | "using-ignored" | "eager-and-inefficient-bool-check" => true,
        "unused-assign" => problem.contains("`_"),
        _ => false,
    }
}

pub struct Context {
    docs: DocModule,
    /// Every name a design may use without loading it, for the lint's
    /// undefined-name check.
    names: HashSet<String>,
}

impl Context {
    pub fn new() -> Self {
        let globals = pf_eval::globals();
        // The builtins, and the std names every sheet starts with. A prelude
        // that does not evaluate leaves the builtins, and a build says why.
        let names = pf_eval::ambient_names().unwrap_or_else(|_| {
            globals
                .names()
                .map(|name| name.as_str().to_owned())
                .collect()
        });
        // Hover over a name a sheet uses without loading it shows what the
        // builtin or the prelude's std function says about itself.
        let docs = pf_eval::docs::ambient().unwrap_or_else(|_| globals.documentation());
        Self {
            names: names.into_iter().collect(),
            docs,
        }
    }
    fn file(uri: &LspUri) -> Result<&Path, String> {
        match uri {
            LspUri::File(path) => Ok(path),
            other => Err(format!("Pathfinder only resolves files, not {other}")),
        }
    }
    /// The file a path in `current_file` names, resolved as a build would.
    fn resolve(&self, path: &str, current_file: &Path) -> Result<PathBuf, String> {
        ModuleRoots::for_file(current_file)
            .map_err(|error| error.to_string())?
            .resolve_from_any_root(path, current_file)
            .map_err(|error| format!("{error:#}"))
    }
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

impl LspContext for Context {
    fn parse_file_with_contents(&self, uri: &LspUri, content: String) -> LspEvalResult {
        let Ok(path) = Self::file(uri) else {
            return LspEvalResult::default();
        };
        let name = path.to_string_lossy();
        match AstModule::parse(&name, content, &Dialect::Standard) {
            Ok(ast) => LspEvalResult {
                diagnostics: ast
                    .lint(Some(&self.names))
                    .into_iter()
                    .filter(|lint| !idiomatic(&lint.short_name, &lint.problem))
                    .map(|lint| eval_message_to_lsp_diagnostic(EvalMessage::from(lint)))
                    .collect(),
                ast: Some(ast),
            },
            Err(error) => LspEvalResult {
                diagnostics: vec![eval_message_to_lsp_diagnostic(EvalMessage::from_error(
                    path, &error,
                ))],
                ast: None,
            },
        }
    }

    fn resolve_load(
        &self,
        path: &str,
        current_file: &LspUri,
        _workspace_root: Option<&Path>,
    ) -> Result<LspUri, String> {
        Ok(LspUri::File(self.resolve(path, Self::file(current_file)?)?))
    }

    /// Completion inserts loads written the way an author would: by library
    /// name when the target lives in one, else relative to the current file.
    fn render_as_load(
        &self,
        target: &LspUri,
        current_file: &LspUri,
        _workspace_root: Option<&Path>,
    ) -> Result<String, String> {
        let (target, current) = (Self::file(target)?, Self::file(current_file)?);
        let roots = ModuleRoots::for_file(current).map_err(|error| error.to_string())?;
        let label = roots.label(target);
        if label.starts_with('@') {
            return Ok(label);
        }
        let directory = current.parent().ok_or("file has no directory")?;
        target
            .strip_prefix(directory)
            .map(|relative| relative.to_string_lossy().into_owned())
            .map_err(|_| format!("{} is outside {}", target.display(), directory.display()))
    }

    /// A string that names a module — the path given to `Module()`, or any
    /// other literal that resolves to an existing file — jumps to that file.
    fn resolve_string_literal(
        &self,
        literal: &str,
        current_file: &LspUri,
        _workspace_root: Option<&Path>,
    ) -> Result<Option<StringLiteralResult>, String> {
        let Ok(current) = Self::file(current_file) else {
            return Ok(None);
        };
        if !literal.ends_with(".star") {
            return Ok(None);
        }
        Ok(self
            .resolve(literal, current)
            .ok()
            .map(|path| StringLiteralResult {
                uri: LspUri::File(path),
                location_finder: None,
            }))
    }

    fn get_load_contents(&self, uri: &LspUri) -> Result<Option<String>, String> {
        match fs::read_to_string(Self::file(uri)?) {
            Ok(contents) => Ok(Some(contents)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn get_environment(&self, _uri: &LspUri) -> DocModule {
        self.docs.clone()
    }

    /// Globals are implemented in Rust; there is no Starlark source to open.
    fn get_uri_for_global_symbol(
        &self,
        _current_file: &LspUri,
        _symbol: &str,
    ) -> Result<Option<LspUri>, String> {
        Ok(None)
    }
}
