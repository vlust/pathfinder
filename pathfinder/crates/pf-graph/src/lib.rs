//! Pathfinder's graph IR, independent of the source language and viewer.

mod builder;
mod derive;
mod diff;
mod endpoints;
mod model;
mod review;

pub use builder::{escape, unescape, Builder};
pub use derive::GraphError;
pub use diff::{diff, Changes, DesignDiff};
pub use model::*;
