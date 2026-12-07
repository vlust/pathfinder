//! A cabinet in 3D, starting from one part on what carries it: its maker's
//! model placed in the part's frame, as its `solid` states, on a rail at
//! its line or on a plate, as its `mount` states.
//!
//! The part's frame is the scene's: seen from the front, x runs right along
//! the part's width, y up along its height and z out of the wall, from the
//! plane it is mounted at. A cabinet's scene places the same frame on its
//! plate.

use pf_aspects::{Mount, Solid};
use pf_scene::transform::{self, Matrix};
use pf_scene::{Builder, Item, ItemKind, Region, Scene, Triangles};

/// How far a rail or a plate runs past the part on each side, so it reads
/// as what the part is on rather than as part of it.
const BEYOND: f64 = 15.0;

/// A plate's thickness, behind the wall face a part is mounted on.
const PLATE: f64 = 2.0;

/// A TS 35 × 7.5 rail's cross-section (EN 60715), across the rail and out
/// of the wall, its centre line at 0 and its front face at 0: brims 35 mm
/// across and 1 mm thick in front, a channel 27 mm across reaching 7.5 mm
/// back to the plate, its walls 1 mm thick.
const TS35: [[f64; 2]; 12] = [
    [-17.5, 0.0],
    [-12.5, 0.0],
    [-12.5, -6.5],
    [12.5, -6.5],
    [12.5, 0.0],
    [17.5, 0.0],
    [17.5, -1.0],
    [13.5, -1.0],
    [13.5, -7.5],
    [-13.5, -7.5],
    [-13.5, -1.0],
    [-17.5, -1.0],
];

const METAL: [f32; 4] = [0.74, 0.76, 0.79, 1.0];
const PLATE_COLOUR: [f32; 4] = [0.58, 0.6, 0.63, 1.0];

/// What carries a part `size` wide and tall, in the part's frame: a rail
/// running across it at its line, or a plate behind it. None for a part
/// that states no mount.
pub fn carrier(mount: Option<Mount>, size: [f64; 2]) -> Option<(Triangles, Matrix)> {
    let [width, height] = size;
    match mount? {
        Mount::Rail { line } => {
            let mut rail = Triangles::new(METAL);
            let profile = Region {
                outer: TS35.to_vec(),
                holes: vec![],
            };
            rail.extrude(&profile, -BEYOND, width + BEYOND);
            // The profile is drawn across the rail (its x) and out of the
            // wall (its y), and runs along its z: turned so it runs along
            // the part's width, at its line.
            let mut turned = transform::IDENTITY;
            turned[..12].copy_from_slice(&[
                0.0, 1.0, 0.0, 0.0, //
                0.0, 0.0, 1.0, 0.0, //
                1.0, 0.0, 0.0, 0.0,
            ]);
            turned[13] = line;
            Some((rail, turned))
        }
        Mount::Wall => {
            let mut plate = Triangles::new(PLATE_COLOUR);
            let (low, high) = ([-BEYOND, -BEYOND], [width + BEYOND, height + BEYOND]);
            let outline = Region {
                outer: vec![low, [high[0], low[1]], high, [low[0], high[1]]],
                holes: vec![],
            };
            plate.extrude(&outline, -PLATE, 0.0);
            Some((plate, transform::IDENTITY))
        }
    }
}

/// The scene of one part, named `name`, on its carrier: the model `step`
/// placed by `solid`, and what `mount` puts it on. A part's `size`, width
/// and height in mm, is what its part states; where it states none, the
/// placed model's.
pub fn part(
    name: &str,
    step: &[u8],
    solid: &Solid,
    mount: Option<Mount>,
    size: [Option<f64>; 2],
) -> Result<Scene, String> {
    let model = pf_scene::tessellate(step)?;
    let placing = solid.placing();
    let mut scene = Builder::new(name);
    let meshes: Vec<usize> = model.meshes.iter().filter_map(|m| scene.mesh(m)).collect();
    // The placed model's box, for a part that states no size.
    let mut extent = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for mesh in &model.meshes {
        let Some([low, high]) = mesh.bounds() else {
            continue;
        };
        for corner in 0..8 {
            let pick = |axis: usize| {
                if corner >> axis & 1 == 0 {
                    low[axis]
                } else {
                    high[axis]
                }
            };
            let p = transform::apply(&placing, [pick(0), pick(1), pick(2)]);
            extent = [
                extent[0].min(p[0]),
                extent[1].min(p[1]),
                extent[2].max(p[0]),
                extent[3].max(p[1]),
            ];
        }
    }
    let size = [
        size[0].unwrap_or(extent[2].max(0.0)),
        size[1].unwrap_or(extent[3].max(0.0)),
    ];
    if let Some((triangles, placed)) = carrier(mount, size) {
        if let Some(mesh) = scene.mesh(&triangles) {
            let mut item = Item::new(ItemKind::Body, vec![mesh]);
            item.transform = placed;
            scene.item(item);
        }
    }
    let mut part = Item::new(ItemKind::Part, meshes);
    part.transform = placing;
    scene.item(part);
    if mount.is_none() {
        scene.note(format!(
            "{name} states no mount, so it stands alone in its own frame"
        ));
    }
    for problem in model.problems {
        scene.note(problem);
    }
    Ok(scene.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(carrier: (Triangles, Matrix)) -> [[f64; 3]; 2] {
        let (triangles, m) = carrier;
        let [low, high] = triangles.bounds().unwrap();
        let (a, b) = (transform::apply(&m, low), transform::apply(&m, high));
        [
            [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])],
            [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])],
        ]
    }

    #[test]
    fn a_rail_runs_across_the_part_at_its_line_behind_its_mounting_plane() {
        let rail = carrier(Some(Mount::Rail { line: 36.2 }), [12.0, 100.0]).unwrap();
        let [low, high] = placed(rail);
        let close = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
        assert!(close(low, [-15.0, 36.2 - 17.5, -7.5]), "{low:?}");
        assert!(close(high, [27.0, 36.2 + 17.5, 0.0]), "{high:?}");
    }

    #[test]
    fn a_plate_is_behind_a_part_on_a_wall() {
        let plate = carrier(Some(Mount::Wall), [40.0, 60.0]).unwrap();
        let [low, high] = placed(plate);
        assert_eq!(low, [-15.0, -15.0, -2.0]);
        assert_eq!(high, [55.0, 75.0, 0.0]);
    }

    #[test]
    fn a_part_with_no_mount_has_no_carrier() {
        assert!(carrier(None, [1.0, 1.0]).is_none());
    }
}
