//! The build: the one place that says what runs in which order ([`build`]),
//! the file it writes ([`Built`], rendered by [`render_html`]), and the
//! reports read from it ([`verdict`], [`bom`], [`cutlist`], [`connections`],
//! [`netlist`]), and what a project can use ([`library`]).
//!
//! A sheet is evaluated by `pf-eval`; what lies beside it is read by
//! [`layouts`]; [`build`] places each cabinet's parts, derives its wires,
//! finishes their ends, measures every assembly and checks the design. Each
//! assembly crate is handed the assemblies of its kind, by the one table in
//! [`AssemblyCrate::of`], and each check crate says which requirements it
//! verifies. [`load`] does all of it for a sheet or a saved build.
//!
//! A system's top level is derived by `pf-system` ([`Derived::systems`]),
//! and its cable list is one of the reports ([`cables`]). A board is read
//! from the KiCad file `pcb` made for it by `pf-board`
//! ([`Derived::boards`]), and shown in 3D ([`Derived::scenes`]).
mod compare;
pub mod database;
mod files;
pub mod finding;
pub mod flow;
mod html;
pub mod model;
mod reports;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use pf_aspects::{
    classes, conductors, mates, resolve, terminations, unverified, AspectError, Conductor, Mate,
    Termination,
};
use pf_cabinet::{Arrangement, Layout, LayoutError};
use pf_eval::timing::span;
use pf_eval::Diagnostic;
use pf_harness::FormboardError;
use pf_harness::Harness;
use pf_ir::{Boundary, IrError};
use serde::Serialize;
use serde_json::Value;

pub use compare::{differences, Difference, Side};
pub use files::{
    formboard_name, layout_name, layouts, lock_name, taken, AssemblyCrate, Behind, Input, Layouts,
    SolidView, Variant, READS,
};
pub use html::{
    render_explorer, render_html, render_html_against, render_live_html, render_snapshot,
    render_workspace, viewer_files, viewer_revision, LivePage, VIEWER_DIR,
};

/// A component's own solid takes precedence over a solid on its part
/// record, where accessories and mounting hardware keep theirs.
pub fn part_solid(aspects: &Value) -> &Value {
    aspects.get("solid").unwrap_or(&aspects["part"]["solid"])
}

/// The explorer's two views share a model and placing. Project the part
/// alone before adding its carrier to the 3D scene.
pub fn part_drawings(
    name: &str,
    aspects: &Value,
    bytes: &[u8],
) -> Result<(pf_scene::Scene, Option<pf_scene::FrontView>), String> {
    let solid = pf_aspects::Solid::try_from(part_solid(aspects)).map_err(|e| e.to_string())?;
    let model = pf_scene::read_model(&solid.file, bytes)?;
    let detail = pf_scene::Detail::named(&solid.detail).unwrap_or_default();
    let front = pf_scene::front(&model, &solid.placing(), &detail);
    let mount = match aspects.get("mount") {
        Some(mount) => Some(pf_aspects::Mount::try_from(mount).map_err(|e| e.to_string())?),
        None => None,
    };
    let length = |name: &str| {
        let value = &aspects["part"][name];
        (value["unit"] == "mm")
            .then(|| value["value"].as_f64())
            .flatten()
            .filter(|v| *v > 0.0)
    };
    let scene = pf_cabinet::scene::part(
        name,
        model,
        &solid,
        mount,
        [length("width"), length("height")],
    );
    Ok((scene, front))
}
pub use reports::{
    bench, bom, cables, check_library, connections, cutlist, label_lists, netlist, summary,
    termination_tables, verdict,
};

// What a reader of a build names: its records, its words and its findings,
// and how two builds differ.
pub use pf_aspects::{words, Domain, Finding, Outcome};
pub use pf_ir::{diff, Connection, Design, End, Instance, Node, Provenance};
pub use pf_wiring::Lock;

use files::{absent, apply_inputs, kind_of};

/// Every type the reader of a build names, for the viewer's TypeScript
/// types (`pf-cli`'s `types` test): the build, the sheets and the commit
/// written beside it, and what the build holds as JSON, each by its key:
/// the aspects an instance or a connection states and the keys of a type
/// record. Each type it uses is visited with it.
pub fn visit_types(visitor: &mut impl ts_rs::TypeVisitor) {
    visitor.visit::<Built>();
    visitor.visit::<Sheet>();
    visitor.visit::<Commit>();
    // An instance's `aspects`.
    visitor.visit::<pf_aspects::Part>();
    visitor.visit::<pf_aspects::Assembly>();
    visitor.visit::<pf_aspects::AssemblyKind>();
    visitor.visit::<pf_aspects::Presentation>();
    visitor.visit::<pf_aspects::Functions>();
    visitor.visit::<pf_aspects::Requirements>();
    visitor.visit::<pf_aspects::Device>();
    visitor.visit::<pf_aspects::Terminations>();
    visitor.visit::<pf_aspects::Mating>();
    visitor.visit::<pf_aspects::Face>();
    visitor.visit::<pf_board::Footprint>();
    // A connection's `terminations`: how each of its ends is finished, by
    // the end's name.
    visitor.visit::<pf_aspects::OnEnd>();
    // A type record's `landing`, by port, and its `circuits`, by parameter.
    visitor.visit::<pf_aspects::Landing>();
    visitor.visit::<pf_aspects::Circuit>();
}

