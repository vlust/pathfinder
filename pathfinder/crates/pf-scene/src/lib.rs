//! A scene: what an assembly looks like in space, as triangles a viewer can
//! turn, with every solid knowing which instance or node of the design it is.
//!
//! A scene is derived, never authored. An assembly crate that knows where its
//! parts are makes one ([`Scene`], through a [`Builder`]): `pf-board` makes a
//! board's from its layout, its body and copper from the layout's own
//! geometry and each part from the STEP model its footprint carries. A
//! cabinet's will be made the same way, from its panel and the models of its
//! parts.
//!
//! A part's model seen from the front, its visible edges projected flat,
//! is [`front`]: what a panel drawing draws for a part shipped only as a
//! solid.
//!
//! A STEP model becomes triangles here ([`tessellate`]), through Diode's
//! fork of Foxtrot, at build time: the built page carries triangles, and
//! needs no WebAssembly and no network to show them. Flat geometry (a board
//! outline) becomes a solid by [`Triangles::extrude`], and what lies on it (a
//! track, a zone fill, silkscreen) a face by [`Triangles::sheet`].
//!
//! # Frame
//!
//! Millimetres, right-handed, z up. A board lies in the xy plane with its
//! front copper at z = 0 and its body below; x is KiCad's x and y is KiCad's
//! y negated, so the scene is not mirrored.
//!
//! # What a viewer reads
//!
//! `meshes` are stored once each; `items` place them. To draw an item, take
//! each mesh it names, decode its three base64 arrays (little-endian `f32`
//! positions and normals, three per vertex, and `u32` indices, three per
//! triangle) and draw it with the item's `transform`, a column-major 4 by 4
//! matrix as WebGL takes it. `bounds` frames the whole scene.
use base64::Engine;
use serde::Serialize;

pub mod view;
pub use view::{along, front, Detail, FrontView};

/// One assembly's scene.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Scene {
    /// The assembly it shows, by instance path.
    pub assembly: String,
    /// Triangle meshes, each of one colour. An item names the ones it is
    /// made of, so a model fitted forty times is stored once.
    pub meshes: Vec<Mesh>,
    /// What stands in the scene: each a set of meshes, placed.
    pub items: Vec<Item>,
    /// The corners of the box around everything, `[min, max]`. A scene with
    /// nothing in it has both corners at the origin.
    pub bounds: [[f64; 3]; 2],
    /// What the scene leaves out or could not make, in words: a part with no
    /// model, a model that would not tessellate.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub notes: Vec<String>,
}

/// Triangles of one colour, in the frame of the item that places them.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "SceneItemKind")]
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
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(rename = "SceneItem")]
pub struct Item {
    pub kind: ItemKind,
    /// Indices into [`Scene::meshes`].
    pub meshes: Vec<usize>,
    /// Where the meshes stand: a 4 by 4 matrix, column-major, from the
    /// meshes' frame into the scene's.
    pub transform: [f64; 16],
    /// Where the meshes stand in a part's own frame, for a part placed on a
    /// carrier: on its footprint's origin, unturned, its top up, as a view
    /// of the part alone shows it. [`Item::transform`] is this, then the
    /// placing.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub own: Option<[f64; 16]>,
    /// The instance it is, by path: selecting it selects that instance.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub instance: Option<String>,
    /// For a part fitted to that instance, a printed tray or a housing,
    /// the role it is fitted in: a view of the instance alone can show it
    /// apart from its host.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fitted: Option<String>,
    /// The node it is part of, by id: following it follows that node.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub node: Option<String>,
    /// The layer it is on, where the assembly has layers (`F.Cu`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub layer: Option<String>,
}

impl Item {
    /// An item of `kind` made of `meshes`, standing where they were made.
    pub fn new(kind: ItemKind, meshes: Vec<usize>) -> Self {
        Self {
            kind,
            meshes,
            transform: transform::IDENTITY,
            own: None,
            instance: None,
            fitted: None,
            node: None,
            layer: None,
        }
    }
}

/// Triangles of one colour as they are made, before they are packed into a
/// [`Mesh`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Triangles {
    pub color: [f32; 4],
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

/// A flat region in the xy plane: an outer boundary and the holes in it,
/// each a closed ring of points that does not repeat its first point at its
/// end. Either direction of travel will do.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Region {
    pub outer: Vec<[f64; 2]>,
    pub holes: Vec<Vec<[f64; 2]>>,
}

