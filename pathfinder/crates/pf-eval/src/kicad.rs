//! A KiCad symbol read into what `symbol(...)` of `@pf/drawing.star` takes.
//!
//! A manufacturer's part states its schematic symbol as it states its
//! footprint, as a file: `KicadSymbol("symbols/THVD1450D.kicad_sym")`.
//! [`read`] turns the symbol in that file into a drawing in a symbol's own
//! units: its graphics as path data, an anchor where each pin ends, named by
//! the pin's number, which is the type's marking and the footprint's pad,
//! and each pin's name and number as text, where KiCad draws them.
//!
//! # Units
//!
//! KiCad draws on a grid of 2.54 mm and puts every pin on it; a symbol here
//! takes 24 units for that grid, the pitch of a row on a Pathfinder card, so
//! a pin lands on a whole unit and a part with pins on rows sits beside the
//! cards it is wired to. KiCad's y points up; a drawing's points down.
//!
//! # What is read
//!
//! - the graphics of the unit drawn, and of every unit (`_0_`): polylines,
//!   rectangles, circles, arcs and Bézier curves, each with its fill: none,
//!   `outline` drawn in ink, `background` drawn in the drawing's surface,
//!   and a colour of its own, an LED's light, in that colour;
//!   a stroke's width is the drawing's one line weight;
//! - text in the body, at its size and justification;
//! - a hidden pin that stands where a drawn pin ends: KiCad's way of
//!   giving one pin a second pad, so it is an anchor at the same place;
//!   and a hidden pin that is `no_connect`, a pad KiCad expects nothing on,
//!   which a sheet may join all the same, so it is drawn as any pin is;
//! - every pin, its line from where it ends to the body, a bubble for an
//!   inverted pin and a wedge for a clock, its name and number placed as
//!   KiCad places them, or not drawn where the symbol hides them, and
//!   `~{...}` drawn with a bar over it;
//! - `extends`: a symbol that extends another takes the other's drawing,
//!   from the same file or, as in KiCad's one-file-per-symbol libraries,
//!   from `<name>.kicad_sym` beside it, through as many symbols as extend
//!   one another;
//! - the `Description` property, as the symbol's doc.
//!
//! A two-pin symbol drawn upright (KiCad's resistor, fuse, inductor) is
//! turned a quarter to lie along its wire, pin 1 on the left, as every
//! two-pin symbol on a Pathfinder sheet does.
//!
//! What the importer leaves to others: the reference, the value and the
//! other fields, which the viewer writes from the part beside the symbol;
//! a pin's alternate functions, which KiCad does not draw either; and the
//! alternate body style (De Morgan), another drawing of the same pins, of
//! which the first is drawn.
//!
//! # What it refuses
//!
//! Each with what and where in the file: a symbol of several units, a power
//! symbol, any other hidden pin that stands on no drawn pin (KiCad joins
//! it to a net by its name, which a sheet never does), two pins with one
//! number, a pin number that stacks several pads, a pin at an angle off the
//! grid, a pin shape other than line, inverted, clock and inverted clock, a
//! dashed or dotted stroke, a hatched fill, a text box, text at an angle
//! other than 0 or 90 degrees, a symbol that extends one it cannot find or
//! extends in a loop, and any graphic it does not know.
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use pcb_sexpr::{Arena, Node, NodeKind};
use serde_json::{json, Value};

/// Units of a symbol for one millimetre: 24 for KiCad's 2.54 mm grid.
const SCALE: f64 = 24.0 / 2.54;
/// The longest path a viewer takes in one stroke.
const STROKE: usize = 1800;
/// A pin's bubble, and its clock wedge, in millimetres.
const BUBBLE: f64 = 0.381;
const WEDGE: f64 = 0.508;
/// The gap between a pin's line and its number, in millimetres.
const GAP: f64 = 0.254;

/// Why a symbol file cannot be drawn, and at which line of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolError {
    /// The file's line, from 1; 0 for the file as a whole.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for SymbolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}", self.message)
        } else {
            write!(f, "line {}: {}", self.line, self.message)
        }
    }
}

impl std::error::Error for SymbolError {}

type Result<T> = std::result::Result<T, SymbolError>;

fn whole(message: impl Into<String>) -> SymbolError {
    SymbolError {
        line: 0,
        message: message.into(),
    }
}

/// One symbol as a drawing: what `symbol(...)` takes, and where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Symbol {
    /// The symbol's name in its file.
    pub name: String,
    pub width: f64,
    pub height: f64,
    /// Path data with its fill: `none`, `surface`, `ink`, or a colour,
    /// `#rrggbb`.
    pub draw: Vec<(String, String)>,
    /// Each pin's number to where it ends.
    pub anchors: BTreeMap<String, [f64; 2]>,
    pub text: Vec<Text>,
    pub doc: Option<String>,
}

