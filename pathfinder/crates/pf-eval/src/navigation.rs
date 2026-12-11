//! Where each name in a sheet is defined, for a reader who follows one.
//!
//! A name is resolved the way Starlark scopes it: a parameter or a variable
//! of the function it is used in, a comprehension's own variable, a name the
//! file defines at its top level, one it loads, then, in a layout sheet, one
//! its schematic binds, since it runs in the schematic's scope, and else one
//! of the names every sheet starts with, from the standard prelude. A loaded name is
//! followed through every file that loads it on, and a top-level alias
//! (`Board = _Board`) through what it names, to where it is written: that is
//! where a reader wants to land. A builtin of the evaluator itself is
//! written in no file and leads nowhere.
//!
//! The path of a `load()`, and the sheet a `Module()` is made from, lead to
//! that file. Every file a name leads to is read too, so a reader can go on
//! from there; the result is each file by its label, the name `load()` knows
//! it by, with its text and its names.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
};

use starlark::syntax::{AstModule, Dialect};
use starlark::{
    codemap::Span,
    syntax::ast::{
        ArgumentP, AssignTargetP, AstAssignTarget, AstExpr, AstLiteral, AstStmt, ClauseP, ExprP,
        ForClauseP, ParameterP, StmtP,
    },
};

use crate::{ModuleRoots, PRELUDE};

/// A place in a file: its label, a line counted from 1 and a column counted
/// from 0, in characters.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

/// A name as it is written in a file, and where it is defined.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name {
    /// The line it is on, from 1, and the columns it spans, from 0.
    pub line: u32,
    pub from: u32,
    pub to: u32,
    pub to_place: Place,
}

/// A file a name can lead to: its path, its text, and the names in it.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub path: PathBuf,
    pub text: String,
    pub names: Vec<Name>,
}

/// What a top-level name of a file is bound to.
#[derive(Debug, Clone)]
enum Binding {
    /// Written here, at this span; or an alias of another top-level name.
    Here(Span, Option<String>),
    /// Loaded: the path `load()` names and the name in that file.
    Loaded(Span, String, String),
}

struct Parsed {
    ast: AstModule,
    label: String,
    top: HashMap<String, Binding>,
}

/// Each file the names of `start` lead to, `start` among them, by label.
/// A file that does not parse is kept with no names: what is shown of it
/// is its text.
pub fn files(roots: &ModuleRoots, start: &[PathBuf]) -> BTreeMap<String, File> {
    let mut reader = Reader {
        roots,
        parsed: HashMap::new(),
        labels: HashMap::new(),
        canonical: HashMap::new(),
        resolved: HashMap::new(),
    };
    let prelude = roots.std_root.join(PRELUDE);
    let mut out = BTreeMap::new();
    let mut queue: Vec<PathBuf> = start.iter().map(|p| canonical(p)).collect();
    let mut seen: BTreeSet<PathBuf> = queue.iter().cloned().collect();
    while let Some(path) = queue.pop() {
        let Ok(text) = crate::cache::read_to_string(&path) else {
            continue;
        };
        let names = reader.names(&path, &prelude);
        let label = roots.label(&path);
        for name in &names {
            let target = reader.path_of(&name.to_place.file);
            if let Some(target) = target {
                if seen.insert(target.clone()) {
                    queue.push(target);
                }
            }
        }
        out.insert(label, File { path, text, names });
    }
    out
}

fn canonical(path: &Path) -> PathBuf {
    crate::absolute(path)
        .canonicalize()
        .unwrap_or_else(|_| crate::absolute(path))
}

struct Reader<'a> {
    roots: &'a ModuleRoots,
    parsed: HashMap<PathBuf, Option<Parsed>>,
    /// The file each label names, of those parsed.
    labels: HashMap<String, PathBuf>,
    /// Each path as the disk names it, and each `load()` path from each
    /// folder as it resolves: a file's every name asks again.
    canonical: HashMap<PathBuf, PathBuf>,
    resolved: HashMap<(String, PathBuf), Option<PathBuf>>,
}

