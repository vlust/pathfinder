//! A KiCad board read back as what was built: [`read`] turns the text of a
//! `.kicad_pcb` into a [`BoardLayout`], with no KiCad and no `pcb`.
//!
//! The layout is what a 2D view of the board draws, already in board
//! coordinates: KiCad's frame, x right and y down, in millimetres, with an
//! angle in degrees counter-clockwise as seen from the front (KiCad's
//! sense; an SVG with y down draws it as `rotate(-angle)`). A footprint's
//! graphics and pads are placed by its position, rotation and side here,
//! so a viewer does no footprint arithmetic. Arcs keep their three points
//! and gain their centre and radius; a rectangle on a footprint turns with
//! it and so becomes a polygon of its four corners.
//!
//! Every footprint is matched to the instance it is ([`crate::instance_at`]
//! on its `Path`), every pad to the port it is (the pad's number is the
//! port's marking, which is the port's name), and every KiCad net to the
//! node its pads' ports are on. So one node is followed across schematic,
//! layout and scene by its id.
//!
//! What the layout does not say is said, as a cabinet's layout says it:
//! parts of the board with no footprint (`unplaced`), and footprints that
//! are no instance of this build (`absent`). A footprint with no `Path` is
//! the layout's own (a mounting hole, a logo) and is neither.
//!
//! The reader fails, with the line, on anything it does not understand
//! that could carry geometry: a top-level item or footprint item it does
//! not know, an old arc written by its centre, a pad whose copper differs
//! by layer. Attributes that only matter to manufacturing (mask margins,
//! thermal relief settings, teardrop rules) are passed over.
use std::collections::{BTreeMap, BTreeSet, HashMap};

use pcb_sexpr::{Arena, Node, NodeKind};
use pf_ir::{within, Design, InstanceKind};
use serde::Serialize;

use crate::geometry::{self, Point};

/// A board file that cannot be read, with the line where it stops making
/// sense to this reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutError {
    /// The line in the file, from 1; 0 for the file as a whole.
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            0 => f.write_str(&self.message),
            line => write!(f, "line {line}: {}", self.message),
        }
    }
}

impl std::error::Error for LayoutError {}

type Result<T> = std::result::Result<T, LayoutError>;

/// A board's layout, read from its KiCad file against the design. Every
/// length is in mm and every point is `[x, y]` in KiCad's frame (y down).
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct BoardLayout {
    /// The board, by instance path.
    pub assembly: String,
    /// The file it was read from, as the build names it.
    pub file: String,
    /// The board's thickness, as the file states it.
    pub thickness: f64,
    /// Every layer the file declares, in the file's order.
    pub layers: Vec<Layer>,
    /// The copper layers, front to back: `F.Cu`, `In1.Cu`, …, `B.Cu`.
    pub copper: Vec<String>,
    /// The physical stack, front to back, as the file's stackup states it:
    /// mask, copper and dielectric with their thickness. Empty when the file
    /// states none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub stackup: Vec<Stacked>,
    /// The board's edge (`Edge.Cuts`), chained into closed loops: each loop
    /// is the outside of a board or a hole in one. Empty when there is none,
    /// or when some of it does not close (see `unclosed`).
    pub outline: Vec<Contour>,
    /// Where an `Edge.Cuts` line ends without meeting another: the outline
    /// does not close there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub unclosed: Vec<Point>,
    pub footprints: Vec<Footprint>,
    /// Track segments and arcs.
    pub tracks: Vec<Track>,
    pub vias: Vec<Via>,
    /// Copper zones and rule areas.
    pub zones: Vec<Zone>,
    /// What is drawn on the board outside any footprint: `Edge.Cuts` lines,
    /// silkscreen, drawings, text.
    pub graphics: Vec<Graphic>,
    /// Each KiCad net, by name, with the node of the design it is.
    pub nets: Vec<BoardNet>,
    /// The connections copper does not yet make: for each node, the pad
    /// pairs that join its separate pieces of copper by the shortest way,
    /// as KiCad draws its ratsnest.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub ratsnest: Vec<Airwire>,
    /// Copper that joins pads of different nodes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub shorts: Vec<Short>,
    /// Components of the board that no footprint is, by path. They are real
    /// and have no place; none is invented.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub unplaced: Vec<String>,
    /// Footprints that name an instance this build of the board does not
    /// contain, said in words.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub absent: Vec<String>,
    /// The STEP models the file embeds, by name, decoded: what the scene's
    /// parts are made from. Not written out: the scene carries their
    /// triangles.
    #[serde(skip)]
    pub models: BTreeMap<String, Vec<u8>>,
}

/// One layer the board file declares.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Layer {
    /// KiCad's name for it: `F.Cu`, `B.SilkS`, `Edge.Cuts`.
    pub name: String,
    /// `copper`, `silkscreen`, `mask`, `paste`, `adhesive`, `courtyard`,
    /// `fabrication`, `edge`, `margin` or `user`.
    pub kind: String,
    /// `front`, `back`, `inner` (an inner copper layer) or `none`.
    pub side: String,
    /// The name the board gives it, where it gives one: `F.Silkscreen`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub user: Option<String>,
}

/// One layer of the physical stack.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Stacked {
    /// The layer's name: a board layer (`F.Cu`) or a dielectric
    /// (`dielectric 1`).
    pub name: String,
    /// What it is, as KiCad says it: `copper`, `core`, `prepreg`,
    /// `Top Solder Mask`.
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub thickness: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub material: Option<String>,
    /// A colour as KiCad names it (`Green`, or `#RRGGBBAA`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub color: Option<String>,
}

/// A closed loop of the board's edge.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Contour {
    /// The loop's points in order, the first not repeated at the end; arcs
    /// and circles are flattened within 5 µm.
    pub points: Vec<Point>,
    /// A hole in the board rather than its outside.
    pub hole: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(rename = "BoardSide")]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Front,
    Back,
}

/// One footprint on the board: a part of the design, or the layout's own.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(rename = "BoardFootprint")]
pub struct Footprint {
    /// Its reference designator, `U1`.
    pub reference: String,
    pub value: String,
    /// The footprint it was made from, `library:name`.
    pub library: String,
    /// Its Zener instance path, as `pcb` wrote it (`S1.C1.C`). None for a
    /// footprint placed in KiCad by hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    /// The instance of the design it is, by path.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub instance: Option<String>,
    /// Its origin on the board.
    pub at: Point,
    /// Degrees, counter-clockwise as seen from the front.
    pub rotation: f64,
    /// The side it is mounted on. A footprint on the back is mirrored: its
    /// graphics and pads below are already so, on the back's layers.
    pub side: Side,
    /// Its attributes as KiCad states them: `smd` or `through_hole`, and
    /// `board_only`, `exclude_from_bom`, `dnp` and the like.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub attributes: Vec<String>,
    /// What it draws, each on its layer: silkscreen, fabrication drawing,
    /// courtyard, and its visible texts.
    pub graphics: Vec<Graphic>,
    pub pads: Vec<Pad>,
    /// Its 3D models, as the footprint places them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub models: Vec<ModelRef>,
}