/// One piece of text in a symbol.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub text: String,
    pub at: [f64; 2],
    pub size: f64,
    /// `start`, `middle` or `end`, along the text.
    pub align: &'static str,
    /// `top`, `middle` or `bottom`: where `at` is across the text.
    pub valign: &'static str,
    /// 0, or 90 for text that reads upward.
    pub angle: i32,
    /// `name`, `number` or `text`.
    pub kind: &'static str,
    /// The character ranges drawn with a bar over them.
    pub bars: Vec<[usize; 2]>,
}

impl Symbol {
    /// The symbol as `kicad_symbol()` returns it to a sheet, its file named
    /// as `file`.
    pub fn json(&self, file: &str) -> Value {
        let draw: Vec<Value> = (self.draw.iter())
            .map(|(d, fill)| match fill.as_str() {
                "none" => json!(d),
                fill => json!({"d": d, "fill": fill}),
            })
            .collect();
        let text: Vec<Value> = (self.text.iter())
            .map(|t| {
                let mut one = json!({"text": t.text, "at": t.at, "size": t.size, "align": t.align,
                    "valign": t.valign, "angle": t.angle, "kind": t.kind});
                if !t.bars.is_empty() {
                    one["bars"] = json!(t.bars);
                }
                one
            })
            .collect();
        let id: String = (self.name.chars())
            .map(|c| {
                if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .take(56)
            .collect();
        let mut out = json!({
            "id": format!("kicad.{id}"),
            "width": self.width,
            "height": self.height,
            "draw": draw,
            "anchors": self.anchors,
            "text": text,
            "kicad": {"file": file, "name": self.name},
        });
        if let Some(doc) = &self.doc {
            out["doc"] = json!(doc);
        }
        out
    }
}

/// Read the symbol `name` from the `.kicad_sym` file at `path`, or the one
/// symbol it holds when `name` is `None`.
pub fn read(path: &Path, name: Option<&str>) -> Result<Symbol> {
    drawing_of(path, name, None, None, 0)
}

/// How many symbols deep `extends` may go before it is taken for a loop.
const DEPTH: usize = 8;

/// The drawing of symbol `name` in the file at `path`, shown as `shown` (the
/// symbol that was asked for, where this one is what it extends) with
/// `doc`, its own description where it has none.
fn drawing_of(
    path: &Path,
    name: Option<&str>,
    shown: Option<&str>,
    doc: Option<String>,
    depth: usize,
) -> Result<Symbol> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    // An error in a file this one extends says which file it is in.
    let theirs = |e: SymbolError| {
        if depth == 0 {
            e
        } else {
            whole(format!("{file_name}, which it extends: {e}"))
        }
    };
    let source = crate::cache::read_to_string(path)
        .map_err(|e| theirs(whole(format!("cannot read it: {e}"))))?;
    let arena = Arena::new();
    let root = parse(&arena, &source).map_err(theirs)?;
    let file = File { source: &source };
    let symbols = file.symbols(root).map_err(theirs)?;
    let chosen = match name {
        Some(name) => (symbols
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, node)| *node))
        .ok_or_else(|| {
            theirs(whole(format!(
                "has no symbol {name:?}; it has {}",
                symbols
                    .iter()
                    .map(|(n, _)| format!("{n:?}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )))
        })?,
        None if symbols.len() == 1 => symbols[0].1,
        None => {
            return Err(whole(format!(
                "holds {} symbols ({}); name the one to draw, KicadSymbol(file, name = \"{}\")",
                symbols.len(),
                symbols
                    .iter()
                    .map(|(n, _)| format!("{n:?}"))
                    .collect::<Vec<_>>()
                    .join(", "),
                symbols.first().map(|(n, _)| *n).unwrap_or_default()
            )))
        }
    };
    let own = file.name(chosen).map_err(theirs)?;
    let shown = shown.unwrap_or(own);
    let doc = doc.or_else(|| file.description(chosen));
    // A symbol that extends another takes its drawing: from this file, or,
    // as KiCad's one-file-per-symbol libraries keep it, from the file named
    // after it beside this one.
    let Some(parent) = find(chosen, "extends") else {
        return file.drawing(shown, chosen, doc).map_err(theirs);
    };
    let parent_name = (items(parent).get(1).and_then(Node::as_str))
        .ok_or_else(|| theirs(file.error(parent, "extends names no symbol")))?;
    if depth >= DEPTH {
        return Err(theirs(file.error(
            parent,
            format!("extends {parent_name:?} {DEPTH} symbols deep; is it a loop?"),
        )));
    }
    if symbols.iter().any(|(n, _)| *n == parent_name) {
        return drawing_of(path, Some(parent_name), Some(shown), doc, depth + 1);
    }
    let beside = path.with_file_name(format!("{parent_name}.kicad_sym"));
    if !crate::cache::is_file(&beside) {
        return Err(theirs(file.error(
            parent,
            format!("extends {parent_name:?}, which is neither in this file nor in {parent_name}.kicad_sym beside it"),
        )));
    }
    drawing_of(&beside, Some(parent_name), Some(shown), doc, depth + 1)
}

fn parse<'a>(arena: &'a Arena, source: &'a str) -> Result<&'a Node<'a>> {
    let root = arena
        .parse(source)
        .map_err(|e| whole(format!("is not an s-expression: {e}")))?;
    if head(root) != Some("kicad_symbol_lib") {
        return Err(whole(
            "is not a KiCad symbol library: it does not start (kicad_symbol_lib ...)",
        ));
    }
    Ok(root)
}

fn items<'a>(node: &Node<'a>) -> &'a [Node<'a>] {
    node.as_list().unwrap_or_default()
}

fn head<'a>(node: &Node<'a>) -> Option<&'a str> {
    items(node).first()?.as_sym()
}

