//! Starlark evaluation is implemented in phases 2–3. Keep the boundary explicit.

use std::path::Path;

use pf_graph::Design;
use thiserror::Error;

#[derive(Debug, Error)]
#[error("Starlark evaluation is not implemented yet ({path}); use `pf build --demo` to try the scaffold")]
pub struct EvalError {
    path: String,
}

pub fn evaluate(path: &Path) -> Result<Design, EvalError> {
    Err(EvalError {
        path: path.display().to_string(),
    })
}