impl Reader<'_> {
    fn canonical(&mut self, path: &Path) -> PathBuf {
        if let Some(known) = self.canonical.get(path) {
            return known.clone();
        }
        let found = canonical(path);
        self.canonical.insert(path.to_owned(), found.clone());
        found
    }

    /// `requested` as a `load()` in the file at `from` resolves it.
    fn resolve(&mut self, requested: &str, from: &Path) -> Option<PathBuf> {
        let key = (
            requested.to_owned(),
            from.parent().unwrap_or(from).to_owned(),
        );
        if let Some(known) = self.resolved.get(&key) {
            return known.clone();
        }
        let found = self.roots.resolve(requested, from).ok();
        self.resolved.insert(key, found.clone());
        found
    }

    fn parse(&mut self, path: &Path) -> Option<&Parsed> {
        let path = self.canonical(path);
        if !self.parsed.contains_key(&path) {
            let label = self.roots.label(&path);
            let parsed = crate::cache::read_to_string(&path)
                .ok()
                .and_then(|text| AstModule::parse(&label, text, &Dialect::Standard).ok())
                .map(|ast| {
                    let mut top = HashMap::new();
                    bind_top(ast.statement(), &mut top);
                    Parsed { ast, label, top }
                });
            if let Some(parsed) = &parsed {
                self.labels.insert(parsed.label.clone(), path.clone());
            }
            self.parsed.insert(path.clone(), parsed);
        }
        self.parsed[&path].as_ref()
    }

    /// The file a label names, from the files read so far.
    fn path_of(&self, label: &str) -> Option<PathBuf> {
        self.labels.get(label).cloned()
    }

    fn place(&mut self, path: &Path, span: Span) -> Option<Place> {
        let parsed = self.parse(path)?;
        let at = parsed.ast.file_span(span).resolve_span();
        Some(Place {
            file: parsed.label.clone(),
            line: at.begin.line as u32 + 1,
            column: at.begin.column as u32,
        })
    }

    /// The start of a file, where a path to it leads.
    fn start_of(&mut self, path: &Path) -> Option<Place> {
        let label = self.parse(path)?.label.clone();
        Some(Place {
            file: label,
            line: 1,
            column: 0,
        })
    }

    /// Where `name`, a top-level name of the file at `path`, is written,
    /// following loads and aliases; `depth` stops a cycle.
    fn definition(&mut self, path: &Path, name: &str, depth: usize) -> Option<Place> {
        if depth > 32 {
            return None;
        }
        let binding = self.parse(path)?.top.get(name)?.clone();
        match binding {
            Binding::Here(span, alias) => {
                if let Some(other) = alias.filter(|other| other != name) {
                    if let Some(place) = self.definition(path, &other, depth + 1) {
                        return Some(place);
                    }
                }
                self.place(path, span)
            }
            Binding::Loaded(span, module, their) => match self.resolve(&module, path) {
                Some(next) => self
                    .definition(&next, &their, depth + 1)
                    .or_else(|| self.place(path, span)),
                None => self.place(path, span),
            },
        }
    }

    /// Every name in the file at `path` that leads somewhere.
    fn names(&mut self, path: &Path, prelude: &Path) -> Vec<Name> {
        let Some(parsed) = self.parse(path) else {
            return vec![];
        };
        // The walk only reads the tree; resolving reads other files, so the
        // uses are gathered first and resolved after.
        let mut uses = vec![];
        let mut scopes: Vec<HashMap<String, Span>> = vec![];
        walk_stmt(parsed.ast.statement(), &mut scopes, &mut uses);
        let codemap = |reader: &mut Self, span: Span| {
            let parsed = reader.parse(path).expect("parsed above");
            parsed.ast.file_span(span).resolve_span()
        };
        let mut out = vec![];
        let in_prelude = self.canonical(path) == self.canonical(prelude);
        for found in uses {
            let target = match &found {
                Use::Local(_, at) => self.place(path, *at),
                Use::Global(_, name) => {
                    let defined = self.parse(path).is_some_and(|p| p.top.contains_key(name));
                    let schematic = crate::layout::schematic_of(path).filter(|schematic| {
                        self.parse(schematic)
                            .is_some_and(|p| p.top.contains_key(name))
                    });
                    if defined {
                        self.definition(path, name, 0)
                    } else if let Some(schematic) = schematic {
                        self.definition(&schematic, name, 0)
                    } else if !in_prelude {
                        self.definition(prelude, name, 0)
                    } else {
                        None
                    }
                }
                Use::Load(_, module, their) => self
                    .resolve(module, path)
                    .and_then(|next| self.definition(&next, their, 0)),
                Use::File(_, requested) => self
                    .resolve(requested, path)
                    .and_then(|next| self.start_of(&next)),
            };
            let Some(to_place) = target else {
                continue;
            };
            let at = codemap(self, found.span());
            // A name is on one line; a string spanning lines is not a path.
            if at.begin.line != at.end.line {
                continue;
            }
            out.push(Name {
                line: at.begin.line as u32 + 1,
                from: at.begin.column as u32,
                to: at.end.column as u32,
                to_place,
            });
        }
        out.sort();
        out.dedup();
        out
    }
}

