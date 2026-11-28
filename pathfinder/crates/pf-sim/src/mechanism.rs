//! The mechanical domain's two derived answers: which junctions nothing
//! positions, and where every body starts.
//!
//! # What positions a frame
//!
//! A junction of frames (a fixing, with every frame on it) has a pose only
//! where a connector on it is *positioned*: its class states the frame's
//! `x` and `y` from its own variables and parameters ([`Class::positions`]).
//! In the PF library a body does (`Fixed`, `Link`, `Payload`, `Anchor`):
//! it has a mass or is the ground. A part that is only a force or a reading
//! between two frames (`LinearActuator`, `LinearSensor`, `AngleSensor`)
//! states no pose, and a `Pivot` shares its point between its two frames
//! (`a.x = b.x`), so it passes a position on and creates none. A junction
//! reached by no positioned connector, directly or through what shares
//! one, has nothing to put it anywhere: a cylinder's rod eye fixed to
//! nothing. The compile holds such a junction with a `PF.Mechanical.Anchor`
//! and says so in a finding, as it grounds an electrical island.
//!
//! # Where the bodies start
//!
//! A sheet states a mechanism's geometry once: each body's frames at local
//! coordinates, the ground's frames where they are. Its pose is not
//! geometry but state, and it has as many degrees of freedom as it has
//! pivots less the loops its cylinders close. The compile derives every
//! body's pose from *coordinates* stated for some joints: a pivot's
//! `angle` (b's frame relative to a's) or a cylinder's stroke `s`.
//!
//! - A coordinate a run states (an experiment's `start`) must hold.
//! - A coordinate a type's binding states, `start = {"angle":
//!   attribute("angle")}` on a pivot, is the pose the sheet draws: it holds
//!   where the run's coordinates leave that joint free, and is the guess
//!   the solve starts from where they do not. So `start = {"C-1": s}` moves
//!   the boom to where that stroke puts it, starting from the drawn angle,
//!   which picks the branch of the triangle the drawing is on.
//!
//! The pose is then solved by Gauss-Newton over the pivots' angles:
//! propagated from the ground along pivots and through bodies, with a
//! residual for every stated stroke and every loop of pivots that closes.
//! A joint nothing fixes, or coordinates that cannot all hold, is an error
//! that names the joints. Each `Link` then starts at its pose (`x0`, `y0`,
//! `phi0`), each `Payload` at its frame's, which is what Rumoca's
//! initialisation needs: a guess far off the constraints converges
//! elsewhere or not at all.

use std::collections::{BTreeMap, BTreeSet};

use crate::library::{Class, Connector};
use crate::Error;

/// A planar pose: a point and an orientation, in metres and radians.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub phi: f64,
}

impl Pose {
    /// The point `(lx, ly)` of a body at this pose, in its local frame.
    fn at(&self, lx: f64, ly: f64) -> (f64, f64) {
        let (s, c) = self.phi.sin_cos();
        (self.x + c * lx - s * ly, self.y + s * lx + c * ly)
    }
}

/// How a class of the PF library moves, as the pose solve needs it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Frames at fixed coordinates, `<frame>_x`, `<frame>_y`, all at `phi`.
    Ground,
    /// A rigid body whose frames sit at local `<frame>_x`, `<frame>_y`; it
    /// starts at `x0`, `y0`, `phi0`.
    Link,
    /// A body whose one frame is its point; it starts at `x0`, `y0`.
    Payload,
    /// Two frames sharing a point, b turned by `angle` from a.
    Revolute,
    /// Two frames `L_retracted + s` apart.
    Stroke,
    /// Nothing the pose depends on: a sensor.
    Free,
}

fn kind(class: &str) -> Option<Kind> {
    Some(match class {
        "PF.Mechanical.Fixed" | "PF.Mechanical.Anchor" => Kind::Ground,
        "PF.Mechanical.Link" => Kind::Link,
        "PF.Mechanical.Payload" => Kind::Payload,
        "PF.Mechanical.Pivot" => Kind::Revolute,
        "PF.Mechanical.LinearActuator" => Kind::Stroke,
        "PF.Mechanical.LinearSensor" | "PF.Mechanical.AngleSensor" => Kind::Free,
        _ => return None,
    })
}