/// A 3D model on a footprint, as KiCad places it: scaled, turned about x,
/// then y, then z by `-rotate`, and moved by `offset`, in the footprint's
/// frame with z out of the side it is on.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct ModelRef {
    /// The model as the footprint names it.
    pub file: String,
    /// The embedded file it is, where it is embedded in the board.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub embedded: Option<String>,
    /// mm.
    pub offset: [f64; 3],
    pub scale: [f64; 3],
    /// Degrees about x, y and z.
    pub rotate: [f64; 3],
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<_>")]
    pub hidden: bool,
}

/// What a pad is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
pub enum PadKind {
    /// On the surface, with no hole.
    Smd,
    /// Through a plated hole.
    ThruHole,
    /// A hole with no plating.
    NpThruHole,
    /// Copper with no mask opening or paste: an edge connector's finger.
    Connect,
}

/// A pad's copper shape, `size` wide and high before its rotation.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(tag = "shape", rename_all = "kebab-case")]
pub enum PadShape {
    Circle,
    Rect,
    /// A stadium: the shorter side's ends fully round.
    Oval,
    /// Corners rounded by `ratio` times the shorter side.
    Roundrect {
        ratio: f64,
    },
    /// Corners in `corners` (`top_left`, `top_right`, `bottom_left`,
    /// `bottom_right`) cut by `chamfer` times the shorter side, the others
    /// rounded by `ratio` times it.
    Chamfered {
        ratio: f64,
        chamfer: f64,
        corners: Vec<String>,
    },
    /// The edge at -x is `delta[0]` longer than the edge at +x, and the
    /// edge at +y `delta[1]` wider than the edge at -y.
    Trapezoid {
        delta: [f64; 2],
    },
    /// An anchor (`circle` or `rect`, of `size`) and drawn primitives, the
    /// primitives already in board coordinates.
    Custom {
        anchor: String,
        primitives: Vec<Drawn>,
    },
}

/// A pad: where it is, its copper, its hole and the port it is.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Pad {
    /// Its number on the footprint, which is the marking of the port it is.
    /// Empty for a pad that is no pin, such as a mounting hole.
    pub number: String,
    pub kind: PadKind,
    #[serde(flatten)]
    pub shape: PadShape,
    /// The centre of its copper shape.
    pub at: Point,
    /// Degrees, counter-clockwise as seen from the front, the footprint's
    /// rotation included.
    pub rotation: f64,
    /// Width and height before rotation.
    pub size: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub drill: Option<Drill>,
    /// Every layer it is on, wildcards spelt out: `*.Cu` is each copper
    /// layer.
    pub layers: Vec<String>,
    /// Whether its hole is plated: a through-hole pad's is, a
    /// non-plated hole's is not, and a surface pad has none.
    pub plated: bool,
    /// The KiCad net it is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub net: Option<String>,
    /// The port it is, by id.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub port: Option<String>,
    /// The node its port is on, by id: by the sheet, whatever net the
    /// layout gives the pad.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub node: Option<String>,
}

/// A hole through a pad.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Drill {
    /// Its centre, which a pad's offset can move off the copper's.
    pub at: Point,
    /// `round`, or `slot`: a stadium `size` wide and high, turned with the
    /// pad.
    pub shape: String,
    /// Width and height; the diameter twice for a round hole.
    pub size: [f64; 2],
}

/// A track: a segment or an arc of copper on one layer.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Track {
    pub layer: String,
    pub width: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub net: Option<String>,
    /// A `line` or an `arc`, as [`Shape`] has them.
    #[serde(flatten)]
    pub shape: Shape,
}

/// A via: a plated hole joining copper layers.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Via {
    pub at: Point,
    /// The copper ring's outer diameter.
    pub diameter: f64,
    pub drill: f64,
    /// The first and last copper layer it joins, front to back; every
    /// copper layer between them is joined too.
    pub layers: [String; 2],
    /// `through`, `blind`, `buried` or `micro`.
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub net: Option<String>,
}

/// A zone: copper poured within an outline, or a rule area that keeps
/// copper out.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Zone {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub net: Option<String>,
    pub layers: Vec<String>,
    /// The outline it was drawn with: one ring, or more where it has holes.
    pub outline: Vec<Vec<Point>>,
    /// The copper KiCad poured, as filled rings on their layer. A ring may
    /// touch itself: KiCad joins a fill's holes to its outside by slits.
    /// Empty when the zone was never filled, or keeps copper out.
    pub fills: Vec<Fill>,
    /// A rule area rather than copper.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<_>")]
    pub keepout: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Fill {
    pub layer: String,
    pub points: Vec<Point>,
}

/// Something drawn on one layer.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Graphic {
    pub layer: String,
    #[serde(flatten)]
    pub drawn: Drawn,
}

/// A shape and how it is drawn: its outline stroked `width` wide (none at
/// 0), its inside filled or not.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Drawn {
    pub width: f64,
    pub fill: bool,
    #[serde(flatten)]
    pub shape: Shape,
}

/// A drawn shape in board coordinates, by its `shape`.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(tag = "shape", rename_all = "kebab-case")]
pub enum Shape {
    Line {
        start: Point,
        end: Point,
    },
    /// From `start` through `mid` to `end`, on the circle about `centre`.
    Arc {
        start: Point,
        mid: Point,
        end: Point,
        centre: Point,
        radius: f64,
    },
    Circle {
        centre: Point,
        radius: f64,
    },
    /// A closed polygon, its first point not repeated; a rectangle is one.
    Polygon {
        points: Vec<Point>,
    },
    /// A cubic Bézier curve by its four control points.
    Curve {
        points: [Point; 4],
    },
    /// Text in KiCad's stroke font, its variables (`${REFERENCE}`) filled
    /// in. `at` is the anchor `horizontal` and `vertical` say; `height` and
    /// `width` are a glyph's; `thickness` its stroke, or the font's normal
    /// weight (an eighth of the height) when None. `mirror` draws it as
    /// read through the board, as text on the back is.
    Text {
        text: String,
        at: Point,
        rotation: f64,
        height: f64,
        width: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        thickness: Option<f64>,
        /// `left`, `center` or `right`.
        horizontal: String,
        /// `top`, `center` or `bottom`.
        vertical: String,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<_>")]
        mirror: bool,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<_>")]
        bold: bool,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<_>")]
        italic: bool,
        /// A font other than KiCad's own, by name.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        face: Option<String>,
    },
}

/// A KiCad net and the node of the design it is.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct BoardNet {
    /// KiCad's name for it, which the tracks, vias and zones on it carry.
    pub name: String,
    /// The node its pads' ports are on, by id; None when they are on no
    /// port or on several nodes.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub node: Option<String>,
}

/// A connection copper does not make yet, between two pads of one node.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Airwire {
    pub node: String,
    /// The two pads' ports, by id.
    pub ports: [String; 2],
    pub from: Point,
    pub to: Point,
}

/// Copper that joins pads of more than one node.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Short {
    pub nodes: Vec<String>,
    /// The ports of the pads on that copper.
    pub ports: Vec<String>,
}

/// The copper layers a pad or a zone names with a wildcard.
fn spelt_out(name: &str, copper: &[String]) -> Vec<String> {
    match name {
        "*.Cu" => copper.to_vec(),
        "F&B.Cu" => vec!["F.Cu".into(), "B.Cu".into()],
        _ => match name.strip_prefix("*.") {
            Some(kind) => vec![format!("F.{kind}"), format!("B.{kind}")],
            None => vec![name.to_owned()],
        },
    }
}

