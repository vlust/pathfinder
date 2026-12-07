//! A sheet is two files: what it is, and how it is built.
//!
//! # The schematic and the layout sheet
//!
//! `cabinet.star` is the schematic: it makes every part that has a port and
//! every net, and puts the ports on the nets. The netlist is complete
//! without anything else. `cabinet.layout.star`, beside it, is its layout
//! sheet: it says how that schematic is built, and connects nothing.
//!
//! The layout sheet is evaluated in the schematic's scope, as the files of
//! one Go package share theirs: every name the schematic binds at its top
//! level is in scope, with no import and no prefix. The names are read
//! only: the schematic's values are frozen before the layout sheet starts,
//! and a layout sheet that binds a name the schematic binds is refused at
//! that line. What a schematic loads is its own, as an import is a file's
//! own in Go; a layout sheet loads what it uses itself.
//!
//! It is evaluated once for every instance of its schematic, right after
//! that instance's schematic and before the instance closes, so what it
//! states is the instance's as if the schematic had stated it, and an
//! error points at the layout sheet's line.
//!
//! # What a layout sheet can call
//!
//! The same language, and other calls, as a `BUILD` file and a `.bzl` file
//! are in Bazel. A layout sheet sees every name a schematic does, and the
//! calls that would make a net or put a port on one refuse there with an
//! error that names the schematic: a net (`Net()`, a net type), `io`,
//! `config`, `Module`, an interface or an instance of one, and a part with
//! ports. Nor is what a reader is shown of the schematic stated there:
//! `Presentation`, `Function` and `Channel` refuse too. What is left is how
//! the schematic is built: conductors, cables and pipes between its ports,
//! the terminations on their ends, parts without ports, the panel and the
//! enclosure, the policies and the kind call. A refusal names the call
//! rather than leaving it undefined, so the message can say where it
//! belongs.
//!
//! A conductor names the ports its ends land on, which the schematic put on
//! one net, and nothing it can be given puts a port on a net
//! ([`crate::build`], "What a layout sheet states"). What a layout sheet
//! does not state, the wiring policy derives, and what it states wins: a
//! stated conductor joins the groups of its ends, and the policy wires the
//! rest of its net.
//!
//! A layout sheet with no schematic beside it is an error at that file,
//! and so is a layout sheet built, made a module or loaded as a sheet.
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use starlark::syntax::{
    ast::{AssignTargetP, AstAssignTarget, AstStmt, Stmt},
    AstModule,
};

use crate::EvalError;

/// What a layout sheet's name ends in: `cabinet.layout.star` lies beside
/// `cabinet.star`.
pub const SUFFIX: &str = ".layout.star";

/// Whether `path` names a layout sheet.
pub fn is_layout_sheet(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().ends_with(SUFFIX))
}

/// The layout sheet of the schematic `sheet`, whether or not it exists:
/// `cabinet.star` has `cabinet.layout.star`.
pub fn layout_sheet_of(sheet: &Path) -> Option<PathBuf> {
    let name = sheet.file_name()?.to_string_lossy();
    let stem = name.strip_suffix(".star")?;
    Some(sheet.with_file_name(format!("{stem}{SUFFIX}")))
}

/// The schematic a layout sheet states how is built: `cabinet.layout.star`
/// is `cabinet.star`'s.
pub fn schematic_of(layout: &Path) -> Option<PathBuf> {
    let name = layout.file_name()?.to_string_lossy();
    let stem = name.strip_suffix(SUFFIX)?;
    Some(layout.with_file_name(format!("{stem}.star")))
}

/// A layout sheet being evaluated: the schematic it reads, as messages
/// name it.
#[derive(Debug, Clone)]
pub(crate) struct Reading {
    pub schematic: String,
}

