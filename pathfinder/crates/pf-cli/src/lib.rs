//! The `pf` command: its arguments, the live server, the watch loop and the
//! language server. Everything a build does is `pf-build`'s; this crate only
//! reads the command line, writes what a build returns, and serves it.
pub mod lsp;
