//! Which copper of a board touches which: the pieces a layout's pads,
//! tracks, vias, zone fills and drawn copper make, found by union-find over
//! everything that meets on a shared copper layer.
//!
//! Two things touch when their copper overlaps or meets: a track's end on a
//! pad, a track crossing a fill, a via in a pad. A track is its centre line
//! widened by half its width with round ends; a via is its ring on every
//! copper layer it spans; a pad is its shape on each of its copper layers,
//! whole across its hole; a fill is the ring KiCad poured; a shape drawn on
//! a copper layer, by a footprint or on the board, is what it covers, which
//! is how a net tie joins its pads. This is the copper as drawn, so a track
//! laid across a pad joins it whether it ends there or not, as the etched
//! board would.
//!
//! It does not catch what touching does not show. Copper closer than the
//! design rules allow but apart is not joined, and no clearance is checked.
//! An unfilled zone joins nothing: a zone is copper only once KiCad has
//! filled it. A pad on an inner layer whose unused ring KiCad removes
//! (`remove_unused_layers`) is taken as having its ring there. A plated
//! hole joins the layers of its pad, and a non-plated hole none. Nothing
//! about width, current or length is judged.
use std::collections::{BTreeMap, BTreeSet};

use crate::geometry::{self, Point};
use crate::layout::{Airwire, BoardLayout, PadKind, Shape as Drawn, Short};

/// How close two pieces of copper must come to count as touching, in mm:
/// rounding, nothing more.
const EPSILON: f64 = 1e-6;

/// Copper on one layer, as it is tested for touching.
enum Shape {
    /// A centre line from `a` to `b`, widened by `r` all round.
    Capsule { a: Point, b: Point, r: f64 },
    /// A filled ring.
    Polygon(Vec<Point>),
}

impl Shape {
    fn bounds(&self) -> [f64; 4] {
        match self {
            Shape::Capsule { a, b, r } => [
                a[0].min(b[0]) - r,
                a[0].max(b[0]) + r,
                a[1].min(b[1]) - r,
                a[1].max(b[1]) + r,
            ],
            Shape::Polygon(ring) => ring.iter().fold(
                [f64::MAX, f64::MIN, f64::MAX, f64::MIN],
                |[x0, x1, y0, y1], p| [x0.min(p[0]), x1.max(p[0]), y0.min(p[1]), y1.max(p[1])],
            ),
        }
    }
}

fn capsule_touches_ring(a: Point, b: Point, r: f64, ring: &[Point]) -> bool {
    geometry::inside(a, ring)
        || geometry::inside(b, ring)
        || (0..ring.len())
            .any(|i| geometry::segments(a, b, ring[i], ring[(i + 1) % ring.len()]) <= r + EPSILON)
}

fn rings_touch(p: &[Point], q: &[Point]) -> bool {
    if p.is_empty() || q.is_empty() {
        return false;
    }
    if geometry::inside(p[0], q) || geometry::inside(q[0], p) {
        return true;
    }
    // Edges of the smaller against those of the larger near them.
    let (small, large) = if p.len() <= q.len() { (p, q) } else { (q, p) };
    (0..small.len()).any(|i| {
        let (a, b) = (small[i], small[(i + 1) % small.len()]);
        let (x0, x1, y0, y1) = (
            a[0].min(b[0]),
            a[0].max(b[0]),
            a[1].min(b[1]),
            a[1].max(b[1]),
        );
        (0..large.len()).any(|j| {
            let (c, d) = (large[j], large[(j + 1) % large.len()]);
            c[0].max(d[0]) >= x0 - EPSILON
                && c[0].min(d[0]) <= x1 + EPSILON
                && c[1].max(d[1]) >= y0 - EPSILON
                && c[1].min(d[1]) <= y1 + EPSILON
                && geometry::segments(a, b, c, d) <= EPSILON
        })
    })
}

fn touch(s: &Shape, t: &Shape) -> bool {
    match (s, t) {
        (Shape::Capsule { a, b, r }, Shape::Capsule { a: c, b: d, r: q }) => {
            geometry::segments(*a, *b, *c, *d) <= r + q + EPSILON
        }
        (Shape::Capsule { a, b, r }, Shape::Polygon(ring))
        | (Shape::Polygon(ring), Shape::Capsule { a, b, r }) => {
            capsule_touches_ring(*a, *b, *r, ring)
        }
        (Shape::Polygon(p), Shape::Polygon(q)) => rings_touch(p, q),
    }
}

struct Sets(Vec<usize>);

impl Sets {
    fn find(&mut self, x: usize) -> usize {
        let mut root = x;
        while self.0[root] != root {
            root = self.0[root];
        }
        let mut at = x;
        while self.0[at] != root {
            (self.0[at], at) = (root, self.0[at]);
        }
        root
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.0[a.max(b)] = a.min(b);
        }
    }
}

/// What copper joins and what it does not.
pub struct Joined {
    /// The shortest pad-to-pad connections that would join each node's
    /// separate pieces.
    pub ratsnest: Vec<Airwire>,
    /// Pieces of copper with pads of several nodes on them.
    pub shorts: Vec<Short>,
}

/// One pad that is a port, for the ratsnest.
struct Terminal<'a> {
    piece: usize,
    node: &'a str,
    port: &'a str,
    at: Point,
}

