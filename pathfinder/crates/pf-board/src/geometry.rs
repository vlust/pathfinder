//! Plane geometry in board coordinates (KiCad's frame: x right, y down, mm):
//! arcs from three points, curves and round ends as polylines, and the
//! copper outline of a pad. Everything here flattens to straight edges no
//! more than [`TOLERANCE`] from the true curve.
use pf_scene::Region;

use crate::layout::{Drawn, Pad, PadShape, Shape};

/// How far a straight edge may stray from the curve it stands for, in mm.
pub const TOLERANCE: f64 = 0.005;

pub type Point = [f64; 2];

/// A length on KiCad's own grid, the nanometre: a point that was computed
/// (turned, or found on a curve) keeps no more digits than the file could
/// have written.
pub fn nm(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

pub fn grid(p: Point) -> Point {
    [nm(p[0]), nm(p[1])]
}

pub fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Turn a point about the origin by `degrees` in KiCad's sense: counter-
/// clockwise as seen on the front, which in a frame with y down is
/// `x cos + y sin, -x sin + y cos`.
pub fn rotate(p: Point, degrees: f64) -> Point {
    if degrees == 0.0 {
        return p;
    }
    let (s, c) = degrees.to_radians().sin_cos();
    [p[0] * c + p[1] * s, -p[0] * s + p[1] * c]
}

/// The centre and radius of the circle through three points; None when
/// they lie on one line.
pub fn circle_through(a: Point, b: Point, c: Point) -> Option<(Point, f64)> {
    let d = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    if d.abs() < 1e-12 {
        return None;
    }
    let sq = |p: Point| p[0] * p[0] + p[1] * p[1];
    let x = (sq(a) * (b[1] - c[1]) + sq(b) * (c[1] - a[1]) + sq(c) * (a[1] - b[1])) / d;
    let y = (sq(a) * (c[0] - b[0]) + sq(b) * (a[0] - c[0]) + sq(c) * (b[0] - a[0])) / d;
    let centre = [x, y];
    Some((grid(centre), nm(distance(centre, a))))
}

/// How many straight edges a curve of `radius` turning through `sweep`
/// radians needs to stay within [`TOLERANCE`].
fn steps(radius: f64, sweep: f64) -> usize {
    if radius <= TOLERANCE {
        return 1;
    }
    let step = 2.0 * (1.0 - TOLERANCE / radius).clamp(-1.0, 1.0).acos();
    ((sweep.abs() / step).ceil() as usize).clamp(1, 256)
}

/// An arc from `start` through `mid` to `end`, as a polyline that begins at
/// `start` and ends at `end`.
pub fn arc_points(start: Point, mid: Point, end: Point) -> Vec<Point> {
    let Some((centre, radius)) = circle_through(start, mid, end) else {
        return vec![start, end];
    };
    let angle = |p: Point| (p[1] - centre[1]).atan2(p[0] - centre[0]);
    let (a0, am, a1) = (angle(start), angle(mid), angle(end));
    let tau = std::f64::consts::TAU;
    let forward = |from: f64, to: f64| (to - from).rem_euclid(tau);
    // The sweep that passes through the middle point.
    let sweep = if forward(a0, am) <= forward(a0, a1) {
        forward(a0, a1)
    } else {
        forward(a0, a1) - tau
    };
    let n = steps(radius, sweep);
    let mut points: Vec<Point> = (0..n)
        .map(|i| {
            let t = a0 + sweep * i as f64 / n as f64;
            [centre[0] + radius * t.cos(), centre[1] + radius * t.sin()]
        })
        .collect();
    points[0] = start;
    points.push(end);
    points
}

/// A whole circle as a closed ring, first point not repeated.
pub fn circle_points(centre: Point, radius: f64) -> Vec<Point> {
    let n = steps(radius, std::f64::consts::TAU).max(8);
    (0..n)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / n as f64;
            [centre[0] + radius * t.cos(), centre[1] + radius * t.sin()]
        })
        .collect()
}

/// A cubic Bézier curve as a polyline from its first to its last point.
pub fn curve_points(p: &[Point; 4]) -> Vec<Point> {
    let length = distance(p[0], p[1]) + distance(p[1], p[2]) + distance(p[2], p[3]);
    let n = ((length / 0.1).ceil() as usize).clamp(4, 64);
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            [
                (0..4).map(|k| w[k] * p[k][0]).sum(),
                (0..4).map(|k| w[k] * p[k][1]).sum(),
            ]
        })
        .collect()
}