/// The first child `(name ...)`.
fn find<'a>(node: &Node<'a>, name: &str) -> Option<&'a Node<'a>> {
    items(node).iter().find(|item| head(item) == Some(name))
}

fn number(node: &Node) -> Option<f64> {
    match node.kind() {
        NodeKind::Int(n) => Some(n as f64),
        NodeKind::F64(f) => Some(f),
        _ => None,
    }
}

fn numbers(node: &Node) -> Vec<f64> {
    items(node).iter().skip(1).filter_map(number).collect()
}

/// Whether `(name yes)`, or the bare `name` of older files, is among the
/// items of `node`.
fn flag(node: &Node, name: &str) -> bool {
    items(node).iter().any(|item| {
        item.as_sym() == Some(name)
            || (head(item) == Some(name) && items(item).get(1).and_then(Node::as_sym) != Some("no"))
    })
}

struct File<'a> {
    source: &'a str,
}

/// A point in millimetres, y up as KiCad has it.
type Point = [f64; 2];

/// What a drawing collects before it is placed in its own units.
#[derive(Default)]
struct Drawn<'a> {
    /// Paths as points and commands, in millimetres, each with its fill.
    shapes: Vec<(Vec<Cmd>, String)>,
    anchors: BTreeMap<String, Point>,
    text: Vec<(Text, Point)>,
    /// Hidden pins, by number, with their name, where they end and their
    /// node: each stands on a pin that is drawn, or is drawn itself.
    hidden: Vec<(String, String, Point, &'a Node<'a>)>,
}

#[derive(Clone, Copy)]
enum Cmd {
    Move(Point),
    Line(Point),
    /// Radius, large arc, sweep (in KiCad's y-up frame), end.
    Arc(f64, bool, bool, Point),
    Cubic(Point, Point, Point),
    Close,
}

impl<'a> File<'a> {
    fn line(&self, node: &Node) -> usize {
        let at = node.span().start.min(self.source.len());
        self.source[..at].bytes().filter(|&b| b == b'\n').count() + 1
    }

    fn error(&self, node: &Node, message: impl Into<String>) -> SymbolError {
        SymbolError {
            line: self.line(node),
            message: message.into(),
        }
    }

    fn symbols(&self, root: &'a Node<'a>) -> Result<Vec<(&'a str, &'a Node<'a>)>> {
        let found: Vec<_> = (items(root).iter())
            .filter(|item| head(item) == Some("symbol"))
            .map(|node| Ok((self.name(node)?, node)))
            .collect::<Result<_>>()?;
        if found.is_empty() {
            return Err(whole("holds no symbol"));
        }
        Ok(found)
    }