impl Triangles {
    pub fn new(color: [f32; 4]) -> Self {
        Self {
            color,
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// How many triangles there are.
    pub fn count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Add another set of triangles, whatever its colour, as this one's.
    pub fn append(&mut self, other: &Triangles) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    /// Add `region` as a solid from z = `bottom` to z = `top`: its two faces
    /// and the walls of its boundary and of every hole, each wall flat.
    ///
    /// The faces are cut into triangles by earcut (Mapbox's ear clipping,
    /// the `earcut` crate). A constrained Delaunay triangulation such as
    /// Foxtrot's `cdt` gives better-shaped triangles, but refuses a ring that
    /// touches itself, and KiCad writes every zone fill so: one ring per
    /// island, its holes joined to the outside by slits of no width. Earcut
    /// takes such a ring, and holes, as they come, and never panics on
    /// them; a shape this degenerate only loses its slivers. A viewer
    /// shades flat faces, so the triangles' shape does not show.
    pub fn extrude(&mut self, region: &Region, bottom: f64, top: f64) {
        let Some(region) = wound(region) else {
            return;
        };
        self.face(&region, top, true);
        self.face(&region, bottom, false);
        for ring in std::iter::once(&region.outer).chain(&region.holes) {
            self.walls(ring, bottom, top);
        }
    }

    /// Add `region` as one face at height `z`, looking up or down: what is
    /// printed or plated on a carrier and has no thickness worth a wall. A
    /// board's copper is 35 µm on a body of 1.6 mm; as a solid its walls and
    /// its hidden face are five sixths of its triangles and show nothing.
    pub fn sheet(&mut self, region: &Region, z: f64, up: bool) {
        if let Some(region) = wound(region) {
            self.face(&region, z, up);
        }
    }

    /// One face of a region whose rings are already wound.
    fn face(&mut self, region: &Region, z: f64, up: bool) {
        let mut points = region.outer.clone();
        let mut starts = vec![];
        for hole in &region.holes {
            starts.push(points.len() as u32);
            points.extend_from_slice(hole);
        }
        let mut cut: Vec<u32> = vec![];
        earcut::Earcut::new().earcut(points.iter().copied(), &starts, &mut cut);
        let base = self.positions.len() as u32;
        let normal = [0.0, 0.0, if up { 1.0 } else { -1.0 }];
        for point in &points {
            self.positions
                .push([point[0] as f32, point[1] as f32, z as f32]);
            self.normals.push(normal);
        }
        for &[a, b, c] in cut.as_chunks::<3>().0 {
            let turn = cross(points[a as usize], points[b as usize], points[c as usize]);
            // Counter-clockwise seen from where the face looks.
            let (b, c) = if (turn > 0.0) == up { (b, c) } else { (c, b) };
            self.indices.extend([base + a, base + b, base + c]);
        }
    }

    /// The walls along one ring, each facing away from the solid. An outer
    /// ring runs counter-clockwise and a hole clockwise, so the solid is
    /// always on the left.
    fn walls(&mut self, ring: &[[f64; 2]], bottom: f64, top: f64) {
        for (i, p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let length = dx.hypot(dy);
            if length < 1e-9 {
                continue;
            }
            let normal = [(dy / length) as f32, (-dx / length) as f32, 0.0];
            let base = self.positions.len() as u32;
            for (x, y, z) in [
                (p[0], p[1], bottom),
                (q[0], q[1], bottom),
                (q[0], q[1], top),
                (p[0], p[1], top),
            ] {
                self.positions.push([x as f32, y as f32, z as f32]);
                self.normals.push(normal);
            }
            self.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    /// The box around the triangles, in their own frame.
    pub fn bounds(&self) -> Option<[[f64; 3]; 2]> {
        let mut points = self.positions.iter();
        let first = points.next()?.map(f64::from);
        Some(points.fold([first, first], |[low, high], p| {
            let p = p.map(f64::from);
            [
                [low[0].min(p[0]), low[1].min(p[1]), low[2].min(p[2])],
                [high[0].max(p[0]), high[1].max(p[1]), high[2].max(p[2])],
            ]
        }))
    }

    /// Packed for a viewer: each array as little-endian bytes in base64.
    pub fn pack(&self) -> Mesh {
        let floats = |values: &[[f32; 3]]| {
            let bytes: Vec<u8> = (values.iter().flatten())
                .flat_map(|v| v.to_le_bytes())
                .collect();
            base64::engine::general_purpose::STANDARD.encode(bytes)
        };
        let indices: Vec<u8> = self.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        Mesh {
            color: self.color,
            positions: floats(&self.positions),
            normals: floats(&self.normals),
            indices: base64::engine::general_purpose::STANDARD.encode(indices),
        }
    }
}

/// Twice the signed area of a triangle: positive when it turns
/// counter-clockwise.
fn cross(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Twice the signed area of a ring: positive when it runs counter-clockwise.
pub fn area(ring: &[[f64; 2]]) -> f64 {
    (0..ring.len())
        .map(|i| {
            let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
            p[0] * q[1] - q[0] * p[1]
        })
        .sum()
}

/// A region's rings wound for a solid on their left: the outer one
/// counter-clockwise, each hole clockwise. None when the outer ring is no
/// area.
fn wound(region: &Region) -> Option<Region> {
    let outer = ring(&region.outer, true);
    if outer.len() < 3 {
        return None;
    }
    let holes = (region.holes.iter())
        .map(|hole| ring(hole, false))
        .filter(|hole| hole.len() >= 3)
        .collect();
    Some(Region { outer, holes })
}

/// A ring with its closing point dropped, running counter-clockwise when
/// `outer` and clockwise when not.
fn ring(points: &[[f64; 2]], outer: bool) -> Vec<[f64; 2]> {
    let mut ring = points.to_vec();
    while ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    if (area(&ring) > 0.0) != outer {
        ring.reverse();
    }
    ring
}

/// Whether `point` is inside `ring`, by the even-odd rule.
pub fn inside(point: [f64; 2], ring: &[[f64; 2]]) -> bool {
    let mut within = false;
    for i in 0..ring.len() {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        if (p[1] > point[1]) != (q[1] > point[1]) {
            let x = p[0] + (point[1] - p[1]) / (q[1] - p[1]) * (q[0] - p[0]);
            if point[0] < x {
                within = !within;
            }
        }
    }
    within
}

/// Closed rings that do not cross, nested into regions: a ring inside an
/// even number of others is an outer boundary, and one inside an odd number
/// is a hole in the smallest ring around it.
pub fn regions(rings: &[Vec<[f64; 2]>]) -> Vec<Region> {
    let around = |i: usize| -> Vec<usize> {
        let Some(&probe) = rings[i].first() else {
            return vec![];
        };
        (0..rings.len())
            .filter(|&j| j != i && rings[j].len() >= 3 && inside(probe, &rings[j]))
            .collect()
    };
    let depth: Vec<Vec<usize>> = (0..rings.len()).map(around).collect();
    let mut regions: Vec<(usize, Region)> = vec![];
    for (i, containers) in depth.iter().enumerate() {
        if containers.len() % 2 == 0 && rings[i].len() >= 3 {
            regions.push((
                i,
                Region {
                    outer: rings[i].clone(),
                    holes: vec![],
                },
            ));
        }
    }
    for (i, containers) in depth.iter().enumerate() {
        if containers.len() % 2 == 1 && rings[i].len() >= 3 {
            // The smallest ring around it is the one inside all the others.
            let parent = (containers.iter()).copied().max_by_key(|&j| depth[j].len());
            if let Some(region) = regions.iter_mut().find(|(j, _)| Some(*j) == parent) {
                region.1.holes.push(rings[i].clone());
            }
        }
    }
    regions.into_iter().map(|(_, region)| region).collect()
}

/// A STEP model as triangles: one set per colour the model states, in the
/// model's own frame and units (millimetres for KiCad's models). Its frame
/// is the one the file places it in: a part the file places in an assembly
/// is moved by that placement from the coordinates its faces are written
/// in, as a CAD viewer shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub meshes: Vec<Triangles>,
    /// Whether the file states any colour. One that states none, an STL
    /// or a STEP file with no style, is drawn in its part's colour where
    /// the part states one, and grey where not.
    pub coloured: bool,
    /// Faces that could not be tessellated, in words. The rest of the model
    /// is there; these are missing from it.
    pub problems: Vec<String>,
}

impl Model {
    pub fn triangles(&self) -> usize {
        self.meshes.iter().map(Triangles::count).sum()
    }

    /// The model as bytes, every number as it is, for a cache to keep:
    /// [`Model::from_bytes`] reads back the same model.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![u8::from(self.coloured)];
        let count = |out: &mut Vec<u8>, n: usize| out.extend((n as u64).to_le_bytes());
        count(&mut out, self.meshes.len());
        for mesh in &self.meshes {
            out.extend(mesh.color.iter().flat_map(|v| v.to_le_bytes()));
            for points in [&mesh.positions, &mesh.normals] {
                count(&mut out, points.len());
                out.extend(points.iter().flatten().flat_map(|v| v.to_le_bytes()));
            }
            count(&mut out, mesh.indices.len());
            out.extend(mesh.indices.iter().flat_map(|v| v.to_le_bytes()));
        }
        count(&mut out, self.problems.len());
        for problem in &self.problems {
            count(&mut out, problem.len());
            out.extend(problem.as_bytes());
        }
        out
    }

    /// The model [`Model::to_bytes`] wrote; none for bytes it did not write.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut at: usize = 0;
        let mut take = |n: usize| -> Option<&[u8]> {
            let taken = bytes.get(at..at.checked_add(n)?)?;
            at += n;
            Some(taken)
        };
        fn word<const N: usize>(b: &[u8]) -> [u8; N] {
            b.try_into().expect("taken by its size")
        }
        macro_rules! count {
            () => {
                usize::try_from(u64::from_le_bytes(word(take(8)?))).ok()?
            };
        }
        macro_rules! floats {
            ($n:expr) => {
                (take(4usize.checked_mul($n)?)?.as_chunks::<4>().0.iter())
                    .map(|b| f32::from_le_bytes(*b))
            };
        }
        let coloured = match take(1)? {
            [0] => false,
            [1] => true,
            _ => return None,
        };
        let meshes = count!();
        let mut model = Model {
            meshes: Vec::with_capacity(meshes.min(1 << 16)),
            coloured,
            problems: vec![],
        };
        for _ in 0..meshes {
            let color: Vec<f32> = floats!(4).collect();
            let mut points = || -> Option<Vec<[f32; 3]>> {
                let n = count!();
                let flat: Vec<f32> = floats!(n.checked_mul(3)?).collect();
                Some(flat.as_chunks::<3>().0.to_vec())
            };
            let positions = points()?;
            let normals = points()?;
            let n = count!();
            let indices = (take(4usize.checked_mul(n)?)?.as_chunks::<4>().0.iter())
                .map(|b| u32::from_le_bytes(*b))
                .collect();
            model.meshes.push(Triangles {
                color: [color[0], color[1], color[2], color[3]],
                positions,
                normals,
                indices,
            });
        }
        for _ in 0..count!() {
            let n = count!();
            model
                .problems
                .push(String::from_utf8(take(n)?.to_vec()).ok()?);
        }
        (at == bytes.len()).then_some(model)
    }
}

/// The scene of one STEP model alone, in its own frame: an item that is a
/// part, of its meshes, named `assembly`. What the model loses in
/// tessellation is a note.
pub fn alone(assembly: &str, step: &[u8]) -> Result<Scene, String> {
    let model = tessellate(step)?;
    let mut scene = Builder::new(assembly);
    let meshes = model.meshes.iter().filter_map(|m| scene.mesh(m)).collect();
    scene.item(Item::new(ItemKind::Part, meshes));
    for problem in model.problems {
        scene.note(problem);
    }
    Ok(scene.finish())
}

/// The colour a mesh with none is drawn in: an STL states no colour.
const UNCOLOURED: [f32; 4] = [0.72, 0.74, 0.76, 1.0];

/// An STL mesh as a model: already triangles, binary or ASCII, its units
/// taken as millimetres, as OpenSCAD writes them. Each triangle's normal is
/// its own face's, so its edges stay sharp. A file that holds no triangle
/// is an error in words.
pub fn read_stl(bytes: &[u8]) -> Result<Model, String> {
    let mut mesh = Triangles::new(UNCOLOURED);
    let mut add = |corners: [[f32; 3]; 3]| {
        let [a, b, c] = corners;
        let (u, v) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if !(length > 0.0 && length.is_finite()) {
            return;
        }
        let normal = n.map(|v| v / length);
        for corner in corners {
            mesh.indices.push(mesh.positions.len() as u32);
            mesh.positions.push(corner);
            mesh.normals.push(normal);
        }
    };
    // A binary file is 80 bytes of header, a count, and 50 bytes a
    // triangle; an ASCII one starts `solid` and says `facet` and `vertex`.
    let binary = bytes.len() >= 84 && {
        let count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        bytes.len() == 84 + 50 * count
    };
    if binary {
        let float = |at: usize| {
            f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        // Each facet: its normal, which is recomputed, then three corners.
        for at in (84..bytes.len()).step_by(50) {
            let corner = |k: usize| [0, 1, 2].map(|i| float(at + 12 + 12 * k + 4 * i));
            add([corner(0), corner(1), corner(2)]);
        }
    } else {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| "the STL file is neither binary nor text".to_owned())?;
        let mut corners: Vec<[f32; 3]> = vec![];
        for line in text.lines() {
            let mut words = line.split_whitespace();
            if words.next() != Some("vertex") {
                continue;
            }
            let at: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
            let [x, y, z] = at[..] else {
                return Err(format!("an STL vertex is three numbers; got {line:?}"));
            };
            corners.push([x, y, z]);
            if corners.len() == 3 {
                add([corners[0], corners[1], corners[2]]);
                corners.clear();
            }
        }
    }
    if mesh.indices.is_empty() {
        return Err("the STL file holds no triangle".into());
    }
    Ok(Model {
        meshes: vec![mesh],
        coloured: false,
        problems: vec![],
    })
}

/// A maker's model as a model, by what its file is: an STL mesh as it is,
/// anything else as a STEP file tessellated.
pub fn read_model(file: &str, bytes: &[u8]) -> Result<Model, String> {
    if file.to_ascii_lowercase().ends_with(".stl") {
        read_stl(bytes)
    } else {
        tessellate(bytes)
    }
}

/// Tessellate a STEP file, keeping the colours it states. A model that
/// cannot be read, or yields no triangle, is an error in words; one that
/// loses some faces is a model with `problems`. Foxtrot can panic on a
/// malformed file, and that is caught and reported the same way.
pub fn tessellate(step: &[u8]) -> Result<Model, String> {
    let run = std::panic::catch_unwind(|| triangulate::colored_mesh::tessellate_step_bytes(step));
    let (mesh, stats) = match run {
        Ok(result) => {
            result.map_err(|error| format!("the STEP file could not be read: {error}"))?
        }
        Err(panic) => {
            let what = (panic.downcast_ref::<String>().cloned())
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            return Err(format!("the tessellator failed on this model: {what}"));
        }
    };
    let mut problems = vec![];
    if !stats.failures.is_empty() {
        let mut kinds: Vec<String> = (stats.failures.iter())
            .map(|failure| format!("{:?}", failure.kind).to_lowercase())
            .collect();
        kinds.sort();
        kinds.dedup();
        problems.push(format!(
            "{} of {} faces could not be tessellated ({})",
            stats.failures.len(),
            stats.num_faces,
            kinds.join(", ")
        ));
    }
    let meshes: Vec<Triangles> = (mesh.submeshes.into_iter())
        .filter(|sub| !sub.indices.is_empty())
        .map(|sub| {
            let mut triangles = Triangles {
                color: sub.color,
                positions: sub.positions,
                normals: sub.normals,
                indices: sub.indices,
            };
            repair_normals(&mut triangles);
            triangles
        })
        .collect();
    if meshes.is_empty() {
        return Err(match problems.pop() {
            Some(problem) => format!("no face could be tessellated: {problem}"),
            None => "the model has no faces".into(),
        });
    }
    Ok(Model {
        meshes,
        coloured: states_colour(step),
        problems,
    })
}

/// Whether a STEP file states a colour anywhere: an RGB colour or one of
/// the standard's named ones. Its faces with no style are tessellated in a
/// grey of the tessellator's own.
fn states_colour(step: &[u8]) -> bool {
    let has = |word: &[u8]| step.windows(word.len()).any(|w| w == word);
    has(b"COLOUR_RGB") || has(b"PRE_DEFINED_COLOUR")
}

/// Give every vertex a unit normal. Foxtrot leaves a zero normal where the
/// surface has none, at a cone's tip or on a degenerate patch: those take
/// the area-weighted normal of their triangles.
fn repair_normals(mesh: &mut Triangles) {
    let unit = |n: &[f32; 3]| {
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        length.is_finite() && (length - 1.0).abs() < 1e-3
    };
    if mesh.normals.iter().all(unit) {
        return;
    }
    let mut sums = vec![[0f32; 3]; mesh.positions.len()];
    for t in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
        let (u, v) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let face = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        for &i in t {
            for k in 0..3 {
                sums[i as usize][k] += face[k];
            }
        }
    }
    for (normal, sum) in mesh.normals.iter_mut().zip(sums) {
        if !unit(normal) {
            let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
            *normal = if length > 0.0 && length.is_finite() {
                sum.map(|v| v / length)
            } else {
                [0.0, 0.0, 1.0]
            };
        }
    }
}

/// Makes a [`Scene`]: meshes stored once, items placing them, and the box
/// around everything kept as items are added.
#[derive(Debug, Clone)]
pub struct Builder {
    assembly: String,
    meshes: Vec<Mesh>,
    /// The box around each mesh, in its own frame.
    boxes: Vec<[[f64; 3]; 2]>,
    items: Vec<Item>,
    bounds: Option<[[f64; 3]; 2]>,
    notes: Vec<String>,
}

impl Builder {
    pub fn new(assembly: impl Into<String>) -> Self {
        Self {
            assembly: assembly.into(),
            meshes: vec![],
            boxes: vec![],
            items: vec![],
            bounds: None,
            notes: vec![],
        }
    }