/// The outline of a stroke of width `2 r` from `a` to `b` with round ends:
/// a track, a line of silkscreen, a via when `a` is `b`.
pub fn capsule(a: Point, b: Point, r: f64) -> Vec<Point> {
    let length = distance(a, b);
    if length < 1e-9 {
        return circle_points(a, r);
    }
    let heading = (b[1] - a[1]).atan2(b[0] - a[0]);
    let half = steps(r, std::f64::consts::PI).max(4);
    let mut ring = vec![];
    for (centre, from) in [
        (b, heading - std::f64::consts::FRAC_PI_2),
        (a, heading + std::f64::consts::FRAC_PI_2),
    ] {
        for i in 0..=half {
            let t = from + std::f64::consts::PI * i as f64 / half as f64;
            ring.push([centre[0] + r * t.cos(), centre[1] + r * t.sin()]);
        }
    }
    ring
}

/// A polyline stroked `width` wide, as one capsule per edge.
pub fn stroke(points: &[Point], width: f64) -> Vec<Region> {
    let r = (width / 2.0).max(TOLERANCE);
    points
        .windows(2)
        .map(|pair| Region {
            outer: capsule(pair[0], pair[1], r),
            holes: vec![],
        })
        .collect()
}

/// A closed ring stroked `width` wide: a band with the ring along its
/// middle. A ring too small for its stroke is a filled disc.
fn band(ring: &[Point], width: f64) -> Vec<Region> {
    let mut closed = ring.to_vec();
    closed.extend(ring.first());
    stroke(&closed, width)
}

/// What a drawn shape covers, as regions in board coordinates: a stroke
/// of its outline, and its inside when filled. Text is not drawn as
/// regions: its strokes need a font, and a scene leaves it out.
pub fn regions(drawn: &Drawn) -> Vec<Region> {
    let filled = |ring: Vec<Point>| -> Vec<Region> {
        let mut out = vec![];
        if drawn.fill {
            out.push(Region {
                outer: ring.clone(),
                holes: vec![],
            });
        }
        if drawn.width > 0.0 {
            out.extend(band(&ring, drawn.width));
        }
        out
    };
    match &drawn.shape {
        Shape::Line { start, end } => stroke(&[*start, *end], drawn.width),
        Shape::Arc {
            start, mid, end, ..
        } => stroke(&arc_points(*start, *mid, *end), drawn.width),
        Shape::Curve { points } => stroke(&curve_points(points), drawn.width),
        Shape::Circle { centre, radius } => filled(circle_points(*centre, *radius)),
        Shape::Polygon { points } => filled(points.clone()),
        Shape::Text { .. } => vec![],
    }
}

/// A closed ring for a drawn shape that encloses something (an outline's
/// circle, rectangle or polygon), or the polyline of one that does not.
pub fn path(shape: &Shape) -> (Vec<Point>, bool) {
    match shape {
        Shape::Line { start, end } => (vec![*start, *end], false),
        Shape::Arc {
            start, mid, end, ..
        } => (arc_points(*start, *mid, *end), false),
        Shape::Curve { points } => (curve_points(points), false),
        Shape::Circle { centre, radius } => (circle_points(*centre, *radius), true),
        Shape::Polygon { points } => (points.clone(), true),
        Shape::Text { .. } => (vec![], false),
    }
}

/// A rectangle `size` wide and high, centred on the origin, its corners
/// rounded by `radius` and cut by `chamfer` where `cut` says: top left,
/// top right, bottom right, bottom left, with y down.
fn rounded(size: [f64; 2], radius: f64, chamfer: f64, cut: [bool; 4]) -> Vec<Point> {
    let (w, h) = (size[0] / 2.0, size[1] / 2.0);
    // Corners in turn, from the top left, each with the directions of the
    // two edges that meet there, in a frame with y down.
    let corners = [
        ([-w, -h], [0.0, 1.0], [1.0, 0.0]),
        ([w, -h], [-1.0, 0.0], [0.0, 1.0]),
        ([w, h], [0.0, -1.0], [-1.0, 0.0]),
        ([-w, h], [1.0, 0.0], [0.0, -1.0]),
    ];
    let mut ring = vec![];
    for (i, (corner, before, after)) in corners.into_iter().enumerate() {
        if cut[i] && chamfer > 0.0 {
            ring.push([
                corner[0] + before[0] * chamfer,
                corner[1] + before[1] * chamfer,
            ]);
            ring.push([
                corner[0] + after[0] * chamfer,
                corner[1] + after[1] * chamfer,
            ]);
        } else if radius > 0.0 {
            let centre = [
                corner[0] + (before[0] + after[0]) * radius,
                corner[1] + (before[1] + after[1]) * radius,
            ];
            let start = [
                corner[0] + before[0] * radius,
                corner[1] + before[1] * radius,
            ];
            let end = [corner[0] + after[0] * radius, corner[1] + after[1] * radius];
            let towards = [corner[0] - centre[0], corner[1] - centre[1]];
            let scale = radius / towards[0].hypot(towards[1]);
            let mid = [
                centre[0] + towards[0] * scale,
                centre[1] + towards[1] * scale,
            ];
            let arc = arc_points(start, mid, end);
            ring.extend_from_slice(&arc);
        } else {
            ring.push(corner);
        }
    }
    ring
}

