//! Everything a sheet can call says what it does, names each of its
//! parameters, and shows one use; and an editor shows it on hover.
use std::collections::BTreeSet;

use starlark::docs::{DocItem, DocMember};
use starlark::environment::GlobalsBuilder;
use starlark::syntax::ast::{AstLiteral, Expr, Stmt};
use starlark::syntax::{AstModule, Dialect};

/// A docstring's `Args:` section, by parameter name.
fn documented_params(doc: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut inside = false;
    for line in doc.lines() {
        let trimmed = line.trim();
        if trimmed == "Args:" {
            inside = true;
            continue;
        }
        if inside && !line.starts_with(' ') && !trimmed.is_empty() {
            inside = false;
        }
        if inside {
            if let Some((name, _)) = trimmed.split_once(':') {
                let name = name.trim_start_matches('*');
                if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    names.insert(name.to_owned());
                }
            }
        }
    }
    names
}

#[test]
fn every_public_std_name_is_documented_with_its_parameters_and_an_example() {
    let mut missing = vec![];
    let std = pf_eval::standard_root().unwrap();
    let mut files: Vec<_> = std::fs::read_dir(&std)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "star"))
        .collect();
    files.sort();
    for path in files {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let source = std::fs::read_to_string(&path).unwrap();
        let ast = AstModule::parse(&file, source, &Dialect::Standard).unwrap();
        let assigned = pf_eval::docs::assigned(&ast);
        let Stmt::Statements(stmts) = &ast.statement().node else {
            continue;
        };
        // A function the file rebinds to what `makes(...)` returns keeps
        // its own docstring.
        let mut defined = BTreeSet::new();
        for stmt in stmts {
            match &stmt.node {
                Stmt::Def(def) if !def.name.ident.starts_with('_') => {
                    let name = &def.name.ident;
                    defined.insert(name.clone());
                    let body = match &def.body.node {
                        Stmt::Statements(body) => body.first(),
                        _ => Some(&*def.body),
                    };
                    let doc = body.and_then(|first| match &first.node {
                        Stmt::Expression(expr) => match &expr.node {
                            Expr::Literal(AstLiteral::String(text)) => Some(text.node.clone()),
                            _ => None,
                        },
                        _ => None,
                    });
                    let Some(doc) = doc else {
                        missing.push(format!("{file}: {name} has no docstring"));
                        continue;
                    };
                    if !doc.contains("Examples:\n") {
                        missing.push(format!("{file}: {name} shows no example"));
                    }
                    let documented = documented_params(&doc);
                    for param in &def.params {
                        let Some(param) = param.split().0 else {
                            continue;
                        };
                        if !documented.contains(param.ident.as_str()) {
                            missing.push(format!(
                                "{file}: {name} does not say what {} is",
                                param.ident
                            ));
                        }
                    }
                }
                Stmt::Assign(assign) => {
                    let mut names = vec![];
                    assign
                        .lhs
                        .visit_lvalue(|name| names.push(name.ident.clone()));
                    for name in names.into_iter().filter(|n| !n.starts_with('_')) {
                        if !assigned.contains_key(&name) && !defined.contains(&name) {
                            missing.push(format!("{file}: {name} has no docstring above it"));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn every_builtin_is_documented_with_its_parameters_and_an_example() {
    let standard: BTreeSet<String> = GlobalsBuilder::standard()
        .build()
        .names()
        .map(|n| n.as_str().to_owned())
        .collect();
    let mut missing = vec![];
    for (name, item) in pf_eval::globals().documentation().members {
        if standard.contains(&name) {
            continue;
        }
        let DocItem::Member(DocMember::Function(function)) = item else {
            continue;
        };
        let Some(docs) = &function.docs else {
            missing.push(format!("{name} has no doc comment"));
            continue;
        };
        if docs.examples.as_deref().is_none_or(|e| e.trim().is_empty()) {
            missing.push(format!("{name} shows no example"));
        }
        for param in function.params.regular_params() {
            if param.docs.is_none() {
                missing.push(format!("{name} does not say what {} is", param.name));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn a_name_every_sheet_has_is_documented_where_an_editor_looks() {
    let docs = pf_eval::docs::ambient().unwrap();
    let names = pf_eval::ambient_names().unwrap();
    let mut missing = vec![];
    for name in names.iter().filter(|n| !n.starts_with('_')) {
        let Some(item) = docs.members.get(name) else {
            missing.push(format!("{name} is not in the editor's environment"));
            continue;
        };
        if item.get_doc_summary().is_none_or(str::is_empty) {
            missing.push(format!("{name} has no summary"));
        }
    }
    // The standard library's own names are checked above; here, what the
    // prelude adds and what the evaluator defines.
    let standard: BTreeSet<String> = GlobalsBuilder::standard()
        .build()
        .names()
        .map(|n| n.as_str().to_owned())
        .collect();
    missing.retain(|line| !standard.iter().any(|s| line.starts_with(&format!("{s} "))));
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}