    /// Store a mesh, and say which it is. None when it has no triangles.
    pub fn mesh(&mut self, triangles: &Triangles) -> Option<usize> {
        let bounds = triangles.bounds().filter(|_| !triangles.is_empty())?;
        self.meshes.push(triangles.pack());
        self.boxes.push(bounds);
        Some(self.meshes.len() - 1)
    }

    /// Add an item. The scene's box grows to hold the corners of each of its
    /// meshes' boxes, placed: exact for a turn by a right angle, a little
    /// generous for any other.
    pub fn item(&mut self, item: Item) {
        for &mesh in &item.meshes {
            let [low, high] = self.boxes[mesh];
            for corner in 0..8 {
                let pick = |axis: usize| {
                    if corner >> axis & 1 == 0 {
                        low[axis]
                    } else {
                        high[axis]
                    }
                };
                let p = transform::apply(&item.transform, [pick(0), pick(1), pick(2)]);
                let grown = match self.bounds {
                    None => [p, p],
                    Some([l, h]) => [
                        [l[0].min(p[0]), l[1].min(p[1]), l[2].min(p[2])],
                        [h[0].max(p[0]), h[1].max(p[1]), h[2].max(p[2])],
                    ],
                };
                self.bounds = Some(grown);
            }
        }
        self.items.push(item);
    }