/// The copper of a pad on any one of its layers, in board coordinates: one
/// or more filled rings. A plated hole's barrel is not here: a pad's copper
/// is taken as whole across its hole.
pub fn pad_rings(pad: &Pad) -> Vec<Vec<Point>> {
    let place = |ring: Vec<Point>| -> Vec<Point> {
        ring.into_iter()
            .map(|p| {
                let q = rotate(p, pad.rotation);
                [pad.at[0] + q[0], pad.at[1] + q[1]]
            })
            .collect()
    };
    let [w, h] = pad.size;
    let short = w.min(h);
    let local = match &pad.shape {
        PadShape::Circle => circle_points([0.0, 0.0], w / 2.0),
        PadShape::Rect => rounded(pad.size, 0.0, 0.0, [false; 4]),
        PadShape::Oval => {
            let r = short / 2.0;
            let (dx, dy) = ((w / 2.0 - r).max(0.0), (h / 2.0 - r).max(0.0));
            capsule([-dx, -dy], [dx, dy], r)
        }
        PadShape::Roundrect { ratio } => rounded(pad.size, short * ratio, 0.0, [false; 4]),
        PadShape::Chamfered {
            ratio,
            chamfer,
            corners,
        } => {
            let at = |name: &str| corners.iter().any(|c| c == name);
            let cut = [
                at("top_left"),
                at("top_right"),
                at("bottom_right"),
                at("bottom_left"),
            ];
            rounded(pad.size, short * ratio, short * chamfer, cut)
        }
        PadShape::Trapezoid { delta } => {
            // As pcbnew draws one: delta[0] lengthens the edge at -x by
            // half of it at each end and shortens the edge at +x as much;
            // delta[1] widens the edge at +y and narrows the one at -y.
            let (w, h) = (w / 2.0, h / 2.0);
            let (dx, dy) = (delta[0] / 2.0, delta[1] / 2.0);
            vec![
                [-w + dy, -h - dx],
                [w - dy, -h + dx],
                [w + dy, h - dx],
                [-w - dy, h + dx],
            ]
        }
        PadShape::Custom { anchor, primitives } => {
            let mut rings = vec![match anchor.as_str() {
                "rect" => place(rounded(pad.size, 0.0, 0.0, [false; 4])),
                _ => place(circle_points([0.0, 0.0], w / 2.0)),
            }];
            // The primitives are in board coordinates already.
            for primitive in primitives {
                rings.extend(regions(primitive).into_iter().map(|region| region.outer));
            }
            return rings;
        }
    };
    vec![place(local)]
}

/// Whether `p` lies inside `ring`, by the even-odd rule.
pub fn inside(p: Point, ring: &[Point]) -> bool {
    pf_scene::inside(p, ring)
}

fn segment_point(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = if length == 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
    };
    distance(p, [a[0] + t * dx, a[1] + t * dy])
}

/// The least distance between two segments: zero where they cross.
pub fn segments(a: Point, b: Point, c: Point, d: Point) -> f64 {
    let side = |p: Point, q: Point, r: Point| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let (d1, d2, d3, d4) = (side(c, d, a), side(c, d, b), side(a, b, c), side(a, b, d));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return 0.0;
    }
    segment_point(a, c, d)
        .min(segment_point(b, c, d))
        .min(segment_point(c, a, b))
        .min(segment_point(d, a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arc_passes_through_its_middle_point_either_way_round() {
        let points = arc_points([1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]);
        assert!(points.iter().all(|p| (p[1]) >= -1e-9));
        let points = arc_points([1.0, 0.0], [0.0, -1.0], [-1.0, 0.0]);
        assert!(points.iter().all(|p| (p[1]) <= 1e-9));
        assert_eq!(points.last(), Some(&[-1.0, 0.0]));
    }

    #[test]
    fn kicad_turns_counter_clockwise_on_screen() {
        // A point to the right turned by 90 degrees goes up, which is -y.
        let p = rotate([1.0, 0.0], 90.0);
        assert!((p[0]).abs() < 1e-12 && (p[1] + 1.0).abs() < 1e-12);
    }

    #[test]
    fn crossing_segments_are_no_distance_apart() {
        assert_eq!(
            segments([0.0, 0.0], [2.0, 2.0], [0.0, 2.0], [2.0, 0.0]),
            0.0
        );
        assert!((segments([0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]) - 1.0).abs() < 1e-12);
    }
}