    fn name(&self, node: &'a Node<'a>) -> Result<&'a str> {
        items(node)
            .get(1)
            .and_then(Node::as_str)
            .ok_or_else(|| self.error(node, "a symbol needs a name"))
    }

    fn description(&self, node: &Node<'a>) -> Option<String> {
        (items(node).iter())
            .filter(|item| head(item) == Some("property"))
            .find(|item| {
                matches!(
                    items(item).get(1).and_then(Node::as_str),
                    Some("Description" | "ki_description")
                )
            })
            .and_then(|item| items(item).get(2).and_then(Node::as_str))
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    }

    fn point(&self, node: &Node<'a>, name: &str) -> Result<Point> {
        let found =
            find(node, name).ok_or_else(|| self.error(node, format!("expected ({name} x y)")))?;
        match numbers(found)[..] {
            [x, y, ..] => Ok([x, y]),
            _ => Err(self.error(found, format!("({name} ...) needs two numbers"))),
        }
    }

    /// The drawing of `node`, a symbol that extends nothing, named `name`.
    fn drawing(&self, name: &str, node: &'a Node<'a>, doc: Option<String>) -> Result<Symbol> {
        if let Some(power) = find(node, "power") {
            return Err(self.error(
                power,
                format!("{name} is a power symbol: it puts a net on a sheet by its name, which a Pathfinder sheet does with a net value"),
            ));
        }
        let names = find(node, "pin_names");
        let numbers_shown = !find(node, "pin_numbers").is_some_and(|n| flag(n, "hide"));
        let names_shown = !names.is_some_and(|n| flag(n, "hide"));
        let offset = names
            .and_then(|n| find(n, "offset"))
            .and_then(|o| items(o).get(1).and_then(number))
            .unwrap_or(0.508);
        // The units: `NAME_U_S`, unit U (0 for every unit) in body style S.
        let own = self.name(node)?;
        let mut units = BTreeMap::new();
        for unit in items(node)
            .iter()
            .filter(|item| head(item) == Some("symbol"))
        {
            let full = self.name(unit)?;
            let (unit_no, style) = (full
                .strip_prefix(own)
                .and_then(|rest| rest.strip_prefix('_')))
            .and_then(|rest| rest.split_once('_'))
            .and_then(|(u, s)| Some((u.parse::<u32>().ok()?, s.parse::<u32>().ok()?)))
            .ok_or_else(|| {
                self.error(
                    unit,
                    format!("unit {full:?} is not named {own}_<unit>_<style>"),
                )
            })?;
            units.insert((unit_no, style), unit);
        }
        let drawn_units: Vec<u32> = units
            .keys()
            .map(|(u, _)| *u)
            .filter(|u| *u > 0)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        if drawn_units.len() > 1 {
            return Err(self.error(
                node,
                format!(
                    "{name} has {} units ({}); a Pathfinder symbol draws a part as one drawing, so give each unit a part of its own or draw them as one",
                    drawn_units.len(),
                    drawn_units.iter().map(|u| u.to_string()).collect::<Vec<_>>().join(", ")
                ),
            ));
        }
        let mut drawn = Drawn::default();
        // Body style 1 is the part's drawing; 0 is every style's.
        for ((_, style), unit) in &units {
            if *style > 1 {
                continue;
            }
            for item in items(unit).iter().skip(2) {
                match head(item) {
                    Some("pin") => {
                        self.pin(item, &mut drawn, numbers_shown, names_shown, offset, false)?
                    }
                    Some("unit_name") => {}
                    Some(_) => self.graphic(item, &mut drawn)?,
                    None => return Err(self.error(item, "expected a graphic or a pin")),
                }
            }
        }
        for (number, pin_name, end, item) in std::mem::take(&mut drawn.hidden) {
            let on = drawn
                .anchors
                .values()
                .any(|p| (p[0] - end[0]).abs() < 1e-6 && (p[1] - end[1]).abs() < 1e-6);
            if on {
                drawn.anchors.insert(number, end);
                continue;
            }
            // KiCad hides a pad it says nothing is joined to; a part on a
            // sheet may join it all the same, so it is drawn as a pin.
            match items(item).get(1).and_then(Node::as_sym) {
                Some("no_connect") => self.pin(item, &mut drawn, numbers_shown, names_shown, offset, true)?,
                _ => {
                    return Err(self.error(
                        item,
                        format!(
                            "pin {number} ({pin_name}) is hidden and stands on no pin that is drawn: KiCad joins such a pin to a net by its name, which a Pathfinder sheet never does; show it in the symbol"
                        ),
                    ))
                }
            }
        }
        if drawn.anchors.is_empty() {
            return Err(self.error(node, format!("{name} has no pins")));
        }
        Ok(place(name, drawn, doc))
    }

    fn graphic(&self, item: &'a Node<'a>, drawn: &mut Drawn<'a>) -> Result<()> {
        let kind = head(item).unwrap_or_default();
        let fill = if kind == "text" {
            "none".to_owned()
        } else {
            self.fill(item)?
        };
        if kind != "text" {
            self.stroke(item)?;
        }
        let shape = match kind {
            "polyline" => {
                let points = self.points(item)?;
                let mut path: Vec<Cmd> = points
                    .iter()
                    .enumerate()
                    .map(|(i, p)| if i == 0 { Cmd::Move(*p) } else { Cmd::Line(*p) })
                    .collect();
                if points.len() < 2 {
                    return Err(self.error(item, "a polyline needs two points"));
                }
                if fill != "none" {
                    path.push(Cmd::Close);
                }
                path
            }
            "rectangle" => {
                let [a, b] = [self.point(item, "start")?, self.point(item, "end")?];
                vec![
                    Cmd::Move(a),
                    Cmd::Line([b[0], a[1]]),
                    Cmd::Line(b),
                    Cmd::Line([a[0], b[1]]),
                    Cmd::Close,
                ]
            }
            "circle" => {
                let c = self.point(item, "center")?;
                let r = find(item, "radius")
                    .and_then(|r| items(r).get(1).and_then(number))
                    .ok_or_else(|| self.error(item, "a circle needs (radius r)"))?;
                let [l, rt] = [[c[0] - r, c[1]], [c[0] + r, c[1]]];
                vec![
                    Cmd::Move(l),
                    Cmd::Arc(r, false, true, rt),
                    Cmd::Arc(r, false, true, l),
                    Cmd::Close,
                ]
            }
            "arc" => {
                let [s, m, e] = [
                    self.point(item, "start")?,
                    self.point(item, "mid")?,
                    self.point(item, "end")?,
                ];
                let (c, r) = circle_through(s, m, e)
                    .ok_or_else(|| self.error(item, "an arc whose three points are on one line"))?;
                // Counter-clockwise from start through mid to end, in KiCad's
                // y-up frame, when the turn start → mid → end is to the left.
                let ccw = (m[0] - s[0]) * (e[1] - s[1]) - (m[1] - s[1]) * (e[0] - s[0]) < 0.0;
                let angle = |p: Point| (p[1] - c[1]).atan2(p[0] - c[0]);
                let tau = std::f64::consts::TAU;
                let span = if ccw {
                    (angle(e) - angle(s)).rem_euclid(tau)
                } else {
                    (angle(s) - angle(e)).rem_euclid(tau)
                };
                let mut path = vec![
                    Cmd::Move(s),
                    Cmd::Arc(r, span > std::f64::consts::PI, ccw, e),
                ];
                if fill != "none" {
                    path.push(Cmd::Close);
                }
                path
            }
            "bezier" => match self.points(item)?[..] {
                [a, b, c, d] => {
                    let mut path = vec![Cmd::Move(a), Cmd::Cubic(b, c, d)];
                    if fill != "none" {
                        path.push(Cmd::Close);
                    }
                    path
                }
                _ => return Err(self.error(item, "a Bézier curve needs four points")),
            },
            "text" => {
                let text = items(item)
                    .get(1)
                    .and_then(Node::as_str)
                    .ok_or_else(|| self.error(item, "text needs its string"))?;
                let found = find(item, "at")
                    .ok_or_else(|| self.error(item, "text needs (at x y angle)"))?;
                let (at, angle) = match numbers(found)[..] {
                    [x, y] => ([x, y], 0.0),
                    [x, y, a, ..] => ([x, y], a),
                    _ => return Err(self.error(found, "(at ...) needs two numbers")),
                };
                // Older libraries write a text's angle in tenths of a degree.
                let angle = match angle as i64 {
                    0 | 180 | 1800 => 0,
                    90 | 900 | 270 | 2700 => 90,
                    other => {
                        return Err(self.error(
                            found,
                            format!("text at {other} degrees; a symbol's text is level or upright"),
                        ))
                    }
                };
                let effects = find(item, "effects");
                if effects.is_some_and(|e| flag(e, "hide")) {
                    return Ok(());
                }
                let size = self.size(effects);
                let justify = effects
                    .and_then(|e| find(e, "justify"))
                    .map(|j| {
                        items(j)
                            .iter()
                            .skip(1)
                            .filter_map(Node::as_sym)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let align = if justify.contains(&"left") {
                    "start"
                } else if justify.contains(&"right") {
                    "end"
                } else {
                    "middle"
                };
                let valign = if justify.contains(&"top") {
                    "top"
                } else if justify.contains(&"bottom") {
                    "bottom"
                } else {
                    "middle"
                };
                let (text, bars) = marked(text);
                drawn.text.push((
                    Text {
                        text,
                        at: [0.0, 0.0],
                        size,
                        align,
                        valign,
                        angle,
                        kind: "text",
                        bars,
                    },
                    at,
                ));
                return Ok(());
            }
            "text_box" => {
                return Err(self.error(
                    item,
                    "a text box; draw its frame as a rectangle and its text as text",
                ))
            }
            other => {
                return Err(self.error(
                    item,
                    format!("a graphic ({other} ...) the importer does not know"),
                ))
            }
        };
        drawn.shapes.push((shape, fill));
        Ok(())
    }

    fn points(&self, item: &Node<'a>) -> Result<Vec<Point>> {
        let pts =
            find(item, "pts").ok_or_else(|| self.error(item, "expected (pts (xy x y) ...)"))?;
        (items(pts).iter().skip(1))
            .map(|xy| match (head(xy), &numbers(xy)[..]) {
                (Some("xy"), [x, y]) => Ok([*x, *y]),
                _ => Err(self.error(xy, "expected (xy x y)")),
            })
            .collect()
    }

    fn fill(&self, item: &Node<'a>) -> Result<String> {
        let fill = find(item, "fill");
        let kind = fill
            .and_then(|f| find(f, "type"))
            .and_then(|t| items(t).get(1).and_then(Node::as_sym));
        match kind {
            None | Some("none") => Ok("none".into()),
            Some("outline") => Ok("ink".into()),
            Some("background") => Ok("surface".into()),
            // A colour of its own, such as an LED's light: drawn in it, and
            // as nothing where it is transparent.
            Some("color") => match fill.and_then(|f| find(f, "color")).map(numbers).as_deref() {
                Some([_, _, _, alpha]) if *alpha <= 0.0 => Ok("none".into()),
                Some([r, g, b, ..]) if [r, g, b].iter().all(|c| (0.0..=255.0).contains(*c)) => {
                    Ok(format!("#{:02x}{:02x}{:02x}", *r as u8, *g as u8, *b as u8))
                }
                _ => Err(self.error(item, "a colour fill needs (color r g b a)")),
            },
            Some(other) => Err(self.error(
                item,
                format!(
                    "a fill of type {other}; KiCad fills with none, outline, background or color"
                ),
            )),
        }
    }

    fn stroke(&self, item: &Node<'a>) -> Result<()> {
        let kind = find(item, "stroke")
            .and_then(|s| find(s, "type"))
            .and_then(|t| items(t).get(1).and_then(Node::as_sym));
        match kind {
            None | Some("default" | "solid") => Ok(()),
            Some(other) => Err(self.error(
                item,
                format!("a {other} stroke; a symbol's lines are solid"),
            )),
        }
    }

    fn size(&self, effects: Option<&Node<'a>>) -> f64 {
        effects
            .and_then(|e| find(e, "font"))
            .and_then(|f| find(f, "size"))
            .and_then(|s| numbers(s).first().copied())
            .unwrap_or(1.27)
    }

    /// One pin: its line, its name and number, and its anchor. A hidden pin
    /// is put aside for the end of the drawing unless `shown`.
    fn pin(
        &self,
        item: &'a Node<'a>,
        drawn: &mut Drawn<'a>,
        numbers_shown: bool,
        names_shown: bool,
        offset: f64,
        shown: bool,
    ) -> Result<()> {
        let style = items(item).get(2).and_then(Node::as_sym).unwrap_or("line");
        let found =
            find(item, "at").ok_or_else(|| self.error(item, "a pin needs (at x y angle)"))?;
        let (end, angle) = match numbers(found)[..] {
            [x, y, a, ..] => ([x, y], a),
            [x, y] => ([x, y], 0.0),
            _ => return Err(self.error(found, "(at ...) needs two numbers")),
        };
        let length = find(item, "length")
            .and_then(|l| items(l).get(1).and_then(number))
            .unwrap_or(2.54);
        let label = |key: &str| -> Result<(String, f64)> {
            let node = find(item, key)
                .ok_or_else(|| self.error(item, format!("a pin needs its ({key} ...)")))?;
            let text = items(node)
                .get(1)
                .and_then(Node::as_str)
                .ok_or_else(|| self.error(node, format!("a pin's {key} is a string")))?;
            Ok((text.to_owned(), self.size(find(node, "effects"))))
        };
        let (number_text, number_size) = label("number")?;
        let (name_text, name_size) = label("name")?;
        if number_text.is_empty() {
            return Err(self.error(item, "a pin with no number: the number is the pad it is"));
        }
        if number_text.starts_with('[') {
            return Err(self.error(item, format!("pin {number_text} stacks several pads on one pin; give each pad a pin of its own")));
        }
        if drawn.anchors.contains_key(&number_text)
            || (!shown && drawn.hidden.iter().any(|(n, ..)| *n == number_text))
        {
            return Err(self.error(
                item,
                format!("two pins are numbered {number_text}; a number is one pad"),
            ));
        }
        let dir: Point = match angle as i64 {
            0 => [1.0, 0.0],
            90 => [0.0, 1.0],
            180 => [-1.0, 0.0],
            270 => [0.0, -1.0],
            other => {
                return Err(self.error(
                    found,
                    format!(
                        "pin {number_text} points at {other} degrees; a pin points along the grid"
                    ),
                ))
            }
        };
        // A hidden pin is drawn by the pin it stands on, its second pad;
        // where it stands on none, it is what KiCad joins to a net by name.
        if flag(item, "hide") && !shown {
            drawn.hidden.push((number_text, name_text, end, item));
            return Ok(());
        }
        let at = |t: f64| [end[0] + dir[0] * t, end[1] + dir[1] * t];
        let inner = at(length);
        let bubble = matches!(style, "inverted" | "inverted_clock");
        let clock = matches!(style, "clock" | "inverted_clock");
        if !matches!(style, "line" | "inverted" | "clock" | "inverted_clock") {
            return Err(self.error(
                item,
                format!("pin {number_text} is drawn {style}; the importer draws a pin as a line, inverted, clock or inverted clock"),
            ));
        }
        if length > 0.0 {
            let stop = if bubble {
                at(length - 2.0 * BUBBLE)
            } else {
                inner
            };
            drawn
                .shapes
                .push((vec![Cmd::Move(end), Cmd::Line(stop)], "none".into()));
        }
        if bubble {
            let [l, r] = [at(length - 2.0 * BUBBLE), inner];
            drawn.shapes.push((
                vec![
                    Cmd::Move(l),
                    Cmd::Arc(BUBBLE, false, true, r),
                    Cmd::Arc(BUBBLE, false, true, l),
                    Cmd::Close,
                ],
                "none".into(),
            ));
        }
        if clock {
            let across = [-dir[1], dir[0]];
            let side = |s: f64| {
                [
                    inner[0] + across[0] * WEDGE * s,
                    inner[1] + across[1] * WEDGE * s,
                ]
            };
            let tip = [inner[0] + dir[0] * WEDGE, inner[1] + dir[1] * WEDGE];
            drawn.shapes.push((
                vec![Cmd::Move(side(1.0)), Cmd::Line(tip), Cmd::Line(side(-1.0))],
                "none".into(),
            ));
        }
        drawn.anchors.insert(number_text.clone(), end);
        // Where KiCad writes the pin's name and number: the name inside the
        // body past the pin's end, the number over the line; with no offset,
        // the name over the line and the number under it.
        let upright = dir[0] == 0.0;
        let angle = if upright { 90 } else { 0 };
        let middle = at(length / 2.0);
        // "Over" a level pin is up; over an upright one, read upward, is to
        // its left.
        let over = |p: Point, by: f64| {
            if upright {
                [p[0] - by, p[1]]
            } else {
                [p[0], p[1] + by]
            }
        };
        let shows_name = names_shown && !name_text.is_empty() && name_text != "~";
        if shows_name {
            let (text, bars) = marked(&name_text);
            let text = Text {
                text,
                at: [0.0, 0.0],
                size: name_size,
                align: "middle",
                valign: "middle",
                angle,
                kind: "name",
                bars,
            };
            if offset > 0.0 {
                // Along the pin, away from it: a pin pointing right (into a
                // body on its right) has its name start past its end.
                let towards = dir[0] + dir[1] > 0.0;
                let place = [inner[0] + dir[0] * offset, inner[1] + dir[1] * offset];
                drawn.text.push((
                    Text {
                        align: if towards { "start" } else { "end" },
                        ..text
                    },
                    place,
                ));
            } else {
                drawn.text.push((
                    Text {
                        valign: "bottom",
                        ..text
                    },
                    over(middle, GAP),
                ));
            }
        }
        if numbers_shown {
            let text = Text {
                text: number_text,
                at: [0.0, 0.0],
                size: number_size,
                align: "middle",
                valign: "bottom",
                angle,
                kind: "number",
                bars: vec![],
            };
            if offset > 0.0 || !shows_name {
                drawn.text.push((text, over(middle, GAP)));
            } else {
                drawn.text.push((
                    Text {
                        valign: "top",
                        ..text
                    },
                    over(middle, -GAP),
                ));
            }
        }
        Ok(())
    }
}

/// The circle through three points, its centre and radius.
fn circle_through(a: Point, b: Point, c: Point) -> Option<(Point, f64)> {
    let d = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    if d.abs() < 1e-12 {
        return None;
    }
    let sq = |p: Point| p[0] * p[0] + p[1] * p[1];
    let x = (sq(a) * (b[1] - c[1]) + sq(b) * (c[1] - a[1]) + sq(c) * (a[1] - b[1])) / d;
    let y = (sq(a) * (c[0] - b[0]) + sq(b) * (a[0] - c[0]) + sq(c) * (b[0] - a[0])) / d;
    Some(([x, y], ((a[0] - x).powi(2) + (a[1] - y).powi(2)).sqrt()))
}

/// KiCad's text markup read: `~{RE}` is RE with a bar over it, and `_{x}`
/// and `^{x}`, a subscript and a superscript, are written in line.
fn marked(text: &str) -> (String, Vec<[usize; 2]>) {
    let mut out = String::new();
    let mut bars = vec![];
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '~' | '_' | '^') && chars.peek() == Some(&'{') {
            chars.next();
            let start = out.chars().count();
            let mut depth = 1;
            for inner in chars.by_ref() {
                match inner {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                out.push(inner);
            }
            if c == '~' {
                bars.push([start, out.chars().count()]);
            }
        } else {
            out.push(c);
        }
    }
    (out, bars)
}