    /// Say what the scene leaves out.
    pub fn note(&mut self, note: impl Into<String>) {
        self.notes.push(note.into());
    }

    pub fn finish(self) -> Scene {
        Scene {
            assembly: self.assembly,
            meshes: self.meshes,
            items: self.items,
            bounds: self.bounds.unwrap_or_default(),
            notes: self.notes,
        }
    }
}

/// 4 by 4 matrices, column-major as [`Item::transform`] is, composed as
/// `multiply(outer, inner)`: `inner` applies first.
pub mod transform {
    pub type Matrix = [f64; 16];

    pub const IDENTITY: Matrix = [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ];

    pub fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
        let mut out = [0.0; 16];
        for column in 0..4 {
            for row in 0..4 {
                out[column * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum();
            }
        }
        out
    }

    /// Compose in order of application: the first matrix applies first.
    pub fn chain(steps: &[Matrix]) -> Matrix {
        steps
            .iter()
            .fold(IDENTITY, |done, step| multiply(step, &done))
    }

    pub fn translation(by: [f64; 3]) -> Matrix {
        let mut m = IDENTITY;
        m[12..15].copy_from_slice(&by);
        m
    }

    pub fn scale(by: [f64; 3]) -> Matrix {
        let mut m = IDENTITY;
        (m[0], m[5], m[10]) = (by[0], by[1], by[2]);
        m
    }