/// Every layout sheet in `dir` whose schematic is not there, as an error at
/// the first: a layout sheet states how its schematic is built, and with
/// none it states nothing.
pub(crate) fn orphans(dir: &Path) -> Result<(), EvalError> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    let mut found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| is_layout_sheet(path))
        .filter(|path| schematic_of(path).is_some_and(|schematic| !schematic.is_file()))
        .collect();
    found.sort();
    match found.first() {
        None => Ok(()),
        Some(layout) => {
            let name = |p: &Path| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            };
            let schematic = schematic_of(layout).expect("found by its suffix");
            Err(EvalError::new(
                format!("{}:1:1", layout.display()),
                format!(
                    "{} is the layout sheet of {}, and there is no {}: a layout sheet states how its schematic is built",
                    name(layout),
                    name(&schematic),
                    name(&schematic)
                ),
            ))
        }
    }
}

/// The error for building, instantiating or loading a layout sheet as if it
/// were a sheet of its own.
pub(crate) fn not_a_sheet(layout: &Path) -> String {
    let name = |p: &Path| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    match schematic_of(layout) {
        Some(schematic) => format!(
            "{} is a layout sheet: it is evaluated with its schematic, {}; name that instead",
            name(layout),
            name(&schematic)
        ),
        None => format!("{} is a layout sheet", name(layout)),
    }
}

/// The names a sheet binds at its top level, each with the place that
/// binds it first: assignments, `def`s and `for` targets, and with `loads`,
/// the names its `load()`s bind too.
pub(crate) fn bindings(ast: &AstModule, loads: bool) -> BTreeMap<String, String> {
    fn target(lhs: &AstAssignTarget, ast: &AstModule, out: &mut BTreeMap<String, String>) {
        match &lhs.node {
            AssignTargetP::Identifier(name) => {
                out.entry(name.node.ident.clone())
                    .or_insert_with(|| ast.file_span(name.span).to_string());
            }
            AssignTargetP::Tuple(items) => {
                for item in items {
                    target(item, ast, out);
                }
            }
            AssignTargetP::Index(_) | AssignTargetP::Dot(..) => {}
        }
    }
    fn visit(stmt: &AstStmt, ast: &AstModule, loads: bool, out: &mut BTreeMap<String, String>) {
        match &stmt.node {
            Stmt::Statements(stmts) => {
                for stmt in stmts {
                    visit(stmt, ast, loads, out);
                }
            }
            Stmt::Assign(assign) => target(&assign.lhs, ast, out),
            Stmt::AssignModify(lhs, ..) => target(lhs, ast, out),
            Stmt::Def(def) => {
                out.entry(def.name.node.ident.clone())
                    .or_insert_with(|| ast.file_span(def.name.span).to_string());
            }
            Stmt::For(each) => {
                target(&each.var, ast, out);
                visit(&each.body, ast, loads, out);
            }
            Stmt::If(_, body) => visit(body, ast, loads, out),
            Stmt::IfElse(_, branches) => {
                visit(&branches.0, ast, loads, out);
                visit(&branches.1, ast, loads, out);
            }
            Stmt::Load(load) if loads => {
                for arg in &load.args {
                    out.entry(arg.local.node.ident.clone())
                        .or_insert_with(|| ast.file_span(arg.local.span).to_string());
                }
            }
            _ => {}
        }
    }
    let mut out = BTreeMap::new();
    visit(ast.statement(), ast, loads, &mut out);
    out
}

/// Refuse a layout sheet that binds a name its schematic binds: the
/// schematic's names are read there, never replaced.
pub(crate) fn rebinds(
    layout: &AstModule,
    schematic: &BTreeMap<String, String>,
    schematic_name: &str,
) -> Result<(), EvalError> {
    let bound = bindings(layout, true);
    let mut clashes: Vec<(&String, &String)> = (bound.iter())
        .filter(|(name, _)| schematic.contains_key(*name))
        .collect();
    clashes.sort_by(|a, b| a.1.cmp(b.1));
    if let Some((name, at)) = clashes.first() {
        return Err(EvalError::new(
            at.as_str(),
            format!(
                "{name} is {schematic_name}'s (bound at {}): a layout sheet reads its schematic's names and binds none of them",
                schematic[*name]
            ),
        ));
    }
    Ok(())
}