/// Turn a drawing in millimetres into the symbol's own units: upright two-pin
/// symbols laid along their wire, y down, the top left corner at 0.
fn place(name: &str, mut drawn: Drawn<'_>, doc: Option<String>) -> Symbol {
    // A quarter turn, top to the left: (x, y) up becomes (-y, x).
    let upright = drawn.anchors.len() == 2 && {
        let mut ends: Vec<&Point> = drawn.anchors.values().collect();
        ends.sort_by(|a, b| b[1].total_cmp(&a[1]));
        (ends[0][0] - ends[1][0]).abs() < 1e-9 && ends[0][1] > ends[1][1]
    };
    let first_on_top = upright && {
        let first = drawn
            .anchors
            .get("1")
            .or_else(|| drawn.anchors.values().next())
            .copied()
            .unwrap_or_default();
        drawn.anchors.values().all(|p| p[1] <= first[1])
    };
    let turn = |p: Point| -> Point {
        if !upright {
            p
        } else if first_on_top {
            [-p[1], p[0]]
        } else {
            [p[1], -p[0]]
        }
    };
    for (shape, _) in &mut drawn.shapes {
        for cmd in shape.iter_mut() {
            *cmd = match *cmd {
                Cmd::Move(p) => Cmd::Move(turn(p)),
                Cmd::Line(p) => Cmd::Line(turn(p)),
                Cmd::Arc(r, large, sweep, p) => Cmd::Arc(r, large, sweep, turn(p)),
                Cmd::Cubic(a, b, c) => Cmd::Cubic(turn(a), turn(b), turn(c)),
                Cmd::Close => Cmd::Close,
            };
        }
    }
    for at in drawn.anchors.values_mut() {
        *at = turn(*at);
    }
    for (text, at) in &mut drawn.text {
        *at = turn(*at);
        if upright {
            text.angle = 90 - text.angle;
        }
    }
    // The extent: every point a path passes through, an arc's or a
    // circle's furthest reach, and every pin's end.
    let mut bounds = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut grow = |p: Point| {
        bounds = [
            bounds[0].min(p[0]),
            bounds[1].min(p[1]),
            bounds[2].max(p[0]),
            bounds[3].max(p[1]),
        ];
    };
    for (shape, _) in &drawn.shapes {
        let mut from = [0.0, 0.0];
        for cmd in shape {
            match *cmd {
                Cmd::Move(p) | Cmd::Line(p) => {
                    grow(p);
                    from = p;
                }
                Cmd::Cubic(a, b, c) => {
                    for p in [a, b, c] {
                        grow(p);
                    }
                    from = c;
                }
                Cmd::Arc(r, large, sweep, p) => {
                    for q in arc_reach(from, p, r, large, sweep) {
                        grow(q);
                    }
                    from = p;
                }
                Cmd::Close => {}
            }
        }
    }
    // A pin's end, and where a text stands, which a symbol's own area holds.
    for p in drawn
        .anchors
        .values()
        .chain(drawn.text.iter().map(|(_, at)| at))
    {
        grow(*p);
    }
    let [left, bottom, right, top] = bounds;
    let to = |p: Point| [round((p[0] - left) * SCALE), round((top - p[1]) * SCALE)];
    let mut draw: Vec<(String, String)> = vec![];
    let mut open = String::new();
    for (shape, fill) in &drawn.shapes {
        let mut d = String::new();
        for cmd in shape {
            let piece = match *cmd {
                Cmd::Move(p) => format!("M {}", pair(to(p))),
                Cmd::Line(p) => format!("L {}", pair(to(p))),
                // The y axis flips, so the sense of a sweep does too.
                Cmd::Arc(r, large, sweep, p) => format!(
                    "A {r} {r} 0 {} {} {}",
                    large as u8,
                    (!sweep) as u8,
                    pair(to(p)),
                    r = num(round(r * SCALE))
                ),
                Cmd::Cubic(a, b, c) => format!("C {} {} {}", pair(to(a)), pair(to(b)), pair(to(c))),
                Cmd::Close => "Z".to_owned(),
            };
            if !d.is_empty() {
                d.push(' ');
            }
            d.push_str(&piece);
        }
        // Lines with no fill share strokes, as many as fit in one.
        if fill == "none" {
            if !open.is_empty() && open.len() + d.len() + 1 > STROKE {
                draw.push((std::mem::take(&mut open), "none".into()));
            }
            if !open.is_empty() {
                open.push(' ');
            }
            open.push_str(&d);
        } else {
            draw.push((d, fill.clone()));
        }
    }
    // Filled shapes first, so the lines are drawn over them.
    draw.sort_by_key(|(_, fill)| fill == "none");
    if !open.is_empty() {
        draw.push((open, "none".into()));
    }
    let anchors = drawn
        .anchors
        .iter()
        .map(|(n, p)| (n.clone(), to(*p)))
        .collect();
    let text = (drawn.text.into_iter())
        .map(|(text, at)| Text {
            at: to(at),
            size: round(text.size * SCALE),
            ..text
        })
        .collect();
    Symbol {
        name: name.to_owned(),
        width: round((right - left) * SCALE).max(1.0),
        height: round((top - bottom) * SCALE).max(1.0),
        draw,
        anchors,
        text,
        doc,
    }
}