    /// A turn about one axis (0 is x, 1 is y, 2 is z), counter-clockwise
    /// seen from the axis's positive end, in degrees.
    pub fn rotation(axis: usize, degrees: f64) -> Matrix {
        let (s, c) = degrees.to_radians().sin_cos();
        // Exact quarter turns keep a part on its grid.
        let snap = |v: f64| if v.abs() < 1e-12 { 0.0 } else { v };
        let (s, c) = (snap(s), snap(c));
        let (i, j) = match axis {
            0 => (1, 2),
            1 => (2, 0),
            _ => (0, 1),
        };
        let mut m = IDENTITY;
        m[i * 4 + i] = c;
        m[i * 4 + j] = s;
        m[j * 4 + i] = -s;
        m[j * 4 + j] = c;
        m
    }

    pub fn apply(m: &Matrix, p: [f64; 3]) -> [f64; 3] {
        let at = |row: usize| m[row] * p[0] + m[4 + row] * p[1] + m[8 + row] * p[2] + m[12 + row];
        [at(0), at(1), at(2)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(at: [f64; 2], side: f64) -> Vec<[f64; 2]> {
        let [x, y] = at;
        vec![[x, y], [x + side, y], [x + side, y + side], [x, y + side]]
    }

    #[test]
    fn an_extruded_square_has_two_faces_and_four_walls_facing_out() {
        let mut solid = Triangles::new([1.0; 4]);
        let region = Region {
            outer: square([0.0, 0.0], 10.0),
            holes: vec![],
        };
        solid.extrude(&region, -1.5, 0.0);
        // Two triangles a face, two a wall.
        assert_eq!(solid.count(), 2 + 2 + 4 * 2);
        assert_eq!(solid.bounds(), Some([[0.0, 0.0, -1.5], [10.0, 10.0, 0.0]]));
        // Every triangle turns counter-clockwise about its own normal.
        for t in solid.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| solid.positions[i as usize].map(f64::from));
            let n = solid.normals[t[0] as usize].map(f64::from);
            let (u, v) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let face = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            assert!(face[0] * n[0] + face[1] * n[1] + face[2] * n[2] > 0.0);
        }
    }

