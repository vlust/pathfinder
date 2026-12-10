//! The explicit layout: a cabinet's panel as its sheet describes it.
//!
//! A sheet states `Panel(Rail(Row(...), Gap(...)), OnPlate(Row(...)), ...)`:
//! which parts stand on which rail, which are screwed to the plate in which
//! band, and in what order, never where. This builds exactly that and
//! derives only the millimetres: positions along each rail come from the
//! parts' widths as `arrange` already packs them, positions across a band
//! of the plate the same way, the spacing of rails and bands from the
//! tallest part on each, the ducts across the plate where the sheet states
//! `Duct(...)`s or else the policy's above every rail and band and below
//! the last, the policy's duct down each side joining the top one to the
//! bottom one, the policy's end brackets and
//! each family's end cover, and the plate's size: the one the sheet fixes,
//! else the mounting panel its enclosure states, else what the rails and
//! bands need. Nothing is chosen. A part the panel leaves out is not placed
//! anywhere; `arrange` lists it, and the `panel` requirement reports it.

use std::collections::BTreeMap;

use pf_aspects::{aspect, Mount, Part, Requirement, Requirements};
use pf_ir::{Design, Instance};
use serde_json::{json, Value};

use crate::{reach, Duct, Held, Layout, LayoutError, Panel, Placement, Rail};

/// The requirement a `Panel` is stated as.
pub const PANEL: &str = "panel";

/// The name the layout records as its source when this solved it.
pub const SOLVED: &str = "Solved by pf-cabinet from the Panel the sheet states";

/// How the policy's parts are named among the parts a layout resolves.
const RAIL: &str = "layout-policy:rail";
const DUCT: &str = "layout-policy:duct";
const END: &str = "layout-policy:end";

/// A TS 35 profile, where the policy names no rail.
const PROFILE: f64 = 35.0;

fn millimetres(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    (value.get("unit")?.as_str()? == "mm").then(|| value.get("value")?.as_f64())?
}

fn dimension(part: &Value, name: &str) -> Option<f64> {
    millimetres(part.get(name)).filter(|v| v.is_finite() && *v > 0.0)
}

/// The layout policy an assembly follows: its own, or its nearest
/// ancestor's.
pub fn policy<'a>(design: &'a Design, path: &str) -> Option<&'a Value> {
    let index = design.index();
    let mut at = index.instance(path);
    while let Some(instance) = at {
        if let Some(policy) = instance.aspects.get("layout") {
            return Some(policy);
        }
        at = instance.parent.as_deref().and_then(|p| index.instance(p));
    }
    None
}

/// The panel an assembly's own sheet states, with its place among the
/// module's requirements.
pub fn stated(instance: &Instance) -> Option<(usize, Requirement)> {
    let stated = aspect::<Requirements>(instance, "requirements")
        .ok()
        .flatten()?;
    stated
        .0
        .into_iter()
        .enumerate()
        .find(|(_, requirement)| requirement.check == PANEL)
}

/// What one row is closed with, and by what, as it is read from the panel.
struct Row {
    parts: Vec<String>,
    left: bool,
    right: bool,
}

enum Along {
    Row(Row),
    Gap(f64),
}

enum Down {
    Rail(Vec<Along>),
    /// A band of the plate: parts screwed to it, from the left.
    Plate(Vec<Along>),
    /// A duct across the plate, of the part the sheet names.
    Duct(Value),
    Gap(f64),
}

/// A bracket or a cover on a rail: held where it sits, centred on the
/// rail. Its width is how much rail it takes.
fn accessory(key: &str, part: &Value, holds: &mut Vec<Held>, reaches: &mut Vec<[f64; 2]>) -> f64 {
    holds.push(Held::Item {
        part: key.to_owned(),
        name: None,
    });
    reaches.extend(dimension(part, "height").map(|h| [h / 2.0, h / 2.0]));
    dimension(part, "width").unwrap_or(0.0)
}

