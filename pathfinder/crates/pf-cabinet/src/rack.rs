//! A 19-inch rack laid out: what is at which unit of its posts, the rails
//! and ducts on each panel and plate, what stands on each shelf, and how
//! long a wire between two placed parts has to be.
//!
//! A rack is built of what a cabinet is built of, with its mount points
//! fixed, so `pf-cabinet` lays out both. This is the explicit stage: it
//! builds exactly the `Elevation` a rack's layout sheet states and derives
//! every millimetre, and it reports what is not described. It chooses no
//! unit and no position on its own.
//!
//! A rack's posts are its fixed mount points, as EIA-310 has them: units of
//! [`U`], counted from U1 at the bottom, three holes in each ([`HOLES`]),
//! the holes [`HOLE_SPACING`] apart across an opening of [`OPENING`]. A sheet
//! names the lowest unit each thing takes, and the thing's part says how many
//! it takes, `units`. What a unit carries is what a cabinet's plate carries:
//!
//! - A panel's rails and ducts. A panel whose part states its `rails`,
//!   their centre lines in mm from its top, has them where its maker put
//!   them, and the sheet's rails and ducts fill them in order: a rail is
//!   filled as a cabinet's rail is, with the policy's end
//!   brackets and each family's end cover. A panel that states none is a
//!   plate of its height and the opening's width, solved by the cabinet's
//!   panel solver with the policy's ducts. Either way the plate is then laid
//!   out, checked and measured as a cabinet's plate is ([`crate::plate`]), so
//!   a rail in a rack is a cabinet's rail.
//! - A shelf's or a drawer's stacks: parts standing on one another, the
//!   stacks side by side from the left. A part stands with the parts fitted
//!   to it, a tray it sits in: the lowest of them on what is below it. The
//!   parts of a stack are flush at their backs, and the deepest stands at
//!   the shelf's front.
//!
//! A rack's sides and its door are plates too, the size its part states.
//!
//! What each part states, read as its datasheet gives it:
//!
//! - The rack: `units`, its height in units; `mounting_depth` between its
//!   front and rear posts, else `depth`; `width`, `height` and `depth` for
//!   its door and sides.
//! - Anything on the posts: `units`; `depth`, how far it reaches from its
//!   posts; `width` across its ears, never more than [`PANEL_WIDTH`].
//! - A panel: `height`, else a panel's of its units; `setback`, how far
//!   behind its posts its face is, else at them; `usable_width`, else the
//!   opening; `rails`, its rail mounts' centre lines from its top, and
//!   `rail_length`, else the usable width less the policy's margin each
//!   side.
//! - A shelf or a drawer: `usable_width`, else the opening; `usable_depth`,
//!   else `depth`; and a drawer's `clear_height` inside it, where a shelf's
//!   is up to the next unit above it.
//!
//! Every surface has a frame in the rack: x across the opening from its
//! left edge as seen from the front, y up from the bottom of U1, z back from
//! the front posts. A wire between two parts on one plate runs through that
//! plate's ducts, as in a cabinet; one between two surfaces covers the
//! distance along the rack's three axes.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Arrangement, Duct, Estimate, Layout, LayoutError, Mounted, Panel, Rail, TOOL};
use pf_aspects::{
    aspect, Assembly, AssemblyKind, Conductor, Finding, Outcome, Part, Requirement, Requirements,
};
use pf_ir::{within, Design, Index, Instance, InstanceKind};
use serde::Serialize;
use serde_json::{json, Value};

/// One rack unit, in mm.
pub const U: f64 = 44.45;

/// How much shorter than its units a panel is, so two fit side by side: a
/// panel of n units is n × [`U`] less this, 43.66 mm for one.
pub const PANEL_SHORT: f64 = 0.79;

/// A 19-inch panel's width across its ears, in mm.
pub const PANEL_WIDTH: f64 = 482.6;

/// The distance between a post's hole centres and the other post's, in mm.
pub const HOLE_SPACING: f64 = 465.1;

/// The clear width between the posts, in mm: the widest anything in the
/// rack can be behind its ears.
pub const OPENING: f64 = 450.0;

/// How far outside the opening each post's hole centres are, in mm.
const POST_INSET: f64 = (HOLE_SPACING - OPENING) / 2.0;

/// The hole centres within one unit, in mm up from its bottom.
pub const HOLES: [f64; 3] = [6.35, 22.225, 38.1];

/// The requirement an `Elevation` is stated as.
pub const RACK: &str = "rack";

/// The requirements verified for a rack.
pub const IMPLEMENTED: [&str; 1] = [RACK];

/// The things concluded about a rack, besides what each of its plates is
/// concluded as a cabinet's: `rail-fill` and `panel-fit`.
pub const CHECKS: [&str; 3] = ["rack-units", "shelf-fit", "conductor-length"];

/// The source a plate's layout records.
pub const SOLVED: &str = "Solved by pf-cabinet from the Elevation the sheet states";

/// The sides of a rack that hold units, and the plates it can have.
pub const SIDES: [&str; 2] = ["front", "rear"];
pub const PLATES: [&str; 3] = ["left", "right", "door"];

const EPSILON: f64 = 1e-6;

fn refuse<T>(message: impl Into<String>) -> Result<T, LayoutError> {
    Err(LayoutError(message.into()))
}

fn millimetres(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    (value.get("unit")?.as_str()? == "mm").then(|| value.get("value")?.as_f64())?
}

/// A dimension a part record states, in mm.
fn dimension(part: &Value, name: &str) -> Option<f64> {
    millimetres(part.get(name)).filter(|v| v.is_finite() && *v > 0.0)
}

fn mm(value: f64) -> String {
    format!("{} mm", (value * 10.0).round() / 10.0)
}

fn add(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}

/// Where a plate is in the rack: the rack point of its top left corner as
/// it is seen, the rack directions its x and y run in, and the one its
/// parts stand out towards, the side it is seen from.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(rename = "PlateFrame")]
pub struct Frame {
    pub origin: [f64; 3],
    pub right: [f64; 3],
    pub down: [f64; 3],
    pub out: [f64; 3],
}

impl Frame {
    /// The rack point of a point on the plate.
    pub fn point(&self, at: [f64; 2]) -> [f64; 3] {
        add(add(self.origin, self.right, at[0]), self.down, at[1])
    }
}

/// One thing on the posts.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(rename = "RackUnit")]
pub struct UnitUse {
    /// Its side and lowest unit, `front-U20`: what its plate or shelf, its
    /// findings and its bill line are called.
    pub id: String,
    pub side: String,
    /// The lowest unit it takes, from U1 at the bottom, and how many.
    pub at: u32,
    pub units: u32,
    /// The rack's component it is, where it is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub instance: Option<String>,
    pub part: Value,
    /// How far it reaches back from its posts, where its part says.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub depth: Option<f64>,
    /// The post holes it covers, on its side's posts, from the bottom and
    /// the left post first as its side is seen: across the opening's frame
    /// as the rack's x runs, and up from the bottom of U1, in mm.
    pub holes: Vec<[f64; 2]>,
}

impl UnitUse {
    /// The highest unit it takes.
    pub fn top(&self) -> u32 {
        self.at + self.units - 1
    }
}

/// A plate in the rack, a unit's panel or a side or the door, laid out as
/// a cabinet's plate is.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(rename = "RackPlate")]
pub struct PlateUse {
    pub frame: Frame,
    pub arrangement: Arrangement,
}

/// One part standing in a stack.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct OnShelf {
    pub path: String,
    /// How high its own underside is above the shelf, in mm: above what is
    /// fitted to it and stands lower, a tray it sits in.
    pub bottom: f64,
    /// Its size as its part states it: across, up, back.
    pub size: [Option<f64>; 3],
    /// Its centre in the rack.
    pub at: [f64; 3],
}

/// Parts standing on one another, from the bottom.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(rename = "RackStack")]
pub struct StackUse {
    /// How far its left edge is from the shelf's, in mm.
    pub left: f64,
    pub parts: Vec<OnShelf>,
}

/// A shelf or a drawer and what stands on it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(rename = "RackShelf")]
pub struct ShelfUse {
    /// How wide and deep it is to stand on, in mm.
    pub width: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub depth: Option<f64>,
    /// How much height its stacks have: a drawer's own, else up to the
    /// next unit above it or the top of the rack.
    pub clear: f64,
    pub stacks: Vec<StackUse>,
}

/// A rack with its elevation read against the design: what its build
/// drawing, its bill and its wire lengths are made from.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Rack {
    pub assembly: String,
    pub part: Value,
    /// Its height in units.
    pub units: u32,
    /// How far apart its front and rear posts are, where its part says.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub depth: Option<f64>,
    /// What is on its posts, front and rear, each from the bottom.
    pub elevation: Vec<UnitUse>,
    /// Every plate, by the unit that is it or by `left`, `right`, `door`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub plates: BTreeMap<String, PlateUse>,
    /// Every shelf and drawer, by its unit.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub shelves: BTreeMap<String, ShelfUse>,
    /// What the rack is built from and its elevation does not place.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub unplaced: Vec<String>,
    /// What a plate places that this build does not contain.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub absent: Vec<String>,
    /// The wires from one surface to another. A wire on one plate is that
    /// plate's, routed through its ducts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub estimates: Vec<Estimate>,
}