    #[test]
    fn a_sheet_is_one_face_looking_the_way_it_is_told() {
        for up in [true, false] {
            let mut mesh = Triangles::new([1.0; 4]);
            let region = Region {
                outer: square([0.0, 0.0], 2.0),
                holes: vec![],
            };
            mesh.sheet(&region, 0.5, up);
            assert_eq!((mesh.positions.len(), mesh.count()), (4, 2));
            let sign = if up { 1.0 } else { -1.0 };
            assert!(mesh.normals.iter().all(|n| *n == [0.0, 0.0, sign]));
            assert!(mesh.positions.iter().all(|p| p[2] == 0.5));
            for &[a, b, c] in mesh.indices.as_chunks::<3>().0 {
                let at = |i: u32| {
                    let p = mesh.positions[i as usize];
                    [f64::from(p[0]), f64::from(p[1])]
                };
                assert_eq!(cross(at(a), at(b), at(c)) > 0.0, up);
            }
        }
    }

    #[test]
    fn a_hole_is_left_open_and_walled() {
        let mut solid = Triangles::new([1.0; 4]);
        let region = Region {
            outer: square([0.0, 0.0], 10.0),
            holes: vec![square([4.0, 4.0], 2.0)],
        };
        solid.extrude(&region, 0.0, 1.0);
        // A square with a square hole is eight triangles a face.
        assert_eq!(solid.count(), 8 + 8 + 8 * 2);
        let tops: Vec<[f32; 3]> = (solid.indices.as_chunks::<3>().0.iter())
            .filter(|t| solid.normals[t[0] as usize][2] > 0.5)
            .map(|t| {
                let [a, b, c] = t.map(|i| solid.positions[i as usize]);
                [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0, 0.0]
            })
            .collect();
        assert!(tops
            .iter()
            .all(|c| !inside([c[0] as f64, c[1] as f64], &square([4.0, 4.0], 2.0))));
    }