/// The parts a strip stands for on a rail, in the order its sheet
/// states, the strips inside it by theirs: None for anything else.
pub fn unit(design: &Design, path: &str) -> Option<Vec<String>> {
    let index = design.index();
    let assembly = index.instance(path)?.aspects.get("assembly")?;
    if assembly.get("kind")?.as_str()? != "strip" {
        return None;
    }
    let parts = assembly.get("parts")?.as_array()?;
    Some(
        (parts.iter())
            .filter_map(Value::as_str)
            .flat_map(|part| unit(design, part).unwrap_or_else(|| vec![part.to_owned()]))
            .collect(),
    )
}

/// The width and height the part of the instance at `path` states.
fn size(design: &Design, path: &str) -> (Option<f64>, Option<f64>) {
    let part = (design.index().instance(path))
        .and_then(|i| aspect::<Part>(i, "part").ok().flatten())
        .map(|part| Value::Object(part.0.into_iter().collect()));
    let of = |name| part.as_ref().and_then(|p| dimension(p, name));
    (of("width"), of("height"))
}

fn refuse<T>(message: impl Into<String>) -> Result<T, LayoutError> {
    Err(LayoutError(message.into()))
}

fn gap(value: &Value) -> Result<f64, LayoutError> {
    millimetres(value.get("gap")).ok_or_else(|| LayoutError("a Gap is a length in mm".into()))
}

/// One rail's contents as a sheet states them, `{"rail": [row or gap]}`.
fn read_rail(entry: &Value) -> Result<Vec<Along>, LayoutError> {
    read_along(entry, "rail")
}

/// A rail's or a band's contents, `{key: [row or gap]}`.
fn read_along(entry: &Value, key: &str) -> Result<Vec<Along>, LayoutError> {
    let along = entry
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| LayoutError("a Panel takes Rail(...), OnPlate(...) and Gap(...)".into()))?;
    along
        .iter()
        .map(|item| {
            if item.get("gap").is_some() {
                return Ok(Along::Gap(gap(item)?));
            }
            let parts = (item.get("row").and_then(Value::as_array))
                .ok_or_else(|| LayoutError("a Rail takes Row(...) and Gap(...)".into()))?
                .iter()
                .map(|p| p.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| LayoutError("a Row lists parts".into()))?;
            let ends = item.get("ends").and_then(Value::as_str).unwrap_or("both");
            Ok(Along::Row(Row {
                parts,
                left: matches!(ends, "both" | "left"),
                right: matches!(ends, "both" | "right"),
            }))
        })
        .collect()
}

fn read(params: &Value) -> Result<Vec<Down>, LayoutError> {
    let rails = params
        .get("rails")
        .and_then(Value::as_array)
        .ok_or_else(|| LayoutError("a Panel lists its rails".into()))?;
    rails
        .iter()
        .map(|entry| {
            if entry.get("gap").is_some() {
                return Ok(Down::Gap(gap(entry)?));
            }
            if entry.get("plate").is_some() {
                return read_along(entry, "plate").map(Down::Plate);
            }
            if let Some(part) = entry.get("duct") {
                return match dimension(part, "width") {
                    Some(_) => Ok(Down::Duct(part.clone())),
                    None => refuse(
                        "a Duct's part states no width, so how much plate it takes is not known",
                    ),
                };
            }
            read_rail(entry).map(Down::Rail)
        })
        .collect()
}

/// A requirement's parameters as one value.
pub(crate) fn params(requirement: &Requirement) -> Value {
    Value::Object(requirement.params.clone().into_iter().collect())
}

/// A layout the sheet described, and the parts it names that are in no
/// library: the policy's, and the families' covers.
pub type Solved = (Layout, BTreeMap<String, Value>);

/// Build the layout an assembly's sheet describes, if it describes one,
/// with the parts it names that are not in any library: the policy's rail,
/// duct and end bracket, and each family's end cover.
pub fn solve(design: &Design, path: &str) -> Option<Result<Solved, LayoutError>> {
    let index = design.index();
    let instance = index.instance(path)?;
    let (_, requirement) = stated(instance)?;
    Some(solve_plate(design, path, &params(&requirement)))
}

/// What one rail holds, filled as a sheet states it: its parts, gaps,
/// brackets and covers from the left, how much rail they take, and how far
/// the part reaching farthest above and below its centre line does.
#[derive(Debug, Clone, PartialEq)]
pub struct Fill {
    pub holds: Vec<Held>,
    pub length: f64,
    /// Above and below the centre line, in mm; None for a rail that holds
    /// nothing that states a height.
    pub reach: Option<[f64; 2]>,
}