/// The elevation a rack's own sheet states, with its place among the
/// module's requirements.
pub fn stated(instance: &Instance) -> Option<(usize, Requirement)> {
    let stated = aspect::<Requirements>(instance, "requirements")
        .ok()
        .flatten()?;
    stated
        .0
        .into_iter()
        .enumerate()
        .find(|(_, requirement)| requirement.check == RACK)
}

/// The nearest assembly an instance is part of.
fn owner<'a>(index: &Index<'a>, path: &str) -> Option<&'a str> {
    let mut at = index.instance(path)?;
    while let Some(parent) = at.parent.as_deref() {
        at = index.instance(parent)?;
        if at.aspects.contains_key("assembly") {
            return Some(&at.path);
        }
    }
    None
}

fn part_of(instance: &Instance) -> Option<Value> {
    let part = aspect::<Part>(instance, "part").ok().flatten()?;
    Some(Value::Object(part.0.into_iter().collect()))
}

/// A part fitted to a component, as its host places it: what it is to its
/// host, its part, and its placing in the host's frame, its origin and the
/// host's directions that are its right, its up and its out.
struct FittedPart<'a> {
    role: &'a str,
    part: &'a Value,
    origin: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
    out: [f64; 3],
}

/// The parts fitted to `instance` that state where they are placed.
fn fitted_parts(instance: &Instance) -> Vec<FittedPart<'_>> {
    let Some(Value::Array(fitted)) = instance.aspects.get("pf.parts") else {
        return vec![];
    };
    fn read(one: &Value) -> Option<FittedPart<'_>> {
        let place = one.get("place")?;
        let triple = |key: &str, read: &dyn Fn(&Value) -> Option<f64>| -> Option<[f64; 3]> {
            let items = place.get(key)?.as_array()?;
            let v: Vec<f64> = items.iter().filter_map(read).collect();
            (v.len() == 3).then(|| [v[0], v[1], v[2]])
        };
        let length = |v: &Value| millimetres(Some(v)).or_else(|| v.as_f64());
        let (right, up) = (
            triple("right", &Value::as_f64)?,
            triple("up", &Value::as_f64)?,
        );
        Some(FittedPart {
            role: one.get("role").and_then(Value::as_str).unwrap_or("part"),
            part: one.get("part")?,
            origin: triple("offset", &length)?,
            right,
            up,
            out: [
                right[1] * up[2] - right[2] * up[1],
                right[2] * up[0] - right[0] * up[2],
                right[0] * up[1] - right[1] * up[0],
            ],
        })
    }
    fitted.iter().filter_map(read).collect()
}

/// What a part takes with the parts fitted to it, in its own frame: the
/// lowest and the highest point on each of its axes. Its own box is from
/// its origin to its size; a fitted part's is its width, height and depth
/// along its right, up and out where its placing puts them. A fitted part
/// that states no size, a contact or a cap, is taken to be within its host.
fn with_fitted(instance: Option<&Instance>, size: [f64; 3]) -> [[f64; 3]; 2] {
    let mut extent = [[0.0; 3], size];
    for fitted in instance.map(fitted_parts).unwrap_or_default() {
        let [Some(w), Some(h), Some(d)] =
            ["width", "height", "depth"].map(|name| dimension(fitted.part, name))
        else {
            continue;
        };
        for corner in 0..8 {
            let pick = |bit: usize, length: f64| if corner >> bit & 1 == 1 { length } else { 0.0 };
            let point = add(
                add(
                    add(fitted.origin, fitted.right, pick(0, w)),
                    fitted.up,
                    pick(1, h),
                ),
                fitted.out,
                pick(2, d),
            );
            for k in 0..3 {
                extent[0][k] = extent[0][k].min(point[k]);
                extent[1][k] = extent[1][k].max(point[k]);
            }
        }
    }
    extent
}

fn whole_number(value: Option<&Value>) -> Option<u32> {
    let value = value?;
    let n = value.as_u64().or_else(|| {
        let f = value.as_f64()?;
        (f.fract() == 0.0 && f >= 0.0).then_some(f as u64)
    })?;
    u32::try_from(n).ok().filter(|n| *n > 0)
}

fn designation(part: &Value) -> String {
    let field = |name| part.get(name).and_then(Value::as_str);
    field("designation")
        .or(field("mpn"))
        .or(field("kind"))
        .unwrap_or("a part")
        .to_owned()
}

/// A unit as the sheet states it, before its contents are laid out.
struct Stated<'a> {
    use_: UnitUse,
    rails: Option<&'a Vec<Value>>,
    stacks: Option<&'a Vec<Value>>,
}

/// Lay out the rack at `path` from the `Elevation` its sheet states, if it
/// states one: its units, each plate through `pf-cabinet`, each shelf, the
/// wires' lengths, and the findings about each. None for a rack whose sheet
/// states no elevation; an elevation that cannot be built is an error that
/// says why.
pub fn arrange(
    design: &Design,
    conductors: &[Conductor],
    path: &str,
) -> Option<Result<(Rack, Vec<Finding>), LayoutError>> {
    let index = design.index();
    let instance = index.instance(path)?;
    let (nth, requirement) = stated(instance)?;
    Some(arrange_stated(design, conductors, path, nth, &requirement))
}

