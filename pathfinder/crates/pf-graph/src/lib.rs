//! Pathfinder's graph IR, independent of the source language and viewer.

mod access;
mod boundaries;
mod builder;
mod derive;
mod diff;
mod findings;
mod mating;
mod model;
mod overlay;
mod read;
mod review;

pub use access::AccessTarget;
pub use boundaries::BOUNDARY_MODEL_VERSION;
pub use builder::{escape, unescape, Builder};
pub use derive::GraphError;
pub use diff::{diff, Changes, DesignDiff};
pub use model::*;
pub use overlay::{Overlay, OverlayEntry};
pub use read::{InstanceFacts, ReadModel, READ_MODEL_VERSION};