/// Join the board's copper and say what it leaves apart and what it
/// joins wrongly.
pub fn connect(layout: &BoardLayout) -> Joined {
    let copper = &layout.copper;
    let layer = |name: &str| copper.iter().position(|c| c == name);
    // Each piece's shapes, by copper layer.
    let mut shapes: Vec<(usize, usize, Shape)> = vec![];
    let mut pieces = 0;
    let mut terminals = vec![];
    for footprint in &layout.footprints {
        for pad in &footprint.pads {
            if pad.kind == PadKind::NpThruHole {
                continue;
            }
            let on: Vec<usize> = pad.layers.iter().filter_map(|l| layer(l)).collect();
            if on.is_empty() {
                continue;
            }
            let piece = pieces;
            pieces += 1;
            for ring in geometry::pad_rings(pad) {
                for &l in &on {
                    shapes.push((l, piece, Shape::Polygon(ring.clone())));
                }
            }
            if let (Some(node), Some(port)) = (&pad.node, &pad.port) {
                terminals.push(Terminal {
                    piece,
                    node,
                    port,
                    at: pad.at,
                });
            }
        }
    }
    for track in &layout.tracks {
        let Some(l) = layer(&track.layer) else {
            continue;
        };
        let piece = pieces;
        pieces += 1;
        let r = track.width / 2.0;
        let line = match &track.shape {
            Drawn::Arc {
                start, mid, end, ..
            } => geometry::arc_points(*start, *mid, *end),
            Drawn::Line { start, end } => vec![*start, *end],
            _ => continue,
        };
        for pair in line.windows(2) {
            shapes.push((
                l,
                piece,
                Shape::Capsule {
                    a: pair[0],
                    b: pair[1],
                    r,
                },
            ));
        }
    }
    for via in &layout.vias {
        let (Some(first), Some(last)) = (layer(&via.layers[0]), layer(&via.layers[1])) else {
            continue;
        };
        let piece = pieces;
        pieces += 1;
        for l in first..=last {
            shapes.push((
                l,
                piece,
                Shape::Capsule {
                    a: via.at,
                    b: via.at,
                    r: via.diameter / 2.0,
                },
            ));
        }
    }
    for zone in layout.zones.iter().filter(|z| !z.keepout) {
        for fill in &zone.fills {
            let Some(l) = layer(&fill.layer) else {
                continue;
            };
            shapes.push((l, pieces, Shape::Polygon(fill.points.clone())));
            pieces += 1;
        }
    }
    let drawn = (layout.footprints.iter())
        .flat_map(|f| &f.graphics)
        .chain(&layout.graphics);
    for graphic in drawn {
        let Some(l) = layer(&graphic.layer) else {
            continue;
        };
        let regions = geometry::regions(&graphic.drawn);
        if regions.is_empty() {
            continue;
        }
        for region in regions {
            shapes.push((l, pieces, Shape::Polygon(region.outer)));
        }
        pieces += 1;
    }

    // Sweep each layer along x: only shapes whose spans overlap are tested.
    let mut sets = Sets((0..pieces).collect());
    let mut by_layer: BTreeMap<usize, Vec<(usize, [f64; 4])>> = BTreeMap::new();
    for (i, (l, _, shape)) in shapes.iter().enumerate() {
        by_layer.entry(*l).or_default().push((i, shape.bounds()));
    }
    for (_, mut entries) in by_layer {
        entries.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
        for (k, (i, a)) in entries.iter().enumerate() {
            for (j, b) in &entries[k + 1..] {
                if b[0] > a[1] + EPSILON {
                    break;
                }
                if b[2] > a[3] + EPSILON || b[3] < a[2] - EPSILON {
                    continue;
                }
                let (p, q) = (shapes[*i].1, shapes[*j].1);
                if sets.find(p) == sets.find(q) {
                    continue;
                }
                if touch(&shapes[*i].2, &shapes[*j].2) {
                    sets.join(p, q);
                }
            }
        }
    }

    // Each node's pads, by the piece of copper they are on.
    let mut of_node: BTreeMap<&str, Vec<&Terminal>> = BTreeMap::new();
    for terminal in &terminals {
        of_node.entry(terminal.node).or_default().push(terminal);
    }
    let mut ratsnest = vec![];
    for (node, pads) in &of_node {
        let root: Vec<usize> = pads.iter().map(|t| sets.find(t.piece)).collect();
        let mut joined: BTreeSet<usize> = root.first().copied().into_iter().collect();
        let all: BTreeSet<usize> = root.iter().copied().collect();
        // Grow from the first piece, by the nearest pad of a piece not yet
        // reached, as a minimum spanning tree over the pieces.
        while joined.len() < all.len() {
            let mut best: Option<(f64, usize, usize)> = None;
            for (i, a) in pads.iter().enumerate() {
                if !joined.contains(&root[i]) {
                    continue;
                }
                for (j, b) in pads.iter().enumerate() {
                    if joined.contains(&root[j]) {
                        continue;
                    }
                    let d = geometry::distance(a.at, b.at);
                    if best.is_none_or(|(e, ..)| d < e) {
                        best = Some((d, i, j));
                    }
                }
            }
            let Some((_, i, j)) = best else { break };
            joined.insert(root[j]);
            ratsnest.push(Airwire {
                node: (*node).to_owned(),
                ports: [pads[i].port.to_owned(), pads[j].port.to_owned()],
                from: pads[i].at,
                to: pads[j].at,
            });
        }
    }

    let mut on_piece: BTreeMap<usize, (BTreeSet<&str>, BTreeSet<&str>)> = BTreeMap::new();
    for terminal in &terminals {
        let entry = on_piece.entry(sets.find(terminal.piece)).or_default();
        entry.0.insert(terminal.node);
        entry.1.insert(terminal.port);
    }
    let shorts = on_piece
        .into_values()
        .filter(|(nodes, _)| nodes.len() > 1)
        .map(|(nodes, ports)| Short {
            nodes: nodes.into_iter().map(str::to_owned).collect(),
            ports: ports.into_iter().map(str::to_owned).collect(),
        })
        .collect();
    Joined { ratsnest, shorts }
}