/// A name used in a file, as the walk finds it.
enum Use {
    /// One bound in a function or a comprehension around it, at that span.
    Local(Span, Span),
    /// A top-level name of the file, or of the prelude.
    Global(Span, String),
    /// A loaded name where `load()` names it: the path and the name there.
    Load(Span, String, String),
    /// A path to a file: a `load()`'s, or a `Module()`'s sheet.
    File(Span, String),
}

impl Use {
    fn span(&self) -> Span {
        match self {
            Use::Local(span, _)
            | Use::Global(span, _)
            | Use::Load(span, _, _)
            | Use::File(span, _) => *span,
        }
    }
}

/// The names a file binds at its top level.
fn bind_top(stmt: &AstStmt, top: &mut HashMap<String, Binding>) {
    match &stmt.node {
        StmtP::Statements(stmts) => stmts.iter().for_each(|s| bind_top(s, top)),
        StmtP::If(_, body) => bind_top(body, top),
        StmtP::IfElse(_, both) => {
            bind_top(&both.0, top);
            bind_top(&both.1, top);
        }
        StmtP::For(each) => {
            bind_target(&each.var, &mut |name, span| {
                top.entry(name).or_insert(Binding::Here(span, None));
            });
            bind_top(&each.body, top);
        }
        StmtP::Def(def) => {
            top.entry(def.name.node.ident.clone())
                .or_insert(Binding::Here(def.name.span, None));
        }
        StmtP::Assign(assign) => {
            let alias = match &assign.rhs.node {
                ExprP::Identifier(other) => Some(other.node.ident.clone()),
                _ => None,
            };
            bind_target(&assign.lhs, &mut |name, span| {
                top.entry(name)
                    .or_insert(Binding::Here(span, alias.clone()));
            });
        }
        StmtP::Load(load) => {
            for arg in &load.args {
                top.entry(arg.local.node.ident.clone())
                    .or_insert(Binding::Loaded(
                        arg.local.span,
                        load.module.node.clone(),
                        arg.their.node.clone(),
                    ));
            }
        }
        _ => {}
    }
}

fn bind_target(target: &AstAssignTarget, bind: &mut impl FnMut(String, Span)) {
    match &target.node {
        AssignTargetP::Identifier(name) => bind(name.node.ident.clone(), name.span),
        AssignTargetP::Tuple(items) => items.iter().for_each(|t| bind_target(t, bind)),
        AssignTargetP::Index(_) | AssignTargetP::Dot(..) => {}
    }
}

/// The names a function binds: its parameters, and whatever its body
/// assigns, loops over or defines, which Starlark makes local to it.
fn bind_locals(stmt: &AstStmt, scope: &mut HashMap<String, Span>) {
    let mut bind = |name: String, span: Span| {
        scope.entry(name).or_insert(span);
    };
    match &stmt.node {
        StmtP::Statements(stmts) => stmts.iter().for_each(|s| bind_locals(s, scope)),
        StmtP::If(_, body) => bind_locals(body, scope),
        StmtP::IfElse(_, both) => {
            bind_locals(&both.0, scope);
            bind_locals(&both.1, scope);
        }
        StmtP::For(each) => {
            bind_target(&each.var, &mut bind);
            bind_locals(&each.body, scope);
        }
        StmtP::Def(def) => bind(def.name.node.ident.clone(), def.name.span),
        StmtP::Assign(assign) => bind_target(&assign.lhs, &mut bind),
        StmtP::AssignModify(target, ..) => bind_target(target, &mut bind),
        _ => {}
    }
}

