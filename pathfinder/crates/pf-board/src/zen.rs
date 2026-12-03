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
//! manufacturer. A part made by a generic becomes a call of that module,
//! its arguments, then its io bound, cast where the generic says so.
//!
//! # What stops it
//!
//! Nothing is skipped: what cannot be written is an error that names the
//! instance. A name Zener cannot take (a dot, `@`, whitespace or anything
//! outside ASCII), a part with no footprint, a pin its footprint has no pad
//! for or its generic no io for, two pins on one io of a generic on two
//! nets, a port outside the electrical domain, a board inside the board,
//! and a board that states no layers.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;

use pf_ir::{within, Design, Instance, InstanceKind, Port};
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
/// file a `footprint` aspect names, as `load()` names it, so this crate
/// touches no file system.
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

/// A generic's argument as Zener takes it.
fn literal(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(quote(text)),
        Value::Bool(true) => Some("True".into()),
        Value::Bool(false) => Some("False".into()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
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
    /// Each module file written, and its text.
    modules: Vec<(String, String)>,
}

/// Union-find over net ids.
struct Joins {
    index: HashMap<String, usize>,
    parent: Vec<usize>,
}

impl Joins {
    fn add(&mut self, net: &str) -> usize {
        if let Some(&at) = self.index.get(net) {
            return at;
        }
        let at = self.parent.len();
        self.parent.push(at);
        self.index.insert(net.to_owned(), at);
        at
    }

    fn root(&mut self, mut at: usize) -> usize {
        while self.parent[at] != at {
            self.parent[at] = self.parent[self.parent[at]];
            at = self.parent[at];
        }
        at
    }

    fn join(&mut self, a: &str, b: &str) {
        let (a, b) = (self.add(a), self.add(b));
        let (a, b) = (self.root(a), self.root(b));
        if a != b {
            self.parent[a.max(b)] = a.min(b);
        }
    }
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
                "is not a board: its sheet says no Board()",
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
        let mut joins = Joins {
            index: HashMap::new(),
            parent: vec![],
        };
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
        for net in &design.nets {
            let Some(owner) = instances.get(net.owner.as_str()) else {
                continue;
            };
            if owner.kind != InstanceKind::Module || !within(&owner.path, &board.path) {
                continue;
            }
            for field in &net.io {
                if let Some(outside) = owner.io.get(field) {
                    joins.join(&net.id, outside);
                }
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
                    format!("argument {key} is {value}, which Zener takes as no value"),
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