/// What a layer is and which side it is on, from KiCad's canonical name.
fn classify(name: &str) -> (&'static str, &'static str) {
    let side = if name.starts_with("F.") {
        "front"
    } else if name.starts_with("B.") {
        "back"
    } else {
        "none"
    };
    let kind = match name.rsplit('.').next().unwrap_or("") {
        "Cu" if name.starts_with("In") => return ("copper", "inner"),
        "Cu" => "copper",
        "SilkS" => "silkscreen",
        "Mask" => "mask",
        "Paste" => "paste",
        "Adhes" => "adhesive",
        "CrtYd" => "courtyard",
        "Fab" => "fabrication",
        "Cuts" => "edge",
        "Margin" => "margin",
        _ if name == "Margin" => "margin",
        _ => "user",
    };
    (kind, side)
}

/// The place of a footprint: maps a point in its own frame to the board's.
#[derive(Debug, Clone, Copy)]
struct Place {
    at: Point,
    rotation: f64,
}

impl Place {
    const BOARD: Place = Place {
        at: [0.0, 0.0],
        rotation: 0.0,
    };

    fn point(&self, p: Point) -> Point {
        let q = geometry::rotate(p, self.rotation);
        geometry::grid([self.at[0] + q[0], self.at[1] + q[1]])
    }
}

fn head<'a>(node: &Node<'a>) -> Option<&'a str> {
    node.as_list()?.first()?.as_sym()
}

fn items<'a>(node: &Node<'a>) -> &'a [Node<'a>] {
    node.as_list().unwrap_or_default()
}

/// The first child list `(name …)`.
fn find<'a>(node: &Node<'a>, name: &str) -> Option<&'a Node<'a>> {
    items(node).iter().find(|item| head(item) == Some(name))
}

fn every<'a>(node: &'a Node<'a>, name: &'a str) -> impl Iterator<Item = &'a Node<'a>> + 'a {
    items(node)
        .iter()
        .filter(move |item| head(item) == Some(name))
}

fn number(node: &Node) -> Option<f64> {
    match node.kind() {
        NodeKind::Int(n) => Some(n as f64),
        NodeKind::F64(f) => Some(f),
        _ => None,
    }
}

/// The numbers after a list's name.
fn numbers(node: &Node) -> Vec<f64> {
    items(node).iter().skip(1).filter_map(number).collect()
}

/// The text after a list's name: `(layer "F.Cu")` is `F.Cu`.
fn text<'a>(node: &Node<'a>, name: &str) -> Option<&'a str> {
    items(find(node, name)?).get(1)?.as_atom()
}

/// Whether a flag is set: `(hide yes)`, or the bare `hide` of older files.
fn flag(node: &Node, name: &str) -> bool {
    items(node).iter().any(|item| item.as_sym() == Some(name))
        || find(node, name).is_some_and(|f| items(f).get(1).and_then(Node::as_sym) != Some("no"))
}