fn arrange_stated(
    design: &Design,
    conductors: &[Conductor],
    path: &str,
    nth: usize,
    requirement: &Requirement,
) -> Result<(Rack, Vec<Finding>), LayoutError> {
    let index = design.index();
    let instance = index.instance(path).expect("the rack is in the design");
    match aspect::<Assembly>(instance, "assembly").ok().flatten() {
        Some(stated) if stated.kind == AssemblyKind::Rack => {}
        Some(stated) => {
            return refuse(format!(
                "{path} is a {}, and an Elevation says how a rack is built",
                stated.kind
            ))
        }
        None => return refuse(format!("{path} is not an assembly")),
    }
    let params = &requirement.params;
    let Some(rack_part) = params.get("part").cloned() else {
        return refuse("an Elevation names the rack's part");
    };
    let Some(units) = whole_number(rack_part.get("units")) else {
        return refuse(format!(
            "the rack {} states no units",
            designation(&rack_part)
        ));
    };
    let depth = dimension(&rack_part, "mounting_depth").or(dimension(&rack_part, "depth"));
    let local = |full: &str| {
        full.strip_prefix(path)
            .map_or(full, |rest| rest.trim_start_matches('/'))
            .to_owned()
    };

    // The units, as the sheet states them.
    let mut stated: Vec<Stated> = vec![];
    for side in SIDES {
        let Some(entries) = params.get(side).and_then(Value::as_array) else {
            continue;
        };
        for entry in entries {
            let Some(at) = whole_number(entry.get("at")) else {
                return refuse(format!("a unit on the {side} is at no unit of the rack"));
            };
            let id = format!("{side}-U{at}");
            let (instance, part) = match (entry.get("instance"), entry.get("part")) {
                (Some(Value::String(at_path)), _) => {
                    let Some(found) = index.instance(at_path) else {
                        return refuse(format!("{id} is {at_path}, which is not in the design"));
                    };
                    let part = part_of(found).unwrap_or(json!({}));
                    (Some(at_path.clone()), part)
                }
                (_, Some(part)) => (None, part.clone()),
                _ => return refuse(format!("{id} is neither a part nor a component")),
            };
            let Some(count) = whole_number(part.get("units")) else {
                let what = instance
                    .as_deref()
                    .map_or_else(|| designation(&part), local);
                return refuse(format!(
                    "{what} is at U{at} on the {side}, and its part states no units"
                ));
            };
            let round = |v: f64| (v * 1000.0).round() / 1000.0;
            let posts = if side == "rear" {
                [OPENING + POST_INSET, -POST_INSET]
            } else {
                [-POST_INSET, OPENING + POST_INSET]
            };
            let holes = (at..at + count)
                .flat_map(|u| HOLES.map(|h| round(f64::from(u - 1) * U + h)))
                .flat_map(|y| posts.map(|x| [round(x), y]))
                .collect();
            stated.push(Stated {
                use_: UnitUse {
                    id,
                    side: side.to_owned(),
                    at,
                    units: count,
                    instance,
                    depth: dimension(&part, "depth"),
                    part,
                    holes,
                },
                rails: entry.get("rails").and_then(Value::as_array),
                stacks: entry.get("stacks").and_then(Value::as_array),
            });
        }
    }
    stated.sort_by(|a, b| (&a.use_.side, a.use_.at).cmp(&(&b.use_.side, b.use_.at)));
    let elevation: Vec<UnitUse> = stated.iter().map(|s| s.use_.clone()).collect();

    let mut findings = vec![];
    let mut plates = BTreeMap::new();
    let mut shelves = BTreeMap::new();
    let mut absent = vec![];
    let policy = crate::solve::policy(design, path)
        .cloned()
        .unwrap_or(json!({}));

    // Each unit's panel, as a cabinet's plate.
    for unit in &stated {
        let Some(rails) = unit.rails else { continue };
        let (plate, found) = unit_plate(design, path, &unit.use_, rails, &policy, depth)?;
        absent.extend(plate.arrangement.absent.iter().cloned());
        findings.extend(found);
        plates.insert(unit.use_.id.clone(), plate);
    }
    // The sides and the door, each a plate the size the rack's part says.
    for name in PLATES {
        let Some(rails) = params
            .get(name)
            .and_then(|p| p.get("rails"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        let (plate, found) = side_plate(design, path, name, &rack_part, units, rails)?;
        absent.extend(plate.arrangement.absent.iter().cloned());
        findings.extend(found);
        plates.insert(name.to_owned(), plate);
    }
    // Each shelf and drawer, with its stacks.
    for unit in &stated {
        let Some(stacks) = unit.stacks else { continue };
        let above = (elevation.iter())
            .filter(|u| u.side == unit.use_.side && u.at > unit.use_.at)
            .map(|u| u.at)
            .min()
            .unwrap_or(units + 1);
        let (shelf, finding) = shelf(design, path, &unit.use_, stacks, above, depth)?;
        findings.push(finding);
        shelves.insert(unit.use_.id.clone(), shelf);
    }

    // A part is in one place.
    let mut places: BTreeMap<String, String> = BTreeMap::new();
    let mut claim = |part: &str, place: String| -> Result<(), LayoutError> {
        match places.insert(part.to_owned(), place.clone()) {
            Some(before) => refuse(format!(
                "{} is placed twice: {before} and {place}",
                local(part)
            )),
            None => Ok(()),
        }
    };
    for unit in &elevation {
        if let Some(at) = &unit.instance {
            claim(at, format!("at {}", unit.id))?;
        }
    }
    for (id, plate) in &plates {
        for (rail, used) in &plate.arrangement.rails {
            for held in used.holds.iter().filter(|h| h.starts_with(path)) {
                claim(held, format!("on rail {rail} of {id}"))?;
            }
        }
    }
    for (id, shelf) in &shelves {
        for part in shelf.stacks.iter().flat_map(|s| &s.parts) {
            claim(&part.path, format!("in a stack on {id}"))?;
        }
    }

    // A unit's panel is fitted with its parts let reach up and down the
    // rack: a part taller than its rail unit stands into the units beside
    // it, and whether those are free is said with the units.
    for unit in &elevation {
        let Some(plate) = plates.get(&unit.id) else {
            continue;
        };
        let Some(panel) = &plate.arrangement.panel else {
            continue;
        };
        let top = plate.frame.origin[1];
        let room = [f64::from(units) * U - top, top - panel.height];
        findings.extend(crate::fit_within(
            design,
            &format!("{path}#{}", unit.id),
            path,
            &plate.arrangement,
            room,
        ));
    }
    let reaching = reach(path, units, &elevation, &plates);
    findings.push(units_finding(
        design, path, units, depth, &elevation, reaching,
    ));

    // What the rack is built from and its elevation does not place: its
    // own components, and each nested assembly as the one object it is. A
    // cable is laid, not mounted.
    let cables: BTreeSet<&str> = (conductors.iter())
        .filter_map(|c| c.cable.as_deref())
        .collect();
    let placed: Vec<&str> = (plates.values())
        .flat_map(|p| p.arrangement.placed.keys())
        .map(String::as_str)
        .chain(places.keys().map(String::as_str))
        .collect();
    let mut unplaced: Vec<String> = (design.instances.iter())
        .filter(|i| owner(&index, &i.path) == Some(path))
        .filter(|i| i.kind == InstanceKind::Component || i.aspects.contains_key("assembly"))
        .filter(|i| {
            let strip = crate::solve::unit(design, &i.path).is_some()
                && placed.iter().any(|at| within(at, &i.path));
            !cables.contains(i.path.as_str())
                && !placed.iter().any(|at| within(&i.path, at))
                && !strip
        })
        .map(|i| i.path.clone())
        .collect();
    unplaced.sort();
    findings.push(placed_finding(design, path, nth, requirement, &unplaced));

    let mut rack = Rack {
        assembly: path.to_owned(),
        part: rack_part,
        units,
        depth,
        elevation,
        plates,
        shelves,
        unplaced,
        absent,
        estimates: vec![],
    };
    findings.extend(measure(design, conductors, &mut rack));
    Ok((rack, findings))
}

/// The plate of a unit's panel: its fixed rails filled in order where its
/// part states them, else solved as a cabinet's plate of its size.
fn unit_plate(
    design: &Design,
    path: &str,
    unit: &UnitUse,
    entries: &[Value],
    policy: &Value,
    depth: Option<f64>,
) -> Result<(PlateUse, Vec<Finding>), LayoutError> {
    let id = &unit.id;
    let part = &unit.part;
    let width = dimension(part, "usable_width").unwrap_or(OPENING);
    let height = dimension(part, "height").unwrap_or(f64::from(unit.units) * U - PANEL_SHORT);
    let mounts: Vec<f64> = (part.get("rails").and_then(Value::as_array))
        .into_iter()
        .flatten()
        .map(|line| millimetres(Some(line)))
        .collect::<Option<_>>()
        .ok_or_else(|| LayoutError(format!("{id}: its part's rails are lengths in mm")))?;
    let named = |e: LayoutError| LayoutError(format!("{id}: {}", e.0));
    let (mut rails, mut ducts, parts) = if mounts.is_empty() {
        if entries.iter().any(|e| e.get("duct").is_some()) {
            return refuse(format!(
                "{id}: a Duct fills a rail mount of a panel whose part states its rails, and {}'s states none; on a plain plate the layout policy's duct runs above every rail",
                designation(part)
            ));
        }
        let params = json!({"rails": entries, "plate": {
            "width": {"value": width, "unit": "mm"}, "height": {"value": height, "unit": "mm"}}});
        let (layout, parts) = crate::solve::solve_plate(design, path, &params).map_err(named)?;
        (layout.rails, layout.ducts, parts)
    } else {
        if entries.iter().any(|e| e.get("gap").is_some()) {
            return refuse(format!(
                "{id}: {}'s rails are where its part states, so no Gap goes between them",
                designation(part)
            ));
        }
        if entries.len() > mounts.len() {
            return refuse(format!(
                "{id}: {} rails and ducts are stated, and {} has {} rail mounts",
                entries.len(),
                designation(part),
                mounts.len()
            ));
        }
        let margin = millimetres(policy.get("margin")).unwrap_or(30.0);
        let length = dimension(part, "rail_length").unwrap_or(width - 2.0 * margin);
        let left = (width - length) / 2.0;
        let mut parts = BTreeMap::new();
        let (mut rails, mut ducts) = (BTreeMap::new(), BTreeMap::new());
        for (k, line) in mounts.iter().enumerate() {
            let entry = entries.get(k);
            if let Some(duct) = entry.and_then(|e| e.get("duct")) {
                let key = format!("{id}:D{}", k + 1);
                parts.insert(key.clone(), duct.clone());
                ducts.insert(
                    format!("D{}", k + 1),
                    Duct {
                        part: Some(key),
                        from: [left, *line],
                        to: [left + length, *line],
                        width: None,
                    },
                );
                continue;
            }
            // A mount the sheet leaves empty still has its rail.
            let holds = match entry {
                Some(rail) => {
                    crate::solve::fill(design, path, rail, &mut parts)
                        .map_err(named)?
                        .holds
                }
                None => vec![],
            };
            rails.insert(
                format!("R{}", k + 1),
                Rail {
                    part: None,
                    at: [left, *line],
                    length,
                    holds,
                },
            );
        }
        (rails, ducts, parts)
    };
    // Named for the unit, so its findings and its bill say where it is.
    rails = rails
        .into_iter()
        .map(|(k, v)| (format!("{id}/{k}"), v))
        .collect();
    ducts = ducts
        .into_iter()
        .map(|(k, v)| (format!("{id}/{k}"), v))
        .collect();
    let layout = Layout {
        assembly: None,
        units: "mm".into(),
        panel: Some(Panel { width, height }),
        rails,
        ducts,
        placements: BTreeMap::new(),
        source: Some(SOLVED.into()),
        doc: None,
    };
    // Its fit is the rack's to judge, which knows what is above and below.
    let (arrangement, found) = crate::plate(design, path, &layout, &parts).map_err(named)?;
    // Its top is the top of its units, less half of what it is short of
    // them; seen from the rear, the rear's left is the rack's right.
    // Its face is `setback` behind its posts, and what is on it stands out
    // towards them.
    let top = f64::from(unit.at - 1 + unit.units) * U - (f64::from(unit.units) * U - height) / 2.0;
    let inset = (OPENING - width) / 2.0;
    let setback = dimension(part, "setback").unwrap_or(0.0);
    let frame = if unit.side == "rear" {
        Frame {
            origin: [OPENING - inset, top, depth.unwrap_or(0.0) - setback],
            right: [-1.0, 0.0, 0.0],
            down: [0.0, -1.0, 0.0],
            out: [0.0, 0.0, 1.0],
        }
    } else {
        Frame {
            origin: [inset, top, setback],
            right: [1.0, 0.0, 0.0],
            down: [0.0, -1.0, 0.0],
            out: [0.0, 0.0, -1.0],
        }
    };
    Ok((PlateUse { frame, arrangement }, found))
}

/// A side or the door: a plate the size the rack's part says, solved as a
/// cabinet's, centred on the rack's units.
fn side_plate(
    design: &Design,
    path: &str,
    name: &str,
    rack: &Value,
    units: u32,
    entries: &[Value],
) -> Result<(PlateUse, Vec<Finding>), LayoutError> {
    let across = if name == "door" { "width" } else { "depth" };
    let size = |what: &str| {
        dimension(rack, what).ok_or_else(|| {
            LayoutError(format!(
                "the rack {} states no {what}, so its {name} has no size",
                designation(rack)
            ))
        })
    };
    let (width, height) = (size(across)?, size("height")?);
    if entries.iter().any(|e| e.get("duct").is_some()) {
        return refuse(format!(
            "{name}: a Duct fills a rail mount of a rack's panel; on a plate the layout policy's duct runs above every rail"
        ));
    }
    let params = json!({"rails": entries, "plate": {
        "width": {"value": width, "unit": "mm"}, "height": {"value": height, "unit": "mm"}}});
    let named = |e: LayoutError| LayoutError(format!("{name}: {}", e.0));
    let (mut layout, parts) = crate::solve::solve_plate(design, path, &params).map_err(named)?;
    layout.rails = std::mem::take(&mut layout.rails)
        .into_iter()
        .map(|(k, v)| (format!("{name}/{k}"), v))
        .collect();
    layout.ducts = std::mem::take(&mut layout.ducts)
        .into_iter()
        .map(|(k, v)| (format!("{name}/{k}"), v))
        .collect();
    layout.source = Some(SOLVED.into());
    let (arrangement, mut found) = crate::plate(design, path, &layout, &parts).map_err(named)?;
    found.extend(crate::fit(
        design,
        &format!("{path}#{name}"),
        path,
        &arrangement,
    ));
    let top = (f64::from(units) * U + height) / 2.0;
    let frame = match name {
        // Seen from outside on the left, the rear is on the left and the
        // front on the right; on the right, the other way round.
        "left" => Frame {
            origin: [0.0, top, width],
            right: [0.0, 0.0, -1.0],
            down: [0.0, -1.0, 0.0],
            out: [-1.0, 0.0, 0.0],
        },
        "right" => Frame {
            origin: [OPENING, top, 0.0],
            right: [0.0, 0.0, 1.0],
            down: [0.0, -1.0, 0.0],
            out: [1.0, 0.0, 0.0],
        },
        // The door's inside, seen through the door from the front; what is
        // on it stands into the rack.
        _ => Frame {
            origin: [(OPENING - width) / 2.0, top, 0.0],
            right: [1.0, 0.0, 0.0],
            down: [0.0, -1.0, 0.0],
            out: [0.0, 0.0, 1.0],
        },
    };
    Ok((PlateUse { frame, arrangement }, found))
}

/// A shelf or a drawer: its stacks side by side from its left, each from
/// the bottom, and one `shelf-fit` finding.
fn shelf(
    design: &Design,
    path: &str,
    unit: &UnitUse,
    entries: &[Value],
    above: u32,
    rack_depth: Option<f64>,
) -> Result<(ShelfUse, Finding), LayoutError> {
    let index = design.index();
    let id = &unit.id;
    let part = &unit.part;
    let width = dimension(part, "usable_width").unwrap_or(OPENING);
    let depth = dimension(part, "usable_depth").or(dimension(part, "depth"));
    let clear = dimension(part, "clear_height").unwrap_or(f64::from(above - unit.at) * U);
    let local = |full: &str| {
        full.strip_prefix(path)
            .map_or(full, |rest| rest.trim_start_matches('/'))
            .to_owned()
    };
    // The surface's front left corner and the rack directions across and
    // back; a rear shelf is seen from the rear.
    let floor = f64::from(unit.at - 1) * U;
    let inset = (OPENING - width) / 2.0;
    let (corner, across, back) = if unit.side == "rear" {
        (
            [OPENING - inset, floor, rack_depth.unwrap_or(0.0)],
            [-1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
        )
    } else {
        ([inset, floor, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0])
    };
    let mut stacks = vec![];
    let mut x = 0.0;
    let mut missing: Vec<String> = vec![];
    let mut problems: Vec<String> = vec![];
    let mut subjects = vec![];
    let mut tallest: f64 = 0.0;
    for entry in entries {
        if let Some(gap) = millimetres(entry.get("gap")) {
            x += gap;
            continue;
        }
        let Some(parts) = entry.get("stack").and_then(Value::as_array) else {
            return refuse(format!("{id}: a shelf holds Stack(...)s and Gap(...)s"));
        };
        let mut on = vec![];
        let mut bottom = 0.0;
        let mut stack_width: f64 = 0.0;
        let mut stack_depth: f64 = 0.0;
        for at in parts {
            let Some(at) = at.as_str() else {
                return refuse(format!("{id}: a Stack lists parts"));
            };
            if !within(at, path) || at == path {
                return refuse(format!("{id} holds {at}, which is not part of {path}"));
            }
            let instance = index.instance(at);
            let record = instance.and_then(part_of);
            let of = |name| record.as_ref().and_then(|p| dimension(p, name));
            let size = [of("width"), of("height"), of("depth")];
            for (value, name) in size.iter().zip(["width", "height", "depth"]) {
                if value.is_none() {
                    missing.push(format!("{} states no {name}", local(at)));
                }
            }
            let [w, h, d] = size.map(|v| v.unwrap_or(0.0));
            // It stands with what is fitted to it, a tray it sits in: the
            // lowest of the two on what is below, its left at the stack's,
            // its back at the stack's. In its frame z is out of its front,
            // from its back.
            let [low, high] = with_fitted(instance, [w, h, d]);
            let taken = [high[0] - low[0], high[1] - low[1], high[2] - low[2]];
            if let Some(limit) = depth.filter(|limit| taken[2] > limit + EPSILON) {
                problems.push(format!(
                    "{} is {} deep, and {id} is {} deep",
                    local(at),
                    mm(taken[2]),
                    mm(limit)
                ));
            }
            let own = bottom - low[1];
            // How far its back is in front of the stack's back; where the
            // stack's back is, is known once every part is.
            let centre = add(
                add(
                    add(corner, across, x - low[0] + w / 2.0),
                    [0.0, 1.0, 0.0],
                    own + h / 2.0,
                ),
                back,
                low[2] - d / 2.0,
            );
            on.push(OnShelf {
                path: at.to_owned(),
                bottom: own,
                size,
                at: centre,
            });
            subjects.push(at.to_owned());
            bottom += taken[1];
            stack_width = stack_width.max(taken[0]);
            stack_depth = stack_depth.max(taken[2]);
        }
        if bottom > clear + EPSILON {
            let names: Vec<String> = on.iter().map(|p| local(&p.path)).collect();
            problems.push(format!(
                "the stack of {} stands {} tall, and {id} has {} clear above it",
                names.join(", "),
                mm(bottom),
                mm(clear)
            ));
        }
        // The parts stand flush at their backs, a lid on the trays below
        // it, and the deepest of them stands at the shelf's front.
        for part in &mut on {
            part.at = add(part.at, back, stack_depth);
        }
        tallest = tallest.max(bottom);
        stacks.push(StackUse { left: x, parts: on });
        x += stack_width;
    }
    if x > width + EPSILON {
        problems.push(format!(
            "the stacks on {id} take {} across, and it is {} wide",
            mm(x),
            mm(width)
        ));
    }
    let count: usize = stacks.iter().map(|s| s.parts.len()).sum();
    let (outcome, message) = if !problems.is_empty() {
        (Outcome::Fail, problems.join("; "))
    } else if !missing.is_empty() {
        (
            Outcome::Insufficient,
            format!(
                "{}, so whether what stands on {id} fits it is not known",
                missing.join(", ")
            ),
        )
    } else {
        (
            Outcome::Pass,
            format!(
                "{} stacks of {count} parts take {} of {id}'s {}, the tallest {} of {} clear",
                stacks.len(),
                mm(x),
                mm(width),
                mm(tallest),
                mm(clear)
            ),
        )
    };
    let finding = Finding::new(
        &index,
        "shelf-fit",
        format_args!("{path}#{id}"),
        outcome,
        if subjects.is_empty() {
            vec![path.to_owned()]
        } else {
            subjects
        },
        message,
    );
    Ok((
        ShelfUse {
            width,
            depth,
            clear,
            stacks,
        },
        finding,
    ))
}

/// The `rack-units` finding: every unit within the rack's height, no wider
/// than a 19-inch panel and clear of the others on its side, and front and
/// rear clear of each other in depth where they share units.
fn units_finding(
    design: &Design,
    path: &str,
    units: u32,
    depth: Option<f64>,
    elevation: &[UnitUse],
    reaching: Vec<String>,
) -> Finding {
    let index = design.index();
    let mut problems = reaching;
    let mut unknown = vec![];
    for unit in elevation {
        if let Some(width) = dimension(&unit.part, "width").filter(|w| *w > PANEL_WIDTH + EPSILON) {
            problems.push(format!(
                "{} is {} wide, and a 19-inch panel is {}",
                unit.id,
                mm(width),
                mm(PANEL_WIDTH)
            ));
        }
        if unit.top() > units {
            problems.push(format!(
                "{} takes U{} to U{}, and the rack has {units}",
                unit.id,
                unit.at,
                unit.top()
            ));
        }
    }
    let shared = |a: &UnitUse, b: &UnitUse| (a.at.max(b.at), a.top().min(b.top()));
    for (i, a) in elevation.iter().enumerate() {
        for b in &elevation[i + 1..] {
            let (low, high) = shared(a, b);
            if low > high {
                continue;
            }
            let span = if low == high {
                format!("U{low}")
            } else {
                format!("U{low} to U{high}")
            };
            if a.side == b.side {
                problems.push(format!("{} and {} both take {span}", a.id, b.id));
                continue;
            }
            match (a.depth, b.depth, depth) {
                (Some(da), Some(db), Some(d)) if da + db > d + EPSILON => problems.push(format!(
                    "{} reaches {} back and {} {} forward at {span}, and the posts are {} apart",
                    a.id,
                    mm(da),
                    b.id,
                    mm(db),
                    mm(d)
                )),
                (Some(_), Some(_), Some(_)) => {}
                _ => {
                    let lacks: Vec<&str> = [(a.depth, a.id.as_str()), (b.depth, b.id.as_str())]
                        .into_iter()
                        .filter(|(d, _)| d.is_none())
                        .map(|(_, id)| id)
                        .chain(depth.is_none().then_some("the rack"))
                        .collect();
                    unknown.push(format!(
                        "whether {} and {} clear each other at {span} is not known: {} states no depth",
                        a.id,
                        b.id,
                        lacks.join(" and ")
                    ));
                }
            }
        }
    }
    let (outcome, message) = if !problems.is_empty() {
        (Outcome::Fail, problems.join("; "))
    } else if !unknown.is_empty() {
        (Outcome::Insufficient, unknown.join("; "))
    } else {
        let taken: u32 = elevation.iter().map(|u| u.units).sum();
        (
            Outcome::Pass,
            format!(
                "{} units take {taken} U of the {units} U rack, none overlapping, front and rear clear of each other",
                elevation.len()
            ),
        )
    };
    Finding::new(
        &index,
        "rack-units",
        format_args!("{path}#units"),
        outcome,
        vec![path.to_owned()],
        message,
    )
}

/// What the parts on each unit's panel reach that they may not: another
/// unit, the rack's top or bottom, or a part of another unit's panel that
/// stands into the same free unit. A part taller than its rail unit may
/// stand into the units above and below it where they are free.
fn reach(
    path: &str,
    units: u32,
    elevation: &[UnitUse],
    plates: &BTreeMap<String, PlateUse>,
) -> Vec<String> {
    let local = |full: &str| {
        full.strip_prefix(path)
            .map_or(full, |rest| rest.trim_start_matches('/'))
            .to_owned()
    };
    // Each body on a unit's panel, in the rack: its unit, its name, and
    // its extent across and up.
    let mut bodies: Vec<(&UnitUse, String, [f64; 4])> = vec![];
    for unit in elevation {
        let Some(plate) = plates.get(&unit.id) else {
            continue;
        };
        let arranged = &plate.arrangement;
        let mut add = |name: String, at: [f64; 2], w: Option<f64>, h: Option<f64>| {
            let (Some(w), Some(h)) = (w, h) else { return };
            let a = plate.frame.point([at[0] - w / 2.0, at[1] - h / 2.0]);
            let b = plate.frame.point([at[0] + w / 2.0, at[1] + h / 2.0]);
            bodies.push((
                unit,
                name,
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[0].max(b[0]),
                    a[1].max(b[1]),
                ],
            ));
        };
        for (at, placed) in arranged.placed.iter().filter(|(_, p)| p.on.is_empty()) {
            add(local(at), placed.at, placed.width, placed.height);
        }
        for item in &arranged.items {
            add(item.id.clone(), item.at, item.width, item.height);
        }
    }
    let unit_of = |y: f64| (y / U).floor() as i64 + 1;
    let mut problems = vec![];
    for (unit, name, [_, low, _, high]) in &bodies {
        if *high > f64::from(units) * U + EPSILON {
            problems.push(format!(
                "{}'s {name} reaches past the top of the rack",
                unit.id
            ));
        }
        if *low < -EPSILON {
            problems.push(format!(
                "{}'s {name} reaches past the bottom of the rack",
                unit.id
            ));
        }
        // What stands out of its own unit, above it and below it: units
        // that overlap their own are said with the units.
        let (own_from, own_to) = (f64::from(unit.at - 1) * U, f64::from(unit.top()) * U);
        let out = [(own_to, *high), (*low, own_from)];
        for other in elevation
            .iter()
            .filter(|o| o.side == unit.side && o.id != unit.id)
        {
            let (from, to) = (f64::from(other.at - 1) * U, f64::from(other.top()) * U);
            if out.iter().any(|(a, b)| b.min(to) - a.max(from) > EPSILON) {
                problems.push(format!("{}'s {name} reaches into {}", unit.id, other.id));
            }
        }
    }
    for (i, (a, an, ra)) in bodies.iter().enumerate() {
        for (b, bn, rb) in &bodies[i + 1..] {
            if a.id == b.id || a.side != b.side {
                continue;
            }
            let across = ra[2].min(rb[2]) - ra[0].max(rb[0]);
            let up = ra[3].min(rb[3]) - ra[1].max(rb[1]);
            if across > EPSILON && up > EPSILON {
                let at = unit_of(ra[1].max(rb[1]) + up / 2.0);
                problems.push(format!("{}'s {an} and {}'s {bn} meet at U{at}", a.id, b.id));
            }
        }
    }
    problems
}

/// The `rack` requirement's finding: every part of the rack placed
/// somewhere in its elevation.
fn placed_finding(
    design: &Design,
    path: &str,
    nth: usize,
    requirement: &Requirement,
    unplaced: &[String],
) -> Finding {
    let index = design.index();
    let name = path.rsplit_once('/').map_or(path, |(_, n)| n);
    let (outcome, message) = if unplaced.is_empty() {
        (
            Outcome::Pass,
            format!("every part of {name} is in its rack: at a unit, on a rail or on a shelf"),
        )
    } else {
        let left: Vec<_> = (unplaced.iter())
            .map(|p| p.strip_prefix(&format!("{path}/")).unwrap_or(p))
            .collect();
        let one = left.len() == 1;
        (
            Outcome::Insufficient,
            format!(
                "{} {} nowhere in the elevation the sheet states, so {} not placed",
                left.join(", "),
                if one { "is" } else { "are" },
                if one { "it is" } else { "they are" }
            ),
        )
    };
    Finding::new(
        &index,
        RACK,
        format_args!("{path}#{nth}"),
        outcome,
        requirement.at.clone(),
        message,
    )
}

/// Where a conductor's end lands in the rack: the placed thing, the plate
/// it is on with where on the plate, and the rack point.
struct Landed {
    thing: String,
    plate: Option<(String, [f64; 2])>,
    point: [f64; 3],
}

fn landed(design: &Design, rack: &Rack, port: &str) -> Option<Landed> {
    for (id, plate) in &rack.plates {
        if let Some((at, _, lands)) = crate::lands(design, &plate.arrangement, port) {
            return Some(Landed {
                thing: at.to_owned(),
                plate: Some((id.clone(), lands)),
                point: plate.frame.point(lands),
            });
        }
    }
    let instance = &design.ports.iter().find(|p| p.id == port)?.instance;
    for shelf in rack.shelves.values() {
        for part in shelf.stacks.iter().flat_map(|s| &s.parts) {
            if within(instance, &part.path) {
                return Some(Landed {
                    thing: part.path.clone(),
                    plate: None,
                    point: part.at,
                });
            }
        }
    }
    let unit = (rack.elevation.iter())
        .find(|u| u.instance.as_ref().is_some_and(|at| within(instance, at)))?;
    let reach = unit.depth.unwrap_or(0.0) / 2.0;
    let z = if unit.side == "rear" {
        rack.depth.unwrap_or(0.0) - reach
    } else {
        reach
    };
    Some(Landed {
        thing: unit.instance.clone()?,
        plate: None,
        point: [
            OPENING / 2.0,
            (f64::from(unit.at - 1) + f64::from(unit.units) / 2.0) * U,
            z,
        ],
    })
}

/// The length each wire of the rack has to cover: through its plate's
/// ducts where both ends are on one plate, else along the rack's three
/// axes. One `conductor-length` finding per wire.
fn measure(design: &Design, conductors: &[Conductor], rack: &mut Rack) -> Vec<Finding> {
    let index = design.index();
    let path = rack.assembly.clone();
    let local = |full: &str| {
        full.strip_prefix(path.as_str())
            .map_or(full, |rest| rest.trim_start_matches('/'))
            .to_owned()
    };
    let mut findings = vec![];
    let mut on_plates: Vec<(String, Estimate)> = vec![];
    for conductor in conductors.iter().filter(|c| c.by == "conductor") {
        if conductor.owner != path && owner(&index, &conductor.owner) != Some(path.as_str()) {
            continue;
        }
        let wire = &conductor.designator;
        let mut report = |outcome, message: String| {
            findings.push(Finding::new(
                &index,
                "conductor-length",
                &conductor.id,
                outcome,
                vec![conductor.id.clone()],
                message,
            ));
        };
        let end = |end: &pf_aspects::End| {
            let mut at: Vec<Landed> = (end.lands.iter())
                .filter_map(|port| landed(design, rack, port))
                .collect();
            at.sort_by(|x, y| x.thing.cmp(&y.thing));
            at.dedup_by(|x, y| x.thing == y.thing);
            at
        };
        let (mut ends_a, mut ends_b) = (end(&conductor.a), end(&conductor.b));
        if ends_a.len() != 1 || ends_b.len() != 1 {
            let (which, at) = if ends_a.len() != 1 {
                ("a", &ends_a)
            } else {
                ("b", &ends_b)
            };
            report(Outcome::Insufficient, match at.len() {
                0 => format!("end {which} of {wire} lands on nothing the elevation places, so its length is not estimated"),
                _ => format!("end {which} of {wire} lands on {}, and which of them it runs to is not recorded",
                    at.iter().map(|l| local(&l.thing)).collect::<Vec<_>>().join(" and ")),
            });
            continue;
        }
        let (a, b) = (ends_a.remove(0), ends_b.remove(0));
        let (length, route, through, plate) = match (&a.plate, &b.plate) {
            (Some((pa, la)), Some((pb, lb))) if pa == pb => {
                let (route, through) = crate::run(
                    &rack.plates[pa].arrangement,
                    (&a.thing, *la),
                    (&b.thing, *lb),
                );
                (crate::length(&route), route, through, Some(pa.clone()))
            }
            _ => (
                (0..3).map(|k| (a.point[k] - b.point[k]).abs()).sum(),
                vec![],
                vec![],
                None,
            ),
        };
        let own = design.connections.iter().find(|c| c.id == conductor.id);
        // A length this tool wrote on an earlier build is not the sheet's.
        let authored = own
            .filter(|c| !c.provenance.contains_key("length"))
            .and_then(|c| millimetres(c.attributes.get("length")));
        let between = format!("{} and {}", local(&a.thing), local(&b.thing));
        match authored {
            None => report(
                Outcome::NotApplicable,
                format!(
                    "{wire} states no length; {} between {between} is estimated from the elevation",
                    mm(length)
                ),
            ),
            Some(cut) if cut + 1e-6 < length => report(
                Outcome::Fail,
                format!(
                    "{wire} is {} and has {} to cover between {between}: {} short",
                    mm(cut),
                    mm(length),
                    mm(length - cut)
                ),
            ),
            Some(cut) => report(
                Outcome::Pass,
                format!(
                    "{wire} is {} and has {} to cover between {between}: {} to spare",
                    mm(cut),
                    mm(length),
                    mm(cut - length)
                ),
            ),
        }
        let estimate = Estimate {
            conductor: conductor.id.clone(),
            from: a.thing.clone(),
            to: b.thing.clone(),
            length,
            route,
            ducts: through,
            authored,
        };
        match plate {
            Some(plate) => on_plates.push((plate, estimate)),
            None => rack.estimates.push(estimate),
        }
    }
    for (plate, estimate) in on_plates {
        if let Some(plate) = rack.plates.get_mut(&plate) {
            plate.arrangement.estimates.push(estimate);
        }
    }
    findings
}

/// Every wire's estimate, on a plate or between surfaces.
pub fn estimates(rack: &Rack) -> impl Iterator<Item = &Estimate> {
    (rack.plates.values())
        .flat_map(|p| &p.arrangement.estimates)
        .chain(&rack.estimates)
}

/// Give each conductor the sheet states no length for the length its
/// rack's elevation estimates, recorded as derived by this crate.
pub fn annotate(design: &mut Design, racks: &[Rack]) {
    let estimated: BTreeMap<&str, f64> = (racks.iter())
        .flat_map(estimates)
        .filter(|estimate| estimate.authored.is_none())
        .map(|estimate| (estimate.conductor.as_str(), estimate.length))
        .collect();
    for connection in &mut design.connections {
        if let Some(length) = estimated.get(connection.id.as_str()) {
            let rounded = (length * 10.0).round() / 10.0;
            connection.derive("length", json!({"value": rounded, "unit": "mm"}), TOOL);
        }
    }
}

/// Where each placed part of a rack is, for a wiring policy choosing the
/// nearest free point: seen from the front, with how far back it is added
/// across, so a part at the rear is as far from one at the front as the
/// rack is deep.
pub fn positions(rack: &Rack) -> BTreeMap<String, [f64; 2]> {
    let flat = |p: [f64; 3]| [p[0] + p[2], -p[1]];
    let mut at = BTreeMap::new();
    for plate in rack.plates.values() {
        for (path, placed) in &plate.arrangement.placed {
            at.insert(path.clone(), flat(plate.frame.point(placed.at)));
        }
    }
    for part in (rack.shelves.values())
        .flat_map(|s| &s.stacks)
        .flat_map(|s| &s.parts)
    {
        at.insert(part.path.clone(), flat(part.at));
    }
    at
}

/// What a rack adds to its bill: the rack, each unit that is hardware and
/// not one of its components, and each plate's rails, ducts and brackets
/// as a cabinet's are billed.
pub fn mounted(rack: &Rack) -> Vec<Mounted> {
    let mut lines: Vec<Mounted> = vec![];
    let mut add = |line: Mounted| match lines.iter_mut().find(|l| l.part == line.part) {
        Some(found) => {
            found.at.extend(line.at);
            found.lengths.extend(line.lengths);
        }
        None => lines.push(line),
    };
    add(Mounted {
        part: rack.part.clone(),
        at: vec!["rack".into()],
        lengths: vec![],
    });
    for unit in rack.elevation.iter().filter(|u| u.instance.is_none()) {
        add(Mounted {
            part: unit.part.clone(),
            at: vec![unit.id.clone()],
            lengths: vec![],
        });
    }
    for plate in rack.plates.values() {
        for line in crate::mounted(&plate.arrangement) {
            add(line);
        }
    }
    lines
}

/// The terminal strip table of every plate of a rack, as a cabinet's is
/// tables a cabinet's.
pub fn strips(design: &Design, conductors: &[Conductor], rack: &Rack) -> Value {
    Value::Array(
        (rack.plates.values())
            .flat_map(
                |plate| match crate::tables::strips(design, conductors, &plate.arrangement) {
                    Value::Array(rows) => rows,
                    other => vec![other],
                },
            )
            .collect(),
    )
}

const METAL: [f32; 4] = [0.74, 0.76, 0.79, 1.0];
const SHEET: [f32; 4] = [0.58, 0.6, 0.63, 1.0];
const DUCT_GREY: [f32; 4] = [0.84, 0.85, 0.85, 1.0];
const PART: [f32; 4] = [0.3, 0.42, 0.58, 1.0];

/// The colour a part is moulded in, from its part record's `colour`.
fn tint(part: Option<&Value>) -> [f32; 4] {
    match part.and_then(|p| p.get("colour")).and_then(Value::as_str) {
        Some("gray" | "grey" | "light gray") => [0.66, 0.68, 0.7, 1.0],
        Some("blue") => [0.2, 0.4, 0.75, 1.0],
        Some("green-yellow") => [0.55, 0.72, 0.2, 1.0],
        Some("black") => [0.16, 0.16, 0.17, 1.0],
        Some("red") => [0.75, 0.2, 0.2, 1.0],
        Some("green") => [0.2, 0.6, 0.3, 1.0],
        _ => PART,
    }
}

/// How deep a part with no stated depth is drawn, and how wide and tall
/// one with no stated size, in mm.
const NOMINAL: f64 = 20.0;

/// Boxes for a scene, one mesh for each size and colour, and each part
/// type's model, stored once.
struct Boxes {
    builder: pf_scene::Builder,
    meshes: BTreeMap<String, usize>,
    models: BTreeMap<String, Vec<usize>>,
}

/// A part's own frame in the rack: where its origin is, and the rack
/// directions of its right, its up and its out of the wall.
struct PartFrame {
    origin: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
    out: [f64; 3],
}

impl Boxes {
    /// The part at `path` as its maker's model, placed by its solid in its
    /// own frame and by `frame` in the rack. False where its type has no
    /// solid or no model was read for it.
    fn solid(
        &mut self,
        design: &Design,
        models: &BTreeMap<String, pf_scene::Model>,
        path: &str,
        frame: &PartFrame,
        unread: &mut BTreeSet<String>,
    ) -> bool {
        let index = design.index();
        let Some(instance) = index.instance(path) else {
            return false;
        };
        let Ok(Some(solid)) = aspect::<pf_aspects::Solid>(instance, "solid") else {
            return false;
        };
        let Some(model) = models.get(&solid.key()) else {
            unread.insert(path.to_owned());
            return false;
        };
        self.model(&solid.key(), model, &solid.placing(), frame, Some(path));
        true
    }

    /// Mounting hardware whose part states a solid, as its model: cut or
    /// stretched to `length` along its x where it is bought by length, a
    /// rail or a duct. False where its part states no solid or no model
    /// was read for it; `name` is what the scene's note calls it.
    fn hardware(
        &mut self,
        models: &BTreeMap<String, pf_scene::Model>,
        part: Option<&Value>,
        length: Option<f64>,
        frame: &PartFrame,
        name: &str,
        unread: &mut BTreeSet<String>,
    ) -> bool {
        let Some(solid) =
            (part.and_then(|p| p.get("solid"))).and_then(|s| pf_aspects::Solid::try_from(s).ok())
        else {
            return false;
        };
        let Some(model) = models.get(&solid.key()) else {
            unread.insert(name.to_owned());
            return false;
        };
        match length {
            // Cut once for each length, in its part's frame.
            Some(length) => {
                let key = format!("{} cut {length:.1}", solid.key());
                let cut = (!self.models.contains_key(&key))
                    .then(|| pf_scene::along(model, &solid.placing(), length));
                let model = cut.as_ref().unwrap_or(model);
                self.model(&key, model, &pf_scene::transform::IDENTITY, frame, None);
            }
            None => self.model(&solid.key(), model, &solid.placing(), frame, None),
        }
        true
    }

    /// The parts fitted to the part at `path` that state a model, each
    /// where its placing puts it in the part's frame, and the part's frame
    /// where `frame` puts it in the rack. One whose model was not read is
    /// said, by its host and its role.
    fn fitted(
        &mut self,
        design: &Design,
        models: &BTreeMap<String, pf_scene::Model>,
        path: &str,
        frame: &PartFrame,
        unread: &mut BTreeSet<String>,
    ) {
        let index = design.index();
        let Some(instance) = index.instance(path) else {
            return;
        };
        for fitted in fitted_parts(instance) {
            let Some(solid) =
                (fitted.part.get("solid")).and_then(|s| pf_aspects::Solid::try_from(s).ok())
            else {
                continue;
            };
            let Some(model) = models.get(&solid.key()) else {
                unread.insert(format!("{path}'s {}", fitted.role));
                continue;
            };
            // A direction of the host's frame, in the rack.
            let host = |d: [f64; 3]| {
                add(
                    add(frame.right.map(|v| v * d[0]), frame.up, d[1]),
                    frame.out,
                    d[2],
                )
            };
            let placed = PartFrame {
                origin: add(frame.origin, host(fitted.origin), 1.0),
                right: host(fitted.right),
                up: host(fitted.up),
                out: host(fitted.out),
            };
            self.model(&solid.key(), model, &solid.placing(), &placed, Some(path));
        }
    }

    /// A model stored once by `key`, placed by `placing` in its part's frame
    /// and by `frame` in the rack.
    fn model(
        &mut self,
        key: &str,
        model: &pf_scene::Model,
        placing: &pf_scene::transform::Matrix,
        frame: &PartFrame,
        instance: Option<&str>,
    ) {
        use pf_scene::{transform, Item, ItemKind};
        let meshes = self
            .models
            .entry(key.to_owned())
            .or_insert_with(|| {
                (model.meshes.iter())
                    .filter_map(|m| self.builder.mesh(m))
                    .collect()
            })
            .clone();
        // The rack's y is the scene's z: each column of the part's frame
        // in the rack, its rows swapped.
        let scene = |p: [f64; 3]| [p[0], p[2], p[1]];
        let [r, u, o, at] = [frame.right, frame.up, frame.out, frame.origin].map(scene);
        let placed = [
            r[0], r[1], r[2], 0.0, //
            u[0], u[1], u[2], 0.0, //
            o[0], o[1], o[2], 0.0, //
            at[0], at[1], at[2], 1.0,
        ];
        let kind = if instance.is_some() {
            ItemKind::Part
        } else {
            ItemKind::Body
        };
        let mut item = Item::new(kind, meshes);
        item.transform = transform::multiply(&placed, placing);
        item.own = Some(*placing);
        item.instance = instance.map(str::to_owned);
        self.builder.item(item);
    }

    /// A box between two rack points, as the scene's frame has it: x
    /// across, y back, z up.
    fn put(
        &mut self,
        a: [f64; 3],
        b: [f64; 3],
        colour: [f32; 4],
        kind: pf_scene::ItemKind,
        instance: Option<&str>,
    ) {
        use pf_scene::{transform, Item, Region, Triangles};
        let scene = |p: [f64; 3]| [p[0], p[2], p[1]];
        let (a, b) = (scene(a), scene(b));
        let low = [0, 1, 2].map(|k| a[k].min(b[k]));
        let size = [0, 1, 2].map(|k| (a[k] - b[k]).abs().max(0.5));
        let key = format!("{:.2} {:.2} {:.2} {colour:?}", size[0], size[1], size[2]);
        let mesh = match self.meshes.get(&key) {
            Some(mesh) => *mesh,
            None => {
                let mut triangles = Triangles::new(colour);
                let [w, d, h] = size;
                let outline = Region {
                    outer: vec![[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]],
                    holes: vec![],
                };
                triangles.extrude(&outline, 0.0, h);
                let Some(mesh) = self.builder.mesh(&triangles) else {
                    return;
                };
                self.meshes.insert(key, mesh);
                mesh
            }
        };
        let mut item = Item::new(kind, vec![mesh]);
        item.transform = transform::translation(low);
        item.instance = instance.map(str::to_owned);
        self.builder.item(item);
    }
}

/// The rack in space, as boxes at the sizes its parts state: its posts,
/// each unit, each plate with its rails, ducts and parts standing out from
/// it, and what stands on each shelf. Each part's box is the instance it
/// is, so selecting it selects the part. A part with no stated depth is
/// drawn [`NOMINAL`] deep, and the scene says which.
///
/// A part whose type states a solid is its maker's model instead, from
/// `models`, by [`pf_aspects::Solid::key`], as the build tessellated it;
/// so is a rail, a duct or a bracket whose part states one, a rail or a
/// duct cut to its length ([`pf_scene::along`]). A part is placed by its solid in
/// its own frame, whose origin is its body's bottom left corner on what
/// carries it, a rail's face, a plate, the posts, or the back of where it
/// stands on a shelf. One whose model is not in `models`, as in a saved
/// build, is its box, and the scene says which.
///
/// The scene's frame is `pf-scene`'s, z up: x across the opening as seen
/// from the front, y back from the front posts, z up from the bottom of U1.
pub fn scene(
    design: &Design,
    rack: &Rack,
    models: &BTreeMap<String, pf_scene::Model>,
) -> pf_scene::Scene {
    use pf_scene::{Builder, ItemKind};
    let index = design.index();
    let mut boxes = Boxes {
        builder: Builder::new(rack.assembly.as_str()),
        meshes: BTreeMap::new(),
        models: BTreeMap::new(),
    };
    // What states a solid that this build did not read: a part's path, or
    // a rail's, a duct's or a bracket's name.
    let mut unread: BTreeSet<String> = BTreeSet::new();
    let height = f64::from(rack.units) * U;
    let depth = rack.depth.unwrap_or(0.0);
    let mut shallow: BTreeSet<String> = BTreeSet::new();
    let part_depth = |path: &str, shallow: &mut BTreeSet<String>| {
        let part = index.instance(path).and_then(part_of);
        part.as_ref()
            .and_then(|p| dimension(p, "depth"))
            .unwrap_or_else(|| {
                shallow.insert(path.to_owned());
                NOMINAL
            })
    };

    // The four posts, along their hole lines.
    let posts = if depth > 0.0 {
        vec![0.0, depth]
    } else {
        vec![0.0]
    };
    for z in posts {
        for x in [-POST_INSET, OPENING + POST_INSET] {
            boxes.put(
                [x - 8.0, 0.0, z - 8.0],
                [x + 8.0, height, z + 8.0],
                METAL,
                ItemKind::Body,
                None,
            );
        }
    }

    // Each unit: a component as its body, a shelf as its tray, anything
    // else that carries no plate as its front panel.
    for unit in &rack.elevation {
        let floor = f64::from(unit.at - 1) * U;
        let tall = f64::from(unit.units) * U;
        let rear = unit.side == "rear";
        let reach = |d: f64| if rear { [depth - d, depth] } else { [0.0, d] };
        if let Some(path) = &unit.instance {
            let width = dimension(&unit.part, "width").unwrap_or(PANEL_WIDTH);
            let high = dimension(&unit.part, "height").unwrap_or(tall - PANEL_SHORT);
            let d = unit.depth.unwrap_or_else(|| {
                shallow.insert(path.clone());
                NOMINAL
            });
            let [z0, z1] = reach(d);
            let (x0, y0) = ((OPENING - width) / 2.0, floor + (tall - high) / 2.0);
            // Its frame's origin is its bottom left on the posts.
            let frame = if rear {
                PartFrame {
                    origin: [OPENING - x0, y0, depth],
                    right: [-1.0, 0.0, 0.0],
                    up: [0.0, 1.0, 0.0],
                    out: [0.0, 0.0, 1.0],
                }
            } else {
                PartFrame {
                    origin: [x0, y0, 0.0],
                    right: [1.0, 0.0, 0.0],
                    up: [0.0, 1.0, 0.0],
                    out: [0.0, 0.0, -1.0],
                }
            };
            boxes.fitted(design, models, path, &frame, &mut unread);
            if boxes.solid(design, models, path, &frame, &mut unread) {
                shallow.remove(path);
                continue;
            }
            boxes.put(
                [x0, y0, z0],
                [x0 + width, y0 + high, z1],
                tint(Some(&unit.part)),
                ItemKind::Part,
                Some(path),
            );
        } else if let Some(shelf) = rack.shelves.get(&unit.id) {
            let [z0, z1] = reach(shelf.depth.unwrap_or(NOMINAL));
            let x0 = (OPENING - shelf.width) / 2.0;
            boxes.put(
                [x0, floor, z0],
                [x0 + shelf.width, floor + 2.0, z1],
                SHEET,
                ItemKind::Body,
                None,
            );
        } else if !rack.plates.contains_key(&unit.id) {
            let [z0, z1] = reach(2.0);
            let x0 = (OPENING - PANEL_WIDTH) / 2.0;
            boxes.put(
                [x0, floor + PANEL_SHORT / 2.0, z0],
                [x0 + PANEL_WIDTH, floor + tall - PANEL_SHORT / 2.0, z1],
                SHEET,
                ItemKind::Body,
                None,
            );
        }
    }

    // Each plate, and what stands out from it towards the side it is seen
    // from: a rail its profile's depth, a part on a rail from the rail's
    // face.
    const RAIL_DEPTH: f64 = 7.5;
    for plate in rack.plates.values() {
        let frame = &plate.frame;
        let arranged = &plate.arrangement;
        let at = |p: [f64; 2], out: f64| add(frame.point(p), frame.out, out);
        if let Some(panel) = &arranged.panel {
            boxes.put(
                at([0.0, 0.0], -2.0),
                at([panel.width, panel.height], 0.0),
                SHEET,
                ItemKind::Body,
                None,
            );
        }
        let up = frame.down.map(|v| -v);
        for (id, rail) in &arranged.rails {
            let half = rail.profile / 2.0;
            let part_frame = PartFrame {
                origin: at([rail.at[0], rail.at[1] + half], 0.0),
                right: frame.right,
                up,
                out: frame.out,
            };
            let name = format!("rail {id}");
            if boxes.hardware(
                models,
                rail.part.as_ref(),
                Some(rail.length),
                &part_frame,
                &name,
                &mut unread,
            ) {
                continue;
            }
            boxes.put(
                at([rail.at[0], rail.at[1] - half], 0.0),
                at([rail.at[0] + rail.length, rail.at[1] + half], RAIL_DEPTH),
                METAL,
                ItemKind::Body,
                None,
            );
        }
        for (id, duct) in &arranged.ducts {
            let half = duct.width / 2.0;
            // A duct runs right along its x; one that runs down the plate
            // is turned a quarter, its x up the plate.
            let across = (duct.from[1] - duct.to[1]).abs() < EPSILON;
            let part_frame = if across {
                PartFrame {
                    origin: at([duct.from[0].min(duct.to[0]), duct.from[1] + half], 0.0),
                    right: frame.right,
                    up,
                    out: frame.out,
                }
            } else {
                PartFrame {
                    origin: at([duct.from[0] + half, duct.from[1].max(duct.to[1])], 0.0),
                    right: up,
                    up: frame.right.map(|v| -v),
                    out: frame.out,
                }
            };
            let name = format!("duct {id}");
            if boxes.hardware(
                models,
                duct.part.as_ref(),
                Some(duct.length),
                &part_frame,
                &name,
                &mut unread,
            ) {
                continue;
            }
            let d = (duct.part.as_ref())
                .and_then(|p| dimension(p, "depth"))
                .unwrap_or(40.0);
            let (low, high) = if (duct.from[1] - duct.to[1]).abs() < EPSILON {
                (
                    [duct.from[0].min(duct.to[0]), duct.from[1] - half],
                    [duct.from[0].max(duct.to[0]), duct.from[1] + half],
                )
            } else {
                (
                    [duct.from[0] - half, duct.from[1].min(duct.to[1])],
                    [duct.from[0] + half, duct.from[1].max(duct.to[1])],
                )
            };
            boxes.put(at(low, 0.0), at(high, d), DUCT_GREY, ItemKind::Body, None);
        }
        for item in &arranged.items {
            let (w, h) = (
                item.width.unwrap_or(NOMINAL),
                item.height.unwrap_or(NOMINAL),
            );
            let d = dimension(&item.part, "depth").unwrap_or(NOMINAL);
            let part_frame = PartFrame {
                origin: at([item.at[0] - w / 2.0, item.at[1] + h / 2.0], RAIL_DEPTH),
                right: frame.right,
                up,
                out: frame.out,
            };
            if boxes.hardware(
                models,
                Some(&item.part),
                None,
                &part_frame,
                &item.id,
                &mut unread,
            ) {
                continue;
            }
            boxes.put(
                at([item.at[0] - w / 2.0, item.at[1] - h / 2.0], RAIL_DEPTH),
                at([item.at[0] + w / 2.0, item.at[1] + h / 2.0], RAIL_DEPTH + d),
                tint(Some(&item.part)),
                ItemKind::Body,
                None,
            );
        }
        for (path, placed) in arranged.placed.iter().filter(|(_, p)| p.on.is_empty()) {
            let (w, h) = (
                placed.width.unwrap_or(NOMINAL),
                placed.height.unwrap_or(NOMINAL),
            );
            let base = if placed.rail.is_some() {
                RAIL_DEPTH
            } else {
                0.0
            };
            let frame = PartFrame {
                origin: at([placed.at[0] - w / 2.0, placed.at[1] + h / 2.0], base),
                right: frame.right,
                up: frame.down.map(|v| -v),
                out: frame.out,
            };
            boxes.fitted(design, models, path, &frame, &mut unread);
            if placed.width.is_some()
                && placed.height.is_some()
                && boxes.solid(design, models, path, &frame, &mut unread)
            {
                continue;
            }
            let d = part_depth(path, &mut shallow);
            let part = index.instance(path).and_then(part_of);
            boxes.put(
                at([placed.at[0] - w / 2.0, placed.at[1] - h / 2.0], base),
                at([placed.at[0] + w / 2.0, placed.at[1] + h / 2.0], base + d),
                tint(part.as_ref()),
                ItemKind::Part,
                Some(path),
            );
        }
    }

    // What stands on each shelf, about its centre; a model's frame has its
    // origin at the bottom left of its back, seen from the shelf's side.
    for (id, part) in (rack.shelves.iter())
        .flat_map(|(id, s)| s.stacks.iter().map(move |stack| (id, stack)))
        .flat_map(|(id, s)| s.parts.iter().map(move |part| (id, part)))
    {
        let [w, h, d] = part.size.map(|v| v.unwrap_or(NOMINAL));
        let half = [w / 2.0, h / 2.0, d / 2.0];
        let c = part.at;
        let frame = if id.starts_with("rear-") {
            PartFrame {
                origin: [c[0] + half[0], c[1] - half[1], c[2] - half[2]],
                right: [-1.0, 0.0, 0.0],
                up: [0.0, 1.0, 0.0],
                out: [0.0, 0.0, 1.0],
            }
        } else {
            PartFrame {
                origin: [c[0] - half[0], c[1] - half[1], c[2] + half[2]],
                right: [1.0, 0.0, 0.0],
                up: [0.0, 1.0, 0.0],
                out: [0.0, 0.0, -1.0],
            }
        };
        boxes.fitted(design, models, &part.path, &frame, &mut unread);
        if part.size.iter().all(Option::is_some)
            && boxes.solid(design, models, &part.path, &frame, &mut unread)
        {
            continue;
        }
        let record = index.instance(&part.path).and_then(part_of);
        boxes.put(
            [0, 1, 2].map(|k| part.at[k] - half[k]),
            [0, 1, 2].map(|k| part.at[k] + half[k]),
            tint(record.as_ref()),
            ItemKind::Part,
            Some(&part.path),
        );
    }
    let local = |p: &str| {
        p.strip_prefix(&format!("{}/", rack.assembly))
            .unwrap_or(p)
            .to_owned()
    };
    if !unread.is_empty() {
        let names: Vec<String> = unread.iter().map(|p| local(p)).collect();
        boxes.builder.note(format!(
            "{} state{} a solid this build did not read, and {} drawn as {}",
            names.join(", "),
            if names.len() == 1 { "s" } else { "" },
            if names.len() == 1 { "is" } else { "are" },
            if names.len() == 1 { "a box" } else { "boxes" }
        ));
    }
    if !shallow.is_empty() {
        let names: Vec<String> = shallow.iter().map(|p| local(p)).collect();
        boxes.builder.note(format!(
            "{} state{} no depth, and {} drawn {NOMINAL} mm deep",
            names.join(", "),
            if names.len() == 1 { "s" } else { "" },
            if names.len() == 1 { "is" } else { "are" }
        ));
    }
    boxes.builder.finish()
}