/// What a screen draws a class as: `ground`, `body`, `pivot`, `actuator`,
/// `sensor`, or `shaft` for a mechanical class with no frame.
pub fn role(class: &Class) -> &'static str {
    match kind(&class.name) {
        Some(Kind::Ground) => "ground",
        Some(Kind::Link | Kind::Payload) => "body",
        Some(Kind::Revolute) => "pivot",
        Some(Kind::Stroke) => "actuator",
        Some(Kind::Free) => "sensor",
        None if class.connectors.values().any(|c| *c == Connector::Frame) => "body",
        None => "shaft",
    }
}

/// The variables of a body's pose a screen reads, where it has them: its
/// local origin's `x`, `y` and its orientation `phi`.
pub fn pose_variables(class: &Class) -> Vec<&'static str> {
    match kind(&class.name) {
        Some(Kind::Link | Kind::Payload) => vec!["x", "y", "phi"],
        _ => vec![],
    }
}

/// Where a frame sits on a class: local coordinates on a body, world
/// coordinates on the ground, none on what has no geometry of its own.
pub fn frame_at(class: &Class, params: &BTreeMap<String, f64>, frame: &str) -> Option<[f64; 2]> {
    let value = |name: String| {
        params
            .get(&name)
            .or_else(|| class.defaults.get(&name))
            .copied()
            .unwrap_or(0.0)
    };
    match kind(&class.name) {
        Some(Kind::Payload) => Some([0.0, 0.0]),
        Some(Kind::Link | Kind::Ground) => {
            Some([value(format!("{frame}_x")), value(format!("{frame}_y"))])
        }
        _ => None,
    }
}

/// Whether `variable` of `class` is a coordinate the pose is solved from:
/// a pivot's `angle`, a linear actuator's stroke `s`. A start value of one
/// is not a modifier of the plant but an input of the solve.
pub fn coordinate(class: &str, variable: &str) -> bool {
    matches!(
        (kind(class), variable),
        (Some(Kind::Revolute), "angle") | (Some(Kind::Stroke), "s")
    )
}

/// One mechanical behaviour, as the solve reads it.
pub struct Part<'a> {
    /// `path (type)`, for messages.
    pub at: String,
    pub class: &'a Class,
    /// Each connector to the junction it is on.
    pub on: BTreeMap<String, usize>,
    /// Each parameter's value: what the binding states, else the class's
    /// default.
    pub params: BTreeMap<String, f64>,
    /// Coordinates a run states, which hold.
    pub stated: BTreeMap<String, f64>,
    /// Coordinates the binding states, which hold where nothing else fixes
    /// the joint.
    pub drawn: BTreeMap<String, f64>,
}

impl Part<'_> {
    fn param(&self, name: &str) -> f64 {
        self.params
            .get(name)
            .or_else(|| self.class.defaults.get(name))
            .copied()
            .unwrap_or(0.0)
    }

    /// A frame's local coordinates on a body.
    fn local(&self, frame: &str) -> (f64, f64) {
        match kind(&self.class.name) {
            Some(Kind::Payload) => (0.0, 0.0),
            _ => (
                self.param(&format!("{frame}_x")),
                self.param(&format!("{frame}_y")),
            ),
        }
    }
}

