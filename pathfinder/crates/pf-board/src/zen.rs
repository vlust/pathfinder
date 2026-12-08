//! The Zener package of a board: what `pcb` reads.
//!
//! [`package`] writes it from an evaluated design and a board in it, as
//! text by path in the package, the same text for the same design:
//!
//! - `pcb.toml`: the workspace and its one board;
//! - `<board>.zen`: the board's sheet as Zener, a header that says which
//!   sheet it comes from and that it is not edited, the modules it uses,
//!   its nets, one call per part in the order the sheet makes them, and
//!   `Board(...)` last;
//! - a `.zen` per module sheet on the board, loaded with
//!   `Module("./<sheet>.zen")` and instantiated with `name=` and each io
//!   bound: its io as `io(Net)`, then its nets and its parts. Instances of
//!   one sheet that come out the same share the file. Where config makes
//!   them differ, the first in sheet order is `<sheet>.zen` and the others
//!   `<sheet>_2.zen`, `<sheet>_3.zen`, in sheet order;
//! - `footprints/<file>.kicad_mod`: each footprint file a part names,
//!   copied as the caller reads it;
//! - `symbols.kicad_symdir/<file>.kicad_sym`: each KiCad symbol file a
//!   part is drawn with, and each file a symbol there extends, copied as
//!   the caller reads them. KiCad's split libraries keep one symbol a file
//!   and find the one a symbol extends in the file of that name beside it,
//!   and Zener finds it so only in a directory named `.kicad_symdir`;
//! - `.gitignore`: what `pcb` and KiCad write beside the layout and write
//!   again on every run, which nobody commits.
//!
//! # Nets
//!
//! A Zener net is one node of the board: the ports one piece of copper
//! joins. Several Pathfinder nets may be one node, where a module's net
//! names two of its io; a component's own nets join nothing here, because
//! each port is a pad of its own and only the board's nets decide what a
//! pad is on. A node is declared in the module that is the nearest common
//! ancestor of everywhere it is used, and passed down through io.
//!
//! Its name is what that module's sheet calls it: the module's io on it, on
//! the board itself, else the module's own net on it. Zener refuses a dot,
//! `@`, whitespace and anything outside ASCII in a net name, so each is
//! written `_` (`spi.cs` is `spi_cs`), and a name already taken in the file
//! gets `_2`, `_3`, so two nodes never become one net. A port marked
//! `NotConnected()` is passed `NotConnected()`.
//!
//! # Parts
//!
//! A part with a footprint file becomes `Component(...)`: the footprint
//! copied into `footprints/`, `pin_defs` from its type's port table (each
//! pin's parameter, else its marking, on the pad of its marking), and
//! `part=Part(...)` where its `part` aspect states an mpn and a
//! manufacturer. A part its type draws with a KiCad symbol
//! (`KicadSymbol(...)`) passes the same file as
//! `symbol=Symbol(library="symbols.kicad_symdir", name=...)`, the library
//! directory and the symbol, or the file in it,
//! `"./symbols.kicad_symdir/<file>"`, where the file is named other than
//! the symbol. `pin_defs` still says which pad each pin is on;
//! the symbol draws them, and its pin numbers are those pads. A part made by a generic becomes a call of that module,
//! its arguments, then its io bound, cast where the generic says so. An
//! argument is written as Zener takes it: a quantity as its number and
//! Zener's spelling of its unit, `value="14.7kOhm 1%"` for `kohm(14.7)`
//! and `percent(1)`; a choice as its text, `package="0603"`; a test
//! point's shape as the footprint Zener names, `variant="Pad_D1.5mm"`.
//!
//! # What stops it
//!
//! Nothing is skipped: what cannot be written is an error that names the
//! instance. A name Zener cannot take (a dot, `@`, whitespace or anything
//! outside ASCII), a part with no footprint, a pin its footprint has no pad
//! for or its generic no io for, two symbol files of one name, a symbol
//! file that cannot be read, two pins on one io of a generic on two
//! nets, a port outside the electrical domain, a board inside the board,
//! a board that states no layers, and an argument Zener takes as no value
//! (a quantity in a unit no generic takes, such as `bar`).
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;

use pf_ir::{within, Design, Instance, InstanceKind, Port};

use crate::nets::Joins;
use serde_json::Value;

use crate::{board_name, Footprint, Generic};

/// A package's files: text by path within the package.
pub type Files = BTreeMap<String, String>;

/// Why a board cannot be written as Zener, and at which instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZenError {
    /// The instance's path.
    pub at: String,
    pub message: String,
}

impl ZenError {
    fn new(at: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            at: at.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ZenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.at, self.message)
    }
}

impl std::error::Error for ZenError {}

/// Every board of a design, by path: each module whose `assembly` aspect
/// says `board`.
pub fn boards(design: &Design) -> Vec<&Instance> {
    (design.instances.iter())
        .filter(|i| i.kind == InstanceKind::Module && assembly_kind(i) == Some("board"))
        .collect()
}

fn assembly_kind(instance: &Instance) -> Option<&str> {
    instance.aspects.get("assembly")?.get("kind")?.as_str()
}

/// The aspect `NotConnected()` records a component's open ports under.
const NOT_CONNECTED: &str = "pf.not_connected";

/// The widest line `pcb fmt` leaves on one line.
const WIDTH: usize = 120;

/// The Zener package of the board at `board`. `order` is every instance's
/// path and every net's id in the order the sheets made them
/// (`pf_eval::Evaluation::order`); one missing from it comes after, by
/// path or id. `footprint` reads the
/// file a `footprint` aspect or a symbol names, as `load()` names it, so
/// this crate touches no file system.
pub fn package(
    design: &Design,
    board: &str,
    order: &[String],
    footprint: &dyn Fn(&str) -> Result<String, String>,
) -> Result<Files, ZenError> {
    let mut emitter = Emitter::new(design, board, order, footprint)?;
    let layers = emitter.layers()?;
    let stem = emitter.stem.clone();
    let sheet = emitter.sheet(emitter.board);
    let (mut text, _) = emitter.module(emitter.board, true)?;
    text.push_str(&format!(
        "\nBoard(name={}, layers={layers}, path=\"layout\")\n",
        quote(&stem)
    ));
    let mut files = std::mem::take(&mut emitter.files);
    files.insert(format!("{stem}.zen"), text);
    for (file, text) in emitter.modules {
        files.insert(file, text);
    }
    files.insert(
        "pcb.toml".into(),
        format!(
            "{}\n[workspace]\npcb-version = \"0.4\"\n\n[board]\nname = \"{stem}\"\npath = \"{stem}.zen\"\n",
            header(&sheet)
        ),
    );
    files.insert(".gitignore".into(), GITIGNORE.into());
    Ok(files)
}

