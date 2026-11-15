//! What a file says about the names it defines, as an editor shows it on
//! hover: a function's own docstring, and for any other name the string
//! literal written on the line above its assignment, the convention the
//! Starlark language server reads.
use std::collections::BTreeMap;

use starlark::docs::{DocItem, DocMember, DocModule, DocProperty, DocString, DocStringKind};
use starlark::syntax::ast::{AssignTargetP, AstLiteral, Expr, Stmt};
use starlark::syntax::{AstModule, Dialect};
use starlark::typing::Ty;

use crate::{globals, EvalError, Store, PRELUDE};

/// The string literal written just above each top-level assignment, by the
/// name it assigns. A name assigned with nothing above it has none, and the
/// file's leading docstring documents the file, not the name below it.
pub fn assigned(ast: &AstModule) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let Stmt::Statements(stmts) = &ast.statement().node else {
        return found;
    };
    let mut above: Option<&str> = None;
    // The file's own docstring is the file's, not its first name's.
    for stmt in stmts.iter().skip(1) {
        match &stmt.node {
            Stmt::Assign(assign) => {
                if let (AssignTargetP::Identifier(name), Some(doc)) = (&assign.lhs.node, above) {
                    found.insert(name.node.ident.clone(), doc.to_owned());
                }
                above = None;
            }
            Stmt::Expression(expr) => {
                above = match &expr.node {
                    Expr::Literal(AstLiteral::String(text)) => Some(text.node.as_str()),
                    _ => None,
                };
            }
            _ => above = None,
        }
    }
    found
}

/// The documentation of every name a sheet may use without loading it: the
/// builtins, and the names the standard library's prelude gives every sheet.
/// This is what an editor shows on hover over such a name.
pub fn ambient() -> Result<DocModule, EvalError> {
    let mut docs = globals().documentation();
    let path = crate::absolute(&crate::standard_root()).join(PRELUDE);
    let source = std::fs::read_to_string(&path)
        .map_err(|e| EvalError::new(path.display().to_string(), e.to_string()))?;
    let ast = AstModule::parse(PRELUDE, source, &Dialect::Standard)
        .map_err(|e| EvalError::new(PRELUDE, e.to_string()))?;
    let written = assigned(&ast);
    let store = Store::for_names()?;
    if let Some(prelude) = store.prelude.borrow().as_ref() {
        for name in prelude.names() {
            let name = name.as_str();
            if name.starts_with('_') {
                continue;
            }
            let item = match prelude.get(name).map(|v| v.value().documentation()) {
                Ok(item @ DocItem::Member(DocMember::Function(_))) => item,
                _ => DocItem::Member(DocMember::Property(DocProperty {
                    docs: written
                        .get(name)
                        .and_then(|doc| DocString::from_docstring(DocStringKind::Starlark, doc)),
                    typ: Ty::any(),
                })),
            };
            docs.members.insert(name.to_owned(), item);
        }
    }
    Ok(docs)
}