    #[test]
    fn rings_nest_into_regions_by_depth() {
        let rings = vec![
            square([0.0, 0.0], 10.0),
            square([2.0, 2.0], 6.0),
            square([4.0, 4.0], 2.0),
            square([20.0, 0.0], 5.0),
        ];
        let regions = regions(&rings);
        assert_eq!(regions.len(), 3);
        assert_eq!(regions[0].holes, vec![square([2.0, 2.0], 6.0)]);
        assert_eq!(regions[1].outer, square([4.0, 4.0], 2.0));
        assert!(regions[2].holes.is_empty());
    }

    #[test]
    fn a_mesh_packs_as_little_endian_base64() {
        let mesh = Triangles {
            color: [1.0, 0.0, 0.0, 1.0],
            positions: vec![[1.0, 0.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]],
            indices: vec![0, 0, 0],
        }
        .pack();
        // 1.0f32 is 0x3f800000.
        assert_eq!(mesh.positions, "AACAPwAAAAAAAAAA");
        assert_eq!(mesh.indices, "AAAAAAAAAAAAAAAA");
    }

    #[test]
    fn transforms_compose_in_the_order_they_apply() {
        use transform::*;
        let m = chain(&[translation([1.0, 0.0, 0.0]), rotation(2, 90.0)]);
        let p = apply(&m, [0.0, 0.0, 0.0]);
        assert!((p[0] - 0.0).abs() < 1e-12 && (p[1] - 1.0).abs() < 1e-12);
        let flip = rotation(0, 180.0);
        assert_eq!(apply(&flip, [1.0, 2.0, 3.0]), [1.0, -2.0, -3.0]);
    }