fn walk_stmt(stmt: &AstStmt, scopes: &mut Vec<HashMap<String, Span>>, uses: &mut Vec<Use>) {
    match &stmt.node {
        StmtP::Statements(stmts) => stmts.iter().for_each(|s| walk_stmt(s, scopes, uses)),
        StmtP::Return(value) => value.iter().for_each(|e| walk_expr(e, scopes, uses)),
        StmtP::Expression(e) => walk_expr(e, scopes, uses),
        StmtP::Assign(assign) => {
            walk_expr(&assign.rhs, scopes, uses);
            walk_target(&assign.lhs, scopes, uses);
        }
        StmtP::AssignModify(target, _, value) => {
            walk_target(target, scopes, uses);
            walk_expr(value, scopes, uses);
        }
        StmtP::If(test, body) => {
            walk_expr(test, scopes, uses);
            walk_stmt(body, scopes, uses);
        }
        StmtP::IfElse(test, both) => {
            walk_expr(test, scopes, uses);
            walk_stmt(&both.0, scopes, uses);
            walk_stmt(&both.1, scopes, uses);
        }
        StmtP::For(each) => {
            walk_expr(&each.over, scopes, uses);
            walk_target(&each.var, scopes, uses);
            walk_stmt(&each.body, scopes, uses);
        }
        StmtP::Def(def) => {
            let mut scope = HashMap::new();
            for param in &def.params {
                if let Some(ident) = param.node.ident() {
                    scope.insert(ident.node.ident.clone(), ident.span);
                }
                if let ParameterP::Normal(_, _, Some(default)) = &param.node {
                    walk_expr(default, scopes, uses);
                }
            }
            bind_locals(&def.body, &mut scope);
            scopes.push(scope);
            walk_stmt(&def.body, scopes, uses);
            scopes.pop();
        }
        StmtP::Load(load) => {
            uses.push(Use::File(load.module.span, load.module.node.clone()));
            for arg in &load.args {
                uses.push(Use::Load(
                    arg.local.span,
                    load.module.node.clone(),
                    arg.their.node.clone(),
                ));
            }
        }
        StmtP::Break | StmtP::Continue | StmtP::Pass => {}
    }
}

/// A target's own names bind; what it indexes or reads a field of is a use.
fn walk_target(
    target: &AstAssignTarget,
    scopes: &mut Vec<HashMap<String, Span>>,
    uses: &mut Vec<Use>,
) {
    match &target.node {
        AssignTargetP::Identifier(_) => {}
        AssignTargetP::Tuple(items) => items.iter().for_each(|t| walk_target(t, scopes, uses)),
        AssignTargetP::Index(both) => {
            walk_expr(&both.0, scopes, uses);
            walk_expr(&both.1, scopes, uses);
        }
        AssignTargetP::Dot(object, _) => walk_expr(object, scopes, uses),
    }
}

fn walk_comprehension(
    for_: &ForClauseP<starlark::syntax::ast::AstNoPayload>,
    clauses: &[ClauseP<starlark::syntax::ast::AstNoPayload>],
    bodies: &[&AstExpr],
    scopes: &mut Vec<HashMap<String, Span>>,
    uses: &mut Vec<Use>,
) {
    // The first iterable is read outside; every variable of every clause is
    // the comprehension's own.
    walk_expr(&for_.over, scopes, uses);
    let mut scope = HashMap::new();
    bind_target(&for_.var, &mut |name, span| {
        scope.insert(name, span);
    });
    for clause in clauses {
        if let ClauseP::For(more) = clause {
            bind_target(&more.var, &mut |name, span| {
                scope.insert(name, span);
            });
        }
    }
    scopes.push(scope);
    for clause in clauses {
        match clause {
            ClauseP::For(more) => walk_expr(&more.over, scopes, uses),
            ClauseP::If(test) => walk_expr(test, scopes, uses),
        }
    }
    for body in bodies {
        walk_expr(body, scopes, uses);
    }
    scopes.pop();
}

