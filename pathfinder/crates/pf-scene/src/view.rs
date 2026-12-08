//! A part seen from the front: the edges of its model a reader sees when
//! looking at it on its carrier, projected flat, as a drawing draws a part
//! its maker ships only as a solid.
//!
//! The model is first put in the part's frame (x right, y up, z out of the
//! wall towards the reader, as `pf_aspects::Solid` places it). An edge is
//! drawn where the model has one: between two faces that meet at more than
//! [`CREASE`] degrees, at the rim of an open face, and where a curved
//! surface turns away from the reader, its silhouette. Of each, only what
//! no nearer face hides is kept: the triangles are drawn into a depth
//! buffer of cells sized by [`CELLS`] and [`ACROSS`], and an edge is kept wherever it
//! is as near as the buffer in its cell. So a hole seen end on is a ring,
//! the back of a part is not drawn through its front, and an edge that lies
//! exactly on another, as a box's back edges lie on its outline, is drawn
//! once. What the depth buffer covers is the part's silhouette, the
//! outline a drawing fills so that what is behind the part is hidden.

use serde::{Deserialize, Serialize};

use crate::transform::{self, Matrix};
use crate::Model;

/// How sharply two faces meet, in degrees, for their shared edge to be
/// drawn: a turned surface's facets meet at less.
pub const CREASE: f64 = 25.0;

/// How many depth cells the longer side of a part is drawn into at most,
/// and the shorter at least: a depth cell is the larger of the two sizes
/// they give, so a long rail is not drawn into millions of cells.
pub const CELLS: f64 = 2400.0;
pub const ACROSS: f64 = 600.0;

/// The shortest run of an edge, in cells, drawn where the rest of the edge
/// is hidden.
const FLICKER: f64 = 6.0;

/// A part seen from the front, in mm in its own frame, y up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrontView {
    /// The box its drawn edges span: left, bottom, right, top.
    pub bounds: [f64; 4],
    /// Its visible edges as an SVG path, `M x y L x y …`, to 0.01 mm. The
    /// y axis runs up, so a drawing with y down flips it.
    pub path: String,
    /// How many edge runs it is made of.
    pub runs: usize,
    /// What it covers seen from the front, its silhouette, as an SVG path
    /// of closed outlines in mm, y up: a hole through the part is an
    /// outline inside another, so a drawing that fills it with the even-odd
    /// rule shows what is behind the part through it and nothing else.
    pub fill: String,
}

/// One edge of the welded mesh: its two ends, and the faces on it.
struct Edge {
    ends: [usize; 2],
    normals: Vec<[f64; 3]>,
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let length = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    (length > 1e-12).then(|| a.map(|v| v / length))
}