/// What `pcb layout` and KiCad write beside the board and write again on
/// every run: the netlist and log of the last run, the footprint table
/// into `.pcb/`, the snapshot `pcb` compares against, KiCad's local view
/// settings, locks and backups. The board and its project file stay.
const GITIGNORE: &str = "\
# Generated by `pf zen`: what `pcb` and KiCad write again on every run.
.pcb/
layout/default.net
layout/layout.log
layout/fp-lib-table
layout/snapshot.layout.json
layout/fp-info-cache
layout/*.kicad_prl
layout/*.lck
layout/*-backups/
layout/_autosave-*
";

fn header(sheet: &str) -> String {
    format!("# Generated by `pf zen` from {sheet}. Do not edit: change the sheet and run `pf zen` again.")
}

/// One node of the board's copper: the Pathfinder nets it is, and the
/// module it is declared in.
struct Node {
    nets: Vec<String>,
    home: String,
}

/// A value in a call: a literal as written, a node by index, a node cast
/// to a net type, an open pin, a call, or a dictionary.
enum Expr {
    Lit(String),
    Node(usize),
    Cast(String, usize),
    Open,
    Call(String, Vec<(Option<String>, Expr)>),
    Dict(Vec<(String, Expr)>),
}

impl Expr {
    fn nodes(&self, out: &mut Vec<usize>) {
        match self {
            Expr::Node(node) | Expr::Cast(_, node) => out.push(*node),
            Expr::Call(_, args) => args.iter().for_each(|(_, e)| e.nodes(out)),
            Expr::Dict(items) => items.iter().for_each(|(_, e)| e.nodes(out)),
            Expr::Lit(_) | Expr::Open => {}
        }
    }

    fn flat(&self, vars: &HashMap<usize, String>) -> String {
        match self {
            Expr::Lit(text) => text.clone(),
            Expr::Node(node) => vars[node].clone(),
            Expr::Cast(ty, node) => format!("{ty}({})", vars[node]),
            Expr::Open => "NotConnected()".into(),
            Expr::Call(callee, args) => {
                let args: Vec<String> = (args.iter())
                    .map(|(key, value)| match key {
                        Some(key) => format!("{key}={}", value.flat(vars)),
                        None => value.flat(vars),
                    })
                    .collect();
                format!("{callee}({})", args.join(", "))
            }
            Expr::Dict(items) => {
                let items: Vec<String> = (items.iter())
                    .map(|(key, value)| format!("{key}: {}", value.flat(vars)))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }
        }
    }

    /// As `pcb fmt` leaves it: on one line where it fits, else one
    /// argument or item a line with a trailing comma, which the formatter
    /// keeps as it is.
    fn render(
        &self,
        out: &mut String,
        indent: usize,
        prefix: &str,
        suffix: &str,
        vars: &HashMap<usize, String>,
    ) {
        let pad = " ".repeat(indent);
        let one = format!("{pad}{prefix}{}{suffix}", self.flat(vars));
        match self {
            Expr::Call(callee, args) if one.chars().count() > WIDTH => {
                out.push_str(&format!("{pad}{prefix}{callee}(\n"));
                for (key, value) in args {
                    let key = key.as_ref().map_or(String::new(), |key| format!("{key}="));
                    value.render(out, indent + 4, &key, ",", vars);
                }
                out.push_str(&format!("{pad}){suffix}\n"));
            }
            Expr::Dict(items) if one.chars().count() > WIDTH => {
                out.push_str(&format!("{pad}{prefix}{{\n"));
                for (key, value) in items {
                    value.render(out, indent + 4, &format!("{key}: "), ",", vars);
                }
                out.push_str(&format!("{pad}}}{suffix}\n"));
            }
            _ => {
                out.push_str(&one);
                out.push('\n');
            }
        }
    }
}

/// Names taken in one `.zen` file, so a generated one never shadows a
/// builtin or another.
struct Scope(HashSet<String>);

impl Scope {
    fn new() -> Self {
        Self(RESERVED.iter().map(|name| (*name).to_owned()).collect())
    }

    /// `base`, or `base_2`, `base_3` where it is taken, now taken.
    fn take(&mut self, base: &str) -> String {
        let mut name = base.to_owned();
        let mut n = 1;
        while self.0.contains(&name) {
            n += 1;
            name = format!("{base}_{n}");
        }
        self.0.insert(name.clone());
        name
    }
}

/// Starlark's keywords and builtins, and the names Zener gives every file.
const RESERVED: &[&str] = &[
    "and",
    "as",
    "assert",
    "async",
    "await",
    "break",
    "class",
    "continue",
    "def",
    "del",
    "elif",
    "else",
    "except",
    "finally",
    "for",
    "from",
    "global",
    "if",
    "import",
    "in",
    "is",
    "lambda",
    "load",
    "nonlocal",
    "not",
    "or",
    "pass",
    "raise",
    "return",
    "try",
    "while",
    "with",
    "yield",
    "True",
    "False",
    "None",
    "all",
    "any",
    "bool",
    "dict",
    "dir",
    "enumerate",
    "fail",
    "float",
    "getattr",
    "hasattr",
    "hash",
    "int",
    "len",
    "list",
    "max",
    "min",
    "print",
    "range",
    "repr",
    "reversed",
    "sorted",
    "str",
    "tuple",
    "type",
    "zip",
    "struct",
    "builtin",
    "Board",
    "Component",
    "File",
    "Ground",
    "Layout",
    "Module",
    "Net",
    "NotConnected",
    "Part",
    "Path",
    "Power",
    "Project",
    "Simulation",
    "SpiceModel",
    "Symbol",
    "check",
    "config",
    "enum",
    "error",
    "field",
    "input",
    "interface",
    "io",
    "output",
    "warn",
];

/// Whether Zener takes `name` for an instance or a net: not empty, and no
/// dot, `@`, whitespace or anything outside ASCII.
fn zener_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|c| {
            c.is_ascii()
                && !c.is_ascii_whitespace()
                && !c.is_ascii_control()
                && c != '.'
                && c != '@'
        })
}

/// A Pathfinder name as a Zener net name: each character Zener refuses
/// written `_`.
fn net_name(name: &str) -> String {
    let name: String = (name.chars())
        .map(|c| if zener_name(&c.to_string()) { c } else { '_' })
        .collect();
    if name.is_empty() {
        "net".into()
    } else {
        name
    }
}

/// A name as a Starlark identifier: anything but a letter, a digit or `_`
/// written `_`, and `n` before a leading digit.
fn ident(name: &str) -> String {
    let mut out: String = (name.chars())
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, 'n');
    }
    out
}

fn is_ident(name: &str) -> bool {
    ident(name) == name && !RESERVED.contains(&name)
}

/// A file's stem as a module's constructor: `power-supply_2` is
/// `PowerSupply2`.
fn constructor(stem: &str) -> String {
    let mut out = String::new();
    for word in stem.split(|c: char| !c.is_ascii_alphanumeric()) {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars);
        }
    }
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, 'M');
    }
    out
}

/// A string literal as `pcb fmt` writes it: in double quotes, unless the
/// text has a double quote and no single one.
fn quote(text: &str) -> String {
    let mark = if text.contains('"') && !text.contains('\'') {
        '\''
    } else {
        '"'
    };
    let mut out = String::from(mark);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == mark => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push(mark);
    out
}

/// A generic's argument as Zener takes it: a string, a number or a bool as
/// it is; a quantity as its number and Zener's spelling of its unit, with
/// its tolerance after it, `"14.7kOhm 1%"`; a test point's shape as the
/// footprint Zener names for it, `"Pad_D1.5mm"`.
fn literal(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(quote(text)),
        Value::Bool(true) => Some("True".into()),
        Value::Bool(false) => Some("False".into()),
        Value::Number(number) => Some(number.to_string()),
        Value::Object(_) => quantity(value)
            .or_else(|| test_point(value))
            .map(|text| quote(&text)),
        _ => None,
    }
}

/// Each unit a quantity is recorded in that Zener takes, and how Zener
/// spells it. A unit not here is one no generic takes.
const ZENER_UNITS: &[(&str, &str)] = &[
    ("mΩ", "mOhm"),
    ("Ω", "Ohm"),
    ("kΩ", "kOhm"),
    ("MΩ", "MOhm"),
    ("pF", "pF"),
    ("nF", "nF"),
    ("µF", "uF"),
    ("nH", "nH"),
    ("µH", "uH"),
    ("mH", "mH"),
    ("mV", "mV"),
    ("V", "V"),
    ("kV", "kV"),
    ("µA", "uA"),
    ("mA", "mA"),
    ("A", "A"),
    ("mW", "mW"),
    ("W", "W"),
    ("Hz", "Hz"),
    ("kHz", "kHz"),
    ("MHz", "MHz"),
    ("GHz", "GHz"),
    ("mm", "mm"),
    ("%", "%"),
];

/// A number as the shortest text that reads back as it: `100`, `14.7`.
fn number(value: &Value) -> Option<String> {
    let number = value.as_number()?;
    Some(match number.as_i64() {
        Some(whole) => whole.to_string(),
        None => format!("{}", number.as_f64()?),
    })
}

/// A quantity, `{"value": 14.7, "unit": "kΩ"}`, as Zener takes it:
/// `14.7kOhm`, and `14.7kOhm 1%` with a tolerance. None for anything else,
/// and for a unit Zener does not take.
fn quantity(value: &Value) -> Option<String> {
    let object = value.as_object()?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "value" | "unit" | "tolerance"))
    {
        return None;
    }
    let unit = object.get("unit")?.as_str()?;
    let (_, zener) = ZENER_UNITS.iter().find(|(recorded, _)| *recorded == unit)?;
    let mut text = format!("{}{zener}", number(object.get("value")?)?);
    if let Some(tolerance) = object.get("tolerance") {
        if tolerance.get("unit")?.as_str()? != "%" || tolerance.get("tolerance").is_some() {
            return None;
        }
        text.push(' ');
        text.push_str(&quantity(tolerance)?);
    }
    Some(text)
}

/// A test point's shape, as `@pf/board.star` records it, as the KiCad
/// footprint Zener's `TestPoint` names for it: `Pad_D1.5mm`,
/// `THTPad_2.0x2.0mm_Drill1.0mm`, `Loop_D2.50mm_Drill1.0mm_Beaded`. A size
/// has one decimal at least, a loop's diameter two, as KiCad names them.
fn test_point(value: &Value) -> Option<String> {
    let mm = |key: &str| -> Option<f64> {
        let size = value.get(key)?;
        (size.get("unit")?.as_str()? == "mm").then_some(())?;
        size.get("value")?.as_f64()
    };
    let one = |size: f64| {
        let text = format!("{size}");
        if text.contains('.') {
            text
        } else {
            format!("{size:.1}")
        }
    };
    let drill = value.get("drill").map(|_| mm("drill").map(one));
    let text = match (value.get("shape")?.as_str()?, drill) {
        ("round pad", None) => format!("Pad_D{}mm", one(mm("diameter")?)),
        ("round pad", Some(drill)) => {
            format!("THTPad_D{}mm_Drill{}mm", one(mm("diameter")?), drill?)
        }
        ("square pad", None) => format!("Pad_{0}x{0}mm", one(mm("side")?)),
        ("square pad", Some(drill)) => {
            format!("THTPad_{0}x{0}mm_Drill{1}mm", one(mm("side")?), drill?)
        }
        ("loop", Some(drill)) => {
            let finish = match value.get("finish").map(|f| f.as_str()) {
                None => "",
                Some(Some("beaded")) => "_Beaded",
                Some(Some("low profile")) => "_LowProfile",
                Some(_) => return None,
            };
            format!("Loop_D{:.2}mm_Drill{}mm{finish}", mm("diameter")?, drill?)
        }
        ("bridge", Some(drill)) => format!("Bridge_Pitch{}mm_Drill{}mm", one(mm("pitch")?), drill?),
        ("plated hole", None) => format!("Plated_Hole_D{}mm", one(mm("diameter")?)),
        _ => return None,
    };
    Some(text)
}

/// A value as a sheet writes it, for an error: a quantity with its unit.
fn shown(value: &Value) -> String {
    match (
        value.get("value").and_then(number),
        value.get("unit").and_then(Value::as_str),
    ) {
        (Some(number), Some(unit)) => format!("{number} {unit}"),
        _ => value.to_string(),
    }
}

/// The directory of a package's symbol files, named as Zener and KiCad
/// take a library split one symbol a file.
const SYMBOLS: &str = "symbols.kicad_symdir";

/// The symbols a KiCad symbol file's symbols extend: each `(extends "X")`.
fn extended(symbols: &str) -> BTreeSet<String> {
    (symbols.match_indices("(extends \""))
        .filter_map(|(at, open)| {
            let rest = &symbols[at + open.len()..];
            Some(rest[..rest.find('"')?].to_owned())
        })
        .filter(|parent| !parent.is_empty())
        .collect()
}

/// The pad numbers of a KiCad footprint: what follows each `(pad `.
fn pads(footprint: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for (at, _) in footprint.match_indices("(pad ") {
        let rest = footprint[at + 5..].trim_start();
        let number = match rest.strip_prefix('"') {
            Some(quoted) => quoted.split('"').next().unwrap_or_default(),
            None => rest
                .split(|c: char| c.is_whitespace() || c == ')')
                .next()
                .unwrap_or_default(),
        };
        if !number.is_empty() {
            found.insert(number.to_owned());
        }
    }
    found
}

/// The nearest common ancestor of instance paths.
fn ancestor<'a>(paths: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut common: Option<Vec<&str>> = None;
    for path in paths {
        let parts: Vec<&str> = path.split('/').collect();
        common = Some(match common {
            None => parts,
            Some(so_far) => (so_far.iter().zip(&parts))
                .take_while(|(a, b)| a == b)
                .map(|(a, _)| *a)
                .collect(),
        });
    }
    common.map(|parts| parts.join("/"))
}

struct Emitter<'a> {
    design: &'a Design,
    board: &'a Instance,
    stem: String,
    /// Where each instance and net comes in the order the sheets made them.
    rank: HashMap<String, usize>,
    /// Each module's children, in sheet order.
    children: HashMap<&'a str, Vec<&'a Instance>>,
    /// Each component's ports, in its type's order.
    ports: HashMap<&'a str, Vec<&'a Port>>,
    /// Ports marked `NotConnected()`, by id.
    open: HashSet<String>,
    node_of: HashMap<String, usize>,
    nodes: Vec<Node>,
    read: &'a dyn Fn(&str) -> Result<String, String>,
    files: Files,
    /// Each footprint file copied, by its name in `footprints/`, with the
    /// file it was named as and its pads.
    footprints: BTreeMap<String, (String, BTreeSet<String>)>,
    /// Each symbol file copied, by its name in the symbol directory, with
    /// the file it was named as.
    symbols: BTreeMap<String, String>,
    /// Each module file written, and its text.
    modules: Vec<(String, String)>,
}

impl<'a> Emitter<'a> {
    fn new(
        design: &'a Design,
        board: &str,
        order: &[String],
        read: &'a dyn Fn(&str) -> Result<String, String>,
    ) -> Result<Self, ZenError> {
        let instances: HashMap<&str, &Instance> = (design.instances.iter())
            .map(|i| (i.path.as_str(), i))
            .collect();
        let board = *instances
            .get(board)
            .ok_or_else(|| ZenError::new(board, "no such instance in the design"))?;
        if board.kind != InstanceKind::Module || assembly_kind(board) != Some("board") {
            return Err(ZenError::new(
                &board.path,
                "is not a board: its layout sheet says no Board()",
            ));
        }
        let stem = board_name(board.ty.as_deref().unwrap_or(board.name())).to_owned();
        if !zener_name(&stem) || stem.contains(['"', '\\']) {
            return Err(ZenError::new(
                &board.path,
                format!("the board is named after its sheet, {stem:?}, and Zener takes no dot, @, quote, whitespace or letter outside ASCII in a name"),
            ));
        }
        let rank: HashMap<String, usize> = (order.iter().enumerate())
            .map(|(at, path)| (path.clone(), at))
            .collect();
        let below: Vec<&Instance> = (design.instances.iter())
            .filter(|i| within(&i.path, &board.path))
            .collect();
        let mut children: HashMap<&str, Vec<&Instance>> = HashMap::new();
        for instance in below.iter().filter(|i| i.path != board.path) {
            if !zener_name(instance.name()) {
                return Err(ZenError::new(
                    &instance.path,
                    format!("Zener cannot name a part or module {:?} on a board: it takes no dot, @, whitespace or letter outside ASCII in a name", instance.name()),
                ));
            }
            if instance.kind == InstanceKind::Module && assembly_kind(instance) == Some("board") {
                return Err(ZenError::new(
                    &instance.path,
                    format!(
                        "is a board inside the board {}; each board is a package of its own",
                        board.path
                    ),
                ));
            }
            if instance.kind == InstanceKind::Component
                && !instance.aspects.contains_key("footprint")
            {
                return Err(ZenError::new(
                    &instance.path,
                    "has no footprint, so it cannot be on a board: its type states none (ComponentType(..., footprint = Footprint(...)))",
                ));
            }
            let parent = instance.parent.as_deref().unwrap_or_default();
            children.entry(parent).or_default().push(instance);
        }
        for list in children.values_mut() {
            list.sort_by_key(|i| (rank.get(&i.path).copied().unwrap_or(usize::MAX), &i.path));
        }

        let domain_of: HashMap<&str, &str> = (design.nets.iter())
            .map(|n| (n.id.as_str(), n.domain.as_str()))
            .collect();
        let mut ports: HashMap<&str, Vec<&Port>> = HashMap::new();
        for port in design
            .ports
            .iter()
            .filter(|p| within(&p.instance, &board.path))
        {
            if port.domain != "electrical" {
                return Err(ZenError::new(
                    &port.instance,
                    format!(
                        "port {} is {}; a board carries electrical nets only",
                        port.name, port.domain
                    ),
                ));
            }
            ports.entry(port.instance.as_str()).or_default().push(port);
        }
        for (path, list) in ports.iter_mut() {
            let order: Vec<&str> = (instances[path].ty.as_ref())
                .and_then(|ty| design.types.get(ty))
                .and_then(|record| record.get("port_order"))
                .and_then(Value::as_array)
                .map(|names| names.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            list.sort_by_key(|p| {
                (
                    order
                        .iter()
                        .position(|n| *n == p.name)
                        .unwrap_or(usize::MAX),
                    p.name.clone(),
                )
            });
        }
        let mut open = HashSet::new();
        for instance in &below {
            if let Some(names) = instance
                .aspects
                .get(NOT_CONNECTED)
                .and_then(Value::as_array)
            {
                for name in names.iter().filter_map(Value::as_str) {
                    open.insert(format!("{}:{name}", instance.path));
                }
            }
        }

        // The board's nodes: the nets ports and io are on, joined where a
        // module's net names its io. A component's own nets join nothing.
        let mut joins = Joins::of(design, &board.path);
        let mut used: Vec<(&str, &str)> = vec![];
        for (path, list) in &ports {
            let parent = instances[path].parent.as_deref().unwrap_or_default();
            for port in list.iter().filter(|p| !open.contains(&p.id)) {
                joins.add(&port.net);
                used.push((port.net.as_str(), parent));
            }
        }
        for module in below.iter().filter(|i| i.kind == InstanceKind::Module) {
            let at = if module.path == board.path {
                board.path.as_str()
            } else {
                module.parent.as_deref().unwrap_or_default()
            };
            for (field, net) in &module.io {
                if domain_of
                    .get(net.as_str())
                    .is_some_and(|d| *d != "electrical")
                {
                    return Err(ZenError::new(
                        &module.path,
                        format!(
                            "io {field} is not electrical; a board carries electrical nets only"
                        ),
                    ));
                }
                joins.add(net);
                used.push((net.as_str(), at));
            }
        }
        let mut node_of = HashMap::new();
        let mut nodes: Vec<Node> = vec![];
        let mut of_root: HashMap<usize, usize> = HashMap::new();
        let mut ids: Vec<(String, usize)> =
            joins.index.iter().map(|(k, v)| (k.clone(), *v)).collect();
        ids.sort();
        for (net, at) in ids {
            let root = joins.root(at);
            let node = *of_root.entry(root).or_insert_with(|| {
                nodes.push(Node {
                    nets: vec![],
                    home: String::new(),
                });
                nodes.len() - 1
            });
            nodes[node].nets.push(net.clone());
            node_of.insert(net, node);
        }
        let mut places: Vec<Vec<&str>> = vec![vec![]; nodes.len()];
        for (net, at) in used {
            places[node_of[net]].push(at);
        }
        for (node, at) in nodes.iter_mut().zip(places) {
            node.home = ancestor(at).unwrap_or_else(|| board.path.clone());
        }
        Ok(Self {
            design,
            board,
            stem,
            rank,
            children,
            ports,
            open,
            node_of,
            nodes,
            read,
            files: Files::new(),
            footprints: BTreeMap::new(),
            symbols: BTreeMap::new(),
            modules: vec![],
        })
    }

    fn layers(&self) -> Result<u64, ZenError> {
        (self.board.aspects.get("assembly"))
            .and_then(|a| a.get("layers"))
            .and_then(Value::as_u64)
            .ok_or_else(|| {
                ZenError::new(
                    &self.board.path,
                    "states no layers, and pcb lays out a board of a known count: Board(layers = 4)",
                )
            })
    }

    /// The sheet a module was made from, as its type names it.
    fn sheet(&self, module: &Instance) -> String {
        module
            .ty
            .clone()
            .unwrap_or_else(|| module.name().to_owned())
    }

    /// A module's `.zen` text, and the name of each of its io as Zener
    /// takes it, by field.
    fn module(
        &mut self,
        module: &'a Instance,
        root: bool,
    ) -> Result<(String, Vec<(String, String)>), ZenError> {
        let mut scope = Scope::new();
        let mut constructors: Vec<(String, String)> = vec![];
        let mut calls: Vec<Expr> = vec![];
        let children = self
            .children
            .get(module.path.as_str())
            .cloned()
            .unwrap_or_default();
        for child in children {
            calls.push(match child.kind {
                InstanceKind::Module => self.child(child, &mut constructors, &mut scope)?,
                InstanceKind::Component => self.part(child, &mut constructors, &mut scope)?,
            });
        }

        // Its io, then the nodes it declares, in the order its sheet made
        // them: the board's io first, its own nets, then what its parts use
        // that it made none of, in the order they use them.
        let mut names = Scope(HashSet::new());
        let mut vars: HashMap<usize, String> = HashMap::new();
        let mut io = vec![];
        let mut io_lines = String::new();
        if !root {
            for (field, net) in &module.io {
                let var = scope.take(&ident(field));
                names.take(&var);
                io_lines.push_str(&format!("{var} = io(Net)\n"));
                vars.entry(self.node_of[net]).or_insert_with(|| var.clone());
                io.push((field.clone(), var));
            }
        }
        let mut uses = vec![];
        calls.iter().for_each(|call| call.nodes(&mut uses));
        if root {
            uses.extend(module.io.values().map(|net| self.node_of[net]));
        }
        let mut declared: Vec<usize> = vec![];
        for node in uses {
            if vars.contains_key(&node) || declared.contains(&node) {
                continue;
            }
            if self.nodes[node].home != module.path {
                return Err(ZenError::new(
                    &module.path,
                    format!(
                        "uses net {} without being given it through its io",
                        self.nodes[node].nets.join(", ")
                    ),
                ));
            }
            declared.push(node);
        }
        let made = |node: &usize| {
            (self.nodes[*node].nets.iter())
                .filter_map(|net| self.rank.get(net))
                .min()
                .copied()
                .unwrap_or(usize::MAX)
        };
        declared.sort_by_key(made);
        let mut net_lines = String::new();
        for node in declared {
            let name = names.take(&net_name(&self.node_name(node, module, root)));
            let var = scope.take(&ident(&name));
            net_lines.push_str(&format!("{var} = Net({})\n", quote(&name)));
            vars.insert(node, var);
        }

        let mut text = header(&self.sheet(module));
        text.push('\n');
        let mut section = |lines: String| {
            if !lines.is_empty() {
                text.push('\n');
                text.push_str(&lines);
            }
        };
        section(
            (constructors.iter())
                .map(|(var, path)| format!("{var} = Module({})\n", quote(path)))
                .collect(),
        );
        section(io_lines);
        section(net_lines);
        let mut parts = String::new();
        for call in &calls {
            call.render(&mut parts, 0, "", "", &vars);
        }
        section(parts);
        Ok((text, io))
    }

    /// What a module's sheet calls a node: on the board, its io on it;
    /// else its own net on it; else the net on it its nearest ancestor owns.
    fn node_name(&self, node: usize, module: &Instance, root: bool) -> String {
        if root {
            if let Some((field, _)) = module.io.iter().find(|(_, net)| self.node_of[*net] == node) {
                return field.clone();
            }
        }
        let nets: Vec<&pf_ir::Net> = (self.nodes[node].nets.iter())
            .filter_map(|id| self.design.nets.iter().find(|n| &n.id == id))
            .collect();
        let own = nets
            .iter()
            .filter(|n| n.owner == module.path)
            .min_by_key(|n| &n.name);
        let nearest = || {
            nets.iter()
                .min_by_key(|n| (n.owner.matches('/').count(), &n.name))
        };
        own.or_else(nearest)
            .map(|net| pf_ir::unescape(&net.name))
            .unwrap_or_else(|| self.nodes[node].nets[0].clone())
    }

    /// A module's constructor in the file being written: its variable.
    fn constructor(
        constructors: &mut Vec<(String, String)>,
        scope: &mut Scope,
        path: &str,
        stem: &str,
    ) -> String {
        if let Some((var, _)) = constructors.iter().find(|(_, p)| p == path) {
            return var.clone();
        }
        let var = scope.take(&constructor(stem));
        constructors.push((var.clone(), path.to_owned()));
        var
    }

    /// A child module's call: its file written first, then the call with
    /// each of its io bound.
    fn child(
        &mut self,
        child: &'a Instance,
        constructors: &mut Vec<(String, String)>,
        scope: &mut Scope,
    ) -> Result<Expr, ZenError> {
        let (text, io) = self.module(child, false)?;
        let file = match self.modules.iter().find(|(_, t)| *t == text) {
            Some((file, _)) => file.clone(),
            None => {
                let sheet = self.sheet(child);
                let base: String = (board_name(&sheet).chars())
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || c == '-' {
                            c
                        } else {
                            '_'
                        }
                    })
                    .collect();
                let taken = |file: &str| {
                    file == format!("{}.zen", self.stem)
                        || self.modules.iter().any(|(f, _)| f == file)
                };
                let mut n = 1;
                let mut file = format!("{base}.zen");
                while taken(&file) {
                    n += 1;
                    file = format!("{base}_{n}.zen");
                }
                self.modules.push((file.clone(), text));
                file
            }
        };
        let stem = file.trim_end_matches(".zen").to_owned();
        let callee = Self::constructor(constructors, scope, &format!("./{file}"), &stem);
        let mut args = vec![(Some("name".to_owned()), Expr::Lit(quote(child.name())))];
        for (field, var) in io {
            args.push((Some(var), Expr::Node(self.node_of[&child.io[&field]])));
        }
        Ok(Expr::Call(callee, args))
    }

    /// The value a port is passed: its node, or `NotConnected()`.
    fn port_value(&self, port: &Port) -> Expr {
        if self.open.contains(&port.id) {
            Expr::Open
        } else {
            Expr::Node(self.node_of[&port.net])
        }
    }

    /// A part's call: `Component(...)` for a footprint file, the generic's
    /// module for a generic.
    fn part(
        &mut self,
        part: &'a Instance,
        constructors: &mut Vec<(String, String)>,
        scope: &mut Scope,
    ) -> Result<Expr, ZenError> {
        let footprint: Footprint = serde_json::from_value(part.aspects["footprint"].clone())
            .map_err(|e| {
                ZenError::new(
                    &part.path,
                    format!("its footprint aspect is not one pf-board reads: {e}"),
                )
            })?;
        let ports = self
            .ports
            .get(part.path.as_str())
            .cloned()
            .unwrap_or_default();
        match (footprint.file, footprint.generic) {
            (Some(file), None) => self.component(part, &file, &ports),
            (None, Some(generic)) => {
                let stem = (generic.module.rsplit('/').next().unwrap_or(&generic.module))
                    .trim_end_matches(".zen")
                    .to_owned();
                let callee = Self::constructor(constructors, scope, &generic.module, &stem);
                self.generic(part, &generic, callee, &ports)
            }
            _ => Err(ZenError::new(
                &part.path,
                "its footprint names a file or a generic, exactly one of them",
            )),
        }
    }

    fn component(
        &mut self,
        part: &Instance,
        label: &str,
        ports: &[&Port],
    ) -> Result<Expr, ZenError> {
        let text = (self.read)(label).map_err(|e| {
            ZenError::new(
                &part.path,
                format!("cannot read its footprint {label}: {e}"),
            )
        })?;
        let file = label.rsplit('/').next().unwrap_or(label).to_owned();
        let (named, found) = (self.footprints.entry(file.clone()))
            .or_insert_with(|| (label.to_owned(), pads(&text)))
            .clone();
        if named != label {
            return Err(ZenError::new(
                &part.path,
                format!("its footprint {label} and {named} are both named {file}, and a package keeps one footprints/ directory"),
            ));
        }
        self.files.insert(format!("footprints/{file}"), text);
        let record = (part.ty.as_ref()).and_then(|ty| self.design.types.get(ty));
        let mut defs = vec![];
        let mut pins = vec![];
        for port in ports {
            if !found.contains(&port.name) {
                return Err(ZenError::new(
                    &part.path,
                    format!(
                        "pin {} has no pad {} on its footprint {file}; its pads are {}",
                        port.name,
                        port.name,
                        found.iter().cloned().collect::<Vec<_>>().join(", ")
                    ),
                ));
            }
            let pin = (record
                .and_then(|r| r.get("ports")?.get(&port.name)?.get("parameter")?.as_str()))
            .unwrap_or(&port.name);
            defs.push((quote(pin), Expr::Lit(quote(&port.name))));
            pins.push((quote(pin), self.port_value(port)));
        }
        let mut args = vec![(Some("name".to_owned()), Expr::Lit(quote(part.name())))];
        let prefix: String = part
            .name()
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .collect();
        if !prefix.is_empty() {
            args.push((Some("prefix".into()), Expr::Lit(quote(&prefix))));
        }
        args.push((
            Some("footprint".into()),
            Expr::Call(
                "File".into(),
                vec![(None, Expr::Lit(quote(&format!("footprints/{file}"))))],
            ),
        ));
        if let Some(symbol) = self.symbol(part)? {
            args.push((Some("symbol".into()), symbol));
        }
        args.push((Some("pin_defs".into()), Expr::Dict(defs)));
        args.push((Some("pins".into()), Expr::Dict(pins)));
        let stated = |key: &str| {
            part.aspects
                .get("part")?
                .get(key)?
                .as_str()
                .map(str::to_owned)
        };
        if let (Some(mpn), Some(manufacturer)) = (stated("mpn"), stated("manufacturer")) {
            args.push((
                Some("part".into()),
                Expr::Call(
                    "Part".into(),
                    vec![
                        (Some("mpn".into()), Expr::Lit(quote(&mpn))),
                        (Some("manufacturer".into()), Expr::Lit(quote(&manufacturer))),
                    ],
                ),
            ));
        }
        Ok(Expr::Call("Component".into(), args))
    }

    /// The `Symbol(...)` a part is drawn with: the KiCad symbol its type
    /// read for the symbol the part shows, copied with every file it
    /// extends into the symbol directory. A part drawn otherwise has none.
    fn symbol(&mut self, part: &Instance) -> Result<Option<Expr>, ZenError> {
        let record = (part.ty.as_ref()).and_then(|ty| self.design.types.get(ty));
        let shown = (part.aspects.get("presentation"))
            .and_then(|p| p.get("symbol")?.as_object())
            .into_iter()
            .flat_map(|views| views.values())
            .filter_map(|view| view.get("name")?.as_str());
        let Some(kicad) = shown
            .filter_map(|name| record?.get("symbols")?.get(name)?.get("kicad"))
            .next()
        else {
            return Ok(None);
        };
        let (Some(label), Some(name)) = (
            kicad.get("file").and_then(Value::as_str),
            kicad.get("name").and_then(Value::as_str),
        ) else {
            return Err(ZenError::new(
                &part.path,
                "its symbol names a KiCad file without the file and the symbol in it",
            ));
        };
        let file = self.symbol_file(part, label)?;
        // A file in the directory is named from `./`: Zener takes a first
        // part with a dot in it, `symbols.kicad_symdir/`, for a dependency.
        let library = if file == format!("{name}.kicad_sym") {
            SYMBOLS.to_owned()
        } else {
            format!("./{SYMBOLS}/{file}")
        };
        Ok(Some(Expr::Call(
            "Symbol".into(),
            vec![
                (Some("library".into()), Expr::Lit(quote(&library))),
                (Some("name".into()), Expr::Lit(quote(name))),
            ],
        )))
    }

    /// Copies the symbol file `label` into the symbol directory, then each
    /// file a symbol in it extends from beside it, and gives its name there.
    fn symbol_file(&mut self, part: &Instance, label: &str) -> Result<String, ZenError> {
        let file = label.rsplit('/').next().unwrap_or(label).to_owned();
        match self.symbols.get(&file) {
            Some(named) if named == label => return Ok(file),
            Some(named) => {
                return Err(ZenError::new(
                    &part.path,
                    format!("its symbol {label} and {named} are both named {file}, and a package keeps one symbol directory"),
                ))
            }
            None => {}
        }
        let text = (self.read)(label).map_err(|e| {
            ZenError::new(&part.path, format!("cannot read its symbol {label}: {e}"))
        })?;
        self.symbols.insert(file.clone(), label.to_owned());
        self.files.insert(format!("{SYMBOLS}/{file}"), text.clone());
        let dir = &label[..label.len() - file.len()];
        // A parent in the same file needs no file of its own; one copied
        // already, or on the way, is not copied again.
        for parent in extended(&text) {
            if !text.contains(&format!("(symbol \"{parent}\"")) {
                self.symbol_file(part, &format!("{dir}{parent}.kicad_sym"))?;
            }
        }
        Ok(file)
    }

    fn generic(
        &self,
        part: &Instance,
        generic: &Generic,
        callee: String,
        ports: &[&Port],
    ) -> Result<Expr, ZenError> {
        let mut args = vec![(Some("name".to_owned()), Expr::Lit(quote(part.name())))];
        for (key, value) in &generic.args {
            if !is_ident(key) {
                return Err(ZenError::new(
                    &part.path,
                    format!("{} takes no argument {key:?}", generic.module),
                ));
            }
            let value = literal(value).ok_or_else(|| {
                ZenError::new(
                    &part.path,
                    format!(
                        "argument {key} of {} is {}, which Zener takes as no value",
                        generic.module,
                        shown(value)
                    ),
                )
            })?;
            args.push((Some(key.clone()), Expr::Lit(value)));
        }
        // Each io once, in the order of its first pin; the pins on one io
        // have to be on one net.
        let mut ios: Vec<(&str, Vec<&Port>)> = vec![];
        for port in ports {
            let io = generic.pins.get(&port.name).ok_or_else(|| {
                ZenError::new(
                    &part.path,
                    format!("pin {} is on no io of {}", port.name, generic.module),
                )
            })?;
            match ios.iter_mut().find(|(name, _)| name == io) {
                Some((_, list)) => list.push(port),
                None => ios.push((io, vec![port])),
            }
        }
        for (io, list) in ios {
            if !is_ident(io) {
                return Err(ZenError::new(
                    &part.path,
                    format!("{} has no io {io:?} Zener can name", generic.module),
                ));
            }
            let values: Vec<String> = (list.iter())
                .map(|p| match self.port_value(p) {
                    Expr::Node(node) => node.to_string(),
                    _ => "open".into(),
                })
                .collect();
            if values.iter().any(|v| *v != values[0]) {
                let pins: Vec<&str> = list.iter().map(|p| p.name.as_str()).collect();
                return Err(ZenError::new(
                    &part.path,
                    format!(
                        "pins {} are one io of {}, {io}, and are not on one net",
                        pins.join(" and "),
                        generic.module
                    ),
                ));
            }
            let value = match (self.port_value(list[0]), generic.nets.get(io)) {
                (Expr::Node(node), Some(ty)) => Expr::Cast(ty.clone(), node),
                (value, _) => value,
            };
            args.push((Some(io.to_owned()), value));
        }
        Ok(Expr::Call(callee, args))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_zener_refuses_is_written_with_underscores() {
        assert_eq!(net_name("CAB-1.x10.loop_p"), "CAB-1_x10_loop_p");
        assert_eq!(net_name("+24 V"), "+24_V");
        assert_eq!(net_name("Ü@1"), "__1");
        assert_eq!(ident("+24V"), "_24V");
        assert_eq!(ident("3v3"), "n3v3");
        assert_eq!(constructor("power-supply_2"), "PowerSupply2");
        assert!(
            zener_name("LED-1") && !zener_name("R1.A") && !zener_name("R 1") && !zener_name("")
        );
    }

    #[test]
    fn a_taken_name_gets_a_number() {
        let mut scope = Scope::new();
        assert_eq!(scope.take("vcc"), "vcc");
        assert_eq!(scope.take("vcc"), "vcc_2");
        assert_eq!(scope.take("Net"), "Net_2");
    }

    #[test]
    fn a_string_is_quoted_as_pcb_fmt_quotes_it() {
        assert_eq!(quote("10k"), "\"10k\"");
        assert_eq!(quote("a \"b\""), "'a \"b\"'");
        assert_eq!(quote("it's \"b\""), "\"it's \\\"b\\\"\"");
        assert_eq!(quote("a\\b\n"), "\"a\\\\b\\n\"");
    }

    #[test]
    fn a_value_is_written_as_zener_takes_it() {
        use serde_json::json;
        let text = |value: Value| literal(&value);
        let q = |value: f64, unit: &str| json!({"value": value, "unit": unit});
        // A quantity is its number and Zener's spelling of its unit, a
        // tolerance after it; a whole number has no decimals.
        assert_eq!(text(q(14.7, "kΩ")).unwrap(), "\"14.7kOhm\"");
        assert_eq!(
            text(json!({"value": 100, "unit": "Ω", "tolerance": {"value": 0.1, "unit": "%"}}))
                .unwrap(),
            "\"100Ohm 0.1%\""
        );
        for (value, unit, zener) in [
            (50.0, "mΩ", "50mOhm"),
            (1.0, "MΩ", "1MOhm"),
            (22.0, "pF", "22pF"),
            (100.0, "nF", "100nF"),
            (2.2, "µF", "2.2uF"),
            (470.0, "nH", "470nH"),
            (4.7, "µH", "4.7uH"),
            (1.0, "mH", "1mH"),
            (3.3, "V", "3.3V"),
            (500.0, "mV", "500mV"),
            (2.0, "kV", "2kV"),
            (5.0, "A", "5A"),
            (20.0, "mA", "20mA"),
            (500.0, "µA", "500uA"),
            (600.0, "W", "600W"),
            (125.0, "mW", "125mW"),
            (32768.0, "Hz", "32768Hz"),
            (32.768, "kHz", "32.768kHz"),
            (16.0, "MHz", "16MHz"),
            (1.0, "GHz", "1GHz"),
            (1.27, "mm", "1.27mm"),
        ] {
            assert_eq!(
                text(q(value, unit)).unwrap(),
                quote(zener),
                "{value} {unit}"
            );
        }
        // A unit no generic takes, or a tolerance that is no ratio, is no value.
        assert_eq!(text(q(2.0, "bar")), None);
        assert_eq!(
            text(json!({"value": 1, "unit": "kΩ", "tolerance": {"value": 1, "unit": "Ω"}})),
            None
        );
        // A choice is its text, as the design records it.
        assert_eq!(text(json!("0603")).unwrap(), "\"0603\"");
    }

    #[test]
    fn a_test_point_is_the_footprint_zener_names_for_its_shape() {
        use serde_json::json;
        let mm = |value: f64| json!({"value": value, "unit": "mm"});
        let variant = |value: Value| test_point(&value);
        for (shape, name) in [
            (
                json!({"shape": "round pad", "diameter": mm(1.5)}),
                "Pad_D1.5mm",
            ),
            (json!({"shape": "round pad", "diameter": 1}), ""),
            (
                json!({"shape": "round pad", "diameter": mm(1.0)}),
                "Pad_D1.0mm",
            ),
            (
                json!({"shape": "square pad", "side": mm(2.0)}),
                "Pad_2.0x2.0mm",
            ),
            (
                json!({"shape": "round pad", "diameter": mm(1.5), "drill": mm(0.7)}),
                "THTPad_D1.5mm_Drill0.7mm",
            ),
            (
                json!({"shape": "square pad", "side": mm(4.0), "drill": mm(2.0)}),
                "THTPad_4.0x4.0mm_Drill2.0mm",
            ),
            (
                json!({"shape": "loop", "diameter": mm(2.5), "drill": mm(1.85)}),
                "Loop_D2.50mm_Drill1.85mm",
            ),
            (
                json!({"shape": "loop", "diameter": mm(1.8), "drill": mm(1.0), "finish": "beaded"}),
                "Loop_D1.80mm_Drill1.0mm_Beaded",
            ),
            (
                json!({"shape": "loop", "diameter": mm(2.5), "drill": mm(1.0), "finish": "low profile"}),
                "Loop_D2.50mm_Drill1.0mm_LowProfile",
            ),
            (
                json!({"shape": "bridge", "pitch": mm(2.0), "drill": mm(0.7)}),
                "Bridge_Pitch2.0mm_Drill0.7mm",
            ),
            (
                json!({"shape": "bridge", "pitch": mm(2.54), "drill": mm(1.3)}),
                "Bridge_Pitch2.54mm_Drill1.3mm",
            ),
            (
                json!({"shape": "plated hole", "diameter": mm(3.0)}),
                "Plated_Hole_D3.0mm",
            ),
            (json!({"shape": "loop", "diameter": mm(2.5)}), ""),
            (json!({"shape": "keystone"}), ""),
        ] {
            let expected = (!name.is_empty()).then(|| name.to_owned());
            assert_eq!(variant(shape.clone()), expected, "{shape}");
        }
    }

    #[test]
    fn a_footprint_pads_are_read_quoted_or_bare() {
        let footprint = "(footprint \"X\"\n\t(pad \"1\" smd rect)\n\t(pad 2 thru_hole circle)\n\t(pad \"\" np_thru_hole)\n\t(pad \"EP\" smd)\n)";
        assert_eq!(
            pads(footprint).into_iter().collect::<Vec<_>>(),
            ["1", "2", "EP"]
        );
    }

    #[test]
    fn a_net_lives_in_the_nearest_module_that_holds_every_use() {
        assert_eq!(ancestor(["b/X", "b/X/Y", "b/X/Z"]).unwrap(), "b/X");
        assert_eq!(ancestor(["b/X/Y", "b/Z"]).unwrap(), "b");
        assert_eq!(ancestor(["b/X1", "b/X10"]).unwrap(), "b");
    }

    #[test]
    fn a_call_too_wide_for_a_line_takes_one_argument_a_line() {
        let vars = HashMap::from([(0, "vcc".to_owned())]);
        let short = Expr::Call("R".into(), vec![(Some("P1".into()), Expr::Node(0))]);
        let mut out = String::new();
        short.render(&mut out, 0, "", "", &vars);
        assert_eq!(out, "R(P1=vcc)\n");
        let long = Expr::Call(
            "Component".into(),
            vec![
                (Some("name".into()), Expr::Lit(quote(&"U".repeat(60)))),
                (
                    Some("pins".into()),
                    Expr::Dict(
                        (0..12)
                            .map(|i| (quote(&format!("pin{i}")), Expr::Node(0)))
                            .collect(),
                    ),
                ),
                (Some("other".into()), Expr::Open),
            ],
        );
        let mut out = String::new();
        long.render(&mut out, 0, "", "", &vars);
        assert!(out.starts_with("Component(\n    name=\"UUU"), "{out}");
        assert!(
            out.contains("    pins={\n        \"pin0\": vcc,\n"),
            "{out}"
        );
        assert!(
            out.ends_with("    },\n    other=NotConnected(),\n)\n"),
            "{out}"
        );
        assert!(out.lines().all(|line| line.len() <= WIDTH));
    }
}
