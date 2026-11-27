//! The `pf` command: its arguments, the live server, the watch loop and the
//! language server. Everything a build does is `pf-build`'s; this crate only
//! reads the command line, writes what a build returns, and serves it. A
//! simulation run is the same: `pf sim` and `pf bus` each read their
//! arguments and run one loop of `pf-sim` or `pf-ops`, and `pf sim run`
//! hands `pf-sim` the command line of this binary for each process it
//! starts.
pub mod lsp;