/// What every consumer derives from a design, written beside the records so
/// that a viewer which cannot run a derivation still has its answer. It is
/// recomputed on every build and ignored when a saved design is loaded, so it
/// can never become input that contradicts the records it came from.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Derived {
    /// Ports joined transitively through nets.
    pub nodes: Vec<Node>,
    /// Where each module's io is reached, inside and outside.
    pub boundaries: Vec<Boundary>,
    /// Every conductor and pipe, from the connections, with what each of its
    /// two ends lands on.
    pub conductors: Vec<Conductor>,
    /// Mated connector pairs, as the wiring has them.
    pub mates: Vec<Mate>,
    /// Every signal a part states, with its pins, their nodes and the
    /// channel that shows it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub signals: Vec<pf_aspects::Signal>,
    /// Every channel a device or a module states, with its pins or nets,
    /// their nodes and the signal it shows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub channels: Vec<pf_aspects::Channel>,
    /// What each port and connection carries, by its id: one field of one
    /// signal. What carries nothing is not listed.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub carried: BTreeMap<String, pf_aspects::Carried>,
    /// How every conductor end is finished, stated or derived, with its ends
    /// resolved and the assembly that builds it, whose bill its parts are on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub terminations: Vec<Termination>,
    /// Each cabinet that has a layout, with its positions
    /// resolved and the lengths its wires have to cover.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub arrangements: Vec<Arrangement>,
    /// Each rack whose sheet states its elevation: its units, each plate
    /// laid out as a cabinet's, its shelves, and its wires' lengths.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub racks: Vec<pf_cabinet::rack::Rack>,
    /// Each harness that has a formboard, with the route of everything in it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub harnesses: Vec<Harness>,
    /// Each system: the bodies and parts of its top level and where every
    /// run between them lands.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub systems: Vec<pf_system::System>,
    /// Each board that has a layout: its copper, footprints and outline in
    /// board coordinates, every pad with the port and node it is, and the
    /// connections its copper does not make yet.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub boards: Vec<pf_board::layout::BoardLayout>,
    /// Each assembly that can be shown in 3D: a board, its body, copper and
    /// parts as triangles, every solid with the instance or node it is; a
    /// rack, its posts, units, plates and parts as boxes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub scenes: Vec<pf_scene::Scene>,
    /// DC current readings before project reserves and validation policy.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub power: Vec<pf_power::PowerReading>,
    /// What every check engine present concluded. With none present, that is
    /// each stated requirement, reported as not verified.
    pub findings: Vec<Finding>,
    /// What the sheets warned about while they evaluated.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub diagnostics: Vec<Diagnostic>,
}

/// A build's one output: the design and what was derived from it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Built {
    #[serde(flatten)]
    pub design: Design,
    /// The layout files read beside the sheets, as authored. They are input
    /// like the records are, so a saved build derives the same answers.
    #[serde(skip_serializing_if = "Layouts::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub layouts: Layouts,
    pub derived: Derived,
    /// Every file the page's Source view can show, by its label, the name
    /// `load()` knows it by: each of the project's sheets, by the module
    /// type it defines, which is its label, and every file a name in them
    /// leads to, a library's and the standard library's among them. It is
    /// what the design was written in, not the design, so it is written
    /// into the page and beside `design.json`, never into it.
    #[serde(skip)]
    pub sources: BTreeMap<String, Sheet>,
    /// The commit the sheets were built from, for a printed page's title
    /// block: like the sources, it describes where the design came from,
    /// so it is written into the page and not into `design.json`.
    #[serde(skip)]
    pub commit: Option<Commit>,
}

/// One sheet as it was read: its file, from the project's folder, its
/// text, and the instances it writes. A schematic and its layout sheet are
/// each one, the schematic naming the other.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
pub struct Sheet {
    pub file: String,
    pub text: String,
    /// The schematic's layout sheet, by the label it is kept under here.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub layout: Option<String>,
    /// Each instance a statement of this sheet makes, by its name in the
    /// module the sheet defines, in the order of its lines. A module of this
    /// type, wherever it is used, holds an instance of each name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub writes: Vec<Writes>,
    /// Each name in the file that leads somewhere, as
    /// `[line, from, to, file, line, column]`: the line it is on and the
    /// columns it spans, and the label of the file it is defined in and the
    /// place there. Lines count from 1, columns from 0 in characters. There
    /// are many, so each is a row rather than a record.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub names: Vec<Leads>,
}

/// A name of a sheet that leads somewhere, as [`Sheet::names`] lists it:
/// `[line, from, to, file, line, column]`.
pub type Leads = (u32, u32, u32, String, u32, u32);

/// An instance a sheet writes: its name in the module, and the first and
/// last line of the statement that makes it, counted from 1.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
pub struct Writes {
    pub from: u32,
    pub to: u32,
    pub name: String,
}

/// The commit of the repository a project's sheets are in, and whether
/// they differ from it.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize, ts_rs::TS)]
pub struct Commit {
    pub id: String,
    /// The project's files differ from the commit: the build is of
    /// uncommitted work.
    pub modified: bool,
}

/// The commit `project` is checked out at, where it is in a git repository.
pub fn commit(project: &Path) -> Option<Commit> {
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(project)
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    let id = git(&["rev-parse", "--short=12", "HEAD"])?;
    let modified = git(&["status", "--porcelain", "--", "."]).is_some_and(|s| !s.is_empty());
    Some(Commit { id, modified })
}

#[derive(Debug)]
pub enum BuildError {
    Ir(IrError),
    Aspect(AspectError),
    /// A formboard that does not fit its harness, with the file's name.
    Formboard(String, FormboardError),
    /// A layout that does not fit its assembly, with the file's name.
    Layout(String, LayoutError),
    /// A wiring policy this build could not apply.
    Wiring(pf_wiring::WiringError),
    /// A wiring lock that cannot be read, with the file's name.
    Lock(String, String),
    /// A layout or formboard file beside a sheet whose kind no crate lays
    /// out that way, with the file's name.
    Misplaced(String, String),
    /// A hint file that cannot be read, or names what is not on its sheet,
    /// with the file and the line.
    Flow(String),
    /// A board's KiCad file that cannot be read, with the file's name.
    Board(String, pf_board::layout::LayoutError),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuildError::Ir(error) => error.fmt(f),
            BuildError::Aspect(error) => error.fmt(f),
            BuildError::Formboard(file, error) => write!(f, "{file}: {error}"),
            BuildError::Layout(file, error) => write!(f, "{file}: {error}"),
            BuildError::Wiring(error) => error.fmt(f),
            BuildError::Lock(file, error) => write!(f, "{file}: {error}"),
            BuildError::Misplaced(file, error) => write!(f, "{file}: {error}"),
            BuildError::Flow(error) => f.write_str(error),
            BuildError::Board(file, error) => write!(f, "{file}: {error}"),
        }
    }
}

