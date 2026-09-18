//! Pathfinder's graph IR, independent of the source language and viewer.

mod boundaries;
mod builder;
mod derive;
mod diff;
mod endpoints;
mod findings;
mod model;
mod review;

pub use boundaries::BOUNDARY_MODEL_VERSION;
pub use builder::{escape, unescape, Builder};
pub use derive::GraphError;
pub use diff::{diff, Changes, DesignDiff};
pub use model::*;