/// Fill one rail as a sheet states it, `Rail(Row(...), Gap(...))`, with
/// the policy of the assembly at `path`: its gap between rows and its end
/// brackets, and each family's end cover. The parts it names that are in no
/// library are added to `parts`. What a rail holds is the same wherever the
/// rail is: on a plate this solves, or at a mount point fixed by the part
/// it is on.
pub fn fill(
    design: &Design,
    path: &str,
    rail: &Value,
    parts: &mut BTreeMap<String, Value>,
) -> Result<Fill, LayoutError> {
    let policy = policy(design, path).cloned().unwrap_or(json!({}));
    let gap = millimetres(policy.get("gap")).unwrap_or(10.0);
    let end = policy.get("end").filter(|v| v.is_object()).cloned();
    let filled = contents(design, path, &read_rail(rail)?, gap, end.as_ref(), parts)?;
    if let Some(end) = end.filter(|_| filled.holds.iter().any(is_end)) {
        parts.insert(END.to_owned(), end);
    }
    Ok(filled)
}

fn is_end(held: &Held) -> bool {
    matches!(held, Held::Item { part, .. } if part == END)
}

fn contents(
    design: &Design,
    path: &str,
    along: &[Along],
    gap: f64,
    end_part: Option<&Value>,
    parts: &mut BTreeMap<String, Value>,
) -> Result<Fill, LayoutError> {
    let index = design.index();
    let size = |path: &str| size(design, path);
    // A family's end cover is its type's: the type says which part closes a
    // row of it.
    let cover = |path: &str| -> Option<(String, Value)> {
        let ty = index.instance(path)?.ty.as_ref()?;
        let part = design.types.get(ty)?.get("accessories")?.get("end-cover")?;
        Some((format!("{ty}:end-cover"), part.clone()))
    };
    let mut holds = vec![];
    let mut length = 0.0;
    // How far each part reaches above and below the rail's centre line.
    let mut reaches: Vec<[f64; 2]> = vec![];
    let mut after_row = false;
    for one in along.iter() {
        let row = match one {
            Along::Gap(gap) => {
                holds.push(Held::Gap { gap: *gap });
                length += gap;
                after_row = false;
                continue;
            }
            Along::Row(row) => row,
        };
        // Two rows with nothing stated between them keep the policy's gap.
        if after_row && gap > 0.0 {
            holds.push(Held::Gap { gap });
            length += gap;
        }
        after_row = true;
        if row.left {
            if let Some(end) = end_part {
                length += accessory(END, end, &mut holds, &mut reaches);
            }
        }
        // A strip stands for its parts, each run closed by its own
        // last part's cover; the parts between units are one run.
        let mut runs: Vec<Vec<String>> = vec![];
        let mut loose: Vec<String> = vec![];
        for part in &row.parts {
            match unit(design, part) {
                Some(inside) => {
                    if !loose.is_empty() {
                        runs.push(std::mem::take(&mut loose));
                    }
                    runs.push(inside);
                }
                None => loose.push(part.clone()),
            }
        }
        if !loose.is_empty() {
            runs.push(loose);
        }
        for run in &runs {
            for part in run {
                let Some(relative) = part.strip_prefix(&format!("{path}/")) else {
                    return refuse(format!(
                        "the panel places {part}, which is not part of {path}"
                    ));
                };
                let (width, height) = size(part);
                holds.push(Held::Instance(relative.to_owned()));
                length += width.unwrap_or(0.0);
                if let (Some(height), Some(instance)) = (height, index.instance(part)) {
                    reaches.push(reach(instance, height));
                }
            }
            if let Some((key, part)) = run.last().and_then(|p| cover(p)) {
                length += accessory(&key, &part, &mut holds, &mut reaches);
                parts.insert(key, part);
            }
        }
        if row.right {
            if let Some(end) = end_part {
                length += accessory(END, end, &mut holds, &mut reaches);
            }
        }
    }
    let reach = reaches
        .into_iter()
        .reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1])]);
    Ok(Fill {
        holds,
        length,
        reach,
    })
}