impl std::error::Error for BuildError {}

/// The layout an assembly is laid out by, with the parts it names resolved:
/// the file beside its sheet, which is what someone pinned, or else the
/// `Panel` its sheet states, solved. The file's name labels what it says.
fn layout_of(
    design: &Design,
    layouts: &Layouts,
    assembly: &pf_ir::Instance,
) -> Result<Option<(pf_cabinet::solve::Solved, String)>, BuildError> {
    let sheet = files::layout_sheet(assembly);
    let sheet = sheet.as_str();
    if let Some(layout) = layouts.placements.get(sheet) {
        let pinned = (layout.clone(), layouts.parts.clone());
        return Ok(Some((pinned, layout_name(sheet))));
    }
    match pf_cabinet::solve::solve(design, &assembly.path) {
        None => Ok(None),
        Some(solved) => {
            let (layout, parts) =
                solved.map_err(|error| BuildError::Layout(sheet.to_owned(), error))?;
            Ok(Some(((layout, parts), sheet.to_owned())))
        }
    }
}

/// What the `Panel` an assembly's sheet states says about the layout it
/// got: every part on a rail or on the plate when the panel was solved; the
/// same rails in the same order, and the same parts on the plate, when a
/// file pinned it.
fn panel_finding(
    design: &Design,
    assembly: &pf_ir::Instance,
    layout: &Layout,
    arranged: &Arrangement,
) -> Option<Finding> {
    let (nth, requirement) = pf_cabinet::solve::stated(assembly)?;
    let index = design.index();
    let path = &assembly.path;
    let local = |p: &str| p.strip_prefix(&format!("{path}/")).unwrap_or(p).to_owned();
    let (outcome, message) = if layout.source.as_deref() == Some(pf_cabinet::solve::SOLVED) {
        if arranged.unplaced.is_empty() {
            (
                pf_aspects::Outcome::Pass,
                format!(
                    "every part of {} is on the panel its sheet states",
                    assembly.name()
                ),
            )
        } else {
            let left: Vec<_> = arranged.unplaced.iter().map(|p| local(p)).collect();
            (
                pf_aspects::Outcome::Insufficient,
                format!(
                    "{} {} nowhere on the panel the sheet states, so {} not placed",
                    left.join(", "),
                    if left.len() == 1 { "is" } else { "are" },
                    if left.len() == 1 { "it is" } else { "they are" }
                ),
            )
        }
    } else {
        let stated = pf_cabinet::solve::rails_stated(path, &requirement).ok()?;
        let pinned = pf_cabinet::solve::rails_of(layout);
        let on_plate = pf_cabinet::solve::plate_stated(path, &requirement).ok()?;
        let placements: Vec<String> = layout.placements.keys().cloned().collect();
        let list = |parts: &[String]| match parts {
            [] => "nothing".to_owned(),
            parts => parts.join(", "),
        };
        match (0..stated.len().max(pinned.len())).find(|n| stated.get(*n) != pinned.get(*n)) {
            None if on_plate != placements => (
                pf_aspects::Outcome::Fail,
                format!(
                    "the panel the sheet states screws {} to the plate, and the layout file places {} off the rails",
                    list(&on_plate),
                    list(&placements)
                ),
            ),
            None => (
                pf_aspects::Outcome::Pass,
                format!(
                    "the layout file places {} rails as the panel the sheet states",
                    stated.len()
                ),
            ),
            Some(n) => (
                pf_aspects::Outcome::Fail,
                format!(
                "rail {} of the panel the sheet states holds {}, and the layout file's holds {}",
                n + 1,
                stated.get(n).map_or("nothing".into(), |r| r.join(", ")),
                pinned.get(n).map_or("nothing".into(), |r| r.join(", "))),
            ),
        }
    };
    Some(Finding::new(
        &index,
        pf_cabinet::solve::PANEL,
        format_args!("{path}#{nth}"),
        outcome,
        requirement.at.clone(),
        message,
    ))
}

/// Check a design against the kernel's invariants and derive everything a
/// consumer reads from it, with no files beside its sheets.
pub fn derive(design: Design, diagnostics: Vec<Diagnostic>) -> Result<Built, BuildError> {
    build(design, diagnostics, Layouts::default())
}

/// The build, in the order it runs. An evaluated design and a saved one take
/// this same path: the kernel's invariants are checked, and everything a
/// consumer reads is derived again.
///
/// Each cabinet's parts are placed, its conductors derived from the nets
/// its sheets state, their ends finished, every assembly measured, and the
/// design checked.
pub fn build(
    design: Design,
    diagnostics: Vec<Diagnostic>,
    layouts: Layouts,
) -> Result<Built, BuildError> {
    build_for(design, diagnostics, layouts, Wanted::Everything)
}

/// What a command reads of a build. A report of the design and its
/// findings (`pf check`, `pf bom`, the tables) reads neither the 3D scenes
/// nor the sheets' text and names, which the viewer draws and navigates
/// with, nor the commit; the build it is given leaves them out, and is
/// otherwise the same build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// Everything the viewer shows: what `pf build` writes.
    Everything,
    /// The design and what was derived from it to check it, with no scene,
    /// no source text and no commit.
    Findings,
}