/// Fill `${NAME}` from `variables`; a variable it does not have stays as
/// written.
fn substitute(text: &str, variables: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find('}') {
            Some(end) => {
                let name = &after[..end];
                match variables.get(&name.to_uppercase()) {
                    Some(value) => out.push_str(value),
                    None => out.push_str(&rest[start..start + 3 + end]),
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Footprint items that carry nothing a layout draws or a build checks.
const FOOTPRINT_PASSED: [&str; 29] = [
    "uuid",
    "tstamp",
    "descr",
    "tags",
    "path",
    "sheetname",
    "sheetfile",
    "duplicate_pad_numbers_are_jumpers",
    "jumper_pad_groups",
    "embedded_fonts",
    "locked",
    "placed",
    "solder_mask_margin",
    "solder_paste_margin",
    "solder_paste_margin_ratio",
    "solder_paste_ratio",
    "clearance",
    "zone_connect",
    "thermal_width",
    "thermal_gap",
    "net_tie_pad_groups",
    "private_layers",
    "component_classes",
    "autoplace_cost90",
    "autoplace_cost180",
    "version",
    "generator",
    "generator_version",
    "group",
];

/// Board items that carry nothing a layout draws or a build checks: setup,
/// the title block, groups, and tuning patterns, whose tracks are written
/// as tracks.
const BOARD_PASSED: [&str; 8] = [
    "version",
    "generator",
    "generator_version",
    "paper",
    "group",
    "generated",
    "embedded_fonts",
    "uuid",
];

struct Reader<'a> {
    source: &'a str,
    /// The names of numbered nets, in a file that numbers them.
    numbered: HashMap<i64, String>,
    copper: Vec<String>,
    variables: BTreeMap<String, String>,
    models: BTreeMap<String, Vec<u8>>,
}

impl<'a> Reader<'a> {
    fn line(&self, node: &Node) -> usize {
        let at = node.span().start.min(self.source.len());
        self.source[..at].bytes().filter(|&b| b == b'\n').count() + 1
    }

    fn error(&self, node: &Node, message: impl Into<String>) -> LayoutError {
        LayoutError {
            line: self.line(node),
            message: message.into(),
        }
    }

    fn point(&self, node: &Node<'a>, name: &str) -> Result<Point> {
        let found =
            find(node, name).ok_or_else(|| self.error(node, format!("expected ({name} x y)")))?;
        match numbers(found)[..] {
            [x, y, ..] => Ok([x, y]),
            _ => Err(self.error(found, format!("({name} …) needs two numbers"))),
        }
    }

    /// `(at x y [angle])`: a point and an angle, 0 when not written.
    fn at(&self, node: &Node<'a>) -> Result<(Point, f64)> {
        let found = find(node, "at").ok_or_else(|| self.error(node, "expected (at x y)"))?;
        match numbers(found)[..] {
            [x, y] => Ok(([x, y], 0.0)),
            [x, y, angle, ..] => Ok(([x, y], angle)),
            _ => Err(self.error(found, "(at …) needs two numbers")),
        }
    }

    fn scalar(&self, node: &Node<'a>, name: &str) -> Result<f64> {
        find(node, name)
            .and_then(|found| numbers(found).first().copied())
            .ok_or_else(|| self.error(node, format!("expected ({name} n)")))
    }

    fn net(&self, node: &Node<'a>) -> Option<String> {
        let found = find(node, "net")?;
        let rest = items(found).get(1..).unwrap_or_default();
        // `(net "GND")` in KiCad 10, `(net 3 "GND")` or `(net 3)` before.
        let named = rest.iter().rev().find_map(Node::as_str);
        let name = match named {
            Some(name) => name.to_owned(),
            None => {
                let number = rest.first().and_then(Node::as_int)?;
                self.numbered.get(&number)?.clone()
            }
        };
        (!name.is_empty()).then_some(name)
    }

    /// A list of points: `(pts (xy x y) … (arc (start …) (mid …) (end …)))`.
    fn points(&self, node: &Node<'a>, place: &Place) -> Result<Vec<Point>> {
        let pts = find(node, "pts").ok_or_else(|| self.error(node, "expected (pts …)"))?;
        let mut out: Vec<Point> = vec![];
        for item in items(pts).iter().skip(1) {
            match head(item) {
                Some("xy") => match numbers(item)[..] {
                    [x, y] => out.push(place.point([x, y])),
                    _ => return Err(self.error(item, "(xy …) needs two numbers")),
                },
                Some("arc") => {
                    let [start, mid, end] =
                        ["start", "mid", "end"].map(|name| self.point(item, name));
                    let arc = geometry::arc_points(
                        place.point(start?),
                        place.point(mid?),
                        place.point(end?),
                    );
                    let skip = usize::from(out.last() == arc.first());
                    out.extend(arc.into_iter().skip(skip).map(geometry::grid));
                }
                _ => return Err(self.error(item, "a point list holds (xy …) and (arc …)")),
            }
        }
        if out.len() > 1 && out.first() == out.last() {
            out.pop();
        }
        Ok(out)
    }

    fn stroke_width(&self, node: &Node<'a>) -> f64 {
        find(node, "stroke")
            .and_then(|stroke| find(stroke, "width"))
            .or_else(|| find(node, "width"))
            .and_then(|w| numbers(w).first().copied())
            .unwrap_or(0.0)
    }

    fn filled(&self, node: &Node<'a>) -> Result<bool> {
        let Some(fill) = find(node, "fill") else {
            return Ok(false);
        };
        match items(fill).get(1).and_then(Node::as_sym) {
            Some("yes" | "solid") => Ok(true),
            Some("no" | "none") | None => Ok(false),
            Some(other) => Err(self.error(fill, format!("a fill of `{other}` is not read"))),
        }
    }

    /// A drawn item, by its kind without the `gr_` or `fp_` before it, with
    /// its layer where it has one. None for hidden text.
    fn drawn(
        &self,
        node: &Node<'a>,
        kind: &str,
        place: &Place,
        variables: &BTreeMap<String, String>,
    ) -> Result<Option<(Option<String>, Drawn)>> {
        let layer = text(node, "layer").map(str::to_owned);
        let width = self.stroke_width(node);
        let fill = self.filled(node)?;
        let shape = match kind {
            "line" => Shape::Line {
                start: place.point(self.point(node, "start")?),
                end: place.point(self.point(node, "end")?),
            },
            "arc" => {
                if find(node, "mid").is_none() {
                    return Err(self.error(
                        node,
                        "an arc written by its centre and angle (KiCad 5) is not read: open and save the board in KiCad 7 or later",
                    ));
                }
                let [start, mid, end] = ["start", "mid", "end"].map(|name| self.point(node, name));
                let (start, mid, end) = (place.point(start?), place.point(mid?), place.point(end?));
                match geometry::circle_through(start, mid, end) {
                    Some((centre, radius)) => Shape::Arc {
                        start,
                        mid,
                        end,
                        centre,
                        radius,
                    },
                    None => Shape::Line { start, end },
                }
            }
            "circle" => {
                let centre = self.point(node, "center")?;
                let edge = self.point(node, "end")?;
                Shape::Circle {
                    centre: place.point(centre),
                    radius: geometry::distance(centre, edge),
                }
            }
            "rect" => {
                if find(node, "radius").is_some_and(|r| numbers(r).first() != Some(&0.0)) {
                    return Err(self.error(node, "a rectangle with rounded corners is not read"));
                }
                let [x0, y0] = self.point(node, "start")?;
                let [x1, y1] = self.point(node, "end")?;
                Shape::Polygon {
                    points: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
                        .into_iter()
                        .map(|p| place.point(p))
                        .collect(),
                }
            }
            "poly" => Shape::Polygon {
                points: self.points(node, place)?,
            },
            "curve" => {
                let points = self.points(node, place)?;
                let points: [Point; 4] = points
                    .try_into()
                    .map_err(|_| self.error(node, "a curve has four control points"))?;
                Shape::Curve { points }
            }
            "text" | "property" => {
                let words = items(node);
                // `(gr_text "…")`, `(fp_text user "…")`, `(property "Name" "…")`.
                let named =
                    kind == "property" || words.get(2).is_some_and(|w| w.as_str().is_some());
                let at_text = if named { 2 } else { 1 };
                let content = words
                    .get(at_text)
                    .and_then(Node::as_atom)
                    .ok_or_else(|| self.error(node, "text with no text"))?;
                let effects = find(node, "effects");
                let hidden = flag(node, "hide") || effects.is_some_and(|e| flag(e, "hide"));
                if hidden || find(node, "at").is_none() {
                    return Ok(None);
                }
                let (at, rotation) = self.at(node)?;
                let font = effects.and_then(|e| find(e, "font"));
                let size = font.and_then(|f| find(f, "size")).map(numbers);
                let (height, width) = match size.as_deref() {
                    Some([h, w, ..]) => (*h, *w),
                    _ => (1.27, 1.27),
                };
                let justify = effects.and_then(|e| find(e, "justify"));
                let said = |word: &str| {
                    justify.is_some_and(|j| items(j).iter().any(|w| w.as_sym() == Some(word)))
                };
                let horizontal = if said("left") {
                    "left"
                } else if said("right") {
                    "right"
                } else {
                    "center"
                };
                let vertical = if said("top") {
                    "top"
                } else if said("bottom") {
                    "bottom"
                } else {
                    "center"
                };
                Shape::Text {
                    text: substitute(content, variables),
                    at: place.point(at),
                    rotation,
                    height,
                    width,
                    thickness: font
                        .and_then(|f| find(f, "thickness"))
                        .and_then(|t| numbers(t).first().copied()),
                    horizontal: horizontal.into(),
                    vertical: vertical.into(),
                    mirror: said("mirror"),
                    bold: font.is_some_and(|f| flag(f, "bold")),
                    italic: font.is_some_and(|f| flag(f, "italic")),
                    face: font.and_then(|f| text(f, "face")).map(str::to_owned),
                }
            }
            other => {
                return Err(self.error(node, format!("a drawn `{other}` is not read")));
            }
        };
        Ok(Some((layer, Drawn { width, fill, shape })))
    }

    fn graphic(
        &self,
        node: &Node<'a>,
        kind: &str,
        place: &Place,
        variables: &BTreeMap<String, String>,
    ) -> Result<Option<Graphic>> {
        let Some((layer, drawn)) = self.drawn(node, kind, place, variables)? else {
            return Ok(None);
        };
        let layer = layer.ok_or_else(|| self.error(node, "a drawn item with no layer"))?;
        Ok(Some(Graphic { layer, drawn }))
    }

    fn embedded(&mut self, node: &Node<'a>) -> Result<()> {
        for file in every(node, "file") {
            let (Some(name), Some(data)) = (text(file, "name"), find(file, "data")) else {
                continue;
            };
            let payload: String = (items(data).iter().skip(1))
                .filter_map(|word| word.atom_text())
                .collect::<Vec<_>>()
                .concat();
            let payload = payload.trim_matches('|');
            let bytes = pcb_sexpr::kicad::decode_embedded_payload(payload.as_bytes())
                .map_err(|error| self.error(file, format!("embedded file {name}: {error}")))?;
            self.models.insert(name.to_owned(), bytes);
        }
        Ok(())
    }

    fn pad(&self, node: &Node<'a>, place: &Place) -> Result<Pad> {
        let words = items(node);
        let number = words.get(1).and_then(Node::as_atom).unwrap_or_default();
        let kind = match words.get(2).and_then(Node::as_sym) {
            Some("smd") => PadKind::Smd,
            Some("thru_hole") => PadKind::ThruHole,
            Some("np_thru_hole") => PadKind::NpThruHole,
            Some("connect") => PadKind::Connect,
            other => return Err(self.error(node, format!("a pad of type {other:?} is not read"))),
        };
        if let Some(stack) = find(node, "padstack") {
            if text(stack, "mode").is_some_and(|mode| mode != "normal") {
                return Err(self.error(
                    stack,
                    "a pad whose copper differs by layer (a padstack) is not read",
                ));
            }
        }
        let (local, rotation) = self.at(node)?;
        let size = match numbers(
            find(node, "size").ok_or_else(|| self.error(node, "expected (size w h)"))?,
        )[..]
        {
            [w, h, ..] => [w, h],
            [d] => [d, d],
            _ => return Err(self.error(node, "(size …) needs a width and a height")),
        };
        let position = place.point(local);
        let ratio = find(node, "roundrect_rratio")
            .and_then(|r| numbers(r).first().copied())
            .unwrap_or(0.0);
        let shape = match words.get(3).and_then(Node::as_sym) {
            Some("circle") => PadShape::Circle,
            Some("rect") => PadShape::Rect,
            Some("oval") => PadShape::Oval,
            Some("roundrect") => match find(node, "chamfer") {
                Some(corners) if items(corners).len() > 1 => PadShape::Chamfered {
                    ratio,
                    chamfer: self.scalar(node, "chamfer_ratio")?,
                    corners: (items(corners).iter().skip(1))
                        .filter_map(|c| c.as_sym().map(str::to_owned))
                        .collect(),
                },
                _ => PadShape::Roundrect { ratio },
            },
            Some("trapezoid") => PadShape::Trapezoid {
                delta: match find(node, "rect_delta").map(numbers).as_deref() {
                    Some([dx, dy, ..]) => [*dx, *dy],
                    _ => [0.0, 0.0],
                },
            },
            Some("custom") => {
                let anchor = find(node, "options")
                    .and_then(|o| text(o, "anchor"))
                    .unwrap_or("circle")
                    .to_owned();
                let frame = Place {
                    at: position,
                    rotation,
                };
                let mut primitives = vec![];
                if let Some(list) = find(node, "primitives") {
                    for primitive in items(list).iter().skip(1) {
                        let kind = head(primitive)
                            .and_then(|h| h.strip_prefix("gr_"))
                            .ok_or_else(|| {
                                self.error(primitive, "a pad primitive is a gr_ shape")
                            })?;
                        if let Some((_, drawn)) =
                            self.drawn(primitive, kind, &frame, &BTreeMap::new())?
                        {
                            primitives.push(drawn);
                        }
                    }
                }
                PadShape::Custom { anchor, primitives }
            }
            other => return Err(self.error(node, format!("a pad of shape {other:?} is not read"))),
        };
        let drill = match find(node, "drill") {
            None => None,
            Some(drill) => {
                let words = items(drill);
                let slot = words.get(1).and_then(Node::as_sym) == Some("oval");
                let size = match numbers(drill)[..] {
                    [d] => [d, d],
                    [w, h, ..] => [w, h],
                    _ => return Err(self.error(drill, "(drill …) needs a diameter")),
                };
                let offset = match find(drill, "offset").map(numbers).as_deref() {
                    Some([x, y, ..]) => [*x, *y],
                    _ => [0.0, 0.0],
                };
                Some((slot, size, offset))
            }
        };
        // The pad's position is its hole's; an offset moves its copper.
        let (at, drill) = match drill {
            None => (position, None),
            Some((_, [0.0, 0.0], _)) => (position, None),
            Some((slot, size, offset)) => {
                let moved = geometry::rotate(offset, rotation);
                (
                    geometry::grid([position[0] + moved[0], position[1] + moved[1]]),
                    Some(Drill {
                        at: position,
                        shape: if slot { "slot" } else { "round" }.into(),
                        size,
                    }),
                )
            }
        };
        let layers = find(node, "layers")
            .map(|l| {
                (items(l).iter().skip(1))
                    .filter_map(Node::as_atom)
                    .flat_map(|name| spelt_out(name, &self.copper))
                    .collect()
            })
            .unwrap_or_default();
        Ok(Pad {
            number: number.to_owned(),
            kind,
            shape,
            at,
            rotation,
            size,
            plated: kind == PadKind::ThruHole && drill.is_some(),
            drill,
            layers,
            net: self.net(node),
            port: None,
            node: None,
        })
    }

    fn model(&self, node: &Node<'a>) -> Result<ModelRef> {
        let file = items(node)
            .get(1)
            .and_then(Node::as_atom)
            .ok_or_else(|| self.error(node, "a model with no file"))?;
        let xyz = |name: &str, default: f64| -> [f64; 3] {
            match find(node, name)
                .and_then(|n| find(n, "xyz"))
                .map(numbers)
                .as_deref()
            {
                Some([x, y, z, ..]) => [*x, *y, *z],
                _ => [default; 3],
            }
        };
        let offset = match find(node, "at") {
            // KiCad 5 placed a model by `at`, in inches.
            Some(_) => xyz("at", 0.0).map(|v| v * 25.4),
            None => xyz("offset", 0.0),
        };
        Ok(ModelRef {
            file: file.to_owned(),
            embedded: file.strip_prefix("kicad-embed://").map(str::to_owned),
            offset,
            scale: xyz("scale", 1.0),
            rotate: xyz("rotate", 0.0),
            hidden: flag(node, "hide"),
        })
    }

    fn footprint(&mut self, node: &Node<'a>) -> Result<Footprint> {
        let library = items(node)
            .get(1)
            .and_then(Node::as_atom)
            .unwrap_or_default()
            .to_owned();
        let side = match text(node, "layer") {
            Some("F.Cu") => Side::Front,
            Some("B.Cu") => Side::Back,
            other => {
                return Err(self.error(node, format!("a footprint on layer {other:?} is not read")))
            }
        };
        // A footprint in its own file has no place: it is at its origin.
        let (at, rotation) = match find(node, "at") {
            Some(_) => self.at(node)?,
            None => ([0.0, 0.0], 0.0),
        };
        let place = Place { at, rotation };
        // Its properties first, for the text that names them.
        let mut properties = BTreeMap::new();
        for property in every(node, "property") {
            let words = items(property);
            if let (Some(name), Some(value)) = (
                words.get(1).and_then(Node::as_atom),
                words.get(2).and_then(Node::as_atom),
            ) {
                properties.insert(name.to_owned(), value.to_owned());
            }
        }
        for text in every(node, "fp_text") {
            let words = items(text);
            let kind = words.get(1).and_then(Node::as_sym);
            if let (Some(kind @ ("reference" | "value")), Some(value)) =
                (kind, words.get(2).and_then(Node::as_atom))
            {
                let name = if kind == "reference" {
                    "Reference"
                } else {
                    "Value"
                };
                properties.insert(name.to_owned(), value.to_owned());
            }
        }
        let mut variables = self.variables.clone();
        for (name, value) in &properties {
            variables.insert(name.to_uppercase(), value.clone());
        }
        variables.insert(
            "LAYER".into(),
            if side == Side::Front { "F.Cu" } else { "B.Cu" }.into(),
        );
        let mut footprint = Footprint {
            reference: properties.get("Reference").cloned().unwrap_or_default(),
            value: properties.get("Value").cloned().unwrap_or_default(),
            library,
            path: properties.get("Path").cloned(),
            instance: None,
            at,
            rotation,
            side,
            attributes: vec![],
            graphics: vec![],
            pads: vec![],
            models: vec![],
        };
        for item in items(node).iter().skip(2) {
            let Some(tag) = head(item) else {
                // `locked` or `placed`, bare, in older files.
                continue;
            };
            match tag {
                "layer" | "at" => {}
                "property" => {
                    footprint
                        .graphics
                        .extend(self.graphic(item, "property", &place, &variables)?);
                }
                "attr" => {
                    footprint.attributes = (items(item).iter().skip(1))
                        .filter_map(|w| w.as_sym().map(str::to_owned))
                        .collect();
                }
                "pad" => footprint.pads.push(self.pad(item, &place)?),
                "model" => footprint.models.push(self.model(item)?),
                "embedded_files" => self.embedded(item)?,
                _ if FOOTPRINT_PASSED.contains(&tag) => {}
                _ => match tag.strip_prefix("fp_") {
                    Some(kind) if kind != "text_box" => {
                        footprint
                            .graphics
                            .extend(self.graphic(item, kind, &place, &variables)?);
                    }
                    _ => {
                        return Err(self.error(
                            item,
                            format!("`{tag}` in footprint {} is not read", footprint.reference),
                        ))
                    }
                },
            }
        }
        Ok(footprint)
    }

    fn track(&self, node: &Node<'a>, arc: bool) -> Result<Track> {
        let layer = text(node, "layer")
            .ok_or_else(|| self.error(node, "a track with no layer"))?
            .to_owned();
        let width = self.scalar(node, "width")?;
        let (start, end) = (self.point(node, "start")?, self.point(node, "end")?);
        let shape = if arc {
            let mid = self.point(node, "mid")?;
            match geometry::circle_through(start, mid, end) {
                Some((centre, radius)) => Shape::Arc {
                    start,
                    mid,
                    end,
                    centre,
                    radius,
                },
                None => Shape::Line { start, end },
            }
        } else {
            Shape::Line { start, end }
        };
        Ok(Track {
            layer,
            width,
            net: self.net(node),
            shape,
        })
    }

    fn via(&self, node: &Node<'a>) -> Result<Via> {
        if let Some(stack) = find(node, "padstack") {
            if text(stack, "mode").is_some_and(|mode| mode != "normal") {
                return Err(self.error(stack, "a via whose size differs by layer is not read"));
            }
        }
        let kind = (items(node).iter().skip(1))
            .find_map(|w| {
                w.as_sym()
                    .filter(|s| matches!(*s, "blind" | "buried" | "micro"))
            })
            .unwrap_or("through");
        let named: Vec<String> = find(node, "layers")
            .map(|l| {
                (items(l).iter().skip(1))
                    .filter_map(Node::as_atom)
                    .flat_map(|name| spelt_out(name, &self.copper))
                    .collect()
            })
            .unwrap_or_default();
        let order = |name: &String| self.copper.iter().position(|c| c == name);
        let spans: Vec<usize> = named.iter().filter_map(order).collect();
        let (Some(first), Some(last)) = (spans.iter().min(), spans.iter().max()) else {
            return Err(self.error(node, "a via on no copper layer of this board"));
        };
        Ok(Via {
            at: self.at(node)?.0,
            diameter: self.scalar(node, "size")?,
            drill: self.scalar(node, "drill")?,
            layers: [self.copper[*first].clone(), self.copper[*last].clone()],
            kind: kind.into(),
            net: self.net(node),
        })
    }

    fn zone(&self, node: &Node<'a>) -> Result<Zone> {
        if let Some(hatched) = find(node, "fill_segments") {
            return Err(self.error(hatched, "a zone filled with segments (KiCad 5) is not read"));
        }
        let layers: Vec<String> = match (text(node, "layer"), find(node, "layers")) {
            (Some(layer), _) => spelt_out(layer, &self.copper),
            (None, Some(list)) => (items(list).iter().skip(1))
                .filter_map(Node::as_atom)
                .flat_map(|name| spelt_out(name, &self.copper))
                .collect(),
            (None, None) => return Err(self.error(node, "a zone on no layer")),
        };
        let net = text(node, "net_name")
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .or_else(|| self.net(node));
        let mut outline = vec![];
        for polygon in every(node, "polygon") {
            outline.push(self.points(polygon, &Place::BOARD)?);
        }
        let mut fills = vec![];
        for filled in every(node, "filled_polygon") {
            let layer = match text(filled, "layer") {
                Some(layer) => layer.to_owned(),
                None if layers.len() == 1 => layers[0].clone(),
                None => {
                    return Err(self.error(filled, "a fill of a zone on several layers names none"))
                }
            };
            fills.push(Fill {
                layer,
                points: self.points(filled, &Place::BOARD)?,
            });
        }
        Ok(Zone {
            name: text(node, "name").map(str::to_owned),
            net,
            layers,
            outline,
            fills,
            keepout: find(node, "keepout").is_some(),
        })
    }
}

/// Read a board file against the design: `file` names it, `source` is what
/// it holds, `nodes` are the design's, and `board` is the instance it lays out.
pub fn read(
    file: &str,
    source: &str,
    design: &Design,
    nodes: &[pf_ir::Node],
    board: &str,
) -> Result<BoardLayout> {
    let arena = Arena::new();
    let root = arena.parse(source).map_err(|error| LayoutError {
        line: 0,
        message: format!("not an s-expression: {error}"),
    })?;
    let mut reader = Reader {
        source,
        numbered: HashMap::new(),
        copper: vec![],
        variables: BTreeMap::new(),
        models: BTreeMap::new(),
    };
    if head(root) != Some("kicad_pcb") {
        return Err(reader.error(root, "not a KiCad board: it does not begin with (kicad_pcb"));
    }
    // What later items refer to: layers, numbered nets, the board's
    // variables.
    let mut layers = vec![];
    for item in items(root).iter().skip(1) {
        match head(item) {
            Some("layers") => {
                for layer in items(item).iter().skip(1) {
                    let words = items(layer);
                    let Some(name) = words.get(1).and_then(Node::as_atom) else {
                        return Err(reader.error(layer, "a layer with no name"));
                    };
                    let (kind, side) = classify(name);
                    layers.push(Layer {
                        name: name.to_owned(),
                        kind: kind.into(),
                        side: side.into(),
                        user: words.get(3).and_then(Node::as_atom).map(str::to_owned),
                    });
                }
            }
            Some("net") => {
                let words = items(item);
                if let (Some(n), Some(name)) = (
                    words.get(1).and_then(Node::as_int),
                    words.get(2).and_then(Node::as_atom),
                ) {
                    reader.numbered.insert(n, name.to_owned());
                }
            }
            Some("property") => {
                let words = items(item);
                if let (Some(name), Some(value)) = (
                    words.get(1).and_then(Node::as_atom),
                    words.get(2).and_then(Node::as_atom),
                ) {
                    reader
                        .variables
                        .insert(name.to_uppercase(), value.to_owned());
                }
            }
            Some("title_block") => {
                for entry in items(item).iter().skip(1) {
                    let words = items(entry);
                    let value = words.last().and_then(Node::as_atom).unwrap_or_default();
                    let name = match head(entry) {
                        Some("title") => "TITLE".to_owned(),
                        Some("date") => "ISSUE_DATE".to_owned(),
                        Some("rev") => "REVISION".to_owned(),
                        Some("company") => "COMPANY".to_owned(),
                        Some("comment") => format!(
                            "COMMENT{}",
                            words.get(1).and_then(Node::as_int).unwrap_or(0)
                        ),
                        _ => continue,
                    };
                    reader.variables.insert(name, value.to_owned());
                }
            }
            _ => {}
        }
    }
    let inner = |name: &str| {
        (name.strip_prefix("In").and_then(|n| n.strip_suffix(".Cu")))
            .and_then(|n| n.parse::<usize>().ok())
    };
    let mut copper: Vec<&Layer> = layers.iter().filter(|l| l.kind == "copper").collect();
    copper.sort_by_key(|l| match l.name.as_str() {
        "F.Cu" => 0,
        "B.Cu" => usize::MAX,
        name => inner(name).unwrap_or(usize::MAX - 1),
    });
    reader.copper = copper.iter().map(|l| l.name.clone()).collect();
    if reader.copper.is_empty() {
        return Err(reader.error(root, "the board declares no copper layer"));
    }
    let variables = reader.variables.clone();

    let mut layout = BoardLayout {
        assembly: board.to_owned(),
        file: file.to_owned(),
        thickness: 1.6,
        layers,
        copper: reader.copper.clone(),
        stackup: vec![],
        outline: vec![],
        unclosed: vec![],
        footprints: vec![],
        tracks: vec![],
        vias: vec![],
        zones: vec![],
        graphics: vec![],
        nets: vec![],
        ratsnest: vec![],
        shorts: vec![],
        unplaced: vec![],
        absent: vec![],
        models: BTreeMap::new(),
    };
    for item in items(root).iter().skip(1) {
        let Some(tag) = head(item) else {
            return Err(reader.error(item, "expected a list"));
        };
        match tag {
            "layers" | "net" | "property" | "title_block" => {}
            "general" => {
                if let Some(thickness) =
                    find(item, "thickness").and_then(|t| numbers(t).first().copied())
                {
                    layout.thickness = thickness;
                }
            }
            "setup" => {
                if let Some(stack) = find(item, "stackup") {
                    for layer in every(stack, "layer") {
                        let Some(name) = items(layer).get(1).and_then(Node::as_atom) else {
                            continue;
                        };
                        layout.stackup.push(Stacked {
                            name: name.to_owned(),
                            kind: text(layer, "type").unwrap_or_default().to_owned(),
                            thickness: find(layer, "thickness")
                                .and_then(|t| numbers(t).first().copied()),
                            material: text(layer, "material").map(str::to_owned),
                            color: text(layer, "color").map(str::to_owned),
                        });
                    }
                }
            }
            "embedded_files" => reader.embedded(item)?,
            "footprint" | "module" => {
                let footprint = reader.footprint(item)?;
                layout.footprints.push(footprint);
            }
            "segment" => layout.tracks.push(reader.track(item, false)?),
            "arc" => layout.tracks.push(reader.track(item, true)?),
            "via" => layout.vias.push(reader.via(item)?),
            "zone" => layout.zones.push(reader.zone(item)?),
            _ if BOARD_PASSED.contains(&tag) => {}
            _ => match tag.strip_prefix("gr_") {
                Some(kind) if kind != "text_box" => {
                    layout.graphics.extend(reader.graphic(
                        item,
                        kind,
                        &Place::BOARD,
                        &variables,
                    )?);
                }
                _ => return Err(reader.error(item, format!("`{tag}` is not read"))),
            },
        }
    }
    layout.models = std::mem::take(&mut reader.models);
    outline(&mut layout);
    resolve(&mut layout, design, nodes, board);
    let joined = crate::copper::connect(&layout);
    layout.ratsnest = joined.ratsnest;
    layout.shorts = joined.shorts;
    Ok(layout)
}

/// The layers a footprint file is read against: a two-layer board's.
const FOOTPRINT_LAYERS: [&str; 15] = [
    "F.Cu",
    "B.Cu",
    "F.Adhes",
    "B.Adhes",
    "F.Paste",
    "B.Paste",
    "F.SilkS",
    "B.SilkS",
    "F.Mask",
    "B.Mask",
    "Edge.Cuts",
    "F.CrtYd",
    "B.CrtYd",
    "F.Fab",
    "B.Fab",
];

/// Read a footprint file (`.kicad_mod`) as a layout of that one part, so it
/// is drawn and seen in 3D as a board's part is: at the origin, on the front
/// of a two-layer board with no outline, its pads on no node, and the STEP
/// models it embeds. `file` names it; the layout's assembly is the
/// footprint's own name.
pub fn footprint(file: &str, source: &str) -> Result<BoardLayout> {
    let arena = Arena::new();
    let root = arena.parse(source).map_err(|error| LayoutError {
        line: 0,
        message: format!("not an s-expression: {error}"),
    })?;
    let copper = vec!["F.Cu".to_owned(), "B.Cu".to_owned()];
    let mut reader = Reader {
        source,
        numbered: HashMap::new(),
        copper: copper.clone(),
        variables: BTreeMap::new(),
        models: BTreeMap::new(),
    };
    if !matches!(head(root), Some("footprint" | "module")) {
        return Err(reader.error(
            root,
            "not a KiCad footprint: it does not begin with (footprint",
        ));
    }
    let part = reader.footprint(root)?;
    let layers = (FOOTPRINT_LAYERS.iter())
        .map(|name| {
            let (kind, side) = classify(name);
            Layer {
                name: (*name).to_owned(),
                kind: kind.into(),
                side: side.into(),
                user: None,
            }
        })
        .collect();
    let mut layout = BoardLayout {
        assembly: part.library.clone(),
        file: file.to_owned(),
        thickness: 1.6,
        layers,
        copper,
        stackup: vec![],
        outline: vec![],
        unclosed: vec![],
        footprints: vec![part],
        tracks: vec![],
        vias: vec![],
        zones: vec![],
        graphics: vec![],
        nets: vec![],
        ratsnest: vec![],
        shorts: vec![],
        unplaced: vec![],
        absent: vec![],
        models: std::mem::take(&mut reader.models),
    };
    outline(&mut layout);
    Ok(layout)
}

/// How far apart two ends of the board's edge may be and still meet:
/// KiCad's own tolerance for chaining an outline.
const CHAINING: f64 = 0.02;

/// Chain the board's edge into closed loops, and say where it is open.
fn outline(layout: &mut BoardLayout) {
    let edges = (layout.graphics.iter())
        .chain(layout.footprints.iter().flat_map(|f| &f.graphics))
        .filter(|g| g.layer == "Edge.Cuts");
    let mut rings: Vec<Vec<Point>> = vec![];
    let mut open: Vec<Vec<Point>> = vec![];
    for edge in edges {
        let (points, closed) = geometry::path(&edge.drawn.shape);
        if points.len() < 2 {
            continue;
        }
        if closed {
            rings.push(points);
        } else {
            open.push(points);
        }
    }
    // Join open pieces end to end, turning one round where it meets the
    // other by its end, until each closes or cannot grow at either end.
    while let Some(mut chain) = open.pop() {
        let mut turned = false;
        loop {
            let (first, last) = (chain[0], chain[chain.len() - 1]);
            if chain.len() > 2 && geometry::distance(first, last) <= CHAINING {
                chain.pop();
                rings.push(std::mem::take(&mut chain));
                break;
            }
            let next = open.iter().position(|piece| {
                let (a, b) = (piece[0], piece[piece.len() - 1]);
                geometry::distance(last, a) <= CHAINING || geometry::distance(last, b) <= CHAINING
            });
            let Some(next) = next else {
                if !turned {
                    // Grow from the other end too.
                    turned = true;
                    chain.reverse();
                    continue;
                }
                layout.unclosed.push(last);
                layout.unclosed.push(first);
                break;
            };
            let mut piece = open.swap_remove(next);
            if geometry::distance(last, piece[0]) > CHAINING {
                piece.reverse();
            }
            chain.extend(piece.into_iter().skip(1));
        }
    }
    // An edge that does not close leaves the board's shape unknown: the
    // loops that do close may be holes of a board that is not there.
    if !layout.unclosed.is_empty() {
        return;
    }
    let on_grid = |ring: Vec<Point>| ring.into_iter().map(geometry::grid).collect();
    for region in pf_scene::regions(&rings) {
        layout.outline.push(Contour {
            points: on_grid(region.outer),
            hole: false,
        });
        for hole in region.holes {
            layout.outline.push(Contour {
                points: on_grid(hole),
                hole: true,
            });
        }
    }
}

/// Match footprints to instances, pads to ports and nets to nodes, and say
/// what the layout leaves out or names in vain.
fn resolve(layout: &mut BoardLayout, design: &Design, nodes: &[pf_ir::Node], board: &str) {
    let ports: HashMap<(&str, &str), &str> = (design.ports.iter())
        .map(|p| ((p.instance.as_str(), p.name.as_str()), p.id.as_str()))
        .collect();
    let node_of: HashMap<&str, &str> = (nodes.iter())
        .flat_map(|node| node.ports.iter().map(|p| (p.as_str(), node.id.as_str())))
        .collect();
    let mut placed = BTreeSet::new();
    for footprint in &mut layout.footprints {
        let Some(path) = &footprint.path else {
            continue;
        };
        match crate::instance_at(design, board, path) {
            Some(instance) => {
                footprint.instance = Some(instance.path.clone());
                placed.insert(instance.path.clone());
                for pad in &mut footprint.pads {
                    if let Some(port) = ports.get(&(instance.path.as_str(), pad.number.as_str())) {
                        pad.port = Some((*port).to_owned());
                        pad.node = node_of.get(port).map(|n| (*n).to_owned());
                    }
                }
            }
            None => layout.absent.push(format!(
                "footprint {} is placed for {path}, and {board} has no instance there in this build",
                footprint.reference
            )),
        }
    }
    // A part of the board is a component below it that no assembly between
    // claims.
    let index = design.index();
    let nested = |path: &str| {
        let mut at = index.instance(path).and_then(|i| i.parent.as_deref());
        while let Some(parent) = at.filter(|p| *p != board) {
            if index
                .instance(parent)
                .is_some_and(|i| i.aspects.contains_key("assembly"))
            {
                return true;
            }
            at = index.instance(parent).and_then(|i| i.parent.as_deref());
        }
        false
    };
    layout.unplaced = (design.instances.iter())
        .filter(|i| i.kind == InstanceKind::Component && i.path != board && within(&i.path, board))
        .filter(|i| !placed.iter().any(|p| within(&i.path, p)) && !nested(&i.path))
        .map(|i| i.path.clone())
        .collect();
    layout.unplaced.sort();
    // Each KiCad net is the node its pads' ports are on, when they agree.
    let mut on: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let names = (layout.tracks.iter().map(|t| &t.net))
        .chain(layout.vias.iter().map(|v| &v.net))
        .chain(layout.zones.iter().map(|z| &z.net))
        .flatten();
    for name in names {
        on.entry(name.as_str()).or_default();
    }
    for pad in layout.footprints.iter().flat_map(|f| &f.pads) {
        if let Some(net) = &pad.net {
            let nodes = on.entry(net.as_str()).or_default();
            nodes.extend(pad.node.as_deref());
        }
    }
    layout.nets = on
        .into_iter()
        .map(|(name, nodes)| BoardNet {
            name: name.to_owned(),
            node: (nodes.len() == 1).then(|| nodes.into_iter().next().unwrap().to_owned()),
        })
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_footprint_file_is_read_as_one_part_with_its_model() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../libraries/hardware/footprints/SOT-23.kicad_mod"
        );
        let source = std::fs::read_to_string(file).unwrap();
        let layout = footprint("@hardware/footprints/SOT-23.kicad_mod", &source).unwrap();
        assert_eq!(layout.assembly, "SOT-23");
        let [part] = &layout.footprints[..] else {
            panic!("one footprint")
        };
        assert_eq!((part.at, part.side), ([0.0, 0.0], Side::Front));
        let pads: Vec<_> = part.pads.iter().map(|p| p.number.as_str()).collect();
        assert_eq!(pads, ["1", "2", "3"]);
        assert_eq!(part.models[0].embedded.as_deref(), Some("SOT-23.step"));
        assert!(layout.models.contains_key("SOT-23.step"));

        let scene = crate::scene::part(&layout);
        assert!(scene.notes.is_empty(), "{:?}", scene.notes);
        assert!(scene
            .items
            .iter()
            .any(|item| item.kind == pf_scene::ItemKind::Part));
        assert!(!scene
            .items
            .iter()
            .any(|item| item.kind == pf_scene::ItemKind::Body));

        // The same model alone, as a part's solid is seen: one part, in its
        // own frame.
        let alone = pf_scene::alone("SOT-23.step", &layout.models["SOT-23.step"]).unwrap();
        assert_eq!(alone.items.len(), 1);
        assert_eq!(alone.items[0].kind, pf_scene::ItemKind::Part);
        assert!(alone.bounds[1][0] > alone.bounds[0][0]);
    }

    #[test]
    fn a_board_file_is_not_a_footprint() {
        let error = footprint("x.kicad_mod", "(kicad_pcb (version 1))").unwrap_err();
        assert!(error.message.contains("not a KiCad footprint"), "{error}");
    }

    #[test]
    fn variables_are_filled_and_unknown_ones_kept() {
        let mut variables = BTreeMap::new();
        variables.insert("REFERENCE".to_owned(), "U1".to_owned());
        assert_eq!(substitute("${REFERENCE}-${reference}", &variables), "U1-U1");
        assert_eq!(substitute("${NOPE} ${", &variables), "${NOPE} ${");
    }

    #[test]
    fn wildcards_spell_out_the_copper_of_this_board() {
        let copper = vec!["F.Cu".to_owned(), "In1.Cu".to_owned(), "B.Cu".to_owned()];
        assert_eq!(spelt_out("*.Cu", &copper), copper);
        assert_eq!(spelt_out("*.Mask", &copper), ["F.Mask", "B.Mask"]);
        assert_eq!(classify("In1.Cu"), ("copper", "inner"));
        assert_eq!(classify("B.SilkS"), ("silkscreen", "back"));
    }
}