fn walk_expr(expr: &AstExpr, scopes: &mut Vec<HashMap<String, Span>>, uses: &mut Vec<Use>) {
    match &expr.node {
        ExprP::Identifier(name) => {
            let ident = &name.node.ident;
            let local = scopes.iter().rev().find_map(|scope| scope.get(ident));
            uses.push(match local {
                Some(at) => Use::Local(name.span, *at),
                None => Use::Global(name.span, ident.clone()),
            });
        }
        ExprP::Call(callee, args) => {
            // A module's sheet is a path to it.
            if let ExprP::Identifier(name) = &callee.node {
                if name.node.ident == "Module" {
                    if let Some(ArgumentP::Positional(first)) = args.args.first().map(|a| &a.node) {
                        if let ExprP::Literal(AstLiteral::String(path)) = &first.node {
                            uses.push(Use::File(path.span, path.node.clone()));
                        }
                    }
                }
            }
            walk_expr(callee, scopes, uses);
            for arg in &args.args {
                walk_expr(arg.node.expr(), scopes, uses);
            }
        }
        ExprP::Lambda(lambda) => {
            let mut scope = HashMap::new();
            for param in &lambda.params {
                if let Some(ident) = param.node.ident() {
                    scope.insert(ident.node.ident.clone(), ident.span);
                }
                if let ParameterP::Normal(_, _, Some(default)) = &param.node {
                    walk_expr(default, scopes, uses);
                }
            }
            scopes.push(scope);
            walk_expr(&lambda.body, scopes, uses);
            scopes.pop();
        }
        ExprP::ListComprehension(body, for_, clauses) => {
            walk_comprehension(for_, clauses, &[body], scopes, uses)
        }
        ExprP::DictComprehension(pair, for_, clauses) => {
            walk_comprehension(for_, clauses, &[&pair.0, &pair.1], scopes, uses)
        }
        ExprP::Tuple(items) | ExprP::List(items) => {
            items.iter().for_each(|e| walk_expr(e, scopes, uses))
        }
        ExprP::Dict(pairs) => {
            for (key, value) in pairs {
                walk_expr(key, scopes, uses);
                walk_expr(value, scopes, uses);
            }
        }
        ExprP::Dot(object, _) => walk_expr(object, scopes, uses),
        ExprP::Index(both) => {
            walk_expr(&both.0, scopes, uses);
            walk_expr(&both.1, scopes, uses);
        }
        ExprP::Index2(three) => {
            walk_expr(&three.0, scopes, uses);
            walk_expr(&three.1, scopes, uses);
            walk_expr(&three.2, scopes, uses);
        }
        ExprP::Slice(object, a, b, c) => {
            walk_expr(object, scopes, uses);
            for part in [a, b, c].into_iter().flatten() {
                walk_expr(part, scopes, uses);
            }
        }
        ExprP::Not(e) | ExprP::Minus(e) | ExprP::Plus(e) | ExprP::BitNot(e) => {
            walk_expr(e, scopes, uses)
        }
        ExprP::Op(left, _, right) => {
            walk_expr(left, scopes, uses);
            walk_expr(right, scopes, uses);
        }
        ExprP::If(three) => {
            walk_expr(&three.0, scopes, uses);
            walk_expr(&three.1, scopes, uses);
            walk_expr(&three.2, scopes, uses);
        }
        ExprP::FString(fstring) => fstring
            .node
            .expressions
            .iter()
            .for_each(|e| walk_expr(e, scopes, uses)),
        ExprP::Literal(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> (PathBuf, ModuleRoots) {
        let dir = std::env::temp_dir().join(format!(
            "pf-navigation-{}-{}",
            std::process::id(),
            files[0].1.len()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        for (name, text) in files {
            let path = dir.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let dir = dir.canonicalize().unwrap();
        let roots = ModuleRoots {
            project_root: dir.clone(),
            std_root: crate::standard_root().unwrap(),
            libraries: BTreeMap::new(),
        };
        (dir, roots)
    }

    /// The names on a line of a file, each as the text it spans and where
    /// it leads.
    fn on_line(files: &BTreeMap<String, File>, label: &str, line: u32) -> Vec<(String, String)> {
        let file = &files[label];
        let text: Vec<char> = file
            .text
            .lines()
            .nth(line as usize - 1)
            .unwrap()
            .chars()
            .collect();
        file.names
            .iter()
            .filter(|n| n.line == line)
            .map(|n| {
                let place = &n.to_place;
                (
                    text[n.from as usize..n.to as usize].iter().collect(),
                    format!("{}:{}:{}", place.file, place.line, place.column),
                )
            })
            .collect()
    }

    #[test]
    fn a_name_leads_to_where_it_is_written_as_starlark_scopes_it() {
        let (dir, roots) = project(&[
            (
                "plant.star",
                "load(\"//lib/parts.star\", \"Relay\", coil = \"COIL\")\nChild = Module(\"child.star\")\n\ndef pair(name, n = coil):\n    x = name\n    return [Relay(x + str(i)) for i in range(n)]\n\npair(\"K\")\nChild(name = \"C\")\nNet(\"a\")\n",
            ),
            ("child.star", "Component(\"R1\")\n"),
            (
                "lib/parts.star",
                "load(\"//lib/base.star\", _Relay = \"Relay\")\nRelay = _Relay\nCOIL = 2\n",
            ),
            ("lib/base.star", "def Relay(name):\n    return Component(name)\n"),
        ]);
        let files = files(&roots, &[dir.join("plant.star")]);
        // A load's path leads to its file, and each name it loads to where
        // that file's name is written, through the alias.
        let targets: BTreeSet<String> = on_line(&files, "plant.star", 1)
            .into_iter()
            .map(|(_, to)| to)
            .collect();
        assert_eq!(
            targets,
            BTreeSet::from(
                [
                    "lib/parts.star:1:0",
                    "lib/base.star:1:4",
                    "lib/parts.star:3:0"
                ]
                .map(String::from)
            )
        );
        // A module's sheet is a path to it.
        assert_eq!(
            on_line(&files, "plant.star", 2),
            [("\"child.star\"".into(), "child.star:1:0".into())]
        );
        // A default reads the file's names; a parameter and a local are the
        // function's, a comprehension's variable its own.
        assert_eq!(
            on_line(&files, "plant.star", 4),
            [("coil".into(), "lib/parts.star:3:0".into())]
        );
        assert_eq!(
            on_line(&files, "plant.star", 5),
            [("name".into(), "plant.star:4:9".into())]
        );
        assert_eq!(
            on_line(&files, "plant.star", 6),
            [
                ("Relay".into(), "lib/base.star:1:4".into()),
                ("x".into(), "plant.star:5:4".into()),
                ("i".into(), "plant.star:6:34".into()),
                ("n".into(), "plant.star:4:15".into()),
            ]
        );
        assert_eq!(
            on_line(&files, "plant.star", 8),
            [("pair".into(), "plant.star:4:4".into())]
        );
        // A name every sheet starts with leads into the prelude's file.
        let net = on_line(&files, "plant.star", 10);
        assert_eq!(net[0].0, "Net");
        assert!(net[0].1.starts_with("@pf/prelude.star:"), "{net:?}");
        // A builtin is written nowhere; `str` and `range` lead nowhere.
        assert!(on_line(&files, "plant.star", 6)
            .iter()
            .all(|(text, _)| text != "str" && text != "range"));
        // Every file a name leads to is there to go on from.
        for label in [
            "child.star",
            "lib/parts.star",
            "lib/base.star",
            "@pf/prelude.star",
        ] {
            assert!(
                files.contains_key(label),
                "{label}: {:?}",
                files.keys().collect::<Vec<_>>()
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_name_in_a_layout_sheet_leads_to_where_its_schematic_binds_it() {
        let (dir, roots) = project(&[
            (
                "cabinet.star",
                "x1 = Component(\"X1\")\nfeed = Net(\"feed\")\n",
            ),
            (
                "cabinet.layout.star",
                "load(\"@pf/layout.star\", \"Panel\", \"Rail\")\nPanel(Rail(x1))\nfeed2 = feed\n",
            ),
        ]);
        let files = files(&roots, &[dir.join("cabinet.layout.star")]);
        let on = on_line(&files, "cabinet.layout.star", 2);
        assert!(
            on.contains(&("x1".into(), "cabinet.star:1:0".into())),
            "{on:?}"
        );
        assert_eq!(
            on_line(&files, "cabinet.layout.star", 3),
            [("feed".into(), "cabinet.star:2:0".into())]
        );
        // What it loads itself is its own.
        assert!(on_line(&files, "cabinet.layout.star", 2)
            .iter()
            .any(|(text, to)| text == "Panel" && to.starts_with("@pf/layout.star:")));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