/// [`build`], deriving what `wanted` reads.
pub fn build_for(
    mut design: Design,
    mut diagnostics: Vec<Diagnostic>,
    layouts: Layouts,
    wanted: Wanted,
) -> Result<Built, BuildError> {
    design.canonicalize();
    pf_aspects::check(&design).map_err(BuildError::Aspect)?;
    // A saved build is wired again from its sheets' nets, never from
    // its own answer.
    pf_wiring::restore(&mut design);
    // Two mated ports are a connection built by `mate`, derived from the
    // faces every build.
    design.clear_derived(pf_harness::TOOL);
    design.clear_derived(pf_aspects::MATING);
    let mated = mates(&design).map_err(BuildError::Aspect)?;
    design
        .connections
        .extend(pf_aspects::mate_connections(&design, &mated));
    design.canonicalize();
    let locks = locks_held(&design, &layouts);

    let positions = place(&design, &layouts)?;
    let mut findings =
        pf_wiring::realize_locked(&mut design, &positions, &locks).map_err(BuildError::Wiring)?;
    let pf_ir::Derived {
        nodes,
        mut boundaries,
    } = design.derive().map_err(BuildError::Ir)?;
    pf_aspects::function_boundaries(&design, &mut boundaries);
    findings.extend(finish(&mut design, &locks)?);
    findings.extend(inputs(&mut design, &layouts, &mut diagnostics));
    findings.extend(flow::findings(&design, &layouts.flows));
    findings.extend(made_models(&design, &layouts.behind));
    let mut rows = vec![];
    let (arrangements, measured) =
        measure_cabinets(&mut design, &layouts, &mut diagnostics, &mut rows)?;
    let power = pf_power::analyse(&design, &rows).map_err(BuildError::Aspect)?;
    findings.extend(power.findings);
    findings.extend(measured);
    let (racks, measured) = measure_racks(&mut design, &mut diagnostics)?;
    findings.extend(measured);
    let before = conductors(&design).map_err(BuildError::Aspect)?;
    let (harnesses, routed) = measure_harnesses(&design, &before, &layouts, &mut diagnostics)?;
    pf_harness::annotate(&mut design, &harnesses);
    // Refresh the conductor records for checks, the viewer and exports.
    let conductors = if harnesses.is_empty() {
        before
    } else {
        conductors(&design).map_err(BuildError::Aspect)?
    };

    // What the sheets require comes first, in the order they stated it, and
    // then what each step above found.
    let mut checked = requirements(&design, &nodes)?;
    checked.append(&mut findings);
    // A node carries one class; two is the first thing a wiring policy could
    // not resolve.
    checked.extend(classes(&design, &nodes).1);
    // Mated housings as products, then the conductor in each of their crimp contacts.
    let mates = mates(&design).map_err(BuildError::Aspect)?;
    checked.extend(pf_checks::mating(&design, &mates).map_err(BuildError::Aspect)?);
    checked.extend(pf_checks::fit(&design, &conductors).map_err(BuildError::Aspect)?);
    // Every cavity of a connector is connected or spare, never left out.
    checked.extend(pf_checks::pinout(&design, &conductors).map_err(BuildError::Aspect)?);
    // Every net inside an assembly is built, or the gap is a finding.
    checked.extend(pf_checks::open(&design, &conductors).map_err(BuildError::Aspect)?);
    checked.extend(pf_checks::supplies(&design));
    // Bonds open and are made once, rails state their potential, and every
    // exposed conductive part reaches protective earth.
    checked.extend(pf_checks::earthing(&design, &nodes).map_err(BuildError::Aspect)?);
    // Each placed generic says its part is not chosen yet.
    checked.extend(pf_checks::chosen(&design).map_err(BuildError::Aspect)?);
    checked.extend(routed);
    // What the sheet states about finishing ends, as checked when it was
    // resolved; and every termination, as recorded on the ends.
    checked.extend(resolve(&design, &conductors).map_err(BuildError::Aspect)?.1);
    let terminations = terminations(&design, &conductors).map_err(BuildError::Aspect)?;
    let mut systems = vec![];
    for system in taken(&design, AssemblyCrate::System) {
        let (derived, found) = pf_system::derive(&design, &conductors, &boundaries, &system.path);
        systems.push(derived);
        checked.extend(found);
    }
    let (boards, mut scenes, laid) = lay_out_boards(&design, &nodes, &layouts, &mut diagnostics)?;
    // Each cabinet in space, from its plate and its enclosure, and each
    // rack from its elevation.
    if wanted == Wanted::Everything {
        let _span = span("scenes");
        scenes.extend(
            (arrangements.iter())
                .map(|arranged| pf_cabinet::scene::cabinet(&design, arranged, &layouts.models)),
        );
        scenes.extend(
            racks
                .iter()
                .map(|rack| pf_cabinet::rack::scene(&design, rack, &layouts.models)),
        );
    } else {
        scenes.clear();
    }
    checked.extend(laid);
    // Which signal each pin carries and each channel shows.
    let (
        pf_aspects::Signals {
            signals,
            channels,
            carried,
        },
        read,
    ) = pf_aspects::signals(&design, &nodes, &conductors).map_err(BuildError::Aspect)?;
    checked.extend(read);

    said_once(&design, &mut checked);
    let derived = Derived {
        nodes,
        boundaries,
        conductors,
        mates,
        signals,
        channels,
        carried,
        terminations,
        arrangements,
        racks,
        harnesses,
        systems,
        boards,
        scenes,
        power: power.readings,
        findings: checked,
        diagnostics,
    };
    Ok(Built {
        design,
        layouts,
        derived,
        sources: BTreeMap::new(),
        commit: None,
    })
}

/// One problem, one finding: a net the wiring policy could not wire, for
/// want of points, is said there with what would take its conductors, and
/// not again as a net that is not built or that nothing builds.
fn said_once(design: &Design, findings: &mut Vec<Finding>) {
    let short: BTreeSet<String> = (findings.iter())
        .filter(|f| f.check == "wiring" && f.outcome == Outcome::Fail)
        .flat_map(|f| f.subjects.iter().cloned())
        .collect();
    if short.is_empty() {
        return;
    }
    let net_of: BTreeMap<&str, &str> = (design.ports.iter())
        .map(|p| (p.id.as_str(), p.net.as_str()))
        .collect();
    findings.retain(|f| {
        let nets: Vec<&str> = match f.check.as_str() {
            "open" => f.subjects.iter().map(String::as_str).collect(),
            "termination" if f.id.ends_with("#unbuilt") => (f.subjects.iter())
                .filter_map(|port| net_of.get(port.as_str()).copied())
                .collect(),
            _ => return true,
        };
        nets.is_empty() || !nets.iter().all(|net| short.contains(*net))
    });
}