/// The front view of `model`, placed in the part's frame by `placing`.
/// None for a model with no triangle.
pub fn front(model: &Model, placing: &Matrix) -> Option<FrontView> {
    // Weld the corners the tessellator repeats on each face, so two faces
    // share the edge they meet on.
    let mut points: Vec<[f64; 3]> = vec![];
    let mut welded: std::collections::HashMap<[i64; 3], usize> = Default::default();
    let mut triangles: Vec<[usize; 3]> = vec![];
    for mesh in &model.meshes {
        let ids: Vec<usize> = (mesh.positions.iter())
            .map(|p| {
                let at = transform::apply(placing, p.map(f64::from));
                let key = at.map(|v| (v * 1e4).round() as i64);
                *welded.entry(key).or_insert_with(|| {
                    points.push(at);
                    points.len() - 1
                })
            })
            .collect();
        for t in mesh.indices.as_chunks::<3>().0 {
            let corner = t.map(|i| ids[i as usize]);
            if corner[0] != corner[1] && corner[1] != corner[2] && corner[0] != corner[2] {
                triangles.push(corner);
            }
        }
    }
    if triangles.is_empty() {
        return None;
    }
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for p in &points {
        for k in 0..3 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }

    // Every edge, with the facing of the triangles on it.
    let mut edges: std::collections::HashMap<(usize, usize), Edge> = Default::default();
    for t in &triangles {
        let [a, b, c] = t.map(|i| points[i]);
        let Some(normal) = unit(cross(
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        )) else {
            continue;
        };
        for (i, j) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let key = (i.min(j), i.max(j));
            edges
                .entry(key)
                .or_insert_with(|| Edge {
                    ends: [key.0, key.1],
                    normals: vec![],
                })
                .normals
                .push(normal);
        }
    }
    let crease = CREASE.to_radians().cos();
    let drawn = |edge: &Edge| match &edge.normals[..] {
        [_] => true,
        [a, b] => {
            let turn = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            let silhouette = (a[2] > 1e-9) != (b[2] > 1e-9);
            turn < crease || silhouette
        }
        // Where more than two faces meet, the model is not one closed
        // skin there; the edge is real.
        _ => true,
    };

    // The depth buffer, nearest z per cell.
    let (wide, tall) = ((high[0] - low[0]).max(1e-3), (high[1] - low[1]).max(1e-3));
    let cell = (wide.max(tall) / CELLS).max(wide.min(tall) / ACROSS);
    let columns = ((high[0] - low[0]) / cell).ceil() as usize + 3;
    let rows = ((high[1] - low[1]) / cell).ceil() as usize + 3;
    let mut depth = vec![f64::NEG_INFINITY; columns * rows];
    let to_cell = |p: [f64; 3]| [(p[0] - low[0]) / cell + 1.0, (p[1] - low[1]) / cell + 1.0];
    for t in &triangles {
        let [a, b, c] = t.map(|i| points[i]);
        let [pa, pb, pc] = [a, b, c].map(to_cell);
        let area = (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pc[0] - pa[0]) * (pb[1] - pa[1]);
        if area.abs() < 1e-12 {
            continue;
        }
        let x0 = pa[0].min(pb[0]).min(pc[0]).floor().max(0.0) as usize;
        let x1 = (pa[0].max(pb[0]).max(pc[0]).ceil() as usize).min(columns - 1);
        let y0 = pa[1].min(pb[1]).min(pc[1]).floor().max(0.0) as usize;
        let y1 = (pa[1].max(pb[1]).max(pc[1]).ceil() as usize).min(rows - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let w0 = ((pb[0] - px) * (pc[1] - py) - (pc[0] - px) * (pb[1] - py)) / area;
                let w1 = ((pc[0] - px) * (pa[1] - py) - (pa[0] - px) * (pc[1] - py)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-9 || w1 < -1e-9 || w2 < -1e-9 {
                    continue;
                }
                let z = w0 * a[2] + w1 * b[2] + w2 * c[2];
                let at = &mut depth[y * columns + x];
                if z > *at {
                    *at = z;
                }
            }
        }
    }
    // The nearest a surface comes to the reader at a point: its cell's.
    let nearest = |p: [f64; 2]| {
        let (x, y) = (p[0].floor(), p[1].floor());
        if x < 0.0 || y < 0.0 || x as usize >= columns || y as usize >= rows {
            return f64::NEG_INFINITY;
        }
        depth[y as usize * columns + x as usize]
    };
    // A point of an edge is seen where no face comes nearer than it by
    // more than a cell's slope allows.
    let slack = 3.0 * cell + 1e-3 * (high[2] - low[2]);

    let mut runs: Vec<[[f64; 2]; 2]> = vec![];
    let mut keys: Vec<&(usize, usize)> = edges.keys().collect();
    keys.sort();
    for key in keys {
        let edge = &edges[key];
        if !drawn(edge) {
            continue;
        }
        let [a, b] = edge.ends.map(|i| points[i]);
        let flat = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if flat < cell * 0.25 {
            continue;
        }
        let steps = ((flat / (cell * 0.5)).ceil() as usize).max(1);
        // A run of a few cells of an edge otherwise hidden is an edge that
        // lies along the outline, flickering in and out of the cells beside
        // it, and is not drawn.
        let mut keep = |from: f64, to: f64| {
            if (to - from) * flat >= FLICKER * cell || (from == 0.0 && to == 1.0) {
                runs.push(piece(a, b, from, to));
            }
        };
        let mut start: Option<f64> = None;
        let mut last = 0.0;
        for s in 0..=steps {
            let t = s as f64 / steps as f64;
            let p = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
            let seen = p[2] + slack >= nearest(to_cell(p));
            match (seen, start) {
                (true, None) => start = Some(t),
                (false, Some(from)) => {
                    keep(from, last);
                    start = None;
                }
                _ => {}
            }
            if seen {
                last = t;
            }
        }
        if let Some(from) = start {
            keep(from, 1.0);
        }
    }
    runs.retain(|[p, q]| (p[0] - q[0]).abs() > 1e-3 || (p[1] - q[1]).abs() > 1e-3);
    // An edge behind another that lies exactly on it, a box's back edge on
    // its outline, is drawn once.
    let mut seen_runs = std::collections::HashSet::new();
    runs.retain(|[p, q]| {
        let key = |a: &[f64; 2]| a.map(|v| (v * 100.0).round() as i64);
        let (a, b) = (key(p), key(q));
        seen_runs.insert(if a <= b { (a, b) } else { (b, a) })
    });

    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for point in runs.iter().flatten() {
        bounds = [
            bounds[0].min(point[0]),
            bounds[1].min(point[1]),
            bounds[2].max(point[0]),
            bounds[3].max(point[1]),
        ];
    }
    if runs.is_empty() {
        bounds = [low[0], low[1], high[0], high[1]];
    }
    // The runs joined end to end into lines, each simplified within
    // [`TOLERANCE`]: a turned surface's rim is a ring of short chords, and
    // a straight edge cut where another crossed it is one line again.
    let lines = chain(&runs);
    let count = runs.len();
    let number = |v: f64| {
        let text = format!("{:.2}", v);
        let text = text.trim_end_matches('0').trim_end_matches('.');
        if text == "-0" {
            "0".to_owned()
        } else {
            text.to_owned()
        }
    };
    let mut path = String::new();
    for line in lines {
        for (n, p) in simplify(&line, TOLERANCE).iter().enumerate() {
            path.push(if n == 0 { 'M' } else { 'L' });
            path.push_str(&format!("{} {}", number(p[0]), number(p[1])));
        }
    }
    // The silhouette: every cell a face covers, its outlines traced along
    // the cells' sides with what is covered on their left, each simplified
    // within a cell.
    let covered = |x: isize, y: isize| {
        x >= 0
            && y >= 0
            && (x as usize) < columns
            && (y as usize) < rows
            && depth[y as usize * columns + x as usize] > f64::NEG_INFINITY
    };
    let mut sides: std::collections::HashMap<[isize; 2], Vec<[isize; 2]>> = Default::default();
    for y in 0..rows as isize {
        for x in 0..columns as isize {
            if !covered(x, y) {
                continue;
            }
            for (open, from, to) in [
                (!covered(x, y - 1), [x, y], [x + 1, y]),
                (!covered(x + 1, y), [x + 1, y], [x + 1, y + 1]),
                (!covered(x, y + 1), [x + 1, y + 1], [x, y + 1]),
                (!covered(x - 1, y), [x, y + 1], [x, y]),
            ] {
                if open {
                    sides.entry(from).or_default().push(to);
                }
            }
        }
    }
    let corner = |c: [isize; 2]| {
        [
            low[0] + (c[0] as f64 - 1.0) * cell,
            low[1] + (c[1] as f64 - 1.0) * cell,
        ]
    };
    let mut starts: Vec<[isize; 2]> = sides.keys().copied().collect();
    starts.sort();
    let mut fill = String::new();
    for start in starts {
        while let Some(next) = sides.get_mut(&start).and_then(Vec::pop) {
            let mut ring = vec![start, next];
            let mut at = next;
            while at != start {
                let Some(step) = sides.get_mut(&at).and_then(Vec::pop) else {
                    break;
                };
                ring.push(step);
                at = step;
            }
            // A ring of a few cells is a speck, not an outline.
            if ring.len() < 9 {
                continue;
            }
            let points: Vec<[f64; 2]> = ring.iter().map(|c| corner(*c)).collect();
            let kept = simplify(&points, cell);
            if kept.len() < 4 {
                continue;
            }
            for (n, p) in kept[..kept.len() - 1].iter().enumerate() {
                fill.push(if n == 0 { 'M' } else { 'L' });
                fill.push_str(&format!("{} {}", number(p[0]), number(p[1])));
            }
            fill.push('Z');
        }
    }
    Some(FrontView {
        bounds: bounds.map(|v| (v * 100.0).round() / 100.0 + 0.0),
        path,
        runs: count,
        fill,
    })
}