/// The junctions nothing positions, among `junctions` (each the frame
/// junctions of the mechanical network, by index): those with a frame on
/// them where no connector is positioned, directly or through a class that
/// shares a potential from another junction.
pub fn unpositioned(parts: &[Part], junctions: usize) -> BTreeSet<usize> {
    let mut positioned = vec![false; junctions];
    let mut framed = vec![false; junctions];
    for part in parts {
        for (connector, &j) in &part.on {
            if part.class.connectors.get(connector) != Some(&Connector::Frame) {
                continue;
            }
            framed[j] = true;
            let own = part.class.positions.get(connector);
            if own.is_some_and(|p| p.contains("x") && p.contains("y")) {
                positioned[j] = true;
            }
        }
    }
    loop {
        let mut changed = false;
        for part in parts {
            for (from, to, potential) in &part.class.shares {
                if potential != "x" {
                    continue;
                }
                let (Some(&a), Some(&b)) = (part.on.get(from), part.on.get(to)) else {
                    continue;
                };
                if positioned[a] != positioned[b] {
                    positioned[a] = true;
                    positioned[b] = true;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    (0..junctions)
        .filter(|&j| framed[j] && !positioned[j])
        .collect()
}

/// What the solve found: each part's start modifiers, and each junction's
/// pose where the mechanism reaches it.
#[derive(Debug, Clone, Default)]
pub struct Solution {
    /// By part index: modifiers such as `x0 = 1.2`.
    pub modifiers: BTreeMap<usize, Vec<(String, f64)>>,
    /// Start values of variables, such as a payload's `phi`.
    pub starts: BTreeMap<usize, Vec<(String, f64)>>,
    pub poses: BTreeMap<usize, Pose>,
    /// Each pivot's angle and each stroke's length, as solved, by part.
    pub coordinates: BTreeMap<usize, (String, f64)>,
    /// By stroke part: the force along it, extending, that holds the
    /// mechanism still against gravity at the solved pose. Present where
    /// the cylinders' lengths fix every pivot (a structure while they are
    /// shut in), so the statics have one answer.
    pub holding: BTreeMap<usize, f64>,
}

/// Wrap an angle into (-π, π].
fn wrap(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

struct Propagated {
    poses: Vec<Option<Pose>>,
    /// Body poses by part.
    bodies: BTreeMap<usize, Pose>,
    residuals: Vec<f64>,
}

/// Every junction's pose for pivot angles `q`, from the ground out, with
/// a residual for each place two ways disagree. `pivots[k]` is the part of
/// angle `q[k]`; `fixed` holds junctions placed already (anchors).
fn propagate(
    parts: &[Part],
    junctions: usize,
    pivots: &[usize],
    q: &[f64],
    fixed: &BTreeMap<usize, Pose>,
) -> Propagated {
    let mut poses: Vec<Option<Pose>> = vec![None; junctions];
    let mut residuals = vec![];
    let mut bodies = BTreeMap::new();
    let put =
        |poses: &mut Vec<Option<Pose>>, residuals: &mut Vec<f64>, j: usize, p: Pose| match poses[j]
        {
            None => {
                poses[j] = Some(p);
                true
            }
            Some(known) => {
                residuals.extend([p.x - known.x, p.y - known.y, wrap(p.phi - known.phi)]);
                false
            }
        };
    for (&j, &p) in fixed {
        poses[j] = Some(p);
    }
    for part in parts {
        if kind(&part.class.name) != Some(Kind::Ground) {
            continue;
        }
        let phi = match part.class.name.as_str() {
            "PF.Mechanical.Anchor" => part.param("phi0"),
            _ => part.param("phi"),
        };
        for (frame, &j) in &part.on {
            let (x, y) = match part.class.name.as_str() {
                "PF.Mechanical.Anchor" => (part.param("x0"), part.param("y0")),
                _ => part.local(frame),
            };
            put(&mut poses, &mut residuals, j, Pose { x, y, phi });
        }
    }
    let angle_of: BTreeMap<usize, f64> = pivots.iter().copied().zip(q.iter().copied()).collect();
    let mut done: BTreeSet<usize> = BTreeSet::new();
    loop {
        let mut changed = false;
        for (i, part) in parts.iter().enumerate() {
            if done.contains(&i) {
                continue;
            }
            match kind(&part.class.name) {
                Some(Kind::Link | Kind::Payload) => {
                    let Some((frame, pose)) = part
                        .on
                        .iter()
                        .find_map(|(f, &j)| poses[j].map(|p| (f.clone(), p)))
                    else {
                        continue;
                    };
                    let (lx, ly) = part.local(&frame);
                    let (s, c) = pose.phi.sin_cos();
                    let body = Pose {
                        x: pose.x - (c * lx - s * ly),
                        y: pose.y - (s * lx + c * ly),
                        phi: pose.phi,
                    };
                    bodies.insert(i, body);
                    for (f, &j) in &part.on {
                        if *f == frame {
                            continue;
                        }
                        let (x, y) = body.at(part.local(f).0, part.local(f).1);
                        put(
                            &mut poses,
                            &mut residuals,
                            j,
                            Pose {
                                x,
                                y,
                                phi: body.phi,
                            },
                        );
                    }
                    done.insert(i);
                    changed = true;
                }
                Some(Kind::Revolute) => {
                    let (Some(&a), Some(&b)) = (part.on.get("a"), part.on.get("b")) else {
                        done.insert(i);
                        continue;
                    };
                    let Some(&angle) = angle_of.get(&i) else {
                        continue;
                    };
                    match (poses[a], poses[b]) {
                        (Some(pa), _) => {
                            let p = Pose {
                                phi: pa.phi + angle,
                                ..pa
                            };
                            put(&mut poses, &mut residuals, b, p);
                        }
                        (None, Some(pb)) => {
                            let p = Pose {
                                phi: pb.phi - angle,
                                ..pb
                            };
                            put(&mut poses, &mut residuals, a, p);
                        }
                        (None, None) => continue,
                    }
                    done.insert(i);
                    changed = true;
                }
                _ => {
                    done.insert(i);
                }
            }
        }
        if !changed {
            break;
        }
    }
    Propagated {
        poses,
        bodies,
        residuals,
    }
}

/// The rank of a matrix, rows of equal length, by elimination with partial
/// pivoting.
fn rank(rows: &[Vec<f64>]) -> usize {
    let mut m: Vec<Vec<f64>> = rows.to_vec();
    let n = m.first().map_or(0, Vec::len);
    let scale = m
        .iter()
        .flatten()
        .fold(0.0_f64, |a, v| a.max(v.abs()))
        .max(1.0);
    let mut r = 0;
    for col in 0..n {
        let Some(best) = (r..m.len()).max_by(|&a, &b| m[a][col].abs().total_cmp(&m[b][col].abs()))
        else {
            break;
        };
        if m[best][col].abs() < 1e-9 * scale {
            continue;
        }
        m.swap(r, best);
        let pivot = m[r].clone();
        for (i, row) in m.iter_mut().enumerate() {
            if i != r {
                let f = row[col] / pivot[col];
                for (value, p) in row.iter_mut().zip(&pivot).skip(col) {
                    *value -= f * p;
                }
            }
        }
        r += 1;
        if r == m.len() {
            break;
        }
    }
    r
}

/// Solve `a x = b` for a square `a` by elimination; `None` where singular.
fn solve_linear(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let best = (col..n).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[best][col].abs() < 1e-14 {
            return None;
        }
        a.swap(col, best);
        b.swap(col, best);
        let pivot = a[col].clone();
        for i in col + 1..n {
            let f = a[i][col] / pivot[col];
            for (value, p) in a[i].iter_mut().zip(&pivot).skip(col) {
                *value -= f * p;
            }
            b[i] -= f * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|k| a[i][k] * x[k]).sum();
        x[i] = (b[i] - s) / a[i][i];
    }
    Some(x)
}

/// One equation the pose holds to, beyond what propagation closes.
enum Equation {
    /// Pivot `k`'s angle is `value`.
    Angle { k: usize, value: f64 },
    /// Part `part`'s two eyes are `length` apart.
    Length { part: usize, length: f64 },
}

/// Solve the poses of every body. `anchored` are the junctions nothing
/// positions; each is placed (where an actuator reaches it, at its stated
/// or retracted length along +x from its other eye) and returned with the
/// rest.
pub fn solve(
    parts: &[Part],
    junctions: usize,
    anchored: &BTreeSet<usize>,
) -> Result<Solution, Error> {
    for part in parts {
        if kind(&part.class.name).is_none()
            && part.on.keys().any(|c| {
                part.class.connectors.get(c) == Some(&Connector::Frame)
                    && part.class.positions.contains_key(c)
            })
        {
            return Err(Error::Network(format!(
                "{}: {} positions a frame, and pf-sim does not know how it moves; the pose solve knows PF.Mechanical's Fixed, Link, Payload, Pivot, LinearActuator and sensors",
                part.at, part.class.name
            )));
        }
    }
    // The pivots the mechanism reaches: a joint between two junctions
    // nothing positions moves nothing the solve could place.
    let all: Vec<usize> = (0..parts.len())
        .filter(|&i| kind(&parts[i].class.name) == Some(Kind::Revolute))
        .collect();
    let reach = propagate(
        parts,
        junctions,
        &all,
        &vec![0.0; all.len()],
        &BTreeMap::new(),
    );
    let pivots: Vec<usize> = all
        .into_iter()
        .filter(|&i| parts[i].on.values().any(|&j| reach.poses[j].is_some()))
        .collect();
    let index_of: BTreeMap<usize, usize> =
        pivots.iter().enumerate().map(|(k, &i)| (i, k)).collect();
    let n = pivots.len();
    // The equations a run states, and those the binding draws.
    let mut hard: Vec<Equation> = vec![];
    let mut soft: Vec<(usize, f64)> = vec![];
    let mut guess = vec![0.0; n];
    let ends =
        |part: &Part| -> Option<(usize, usize)> { Some((*part.on.get("a")?, *part.on.get("b")?)) };
    for (i, part) in parts.iter().enumerate() {
        match kind(&part.class.name) {
            Some(Kind::Revolute) => {
                let k = index_of[&i];
                if let Some(&value) = part.drawn.get("angle") {
                    guess[k] = value;
                    soft.push((k, value));
                }
                if let Some(&value) = part.stated.get("angle") {
                    if !part.drawn.contains_key("angle") {
                        guess[k] = value;
                    }
                    hard.push(Equation::Angle { k, value });
                }
            }
            Some(Kind::Stroke) => {
                let Some(&s) = part.stated.get("s").or_else(|| part.drawn.get("s")) else {
                    continue;
                };
                let Some((a, b)) = ends(part) else { continue };
                if anchored.contains(&a) || anchored.contains(&b) {
                    continue;
                }
                hard.push(Equation::Length {
                    part: i,
                    length: part.param("L_retracted") + s,
                });
            }
            _ => {}
        }
    }
    let none = BTreeMap::new();
    let residual = |q: &[f64]| -> Result<Vec<f64>, Error> {
        let p = propagate(parts, junctions, &pivots, q, &none);
        let mut r = p.residuals;
        for eq in &hard {
            match *eq {
                Equation::Angle { k, value } => r.push(wrap(q[k] - value)),
                Equation::Length { part, length } => {
                    let (a, b) = ends(&parts[part]).expect("a stroke has two eyes");
                    let (Some(pa), Some(pb)) = (p.poses[a], p.poses[b]) else {
                        return Err(Error::Network(format!(
                            "{}: its stroke is stated, and one of its eyes is on nothing a pivot or a body places",
                            parts[part].at
                        )));
                    };
                    r.push((pb.x - pa.x).hypot(pb.y - pa.y) - length);
                }
            }
        }
        Ok(r)
    };
    let jacobian =
        |q: &[f64], r0: &[f64], extra: &[(usize, f64)]| -> Result<Vec<Vec<f64>>, Error> {
            let h = 1e-7;
            let mut columns = vec![];
            for k in 0..n {
                let mut q1 = q.to_vec();
                q1[k] += h;
                let r1 = residual(&q1)?;
                columns.push(
                    r1.iter()
                        .zip(r0)
                        .map(|(a, b)| (a - b) / h)
                        .collect::<Vec<f64>>(),
                );
            }
            let mut rows: Vec<Vec<f64>> = (0..r0.len())
                .map(|row| (0..n).map(|k| columns[k][row]).collect())
                .collect();
            for &(k, _) in extra {
                let mut row = vec![0.0; n];
                row[k] = 1.0;
                rows.push(row);
            }
            Ok(rows)
        };
    // Which drawn angles hold: each that fixes a freedom the run's
    // coordinates leave.
    let mut q = guess.clone();
    let r0 = residual(&q)?;
    let mut kept: Vec<(usize, f64)> = vec![];
    let mut base = rank(&jacobian(&q, &r0, &kept)?);
    for &(k, value) in &soft {
        let mut trial = kept.clone();
        trial.push((k, value));
        let r = rank(&jacobian(&q, &r0, &trial)?);
        if r > base {
            kept = trial;
            base = r;
        }
    }
    if base < n {
        let mut free = vec![];
        let mut probe = kept.clone();
        for k in 0..n {
            let mut trial = probe.clone();
            trial.push((k, 0.0));
            let r = rank(&jacobian(&q, &r0, &trial)?);
            if r > base {
                free.push(parts[pivots[k]].at.clone());
                probe = trial;
                base = r;
            }
        }
        return Err(Error::Network(format!(
            "the mechanism's pose is not stated: nothing fixes the angle of {}. State it where the sheet draws the joint (a pivot's angle = deg(...)), or start a cylinder across it (start = {{truth(\"C-1\").s: mm(...)}})",
            free.join(" and ")
        )));
    }
    let full = |q: &[f64]| -> Result<Vec<f64>, Error> {
        let mut r = residual(q)?;
        r.extend(kept.iter().map(|&(k, v)| wrap(q[k] - v)));
        Ok(r)
    };
    let norm = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>().sqrt();
    let mut r = full(&q)?;
    for _ in 0..100 {
        if norm(&r) < 1e-12 {
            break;
        }
        let base_r = residual(&q)?;
        let j = jacobian(&q, &base_r, &kept)?;
        // The normal equations, lightly damped.
        let mut jtj = vec![vec![0.0; n]; n];
        let mut jtr = vec![0.0; n];
        for (row, value) in j.iter().zip(&r) {
            for a in 0..n {
                jtr[a] -= row[a] * value;
                for b in 0..n {
                    jtj[a][b] += row[a] * row[b];
                }
            }
        }
        for (a, row) in jtj.iter_mut().enumerate() {
            row[a] *= 1.0 + 1e-12;
        }
        let Some(dq) = solve_linear(jtj, jtr) else {
            break;
        };
        let mut step = 1.0;
        let before = norm(&r);
        loop {
            let trial: Vec<f64> = q.iter().zip(&dq).map(|(a, d)| a + step * d).collect();
            let rt = full(&trial)?;
            if norm(&rt) < before || step < 1e-6 {
                q = trial;
                r = rt;
                break;
            }
            step *= 0.5;
        }
    }
    if norm(&r) > 1e-8 {
        let stated: Vec<String> = hard
            .iter()
            .map(|eq| match *eq {
                Equation::Angle { k, value } => {
                    format!("{} at {:.2} deg", parts[pivots[k]].at, value.to_degrees())
                }
                Equation::Length { part, length } => {
                    format!("{} {:.1} mm eye to eye", parts[part].at, length * 1e3)
                }
            })
            .collect();
        return Err(Error::Network(format!(
            "the mechanism cannot take the pose its coordinates state ({}): they miss by {:.3} mm; a stroke beyond what the geometry reaches, or two coordinates that disagree",
            stated.join(", "),
            norm(&r) * 1e3
        )));
    }
    let p = propagate(parts, junctions, &pivots, &q, &none);
    let mut solution = Solution::default();
    for (j, pose) in p.poses.iter().enumerate() {
        if let Some(pose) = pose {
            solution.poses.insert(j, *pose);
        }
    }
    for (k, &i) in pivots.iter().enumerate() {
        solution.coordinates.insert(i, ("angle".into(), wrap(q[k])));
    }
    // Anchors: where an actuator reaches one, at its length from its
    // other eye along +x; else at the origin.
    for &j in anchored {
        let mut place = Pose::default();
        for part in parts {
            if kind(&part.class.name) != Some(Kind::Stroke) {
                continue;
            }
            let Some((a, b)) = ends(part) else { continue };
            let other = if a == j {
                b
            } else if b == j {
                a
            } else {
                continue;
            };
            if let Some(from) = solution.poses.get(&other) {
                let s = part
                    .stated
                    .get("s")
                    .or_else(|| part.drawn.get("s"))
                    .copied()
                    .unwrap_or(0.0);
                let length = part.param("L_retracted") + s;
                let sign = if a == j { -1.0 } else { 1.0 };
                place = Pose {
                    x: from.x + sign * length,
                    y: from.y,
                    phi: 0.0,
                };
                break;
            }
        }
        solution.poses.insert(j, place);
    }
    solution.holding = holding(parts, junctions, &pivots, &q, anchored);
    for (i, part) in parts.iter().enumerate() {
        match kind(&part.class.name) {
            Some(Kind::Link) => {
                if let Some(body) = p.bodies.get(&i) {
                    solution.modifiers.insert(
                        i,
                        vec![
                            ("x0".into(), body.x),
                            ("y0".into(), body.y),
                            ("phi0".into(), body.phi),
                        ],
                    );
                }
            }
            Some(Kind::Payload) => {
                if let Some(body) = p.bodies.get(&i) {
                    solution
                        .modifiers
                        .insert(i, vec![("x0".into(), body.x), ("y0".into(), body.y)]);
                    solution.starts.insert(i, vec![("phi".into(), body.phi)]);
                }
            }
            Some(Kind::Stroke) => {
                if let Some((a, b)) = ends(part) {
                    if let (Some(pa), Some(pb)) = (solution.poses.get(&a), solution.poses.get(&b)) {
                        let l = (pb.x - pa.x).hypot(pb.y - pa.y);
                        solution
                            .coordinates
                            .insert(i, ("s".into(), l - part.param("L_retracted")));
                    }
                }
            }
            _ => {}
        }
    }
    Ok(solution)
}

/// The force each stroke part holds at pivot angles `q`, by virtual work:
/// with the strokes' lengths `L(q)` and gravity's potential `V(q)` (each
/// link's mass at its centre, each payload's at its point), the forces
/// `F` that hold still satisfy `Jᵀ F = ∇V`, `J = ∂L/∂q`. Solved where the
/// strokes reached are as many as the pivots and `J` is regular: then the
/// cylinders, shut in, make the mechanism a structure. Elsewhere it has no
/// one answer (a free joint, or a cylinder more than the joints need) and
/// nothing is returned.
fn holding(
    parts: &[Part],
    junctions: usize,
    pivots: &[usize],
    q: &[f64],
    anchored: &BTreeSet<usize>,
) -> BTreeMap<usize, f64> {
    let none = BTreeMap::new();
    let strokes: Vec<usize> = (0..parts.len())
        .filter(|&i| kind(&parts[i].class.name) == Some(Kind::Stroke))
        .filter(|&i| {
            let on = &parts[i].on;
            match (on.get("a"), on.get("b")) {
                (Some(a), Some(b)) => !anchored.contains(a) && !anchored.contains(b),
                _ => false,
            }
        })
        .collect();
    let n = pivots.len();
    if n == 0 || strokes.len() != n {
        return BTreeMap::new();
    }
    let state = |q: &[f64]| -> Option<(Vec<f64>, f64)> {
        let p = propagate(parts, junctions, pivots, q, &none);
        let mut lengths = vec![];
        for &i in &strokes {
            let (pa, pb) = (p.poses[parts[i].on["a"]]?, p.poses[parts[i].on["b"]]?);
            lengths.push((pb.x - pa.x).hypot(pb.y - pa.y));
        }
        let mut v = 0.0;
        for (&i, body) in &p.bodies {
            let part = &parts[i];
            let g = part.param("g");
            let y = match kind(&part.class.name) {
                Some(Kind::Link) => body.at(part.param("cm_x"), part.param("cm_y")).1,
                Some(Kind::Payload) => body.y,
                _ => continue,
            };
            v += part.param("m") * g * y;
        }
        Some((lengths, v))
    };
    let h = 1e-6;
    let mut jt = vec![vec![0.0; n]; n];
    let mut grad = vec![0.0; n];
    for k in 0..n {
        let (mut up, mut down) = (q.to_vec(), q.to_vec());
        up[k] += h;
        down[k] -= h;
        let (Some((lu, vu)), Some((ld, vd))) = (state(&up), state(&down)) else {
            return BTreeMap::new();
        };
        for (row, (a, b)) in lu.iter().zip(&ld).enumerate() {
            // Jᵀ: row k is pivot k, column the stroke.
            jt[k][row] = (a - b) / (2.0 * h);
        }
        grad[k] = (vu - vd) / (2.0 * h);
    }
    if rank(&jt) < n {
        return BTreeMap::new();
    }
    match solve_linear(jt, grad) {
        Some(f) => strokes.into_iter().zip(f).collect(),
        None => BTreeMap::new(),
    }
}