/// One band of the plate as a sheet states it, `OnPlate(Row(...),
/// Gap(...))`: each part, by its path below the assembly, with where its
/// left edge is along the band and its width; how much of the plate's
/// width the band takes; and how far its tallest part reaches above and
/// below the line every part is centred on.
struct Band {
    parts: Vec<(String, f64, f64)>,
    length: f64,
    reach: Option<[f64; 2]>,
}

/// Fill a band of the plate: its parts packed from the left as a rail's
/// are, rows apart by the policy's `gap`, with no brackets and no covers.
/// A part that snaps onto a rail, or a strip, is refused: it goes in a
/// `Rail`.
fn band(design: &Design, path: &str, along: &[Along], gap: f64) -> Result<Band, LayoutError> {
    let index = design.index();
    let (mut parts, mut length, mut reaches) = (vec![], 0.0, vec![]);
    let mut after_row = false;
    for one in along {
        let row = match one {
            Along::Gap(gap) => {
                length += gap;
                after_row = false;
                continue;
            }
            Along::Row(row) => row,
        };
        if after_row {
            length += gap;
        }
        after_row = true;
        for part in &row.parts {
            let Some(relative) = part.strip_prefix(&format!("{path}/")) else {
                return refuse(format!(
                    "the panel places {part}, which is not part of {path}"
                ));
            };
            if unit(design, part).is_some() {
                return refuse(format!(
                    "{relative} is on the plate, and it is a strip, which stands on a rail; put it in a Rail(...)"
                ));
            }
            let instance = index.instance(part);
            if let Some(Ok(Some(Mount::Rail { .. }))) =
                instance.map(|i| aspect::<Mount>(i, "mount"))
            {
                return refuse(format!(
                    "{relative} is on the plate, and it snaps onto a rail; put it in a Rail(...)"
                ));
            }
            let (width, height) = size(design, part);
            let width = width.unwrap_or(0.0);
            parts.push((relative.to_owned(), length, width));
            length += width;
            reaches.extend(height.map(|h| [h / 2.0, h / 2.0]));
        }
    }
    let reach = reaches
        .into_iter()
        .reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1])]);
    Ok(Band {
        parts,
        length,
        reach,
    })
}

/// What runs across a plate, filled: a rail's contents, or a band's.
enum Across {
    Rail(String, Vec<Held>),
    Plate(Vec<(String, f64, f64)>),
}

