//! A scene: what an assembly looks like in space, as triangles a viewer can
//! turn, with every solid knowing which instance or node of the design it is.
//!
//! A scene is derived, never authored. An assembly crate that knows where its
//! parts are makes one ([`Scene`]): `pf-board` makes a board's from its
//! layout, its body and copper from the layout's own geometry and each part
//! from the STEP model its footprint carries. A cabinet's will be made the
//! same way, from its panel and the models of its parts.
//!
//! A STEP model becomes triangles here ([`tessellate`]), through Diode's
//! fork of Foxtrot, at build time: the built page carries triangles, and
//! needs no WebAssembly and no network to show them.
//!
//! # Frame
//!
//! Millimetres, right-handed, z up. A board lies in the xy plane with its
//! front copper at z = 0 and its body below; x is KiCad's x and y is KiCad's
//! y negated, so the scene is not mirrored.
use serde::Serialize;

/// One assembly's scene.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scene {
    /// The assembly it shows, by instance path.
    pub assembly: String,
    /// Triangle meshes, each of one colour. An item names the ones it is
    /// made of, so a model fitted forty times is stored once.
    pub meshes: Vec<Mesh>,
    /// What stands in the scene: each a set of meshes, placed.
    pub items: Vec<Item>,
    /// The corners of the box around everything, `[min, max]`.
    pub bounds: [[f64; 3]; 2],
}

/// Triangles of one colour, in the frame of the item that places them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mesh {
    /// Red, green, blue and opacity, each 0 to 1.
    pub color: [f32; 4],
    /// Vertex positions, three little-endian `f32` each, as base64.
    pub positions: String,
    /// Vertex normals, as `positions`.
    pub normals: String,
    /// Triangles, three little-endian `u32` vertex indices each, as base64.
    pub indices: String,
}

/// What an item is, which decides how a viewer draws and picks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ItemKind {
    /// The carrier: a board's laminate, a cabinet's plate.
    Body,
    /// A conductor on the carrier: a track, a pad, a via, a zone.
    Copper,
    /// Printed marking.
    Marking,
    /// A part of the design, from its model.
    Part,
}

/// One thing in a scene.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub kind: ItemKind,
    /// Indices into [`Scene::meshes`].
    pub meshes: Vec<usize>,
    /// Where the meshes stand: a 4 by 4 matrix, column-major, from the
    /// meshes' frame into the scene's.
    pub transform: [f64; 16],
    /// The instance it is, by path: selecting it selects that instance.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    /// The node it is part of, by id: following it follows that node.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// The layer it is on, where the assembly has layers (`F.Cu`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
}