    #[test]
    fn the_scene_box_holds_every_placed_mesh() {
        let mut builder = Builder::new("a");
        let mut cube = Triangles::new([1.0; 4]);
        cube.extrude(
            &Region {
                outer: square([0.0, 0.0], 1.0),
                holes: vec![],
            },
            0.0,
            1.0,
        );
        let mesh = builder.mesh(&cube).unwrap();
        assert_eq!(builder.mesh(&Triangles::default()), None);
        let mut item = Item::new(ItemKind::Part, vec![mesh]);
        item.transform = transform::translation([10.0, 0.0, -5.0]);
        builder.item(item);
        let scene = builder.finish();
        assert_eq!(scene.bounds, [[10.0, 0.0, -5.0], [11.0, 1.0, -4.0]]);
        assert_eq!(scene.meshes.len(), 1);
    }

    #[test]
    fn an_stl_mesh_is_read_as_it_is_binary_or_text() {
        let text = "solid t\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 10 0 0\nvertex 0 5 0\nendloop\nendfacet\nendsolid t\n";
        let model = read_stl(text.as_bytes()).unwrap();
        assert_eq!(model.triangles(), 1);
        assert_eq!(
            model.meshes[0].bounds().unwrap(),
            [[0.0, 0.0, 0.0], [10.0, 5.0, 0.0]]
        );
        let mut binary = vec![0u8; 80];
        binary.extend(1u32.to_le_bytes());
        for v in [
            0.0f32, 0.0, 1.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 5.0, 2.0,
        ] {
            binary.extend(v.to_le_bytes());
        }
        binary.extend([0u8, 0]);
        let model = read_model("part.STL", &binary).unwrap();
        assert_eq!(
            model.meshes[0].bounds().unwrap(),
            [[0.0, 0.0, 0.0], [10.0, 5.0, 2.0]]
        );
        assert!(read_stl(b"solid empty\nendsolid empty\n").is_err());
    }

    #[test]
    fn a_file_that_is_no_step_is_an_error_in_words() {
        let error = tessellate(b"not a step file").unwrap_err();
        assert!(!error.is_empty());
    }

    #[test]
    fn a_model_reads_back_from_its_bytes_as_it_was() {
        let mut cube = Triangles::new([0.25, 0.5, 0.75, 1.0]);
        cube.extrude(
            &Region {
                outer: square([0.1, 0.2], 1.3),
                holes: vec![],
            },
            -0.5,
            f64::from(f32::MAX),
        );
        let model = Model {
            meshes: vec![cube, Triangles::new([1.0; 4])],
            coloured: true,
            problems: vec!["2 of 9 faces could not be tessellated (ü)".into()],
        };
        let bytes = model.to_bytes();
        assert_eq!(Model::from_bytes(&bytes), Some(model));
        // Cut short or run on, the bytes are no model.
        assert_eq!(Model::from_bytes(&bytes[..bytes.len() - 1]), None);
        assert_eq!(Model::from_bytes(&[bytes.as_slice(), &[0]].concat()), None);
    }
}