/// Build the plate a sheet's rails describe, `{"rails": [...], "plate":
/// {...}}` as a `Panel` states it, for the assembly at `path`: its rails
/// spaced down the plate, the policy's ducts between them and down each
/// side, and the plate's size where the params fix none. Any plate whose
/// rails are not fixed is laid out the same way, at the size the params
/// give it.
pub fn solve_plate(design: &Design, path: &str, params: &Value) -> Result<Solved, LayoutError> {
    let index = design.index();
    let policy = policy(design, path).cloned().unwrap_or(json!({}));
    let mm = |name: &str, default: f64| millimetres(policy.get(name)).unwrap_or(default);
    let (gap, clearance, margin) = (mm("gap", 10.0), mm("clearance", 10.0), mm("margin", 30.0));
    let spare = policy.get("spare").and_then(Value::as_f64).unwrap_or(0.0);
    let mut parts = BTreeMap::new();
    let named = |key: &str| policy.get(key).filter(|v| v.is_object()).cloned();
    let (rail_part, duct_part, end_part) = (named("rail"), named("duct"), named("end"));
    for (key, part) in [(RAIL, &rail_part), (DUCT, &duct_part), (END, &end_part)] {
        if let Some(part) = part {
            parts.insert(key.to_owned(), part.clone());
        }
    }
    let profile = rail_part
        .as_ref()
        .and_then(|p| dimension(p, "width"))
        .unwrap_or(PROFILE);
    let duct = duct_part.as_ref().and_then(|p| dimension(p, "width"));

    // The plate: the one the sheet fixes, else the enclosure's own panel.
    let enclosure_plate = index
        .instance(path)
        .and_then(crate::faces::stated)
        .and_then(|r| {
            let part = crate::faces::part(design, &r)?;
            let panel = part.get("mounting_panel")?;
            Some((dimension(panel, "width")?, dimension(panel, "height")?))
        });

    let down = read(params)?;
    // What runs across the plate, from the top, each with how much of the
    // plate's width it takes and how far it reaches above and below its
    // line.
    let mut content: Vec<(Across, f64, [f64; 2])> = vec![];
    let mut count = 0;
    for item in down.iter() {
        match item {
            Down::Rail(along) => {
                let Fill {
                    holds,
                    length,
                    reach,
                } = contents(design, path, along, gap, end_part.as_ref(), &mut parts)?;
                count += 1;
                let id = format!("R{count}");
                let reach = reach.unwrap_or([profile / 2.0; 2]);
                content.push((Across::Rail(id, holds), length, reach));
            }
            Down::Plate(along) => {
                let Band {
                    parts: on,
                    length,
                    reach,
                } = band(design, path, along, gap)?;
                content.push((Across::Plate(on), length, reach.unwrap_or([0.0; 2])));
            }
            Down::Duct(_) | Down::Gap(_) => {}
        }
    }

    // Along: with ducts, a duct runs down each side of the plate and a rail
    // or a band from the clearance beside one to the clearance beside the
    // other; without, from the margin to the margin. A plate the sheet or
    // its enclosure fixes sets the length; otherwise the longest rail or
    // band does, with its spare share kept free.
    let plate = params.get("plate");
    let fixed = plate
        .and_then(|p| Some((millimetres(p.get("width"))?, millimetres(p.get("height"))?)))
        .or(enclosure_plate);
    // The ducts across the plate are the ones the sheet states, where it
    // states any, else the policy's above every rail and band and below
    // the last. Wherever two or more run across it, the policy's duct runs
    // down each side, joining the top one to the bottom one.
    let stated = down.iter().filter(|d| matches!(d, Down::Duct(_))).count();
    let runs = if stated > 0 {
        stated
    } else if duct.is_some() {
        content.len() + 1
    } else {
        0
    };
    let side = duct.filter(|_| runs >= 2);
    let inset = side.map_or(margin, |w| w + clearance);
    let longest = content.iter().map(|(_, l, _)| *l).fold(0.0, f64::max);
    let rail_length = match fixed {
        Some((width, _)) => width - 2.0 * inset,
        None => (longest / (1.0 - spare) * 10.0).ceil() / 10.0,
    };
    let width = rail_length + 2.0 * inset;

    // Down: a duct, then each rail or band as close under it as the part
    // reaching farthest above its line allows, then the next duct as close
    // as the one reaching farthest below allows; a Gap between them is kept as
    // written.
    let mut y = 0.0;
    let mut ducts = BTreeMap::new();
    let across_at = |y: &mut f64, ducts: &mut BTreeMap<String, Duct>, key: &str, w: f64| {
        let centre = *y + w / 2.0;
        ducts.insert(
            format!("D{}", ducts.len() + 1),
            Duct {
                part: Some(key.to_owned()),
                from: [0.0, centre],
                to: [width, centre],
                width: None,
            },
        );
        *y += w;
    };
    // The policy's duct, where the sheet states none of its own.
    let duct_at = |y: &mut f64, ducts: &mut BTreeMap<String, Duct>| {
        if let Some(w) = duct.filter(|_| stated == 0) {
            across_at(y, ducts, DUCT, w);
        }
    };
    duct_at(&mut y, &mut ducts);
    let mut placed_rails = BTreeMap::new();
    let mut placements = BTreeMap::new();
    let mut by_order = content.into_iter();
    for item in &down {
        match item {
            Down::Gap(gap) => {
                y += gap;
                continue;
            }
            Down::Duct(part) => {
                let key = format!("panel:D{}", ducts.len() + 1);
                let w = dimension(part, "width").expect("a stated duct's width is read");
                parts.insert(key.clone(), part.clone());
                across_at(&mut y, &mut ducts, &key, w);
                continue;
            }
            Down::Rail(_) | Down::Plate(_) => {}
        }
        let (across, _, [above, below]) = by_order.next().expect("one entry per rail and band");
        y += clearance + above;
        let line = (y * 10.0).round() / 10.0;
        match across {
            Across::Rail(id, holds) => {
                placed_rails.insert(
                    id,
                    Rail {
                        part: rail_part.as_ref().map(|_| RAIL.to_owned()),
                        at: [inset, line],
                        length: rail_length,
                        holds,
                    },
                );
            }
            // Each part centred on the band's line, as far along it as
            // what is before it takes.
            Across::Plate(on) => {
                for (relative, left, width) in on {
                    let centre = ((inset + left + width / 2.0) * 1000.0).round() / 1000.0;
                    placements.insert(
                        relative,
                        Placement {
                            at: [centre, line],
                            rotation: None,
                        },
                    );
                }
            }
        }
        y += below + clearance;
        duct_at(&mut y, &mut ducts);
    }
    // The side ducts join the first duct to the last, so a wire from one
    // rail to another runs down a side.
    let centres: Vec<f64> = ducts.values().map(|d| d.from[1]).collect();
    let top = centres.iter().copied().fold(f64::INFINITY, f64::min);
    let bottom = centres.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if let Some(w) = side {
        if bottom > top {
            for x in [w / 2.0, width - w / 2.0] {
                ducts.insert(
                    format!("D{}", ducts.len() + 1),
                    Duct {
                        part: Some(DUCT.to_owned()),
                        from: [x, top],
                        to: [x, bottom],
                        width: None,
                    },
                );
            }
        }
    }
    let height = fixed.map_or((y * 10.0).ceil() / 10.0, |(_, h)| h);
    let layout = Layout {
        assembly: None,
        units: "mm".into(),
        panel: Some(Panel { width, height }),
        rails: placed_rails,
        ducts,
        placements,
        source: Some(SOLVED.into()),
        doc: None,
    };
    // Held to everything a file is held to: a part on two rails, a gap that
    // is not a length.
    let checked = layout.checked(false)?;
    Ok((checked, parts))
}