/// The lock each module of a sheet with one is held to.
fn locks_held(design: &Design, layouts: &Layouts) -> BTreeMap<String, (String, pf_wiring::Lock)> {
    let mut locks = BTreeMap::new();
    for module in (design.instances.iter()).filter(|i| i.kind == pf_ir::InstanceKind::Module) {
        let sheet = files::layout_sheet(module);
        let sheet = sheet.as_str();
        if let Some(lock) = layouts.locks.get(sheet) {
            locks.insert(module.path.clone(), (lock_name(sheet), lock.clone()));
        }
    }
    locks
}

/// Place each cabinet's parts: where every part sits on a measured panel,
/// so that a derived wire lands on the nearest free point. The layout is
/// read against the sheets as written, before any wire is derived.
fn place(design: &Design, layouts: &Layouts) -> Result<BTreeMap<String, [f64; 2]>, BuildError> {
    let mut positions = BTreeMap::new();
    let unwired = conductors(design).map_err(BuildError::Aspect)?;
    for cabinet in taken(design, AssemblyCrate::Cabinet) {
        let Some(((layout, parts), _)) = layout_of(design, layouts, cabinet)? else {
            continue;
        };
        if let Ok((arranged, _)) =
            pf_cabinet::arrange(design, &unwired, &cabinet.path, &layout, &parts)
        {
            positions.extend(
                arranged
                    .placed
                    .into_iter()
                    .map(|(path, placed)| (path, placed.at)),
            );
        }
    }
    for rack in taken(design, AssemblyCrate::Rack) {
        if let Some(Ok((arranged, _))) = pf_cabinet::rack::arrange(design, &unwired, &rack.path) {
            positions.extend(pf_cabinet::rack::positions(&arranged));
        }
    }
    Ok(positions)
}

/// Finish every conductor end nobody finished, by its policy where it has
/// one; what is still unfinished is a finding.
fn finish(
    design: &mut Design,
    locks: &BTreeMap<String, (String, pf_wiring::Lock)>,
) -> Result<Vec<Finding>, BuildError> {
    let wired = conductors(design).map_err(BuildError::Aspect)?;
    pf_wiring::terminate_locked(design, &wired, locks).map_err(BuildError::Wiring)
}