/// The points an arc from `from` to `to` reaches furthest along each axis,
/// with its ends, in KiCad's y-up frame.
fn arc_reach(from: Point, to: Point, r: f64, large: bool, ccw: bool) -> Vec<Point> {
    let mut reach = vec![from, to];
    // The centre: the one of the two circles through both ends on the side
    // the flags choose.
    let mid = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
    let half = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt() / 2.0;
    if half < 1e-12 {
        return reach;
    }
    let along = ((r * r - half * half).max(0.0)).sqrt();
    let normal = [
        -(to[1] - from[1]) / (2.0 * half),
        (to[0] - from[0]) / (2.0 * half),
    ];
    let sign = if large == ccw { 1.0 } else { -1.0 };
    let c = [
        mid[0] + normal[0] * along * sign,
        mid[1] + normal[1] * along * sign,
    ];
    let angle = |p: Point| (p[1] - c[1]).atan2(p[0] - c[0]);
    let tau = std::f64::consts::TAU;
    let (start, span) = if ccw {
        (angle(from), (angle(to) - angle(from)).rem_euclid(tau))
    } else {
        (angle(to), (angle(from) - angle(to)).rem_euclid(tau))
    };
    let span = if half * 2.0 > 1e-9 && span < 1e-9 {
        tau
    } else {
        span
    };
    for k in 0..4 {
        let a = k as f64 * std::f64::consts::FRAC_PI_2;
        if (a - start).rem_euclid(tau) <= span {
            reach.push([c[0] + r * a.cos(), c[1] + r * a.sin()]);
        }
    }
    reach
}

fn round(value: f64) -> f64 {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded == 0.0 {
        0.0
    } else {
        rounded
    }
}

fn num(value: f64) -> String {
    let text = format!("{value}");
    text.strip_suffix(".0").map(str::to_owned).unwrap_or(text)
}

fn pair(p: [f64; 2]) -> String {
    format!("{} {}", num(p[0]), num(p[1]))
}