/// How many ducts a panel's params state across the plate.
pub(crate) fn ducts_stated(params: &Value) -> usize {
    read(params).map_or(0, |down| {
        (down.iter()).filter(|d| matches!(d, Down::Duct(_))).count()
    })
}

/// The order of the parts on each rail, top to bottom, as a layout has them:
/// what a panel and a pinned file are compared by.
pub fn rails_of(layout: &Layout) -> Vec<Vec<String>> {
    let mut rails: Vec<&Rail> = layout.rails.values().collect();
    rails.sort_by(|a, b| a.at[1].total_cmp(&b.at[1]));
    rails
        .iter()
        .map(|rail| {
            rail.holds
                .iter()
                .filter_map(|held| match held {
                    Held::Instance(path) => Some(path.clone()),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

/// The same, as a panel states it.
pub fn rails_stated(
    path: &str,
    requirement: &Requirement,
) -> Result<Vec<Vec<String>>, LayoutError> {
    Ok(read(&params(requirement))?
        .into_iter()
        .filter_map(|down| match down {
            Down::Rail(along) => Some(
                along
                    .into_iter()
                    .filter_map(|one| match one {
                        Along::Row(row) => Some(row.parts),
                        Along::Gap(_) => None,
                    })
                    .flatten()
                    .map(|p| p.strip_prefix(&format!("{path}/")).unwrap_or(&p).to_owned())
                    .collect(),
            ),
            Down::Plate(_) | Down::Duct(_) | Down::Gap(_) => None,
        })
        .collect())
}

/// The parts a panel screws to the plate, by path below the assembly,
/// sorted: what a pinned file's placements are compared with.
pub fn plate_stated(path: &str, requirement: &Requirement) -> Result<Vec<String>, LayoutError> {
    let mut on: Vec<String> = read(&params(requirement))?
        .into_iter()
        .filter_map(|down| match down {
            Down::Plate(along) => Some(along),
            _ => None,
        })
        .flatten()
        .filter_map(|one| match one {
            Along::Row(row) => Some(row.parts),
            Along::Gap(_) => None,
        })
        .flatten()
        .map(|p| p.strip_prefix(&format!("{path}/")).unwrap_or(&p).to_owned())
        .collect();
    on.sort();
    Ok(on)
}