/// How far a simplified line may stray from the edges it stands for, in mm.
pub const TOLERANCE: f64 = 0.02;

/// Runs joined into lines where one ends where another begins or ends,
/// each line as its points in order.
fn chain(runs: &[[[f64; 2]; 2]]) -> Vec<Vec<[f64; 2]>> {
    use std::collections::HashMap;
    let key = |p: &[f64; 2]| p.map(|v| (v * 100.0).round() as i64);
    let mut at: HashMap<[i64; 2], Vec<usize>> = HashMap::new();
    for (n, [p, q]) in runs.iter().enumerate() {
        at.entry(key(p)).or_default().push(n);
        at.entry(key(q)).or_default().push(n);
    }
    let mut used = vec![false; runs.len()];
    let mut lines = vec![];
    for first in 0..runs.len() {
        if used[first] {
            continue;
        }
        used[first] = true;
        let mut line = vec![runs[first][0], runs[first][1]];
        // Grow it forward from its last point, then backward from its first.
        for forward in [true, false] {
            loop {
                let end = if forward {
                    line[line.len() - 1]
                } else {
                    line[0]
                };
                let next = at
                    .get(&key(&end))
                    .and_then(|all| all.iter().find(|&&n| !used[n]).copied());
                let Some(n) = next else { break };
                used[n] = true;
                let [p, q] = runs[n];
                let far = if key(&p) == key(&end) { q } else { p };
                if forward {
                    line.push(far);
                } else {
                    line.insert(0, far);
                }
            }
        }
        lines.push(line);
    }
    lines
}