/// Values from outside the source. They come in once the wires exist, so an
/// as-built length can reach a derived wire, and before any tool measures
/// one: input beats derived, and authored beats input.
fn inputs(
    design: &mut Design,
    layouts: &Layouts,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Finding> {
    let disagree = apply_inputs(design, &layouts.inputs, diagnostics);
    let index = design.index();
    disagree
        .into_iter()
        .map(|(path, attribute, message)| {
            Finding::new(
                &index,
                "attribute-source",
                format_args!("{path}#{attribute}"),
                Outcome::Fail,
                vec![path.clone()],
                message,
            )
        })
        .collect()
}

/// Measure each cabinet on its panel. A wire the sheet gives no length takes
/// the one its layout estimates, so that value is forgotten first and
/// written again: a saved build carries it, and it is never its own input.
fn measure_cabinets(
    design: &mut Design,
    layouts: &Layouts,
    diagnostics: &mut Vec<Diagnostic>,
    rows: &mut Vec<Vec<String>>,
) -> Result<(Vec<Arrangement>, Vec<Finding>), BuildError> {
    design.clear_derived(pf_cabinet::TOOL);
    let stated = conductors(design).map_err(BuildError::Aspect)?;
    let mut arrangements = vec![];
    let mut findings = vec![];
    for cabinet in taken(design, AssemblyCrate::Cabinet) {
        let Some(((layout, parts), file)) = layout_of(design, layouts, cabinet)? else {
            continue;
        };
        // Preserve physical adjacency for backplane supplies. Arrangement
        // drops gaps and accessories can separate two blocks on one rail.
        for rail in layout.rails.values() {
            for run in rail
                .holds
                .split(|h| !matches!(h, pf_cabinet::Held::Instance(_)))
            {
                if !run.is_empty() {
                    rows.push(
                        run.iter()
                            .filter_map(|h| match h {
                                pf_cabinet::Held::Instance(name) => {
                                    Some(format!("{}/{name}", cabinet.path))
                                }
                                _ => None,
                            })
                            .collect(),
                    );
                }
            }
        }
        let (arranged, found) =
            pf_cabinet::arrange(design, &stated, &cabinet.path, &layout, &parts)
                .map_err(|error| BuildError::Layout(file.clone(), error))?;
        absent(diagnostics, file, &arranged.absent);
        findings.extend(panel_finding(design, cabinet, &layout, &arranged));
        let found = longer_leads(design, &layouts.variants, &arranged, found);
        arrangements.push(arranged);
        findings.extend(found);
    }
    pf_cabinet::annotate(design, &arrangements);
    Ok((arrangements, findings))
}

/// A lead its part fixes that does not reach names the type made by the
/// same function that does, the shortest, where its library has one; and
/// says so where none of those is long enough.
fn longer_leads(
    design: &Design,
    variants: &BTreeMap<String, Vec<files::Variant>>,
    arranged: &Arrangement,
    mut findings: Vec<Finding>,
) -> Vec<Finding> {
    let millimetres = |value: Option<&Value>| -> Option<f64> {
        let value = value?;
        (value.get("unit")?.as_str()? == "mm").then_some(())?;
        value.get("value")?.as_f64()
    };
    for finding in (findings.iter_mut())
        .filter(|f| f.check == "conductor-length" && f.outcome == Outcome::Fail)
    {
        let Some(id) = finding.subjects.first() else {
            continue;
        };
        let Some(conductor) = design.connections.iter().find(|c| c.id == *id) else {
            continue;
        };
        let (Some(_), Some(run)) = (
            pf_cabinet::lead(design, conductor),
            (arranged.estimates.iter())
                .find(|e| e.conductor == *id)
                .map(|e| e.length),
        ) else {
            continue;
        };
        let Some(family) = (conductor.cable.as_deref())
            .and_then(|cable| design.instance(cable))
            .and_then(|cable| cable.ty.as_deref())
            .and_then(|ty| variants.get(ty))
        else {
            continue;
        };
        let serves = (family.iter())
            .filter_map(|v| Some((millimetres(v.part.get("length"))?, v)))
            .filter(|(length, _)| *length + 1e-6 >= run)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        finding.message += &match serves {
            Some((length, variant)) => format!(
                "; {}, made by the same function, is {}{}",
                variant.name,
                pf_cabinet::mm(length),
                (variant.part.get("included_with").and_then(Value::as_str))
                    .map_or(String::new(), |with| format!(", delivered with {with}"))
            ),
            None if family.is_empty() => continue,
            None => "; no type made by the same function is long enough".to_owned(),
        };
    }
    findings
}

/// Lay out each rack from the elevation its sheet states, and measure its
/// wires, as each cabinet is measured. It runs after the cabinets, whose
/// measuring forgot every length this crate wrote before.
fn measure_racks(
    design: &mut Design,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<(Vec<pf_cabinet::rack::Rack>, Vec<Finding>), BuildError> {
    // What this crate derived before was forgotten with the cabinets'.
    let stated = conductors(design).map_err(BuildError::Aspect)?;
    let mut racks = vec![];
    let mut findings = vec![];
    for rack in taken(design, AssemblyCrate::Rack) {
        let sheet = rack.ty.as_deref().unwrap_or_default().to_owned();
        let Some(arranged) = pf_cabinet::rack::arrange(design, &stated, &rack.path) else {
            continue;
        };
        let (arranged, found) =
            arranged.map_err(|error| BuildError::Layout(sheet.clone(), error))?;
        absent(diagnostics, sheet, &arranged.absent);
        racks.push(arranged);
        findings.extend(found);
    }
    pf_cabinet::rack::annotate(design, &racks);
    Ok((racks, findings))
}

/// A made part's model older than the file it is made from is drawn as it
/// was, not as it is made now: one `made-model` finding for each, not
/// failed, since the model may still be right, but not known to be.
fn made_models(design: &Design, behind: &[files::Behind]) -> Vec<Finding> {
    let index = design.index();
    behind
        .iter()
        .map(|one| {
            Finding::new(
                &index,
                "made-model",
                &one.model,
                Outcome::Insufficient,
                vec![],
                format!(
                    "{}'s model {} is older than {}, which it is made from: make it again",
                    one.part, one.model, one.source
                ),
            )
        })
        .collect()
}

/// Measure each harness on the formboard beside its sheet. One without a
/// board is not an error: where its wires run is not recorded, and a
/// finding says so.
fn measure_harnesses(
    design: &Design,
    conductors: &[Conductor],
    layouts: &Layouts,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<(Vec<Harness>, Vec<Finding>), BuildError> {
    let mut harnesses = vec![];
    let mut findings = vec![];
    for harness in taken(design, AssemblyCrate::Harness) {
        let sheet = files::layout_sheet(harness);
        let sheet = sheet.as_str();
        let file = formboard_name(sheet);
        // A sheet that states its sections makes its own board; the file
        // beside it only pins nodes.
        if let Some(derived) =
            pf_harness::sections::solve(design, &harness.path, layouts.formboards.get(sheet))
        {
            let derived = derived.map_err(|error| BuildError::Formboard(file.clone(), error))?;
            let (mut routed, found) =
                pf_harness::route(design, conductors, &harness.path, &derived.board)
                    .map_err(|error| BuildError::Formboard(file.clone(), error))?;
            routed.covers = derived.covers;
            findings.extend(found);
            findings.extend(pf_harness::layout_findings(design, &routed));
            let (labels, unfit) = pf_harness::labels(design, conductors, &routed);
            routed.labels = labels;
            findings.extend(unfit);
            harnesses.push(routed);
            continue;
        }
        match layouts.formboards.get(sheet) {
            Some(board) => {
                let (mut routed, found) =
                    pf_harness::route(design, conductors, &harness.path, board)
                        .map_err(|error| BuildError::Formboard(file.clone(), error))?;
                let (labels, unfit) = pf_harness::labels(design, conductors, &routed);
                routed.labels = labels;
                findings.extend(unfit);
                absent(diagnostics, file, &routed.absent);
                harnesses.push(routed);
                findings.extend(found);
            }
            None => findings.extend(pf_harness::unrouted(
                design,
                conductors,
                &harness.path,
                &file,
            )),
        }
    }
    Ok((harnesses, findings))
}

/// Read each board's KiCad file against the design, say what it does not
/// build, and make its scene. A board with no file builds, and a finding
/// says it has no layout yet. Every instance of a board sheet is read from
/// that sheet's one file, each against its own paths.
#[allow(clippy::type_complexity)]
fn lay_out_boards(
    design: &Design,
    nodes: &[Node],
    layouts: &Layouts,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<
    (
        Vec<pf_board::layout::BoardLayout>,
        Vec<pf_scene::Scene>,
        Vec<Finding>,
    ),
    BuildError,
> {
    let (mut boards, mut scenes, mut findings) = (vec![], vec![], vec![]);
    for board in taken(design, AssemblyCrate::Board) {
        let sheet = board.ty.as_deref().unwrap_or_default();
        let file = pf_board::layout_file(sheet);
        let Some(text) = layouts.boards.get(sheet) else {
            findings.push(pf_board::check::without_layout(design, &board.path, &file));
            continue;
        };
        let layout = pf_board::layout::read(&file, text, design, nodes, &board.path)
            .map_err(|error| BuildError::Board(file.clone(), error))?;
        absent(diagnostics, file, &layout.absent);
        findings.extend(pf_board::check::findings(design, &layout));
        scenes.push(pf_board::scene::scene(&layout));
        boards.push(layout);
    }
    Ok((boards, scenes, findings))
}

/// Who verifies a stated requirement: the crate that owns its subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verifier {
    /// `pf-checks`, for a check about connectivity or lengths anywhere.
    Checks,
    /// `pf-cabinet`, for a check about a cabinet's panel, with its layout.
    Cabinet,
    /// `pf-cabinet`, for a rack's elevation.
    Rack,
}

/// Each crate says which checks it implements; the module stating the
/// requirement says whose subject it is.
fn verifier(module: &pf_ir::Instance, check: &str) -> Option<Verifier> {
    if pf_checks::IMPLEMENTED.contains(&check) {
        return Some(Verifier::Checks);
    }
    match kind_of(module).and_then(AssemblyCrate::of) {
        Some(AssemblyCrate::Cabinet) if pf_cabinet::IMPLEMENTED.contains(&check) => {
            Some(Verifier::Cabinet)
        }
        Some(AssemblyCrate::Rack) if pf_cabinet::rack::IMPLEMENTED.contains(&check) => {
            Some(Verifier::Rack)
        }
        _ => None,
    }
}

/// What the sheets require, in the order they stated it: what `pf-checks`
/// concludes, and every requirement no crate verifies, as not verified. A
/// cabinet's panel is concluded where it is measured. They are read once
/// every length is in place, so a limit is held against a derived length as
/// it is against an authored one.
fn requirements(design: &Design, nodes: &[Node]) -> Result<Vec<Finding>, BuildError> {
    let mut required = unverified(design, |module, check| verifier(module, check).is_some())
        .map_err(BuildError::Aspect)?;
    required.extend(pf_checks::requirements(design, nodes).map_err(BuildError::Aspect)?);
    required.sort_by_key(|finding| {
        let stated = finding.id.split_once(':').map_or("", |(_, stated)| stated);
        let (module, nth) = stated.rsplit_once('#').unwrap_or((stated, "0"));
        (module.to_owned(), nth.parse::<usize>().unwrap_or(0))
    });
    Ok(required)
}

/// Only the Starlark result is reusable. Inputs, boards, models, locks,
/// derived findings and source navigation are read afresh by each command.
fn evaluate_sheet(
    root: &Path,
    options: &pf_eval::EvaluateOptions,
) -> Result<pf_eval::Evaluation, Box<dyn std::error::Error>> {
    use pf_eval::cache::{self, Key, Reads};
    if std::env::var("PF_CACHE").as_deref() == Ok("off") {
        return Ok(pf_eval::evaluate_with_options(root, options)?);
    }
    let cwd = std::env::current_dir()?;
    let absolute = cwd.join(root);
    // A workspace comparison can change working copies without editing
    // the manifest or any file read from the previous copy.
    let libraries: Vec<_> = options
        .libraries
        .iter()
        .map(|(name, path)| (name, cwd.join(path)))
        .collect();
    let standard = pf_eval::standard_root()?;
    let config = serde_json::to_vec(&options.config)?;
    let mut inputs = vec![
        absolute.as_os_str().as_encoded_bytes(),
        standard.as_os_str().as_encoded_bytes(),
        &config,
    ];
    for (name, path) in &libraries {
        inputs.extend([name.as_bytes(), path.as_os_str().as_encoded_bytes()]);
    }
    let key = Key::new(&inputs);
    // Keep the dependency header separate so an edited project never
    // needs to deserialize the obsolete graph.
    if let Some(bytes) = cache::get("evaluation", &key) {
        let read = || {
            let at = bytes.iter().position(|b| *b == b'\n')?;
            let reads: Reads = serde_json::from_slice(&bytes[..at]).ok()?;
            if !reads.hold() {
                return None;
            }
            let evaluation = serde_json::from_slice(&bytes[at + 1..]).ok()?;
            reads.include();
            Some(evaluation)
        };
        if let Some(evaluation) = read() {
            let _hit = span("evaluation reused");
            return Ok(evaluation);
        }
    }
    let (result, reads) = cache::recording(|| pf_eval::evaluate_with_options(&absolute, options));
    let evaluated = result?;
    if let Ok(mut bytes) = serde_json::to_vec(&reads) {
        bytes.push(b'\n');
        if serde_json::to_writer(&mut bytes, &evaluated).is_ok() {
            cache::put("evaluation", &key, &bytes);
        }
    }
    Ok(evaluated)
}

/// Build a sheet, or load a saved build and build it again: evaluate it with
/// `config`, read what lies beside its sheets, add the attribute values in
/// `inputs`, and run [`build`]. A saved build keeps the files and inputs it
/// was built with; whatever it derived is dropped and derived again.
pub fn load(
    root: &Path,
    config: BTreeMap<String, Value>,
    inputs: &[PathBuf],
) -> Result<Built, Box<dyn std::error::Error>> {
    load_for(root, config, inputs, Wanted::Everything)
}

/// [`load`], deriving what `wanted` reads.
pub fn load_for(
    root: &Path,
    config: BTreeMap<String, Value>,
    inputs: &[PathBuf],
    wanted: Wanted,
) -> Result<Built, Box<dyn std::error::Error>> {
    load_with_libraries(root, config, inputs, wanted, BTreeMap::new())
}

/// Build a sheet with explicit working copies for selected libraries.
/// Other dependencies still come from the sheet's own manifest.
pub fn load_with_libraries(
    root: &Path,
    config: BTreeMap<String, Value>,
    inputs: &[PathBuf],
    wanted: Wanted,
    libraries: BTreeMap<String, PathBuf>,
) -> Result<Built, Box<dyn std::error::Error>> {
    let everything = wanted == Wanted::Everything;
    let mut sources = BTreeMap::new();
    let (design, diagnostics, mut layouts) = if root.extension().is_some_and(|ext| ext == "json") {
        if !config.is_empty() {
            return Err("--config requires a .star source".into());
        }
        #[derive(serde::Deserialize)]
        struct Saved {
            #[serde(flatten)]
            design: Design,
            #[serde(default)]
            layouts: Layouts,
        }
        let saved: Saved = serde_json::from_slice(&pf_eval::cache::read(root)?)?;
        (saved.design, vec![], saved.layouts)
    } else {
        let options = pf_eval::EvaluateOptions {
            config,
            libraries,
            ..Default::default()
        };
        let evaluated = {
            let _span = span("evaluate");
            evaluate_sheet(root, &options)?
        };
        let mut layouts = {
            let _span = span("layouts");
            layouts(&evaluated)?
        };
        // The project's own sheets; a library's is a leaf nobody opens. A
        // root given by its bare name, `plant.star`, has an empty folder,
        // which is where it is run.
        let project = (root.parent())
            .filter(|folder| !folder.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let project = project
            .canonicalize()
            .unwrap_or_else(|_| project.to_owned());
        let canonical = |file: &Path| file.canonicalize().unwrap_or_else(|_| file.to_owned());
        let roots = pf_eval::ModuleRoots {
            project_root: project.clone(),
            std_root: pf_eval::standard_root()?,
            libraries: pf_eval::library_roots(root, &options)?
                .into_iter()
                .map(|(name, path)| (name, canonical(&path)))
                .collect(),
        };
        // What a module of type `ty` holds that `sheet` wrote, rather than a
        // library's function it called.
        let writes = |ty: &str, sheet: &Path| {
            let mut writes: Vec<Writes> = (evaluated.written.iter())
                .filter_map(|(path, written)| {
                    let part = evaluated.instance(path)?;
                    let parent = pf_aspects::sheet_of(part)?;
                    let name = part.name();
                    (evaluated.instance(parent)?.ty.as_deref() == Some(ty)
                        && canonical(&written.file) == sheet)
                        .then(|| Writes {
                            from: written.from,
                            to: written.to,
                            name: name.to_owned(),
                        })
                })
                .collect();
            writes.sort();
            writes.dedup();
            writes
        };
        let mut sheets: Vec<PathBuf> = vec![];
        for (ty, file) in evaluated
            .sheets
            .iter()
            .filter(|(ty, _)| !ty.starts_with('@'))
        {
            let text = pf_eval::cache::read_to_string(file)?;
            let sheet = canonical(file);
            sheets.push(file.clone());
            // Its layout sheet, kept by its own label beside it.
            let layout = match pf_eval::layout::layout_sheet_of(file)
                .filter(|l| pf_eval::cache::is_file(l))
            {
                Some(path) => {
                    let label = roots.label(&canonical(&path));
                    sources.insert(
                        label.clone(),
                        Sheet {
                            file: label.clone(),
                            text: pf_eval::cache::read_to_string(&path)?,
                            layout: None,
                            writes: writes(ty, &canonical(&path)),
                            names: vec![],
                        },
                    );
                    sheets.push(path);
                    Some(label)
                }
                None => None,
            };
            sources.insert(
                ty.clone(),
                Sheet {
                    file: roots.label(&sheet),
                    text,
                    layout,
                    writes: writes(ty, &sheet),
                    names: vec![],
                },
            );
        }
        // Where each name in them is defined, and the files that leads to.
        let navigated = match everything {
            true => {
                let _span = span("sources");
                pf_eval::navigation::files(&roots, &sheets)
            }
            false => Default::default(),
        };
        for (label, read) in navigated {
            let names = (read.names.into_iter())
                .map(|n| {
                    (
                        n.line,
                        n.from,
                        n.to,
                        n.to_place.file,
                        n.to_place.line,
                        n.to_place.column,
                    )
                })
                .collect();
            let sheet = sources.entry(label.clone()).or_insert_with(|| Sheet {
                file: label,
                text: read.text,
                layout: None,
                writes: vec![],
                names: vec![],
            });
            sheet.names = names;
        }
        // Each part type's front view, from the model its solid names.
        let _views = span("views");
        let (views, models, behind, unread) =
            files::views(&evaluated.design, &layouts.parts, &roots, root, everything);
        drop(_views);
        layouts.views = views;
        layouts.models = models;
        layouts.behind = behind;
        let mut diagnostics = evaluated.diagnostics;
        diagnostics.extend(unread);
        (evaluated.design, diagnostics, layouts)
    };
    for file in inputs {
        let input = Input::parse(&pf_eval::cache::read_to_string(file)?)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        layouts.inputs.insert(name.into_owned(), input);
    }
    let mut built = {
        let _span = span("build");
        build_for(design, diagnostics, layouts, wanted)?
    };
    if everything {
        built.sources = sources;
    }
    // A saved build has no repository to look at.
    if everything && root.extension().is_some_and(|ext| ext == "star") {
        built.commit = commit(
            root.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        );
    }
    Ok(built)
}

/// What a project can use: each library, its files, and per file the types
/// it defines, with their kind, the first line of their doc, and what each
/// constructor makes, as `pf library` lists it.
pub fn catalogue(project: &Path) -> Result<Vec<pf_eval::catalogue::Library>, pf_eval::EvalError> {
    pf_eval::catalogue::libraries(project)
}

/// The wiring every assembly with a policy was given, by the lock file
/// beside the sheet it was built from. One lock per sheet: every instance
/// of it is wired by the same rule from the same points, so the first one
/// speaks for all. A sheet of a library the design loads (`@lib/...`) is
/// the library's, not the design's: no lock is written into it, and what
/// its policy derives is derived again on every build.
pub fn locks(
    root: &Path,
    config: BTreeMap<String, Value>,
) -> Result<BTreeMap<PathBuf, Lock>, Box<dyn std::error::Error>> {
    if root.extension().is_some_and(|ext| ext == "json") {
        return Err(
            "pf lock reads a .star source: a lock is written beside the sheet it ports".into(),
        );
    }
    let options = pf_eval::EvaluateOptions {
        config,
        ..Default::default()
    };
    let evaluated = evaluate_sheet(root, &options)?;
    let sheets = evaluated.sheets.clone();
    let files = layouts(&evaluated)?;
    let built = build(evaluated.design, evaluated.diagnostics, files)?;
    let mut written = BTreeMap::new();
    for module in (built.design.instances.iter()).filter(|i| i.aspects.contains_key("realized")) {
        let Some(sheet) = (module.ty.as_ref())
            .filter(|ty| !ty.starts_with('@'))
            .and_then(|ty| sheets.get(ty))
        else {
            continue;
        };
        let name = lock_name(
            &Path::new(&files::layout_sheet(module))
                .file_name()
                .unwrap_or_default()
                .to_string_lossy(),
        );
        written
            .entry(sheet.with_file_name(name))
            .or_insert_with(|| pf_wiring::lock_of(&built.design, &module.path));
    }
    Ok(written)
}