/// A line with every point dropped that it can lose and stay within
/// `tolerance` of itself (Douglas and Peucker).
fn simplify(line: &[[f64; 2]], tolerance: f64) -> Vec<[f64; 2]> {
    if line.len() < 3 {
        return line.to_vec();
    }
    let (a, b) = (line[0], line[line.len() - 1]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = (dx * dx + dy * dy).sqrt();
    let off = |p: &[f64; 2]| {
        if length < 1e-9 {
            ((p[0] - a[0]).powi(2) + (p[1] - a[1]).powi(2)).sqrt()
        } else {
            ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / length
        }
    };
    let (far, distance) = (line.iter().enumerate())
        .skip(1)
        .take(line.len() - 2)
        .map(|(n, p)| (n, off(p)))
        .fold(
            (0, 0.0),
            |best, one| if one.1 > best.1 { one } else { best },
        );
    if distance <= tolerance {
        return vec![a, b];
    }
    let mut head = simplify(&line[..=far], tolerance);
    head.pop();
    head.extend(simplify(&line[far..], tolerance));
    head
}

/// A model bought by length, a rail or a duct, cut to `length` along its
/// part's x: `placing` puts it in the part's frame, and the result is in
/// that frame. A model at least as long is cut at `length`, its faces
/// clipped there, as a perforated rail is the same along all of it; a
/// shorter one is stretched to it. Either way it runs from its own start.
pub fn along(model: &Model, placing: &Matrix, length: f64) -> Model {
    let turn = |n: [f32; 3]| {
        let n = n.map(f64::from);
        let m = placing;
        [0, 1, 2].map(|r| (m[r] * n[0] + m[4 + r] * n[1] + m[8 + r] * n[2]) as f32)
    };
    let placed: Vec<(Vec<[f64; 3]>, &crate::Triangles)> = (model.meshes.iter())
        .map(|mesh| {
            let points = (mesh.positions.iter())
                .map(|p| transform::apply(placing, p.map(f64::from)))
                .collect();
            (points, mesh)
        })
        .collect();
    let start = (placed.iter())
        .flat_map(|(points, _)| points.iter().map(|p| p[0]))
        .fold(f64::INFINITY, f64::min);
    let end = (placed.iter())
        .flat_map(|(points, _)| points.iter().map(|p| p[0]))
        .fold(f64::NEG_INFINITY, f64::max);
    let reach = start + length;
    let stretch = if end < reach && end > start {
        (reach - start) / (end - start)
    } else {
        1.0
    };
    let mut meshes = vec![];
    for (points, mesh) in placed {
        let mut cut = crate::Triangles::new(mesh.color);
        let corner = |i: u32| {
            let p = points[i as usize];
            let at = [start + (p[0] - start) * stretch, p[1], p[2]];
            (at, turn(mesh.normals[i as usize]))
        };
        for t in mesh.indices.as_chunks::<3>().0 {
            let ring = t.map(corner);
            for (a, b, c) in clip(&ring, reach) {
                for (p, n) in [a, b, c] {
                    cut.positions.push(p.map(|v| v as f32));
                    cut.normals.push(n);
                    cut.indices.push(cut.indices.len() as u32);
                }
            }
        }
        if !cut.indices.is_empty() {
            meshes.push(cut);
        }
    }
    Model {
        meshes,
        problems: model.problems.clone(),
    }
}

type Corner = ([f64; 3], [f32; 3]);

/// What of a triangle lies at or before `x`, as triangles.
fn clip(ring: &[Corner; 3], x: f64) -> Vec<(Corner, Corner, Corner)> {
    let inside = |c: &Corner| c.0[0] <= x + 1e-9;
    if ring.iter().all(inside) {
        return vec![(ring[0], ring[1], ring[2])];
    }
    if !ring.iter().any(inside) {
        return vec![];
    }
    // The polygon the plane leaves, in order, then fanned.
    let mut kept: Vec<Corner> = vec![];
    for k in 0..3 {
        let (a, b) = (ring[k], ring[(k + 1) % 3]);
        if inside(&a) {
            kept.push(a);
        }
        if inside(&a) != inside(&b) {
            let t = (x - a.0[0]) / (b.0[0] - a.0[0]);
            let p = [0, 1, 2].map(|i| a.0[i] + (b.0[i] - a.0[i]) * t);
            let n = [0, 1, 2].map(|i| a.1[i] + (b.1[i] - a.1[i]) * t as f32);
            kept.push((p, n));
        }
    }
    (1..kept.len() - 1)
        .map(|k| (kept[0], kept[k], kept[k + 1]))
        .collect()
}

/// The part of the edge from `a` to `b` between `from` and `to`, flat.
fn piece(a: [f64; 3], b: [f64; 3], from: f64, to: f64) -> [[f64; 2]; 2] {
    let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    [at(from), at(to)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Region, Triangles};

    /// A box `w` by `h` by `d` with its back on the wall.
    fn block(w: f64, h: f64, d: f64) -> Triangles {
        let mut t = Triangles::new([1.0; 4]);
        let outline = Region {
            outer: vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
            holes: vec![],
        };
        t.extrude(&outline, 0.0, d);
        t
    }

    fn view(meshes: Vec<Triangles>) -> FrontView {
        let model = Model {
            meshes,
            problems: vec![],
        };
        front(&model, &transform::IDENTITY).unwrap()
    }

    #[test]
    fn a_box_seen_from_the_front_is_its_outline_and_nothing_behind_it() {
        let seen = view(vec![block(10.0, 20.0, 5.0)]);
        assert_eq!(seen.bounds, [0.0, 0.0, 10.0, 20.0]);
        // Its four sides, each once: the back's edges lie exactly behind
        // the front's and are hidden by it.
        assert_eq!(seen.runs, 4, "{}", seen.path);
    }

    #[test]
    fn a_smaller_box_in_front_hides_what_is_behind_it() {
        // A plate 40 by 40, 2 deep, and a block 10 by 10 standing 10 out
        // of its middle: the plate's edges are seen, and the block's front.
        let mut front_block = block(10.0, 10.0, 10.0);
        for p in &mut front_block.positions {
            p[0] += 15.0;
            p[1] += 15.0;
        }
        let seen = view(vec![block(40.0, 40.0, 2.0), front_block]);
        assert_eq!(seen.bounds, [0.0, 0.0, 40.0, 40.0]);
        assert!(
            seen.path.contains("M15 15") || seen.path.contains("L15 15"),
            "{}",
            seen.path
        );
        // Nothing of the plate's front face is drawn inside the block's
        // outline: no point strictly inside 15..25 on both axes.
        let numbers: Vec<f64> = (seen.path.split(['M', 'L', ' ']))
            .filter_map(|n| n.parse().ok())
            .collect();
        for xy in numbers.chunks(2) {
            let inside = |v: f64| v > 15.01 && v < 24.99;
            assert!(!(inside(xy[0]) && inside(xy[1])), "{xy:?} in {}", seen.path);
        }
    }

    #[test]
    fn a_part_whose_up_runs_down_a_models_axis_is_seen_from_its_front() {
        // A body 36 wide (x), 120 deep (y) and 130 tall (z, down from 130),
        // with a 10 mm knob on its front, y 120, and a 4 mm one on top,
        // z 130. Its solid: right +x, up -z, origin (0, 0, 130); so the
        // reader looks along -y, at the front, and the knob is seen.
        let mut body = block(36.0, 120.0, 130.0);
        let mut front_knob = block(10.0, 10.0, 10.0);
        for p in &mut front_knob.positions {
            *p = [p[0] + 13.0, p[2] + 120.0, p[1] + 60.0];
        }
        let mut top_knob = block(4.0, 4.0, 4.0);
        for p in &mut top_knob.positions {
            p[0] += 16.0;
            p[1] += 50.0;
            p[2] += 130.0;
        }
        body.append(&front_knob);
        body.append(&top_knob);
        let placing = [
            1.0, 0.0, 0.0, 0.0, // x is right
            0.0, 0.0, 1.0, 0.0, // y is out of the wall
            0.0, -1.0, 0.0, 0.0, // z is down
            0.0, 130.0, 0.0, 1.0,
        ];
        let model = Model {
            meshes: vec![body],
            problems: vec![],
        };
        let seen = front(&model, &placing).unwrap();
        // 36 wide and 130 tall, with the top knob 4 mm over it.
        assert_eq!(seen.bounds, [0.0, -4.0, 36.0, 130.0]);
        // The front knob's outline, at x 13 to 23 and y 60 to 70 below the
        // top: 130 - 70 = 60 up to 70.
        for corner in ["13 60", "23 60", "23 70", "13 70"] {
            assert!(seen.path.contains(corner), "{corner} in {}", seen.path);
        }
    }

    #[test]
    fn the_silhouette_is_what_the_part_covers_and_a_hole_through_it_is_open() {
        let mut t = Triangles::new([1.0; 4]);
        let outline = Region {
            outer: vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]],
            holes: vec![vec![[5.0, 5.0], [15.0, 5.0], [15.0, 15.0], [5.0, 15.0]]],
        };
        t.extrude(&outline, 0.0, 3.0);
        let seen = view(vec![t]);
        // Two closed outlines: the part's and the hole's.
        assert_eq!(seen.fill.matches('Z').count(), 2, "{}", seen.fill);
        let numbers: Vec<f64> = (seen.fill.split(['M', 'L', 'Z', ' ']))
            .filter_map(|n| n.parse().ok())
            .collect();
        let near = |v: f64, to: &[f64]| to.iter().any(|t| (v - t).abs() < 0.1);
        assert!(
            numbers.iter().all(|v| near(*v, &[0.0, 5.0, 15.0, 20.0])),
            "{}",
            seen.fill
        );
    }

    #[test]
    fn a_model_bought_by_length_is_cut_to_it_or_stretched_to_it() {
        let long = Model {
            meshes: vec![block(100.0, 35.0, 7.5)],
            problems: vec![],
        };
        let extent = |m: &Model| {
            let xs = m
                .meshes
                .iter()
                .flat_map(|t| t.positions.iter().map(|p| p[0] as f64));
            let (lo, hi) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
                (a.min(x), b.max(x))
            });
            [lo, hi]
        };
        let cut = along(&long, &transform::IDENTITY, 60.0);
        assert_eq!(extent(&cut), [0.0, 60.0]);
        assert!(cut.triangles() >= long.triangles());
        let stretched = along(&long, &transform::IDENTITY, 250.0);
        assert_eq!(extent(&stretched), [0.0, 250.0]);
        assert_eq!(stretched.triangles(), long.triangles());
        // Seen from the front, the cut one is 60 long.
        let seen = front(&cut, &transform::IDENTITY).unwrap();
        assert_eq!(seen.bounds, [0.0, 0.0, 60.0, 35.0]);
    }

    #[test]
    fn the_part_is_seen_in_its_own_frame_as_its_solid_places_it() {
        // A model lying on its side: its z is the part's width.
        let placing = [
            0.0, 0.0, 1.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            -1.0, 0.0, 0.0, 0.0, //
            5.0, 0.0, 0.0, 1.0,
        ];
        let model = Model {
            meshes: vec![block(30.0, 20.0, 5.0)],
            problems: vec![],
        };
        let seen = front(&model, &placing).unwrap();
        assert_eq!(seen.bounds, [0.0, 0.0, 5.0, 20.0]);
    }
}
