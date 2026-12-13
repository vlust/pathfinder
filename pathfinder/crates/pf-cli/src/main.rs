use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Args, Parser, Subcommand, ValueEnum};
use pf_build::{Built, Domain};

mod comments;
mod editor;
mod explore;
mod mcp;
mod model;
mod pictures;
mod relay;
mod render;
mod requests;
mod serve;
mod sessions;
#[cfg(test)]
mod types;
mod watch;
mod workspace;

#[derive(Parser)]
#[command(
    name = "pf",
    version,
    about = "Build and browse Pathfinder system graphs"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Source {
    /// Root .star file or an existing design.json
    root: PathBuf,
    /// Override NAME or INSTANCE/PATH.NAME with a JSON value; repeat for multiple keys
    #[arg(long, value_name = "NAME=JSON", value_parser = parse_config)]
    config: Vec<(String, serde_json::Value)>,
    /// Attribute values from outside the source, {"source": ..., "values": {PATH: {NAME: VALUE}}}; repeat to add files
    #[arg(long, value_name = "INPUT.JSON")]
    input: Vec<PathBuf>,
}

#[derive(Args)]
struct Findings {
    #[command(flatten)]
    source: Source,
    /// List only the findings of this check, `wiring` say; repeat for several
    #[arg(long, value_name = "CHECK")]
    check: Vec<String>,
    /// List only the findings with this outcome; repeat for several
    #[arg(long, value_enum)]
    outcome: Vec<OutcomeArg>,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum OutcomeArg {
    Pass,
    Fail,
    Advisory,
    Insufficient,
    NotApplicable,
}

impl OutcomeArg {
    fn outcome(self) -> pf_build::Outcome {
        match self {
            OutcomeArg::Pass => pf_build::Outcome::Pass,
            OutcomeArg::Advisory => pf_build::Outcome::Advisory,
            OutcomeArg::Fail => pf_build::Outcome::Fail,
            OutcomeArg::Insufficient => pf_build::Outcome::Insufficient,
            OutcomeArg::NotApplicable => pf_build::Outcome::NotApplicable,
        }
    }
}

#[derive(Args)]
struct Build {
    #[command(flatten)]
    source: Source,
    /// Output directory
    #[arg(short, long, default_value = "out")]
    output: PathBuf,
    /// Compare with a previous design.json (read before replacing output)
    #[arg(long, value_name = "DESIGN.JSON")]
    against: Option<PathBuf>,
}

#[derive(Args)]
struct Watch {
    #[command(flatten)]
    build: Build,
    /// Address, or bare port, for the built-in viewer server
    #[arg(long, value_name = "ADDR", default_value = "127.0.0.1:8000")]
    serve: String,
    /// Rebuild only, without serving the viewer
    #[arg(long)]
    no_serve: bool,
    /// Let the viewer start a T3 Code thread from comments: `here` in this
    /// folder, so its edits rebuild live, or `worktree` in a new git worktree
    #[arg(long, value_enum, env = "PF_T3", value_name = "WHERE")]
    t3: Option<sessions::T3>,
    /// The agent a copied command starts on the comments' prompt
    #[arg(
        long,
        env = "PF_AGENT",
        default_value = "claude",
        value_name = "COMMAND"
    )]
    agent: String,
    /// The editor the viewer opens a line of a sheet in, Alt-clicked: a
    /// command, with `{file}`, `{line}` and `{column}` where it takes them.
    /// Without it, $VISUAL or $EDITOR when that is Zed, VS Code, VSCodium,
    /// Cursor or Sublime Text
    #[arg(long, env = "PF_EDITOR", value_name = "COMMAND")]
    editor: Option<String>,
}

/// How the workspace is served, and how it starts sessions.
#[derive(Args)]
struct Opening {
    /// Address, or bare port, for the workspace
    #[arg(long, value_name = "ADDR", default_value = "127.0.0.1:8000")]
    serve: String,
    /// Serve it without opening it in the browser
    #[arg(long)]
    no_browser: bool,
    /// What changes are compared with: a commit, a branch or a tag; the
    /// workspace can choose another
    #[arg(long, default_value = "HEAD", value_name = "REF")]
    base: String,
    /// Where a T3 Code thread a comment starts works: `here`, the project's
    /// folder, so its edits show in the workspace as they are saved, or
    /// `worktree`. `here` by default where `t3` is installed
    #[arg(long, value_enum, env = "PF_T3", value_name = "WHERE")]
    t3: Option<sessions::T3>,
    /// The agent a copied command starts on the comments' prompt
    #[arg(
        long,
        env = "PF_AGENT",
        default_value = "claude",
        value_name = "COMMAND"
    )]
    agent: String,
    /// The editor a line of a sheet is opened in, Alt-clicked: a command,
    /// with `{file}`, `{line}` and `{column}` where it takes them
    #[arg(long, env = "PF_EDITOR", value_name = "COMMAND")]
    editor: Option<String>,
}

impl Opening {
    fn options(self, project: PathBuf) -> workspace::Options {
        // A workspace is where threads are started from: where T3 Code is
        // installed it starts them in the project unless told otherwise.
        let t3 = self.t3.or_else(|| {
            std::process::Command::new("t3")
                .arg("--version")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
                .then_some(sessions::T3::Here)
        });
        workspace::Options {
            project,
            serve: self.serve,
            browser: !self.no_browser,
            sessions: sessions::Sessions {
                t3,
                agent: self.agent,
            },
            editor: self.editor,
            base: self.base,
        }
    }
}

#[derive(Args)]
#[command(after_long_help = RENDER_HELP)]
struct Render {
    #[command(flatten)]
    source: Source,
    /// Output directory of the build
    #[arg(short, long, default_value = "out")]
    output: PathBuf,
    /// Where the PNG files go: <OUTPUT>/render by default
    #[arg(long, value_name = "DIR")]
    images: Option<PathBuf>,
    /// The module or assembly drawn, by instance path, with every assembly
    /// inside it: `plant/cabinet` for one cabinet of a plant. The design's
    /// root by default
    #[arg(long, value_name = "PATH")]
    scope: Option<String>,
    /// A view to draw; repeat for more. Every view that applies by default.
    /// One asked for that nothing in the scope has is an error
    #[arg(long, value_enum)]
    view: Vec<RenderView>,
    /// One block of the schematic to draw, by its name: a function's, or a
    /// module's whose sheet names none, `--block "24 V supply"`. Every
    /// block of every sheet in the scope by default. A name no sheet there
    /// has is an error that lists the blocks there are
    #[arg(long, value_name = "NAME")]
    block: Option<String>,
    /// The size of each picture fitted whole, in pixels
    #[arg(long, value_name = "WIDTHxHEIGHT", default_value = "1600x1000", value_parser = parse_size)]
    size: (u32, u32),
    /// How long the page may take to start, and each picture to draw, in
    /// seconds
    #[arg(long, value_name = "SECONDS", default_value_t = 60)]
    timeout: u64,
    /// The Chrome or Chromium to draw with. Without it, one on the PATH
    /// (chromium, google-chrome), in macOS's Applications, or the newest
    /// Chromium Playwright installed
    #[arg(long, env = "PF_BROWSER", value_name = "PATH")]
    browser: Option<PathBuf>,
}

const RENDER_HELP: &str = "\
Views, in the light theme, nothing selected:
  schematic  a module's sheet, once per domain it has. The scope's and each
             assembly's sheet fitted whole, schematic-electrical.png, is an
             overview. Each block of every sheet is drawn alone at one scale
             that reads, as large as the block is, in a folder of the
             domain's: schematic-electrical/24_V_supply.png. A block is a
             function's frame, or the whole sheet of a module that names
             no function; a module's own sheet is drawn below its path.
  layout     an assembly as laid out: a cabinet's plate with each face of its
             enclosure beside it, a harness's formboard, a board, a rack
  3d         an assembly's 3D scene, from two fixed cameras:
               3d-front.png  square to its front: a cabinet or a rack level
                             from the door side, its door open to the left and
                             seen edge-on; a board from straight above
               3d-iso.png    isometric, from the front right corner raised
                             35°, so the open door hides none of the plate

Each picture but a block is fitted whole into --size. Each is
<IMAGES>/<scope path>/<view>.png, for the scope and for every assembly and
module inside it, e.g. out/render/plant/cabinet/layout.png. The paths written
are printed one per line, after the build's summary.";

#[derive(Clone, Copy, ValueEnum)]
enum RenderView {
    Schematic,
    Layout,
    #[value(name = "3d")]
    Scene,
}

impl RenderView {
    /// The view as the viewer names it.
    fn page_name(self) -> &'static str {
        match self {
            RenderView::Schematic => "schematic",
            RenderView::Layout => "layout",
            RenderView::Scene => "scene",
        }
    }
}

fn parse_size(raw: &str) -> Result<(u32, u32), String> {
    let (width, height) = raw
        .split_once(['x', 'X'])
        .ok_or("expected WIDTHxHEIGHT, e.g. 1600x1000")?;
    // Narrower than this, the viewer wraps its toolbar or stacks its
    // sidebar under the drawing.
    let side = |one: &str, least: u32| -> Result<u32, String> {
        let value: u32 = one
            .trim()
            .parse()
            .map_err(|_| format!("{one:?} is not a number of pixels"))?;
        if !(least..=8000).contains(&value) {
            return Err(format!("{value} px is outside {least} to 8000"));
        }
        Ok(value)
    };
    Ok((side(width, 600)?, side(height, 300)?))
}

#[derive(Args)]
struct Zen {
    /// Root .star file
    root: PathBuf,
    /// Override NAME or INSTANCE/PATH.NAME with a JSON value; repeat for multiple keys
    #[arg(long, value_name = "NAME=JSON", value_parser = parse_config)]
    config: Vec<(String, serde_json::Value)>,
    /// Write nothing; list each file that is missing, differs or is left
    /// over, and exit with 1 when there is one
    #[arg(long)]
    check: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum DomainArg {
    Electrical,
    Fluidic,
    Network,
}

#[derive(Args)]
#[command(args_conflicts_with_subcommands = true)]
struct Library {
    #[command(subcommand)]
    command: Option<LibraryCommand>,
    /// The project's directory; the current one by default
    #[arg(default_value = ".")]
    project: PathBuf,
    /// Print the catalogue as JSON: per type its record as it describes
    /// itself, and the line that defines it
    #[arg(long)]
    json: bool,
}

#[derive(Subcommand)]
enum LibraryCommand {
    /// Measure a STEP or STL in its own axes before declaring a Solid
    Model {
        /// The manufacturer's model file
        file: PathBuf,
        /// Draw all six sides, labelled with the right and up axes
        #[arg(long)]
        svg: Option<PathBuf>,
        /// Print bounds, size, triangle count and model problems as JSON
        #[arg(long)]
        json: bool,
    },
    /// Print the types of every library the project can load that hold
    /// every word, best first, one line a type: the types one function
    /// made together under one line, with the values that tell them apart.
    /// A word is found in a type's names, part number, the words of the
    /// types it is under, maker, series, the function that made it, values,
    /// mating face or doc; `24v` finds `24 V`. When none holds every word,
    /// those that hold most, with the words each lacks
    Find {
        /// Words to search for: an MPN, a maker, a kind, a rating such as 24v
        #[arg(required_unless_present_any = ["kind", "maker"])]
        words: Vec<String>,
        /// Only types under the type with this word, `contactor`, or with
        /// this word in its word, `supply`, or under this type,
        /// `pf.Contactor3`
        #[arg(long)]
        kind: Vec<String>,
        /// Only parts whose maker's name holds this, `abb`
        #[arg(long)]
        maker: Vec<String>,
        /// Every type that holds the words, however faintly, the types one
        /// function made under it
        #[arg(long)]
        all: bool,
        /// Print the rows as JSON: each type's name, load line, usage, path
        /// in the tree, maker and part number, as `pf mcp`'s library_find
        /// gives them
        #[arg(long)]
        json: bool,
        /// The project's directory; the current one by default
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
    /// Print one type whole: where it is and how a sheet loads it, the
    /// types it is under and those under it, doc, part values, datasheet
    /// and what it leaves unread, its ports, what a call takes, attributes,
    /// landings and how it mates
    Show {
        /// Its name in its file, its type's name, its part number or its
        /// designation
        name: String,
        /// Print it as JSON, as `pf mcp`'s library_show gives it
        #[arg(long)]
        json: bool,
        /// The project's directory; the current one by default
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
    /// Write every type of every library the project can load, evaluated,
    /// to one SQLite database in the project's out/, and print where it is,
    /// its tables and a query: choose a part by asking it with sqlite3,
    /// then `show` the one or two that answer
    Build {
        /// The project's directory; the current one by default
        #[arg(default_value = ".")]
        project: PathBuf,
    },
    /// Serve the explorer of one library, kept current as its files change
    /// (Ctrl-C to stop)
    Serve {
        /// The library's directory, which its own pathfinder.json names
        #[arg(default_value = ".")]
        library: PathBuf,
        /// Address, or bare port, for the explorer
        #[arg(long, value_name = "ADDR", default_value = "127.0.0.1:8100")]
        serve: String,
        /// The editor the explorer opens a type's lines in: a command, with
        /// `{file}`, `{line}` and `{column}` where it takes them. Without it,
        /// $VISUAL or $EDITOR when that is a known editor
        #[arg(long, env = "PF_EDITOR", value_name = "COMMAND")]
        editor: Option<String>,
        /// Let the explorer start a T3 Code thread to add or repair a part:
        /// `here` in the library's folder, so its edits show as they are
        /// saved, or `worktree` in a new git worktree of it
        #[arg(long, value_enum, env = "PF_T3", value_name = "WHERE")]
        t3: Option<sessions::T3>,
        /// The agent a copied command starts on a request's prompt
        #[arg(
            long,
            env = "PF_AGENT",
            default_value = "claude",
            value_name = "COMMAND"
        )]
        agent: String,
    },
    /// Check one library: every file reads; list each bought part with no
    /// datasheet and each value its source does not state; build each
    /// sheet in its tests/ and list what its checks found. Fails when a
    /// file cannot be read, or a test sheet does not build or fails its
    /// checks
    Check {
        /// The library: its name as the project loads it (`parts`, `@parts`,
        /// `@pf`, `//lib`), or its directory, which its own pathfinder.json
        /// names
        #[arg(default_value = ".")]
        library: String,
        /// The project's directory; the current one by default
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
    /// Pin a git library of the nearest pathfinder.json to a commit, and
    /// fetch it: the remote's HEAD, or what --rev names
    Update {
        /// The library's name, as `@name/` loads it
        name: String,
        /// A branch, tag or commit of its repository
        #[arg(long)]
        rev: Option<String>,
        /// The project's directory; the current one by default
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
}

#[derive(Subcommand)]
enum Command {
    /// Start a project in a new folder: a manifest, a design that builds,
    /// a library of its own and a first commit; then open it
    New {
        /// The folder to start it in, empty or not there yet
        dir: PathBuf,
        /// Write the project without opening it
        #[arg(long)]
        no_open: bool,
        #[command(flatten)]
        open: Opening,
    },
    /// Open a project in the browser. Browse or create designs, inspect
    /// libraries, review changes as files are saved and work with one
    /// T3 Code session per design (Ctrl-C to stop)
    Develop {
        /// A folder of the project; the current one by default
        #[arg(default_value = ".")]
        project: PathBuf,
        #[command(flatten)]
        open: Opening,
    },
    /// Write design.json and standalone engineering and manufacturing HTML pages
    Build(Build),
    /// Validate a design, printing diagnostics and failing on errors
    Check(Source),
    /// Print a JSON array of connectivity nodes
    Netlist {
        #[command(flatten)]
        source: Source,
        #[arg(long, value_enum, default_value = "electrical")]
        domain: DomainArg,
    },
    /// Print the engineering check findings as JSON: a count of every
    /// finding by check and outcome, then the findings asked for
    Findings(Findings),
    /// Print a JSON bill of materials grouped by nearest assembly
    Bom(Source),
    /// Print physical electrical connection endpoints and conductor assignments
    Connections(Source),
    /// Print declared material cut lengths, once per physical instance
    Cutlist(Source),
    /// Print each harness's termination tables: per connector, every cavity
    /// with its conductor, colour, size, strip length and contact or ferrule
    Terminations(Source),
    /// Print each harness's label list: every label's text, its marker, and
    /// where it goes
    Labels(Source),
    /// Print each system's cable list: every harness and cable at its top level
    Cables(Source),
    /// Port the wiring a policy derives: write each of the project's sheets' .wiring.lock.json beside it, never into a library
    Lock(Source),
    /// Write each board's Zener package beside its sheet, <sheet>.pcb/, for
    /// `pcb layout`; with --check, write nothing and fail on any file that
    /// is missing, differs or is left over
    Zen(Zen),
    /// Build, then write PNG pictures of the design's views: its schematics,
    /// each assembly's layout and its 3D scene, drawn by a headless Chrome
    Render(Render),
    /// Rebuild on .star changes and serve the viewer live (Ctrl-C to stop)
    Watch(Watch),
    /// Print what a project can use: each library, and per kind of part or
    /// type how many it has and who makes them; `find` searches them and
    /// `show` reads one
    Library(Library),
    /// Serve the language server on stdio, for editor navigation and hover
    Lsp,
    /// Serve the viewer a person has open as MCP tools on stdio, for an
    /// agent: what is on screen, and acting on it (select, follow,
    /// highlight), relayed through the `pf watch` serving the page; and
    /// the libraries of the project here, found and shown as `pf library
    /// find --json` and `show --json` give them
    Mcp {
        /// Address, or bare port, of the `pf watch` server
        #[arg(long, value_name = "ADDR", default_value = "127.0.0.1:8000")]
        serve: String,
    },
    /// Compare two designs record by record and print every difference, by
    /// record and field; exit with 1 when they differ
    Diff {
        /// The design before: a design.json, or a root .star file to build
        old: PathBuf,
        /// The design after: a design.json, or a root .star file to build
        new: PathBuf,
    },
}

fn parse_config(raw: &str) -> Result<(String, serde_json::Value), String> {
    let (name, value) = raw.split_once('=').ok_or("expected NAME=JSON")?;
    if name.is_empty() {
        return Err("config name cannot be empty".into());
    }
    let value = serde_json::from_str(value).map_err(|e| format!("invalid config JSON: {e}"))?;
    Ok((name.into(), value))
}

fn load(source: &Source) -> Result<Built, Box<dyn Error>> {
    load_for(source, pf_build::Wanted::Everything)
}

/// A build for a report of the design and its findings, which reads no
/// scene and no source text.
fn report(source: &Source) -> Result<Built, Box<dyn Error>> {
    load_for(source, pf_build::Wanted::Findings)
}

fn load_for(source: &Source, wanted: pf_build::Wanted) -> Result<Built, Box<dyn Error>> {
    let built = pf_build::load_for(&source.root, config(source)?, &source.input, wanted)?;
    for diagnostic in &built.derived.diagnostics {
        eprintln!(
            "{:?} {}: {}",
            diagnostic.level, diagnostic.at, diagnostic.message
        );
    }
    Ok(built)
}

/// The `--config` overrides, each named once.
fn config(source: &Source) -> Result<BTreeMap<String, serde_json::Value>, Box<dyn Error>> {
    let mut config = BTreeMap::new();
    for (name, value) in &source.config {
        if config.insert(name.clone(), value.clone()).is_some() {
            return Err(format!("duplicate config override {name:?}").into());
        }
    }
    Ok(config)
}

/// A design as JSON: a saved design.json read as written, so one from
/// another version compares too, or a sheet built now.
fn design(path: &Path) -> Result<serde_json::Value, Box<dyn Error>> {
    if path.extension().is_some_and(|e| e == "json") {
        return Ok(serde_json::from_str(&fs::read_to_string(path)?)?);
    }
    let built = load(&Source {
        root: path.to_owned(),
        config: vec![],
        input: vec![],
    })?;
    Ok(serde_json::to_value(&built)?)
}

fn baseline(build: &Build) -> Result<Option<Built>, Box<dyn Error>> {
    build
        .against
        .as_ref()
        .map(|path| {
            load(&Source {
                root: path.clone(),
                config: vec![],
                // A saved build carries the inputs it was built with.
                input: vec![],
            })
        })
        .transpose()
}

fn build(build: &Build) -> Result<(), Box<dyn Error>> {
    let previous = baseline(build)?;
    build_against(build, previous.as_ref()).map(drop)
}

fn build_against(build: &Build, previous: Option<&Built>) -> Result<Built, Box<dyn Error>> {
    let built = load(&build.source)?;
    if previous.is_some_and(|old| old.design.root != built.design.root) {
        return Err("comparison requires designs with the same root instance".into());
    }
    let json = {
        let _span = pf_eval::timing::span("design.json");
        serde_json::to_string_pretty(&built)? + "\n"
    };
    let page = {
        let _span = pf_eval::timing::span("index.html");
        pf_build::render_live_html(&built, previous)?
    };
    let _span = pf_eval::timing::span("write");
    fs::create_dir_all(&build.output)?;
    // Rename complete files so HTTP polling never reads a partial JSON write.
    publish_pages(&build.output, &page)?;
    publish(&build.output.join("design.json"), &json)?;
    // The sheets beside the design, so a page that is watching shows the
    // source of the build it shows.
    publish(
        &build.output.join("sources.json"),
        &serde_json::to_string(&built.sources)?,
    )?;
    publish_status(&build.output, "ready", None, Some(&page))?;
    print!("{}", pf_build::summary(&built, previous));
    println!("viewer: {}", build.output.join("index.html").display());
    println!(
        "manufacturing: {}",
        build.output.join("manufacturing.html").display()
    );
    Ok(built)
}

/// Build, then draw the pictures `args` asks for and print their paths.
fn draw(args: Render) -> Result<(), Box<dyn Error>> {
    let images = args
        .images
        .clone()
        .unwrap_or_else(|| args.output.join("render"));
    let views: Vec<&str> = args.view.iter().map(|one| one.page_name()).collect();
    let build = Build {
        source: args.source,
        output: args.output,
        against: None,
    };
    // Rendering a JSON snapshot must not overwrite it or its source map.
    let snapshot = if build
        .source
        .root
        .extension()
        .is_some_and(|ext| ext == "json")
    {
        let built = load(&build.source)?;
        print!("{}", pf_build::summary(&built, None));
        Some(if build.source.input.is_empty() {
            pf_build::render_snapshot(&built, &design(&build.source.root)?)?
        } else {
            pf_build::render_html(&built)?
        })
    } else {
        build_against(&build, None)?;
        None
    };
    let written = render::render(&render::Request {
        snapshot,
        page: &build.output.join("index.html"),
        images: &images,
        scope: args.scope.as_deref(),
        views: &views,
        block: args.block.as_deref(),
        size: args.size,
        timeout: std::time::Duration::from_secs(args.timeout),
        browser: args.browser.as_deref(),
    })?;
    for file in written {
        println!("{}", file.display());
    }
    Ok(())
}

/// Published separately from the last good graph so a failed source build can
/// never leave its old engineering results looking current.
fn publish_status(
    output: &Path,
    state: &str,
    error: Option<&str>,
    page: Option<&pf_build::LivePage>,
) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(output)?;
    let revision = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos()
        .to_string();
    // The viewer the page is assembled from: a page served live reloads
    // itself when it changes, as it does under `PF_VIEWER`.
    let status = serde_json::json!({
        "version": 1, "state": state, "revision": revision, "error": error,
        "viewer": page.map(|p| &p.viewer), "graph": page.map(|p| &p.graph),
    });
    publish(
        &output.join("build-status.json"),
        &serde_json::to_string(&status)?,
    )?;
    Ok(())
}

// A live viewer refreshes the same tables it would have read on opening
// index.html, so a download after an edit uses the current instructions.
fn publish_pages(output: &Path, page: &pf_build::LivePage) -> std::io::Result<()> {
    publish(&output.join("index.html"), &page.html)?;
    publish(&output.join("bench.json"), &page.bench)?;
    publish(&output.join("manufacturing.html"), &page.manufacturing)
}

fn publish(path: &Path, contents: &str) -> std::io::Result<()> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = fs::write(&temp, contents).and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

/// Write the wiring every assembly with a policy was given, beside the sheet
/// it was built from. Later builds keep those names and values and report
/// every difference the rule makes, so a change to a rule or a sheet is a
/// finding and a diff, never a silent change on the shop floor.
/// The findings of a build, counted first: by check, how many of each
/// outcome, over every finding, so what is left to fix shows before any of
/// it; then the findings of the checks and outcomes asked for, or all.
fn findings(args: &Findings) -> Result<String, Box<dyn Error>> {
    let built = report(&args.source)?;
    let all = &built.derived.findings;
    let mut summary: BTreeMap<&str, BTreeMap<pf_build::Outcome, usize>> = BTreeMap::new();
    for finding in all {
        *(summary.entry(&finding.check).or_default())
            .entry(finding.outcome)
            .or_default() += 1;
    }
    if let Some(unknown) = (args.check.iter()).find(|c| !summary.contains_key(c.as_str())) {
        let checks: Vec<&str> = summary.keys().copied().collect();
        return Err(format!(
            "no finding is of check {unknown}; this design's checks are {}",
            checks.join(", ")
        )
        .into());
    }
    let outcomes: Vec<pf_build::Outcome> = args.outcome.iter().map(|o| o.outcome()).collect();
    let listed: Vec<&pf_build::Finding> = (all.iter())
        .filter(|f| args.check.is_empty() || args.check.contains(&f.check))
        .filter(|f| outcomes.is_empty() || outcomes.contains(&f.outcome))
        .collect();
    // A struct, so the count is written before the findings.
    #[derive(serde::Serialize)]
    struct Listed<'a> {
        summary: BTreeMap<&'a str, BTreeMap<pf_build::Outcome, usize>>,
        findings: Vec<&'a pf_build::Finding>,
    }
    Ok(serde_json::to_string_pretty(&Listed {
        summary,
        findings: listed,
    })?)
}

fn lock(source: &Source) -> Result<(), Box<dyn Error>> {
    let written = pf_build::locks(&source.root, config(source)?)?;
    if written.is_empty() {
        println!("nothing to lock: no assembly here has a wiring policy");
    }
    for (file, lock) in written {
        fs::write(&file, serde_json::to_string_pretty(&lock)? + "\n")?;
        println!(
            "locked {} {}s: {}",
            lock.conductors.len(),
            pf_build::words(Domain::Electrical.as_str()).built(),
            file.display()
        );
    }
    Ok(())
}

/// Write the Zener package of every board in the design beside the sheet it
/// is built from, or with `--check` say what writing would change. A
/// package is generated whole: its `.zen` files and footprints are replaced,
/// one left from an earlier run is removed, and `layout/`, where the board
/// is laid out, is never touched.
fn zen(args: &Zen) -> Result<ExitCode, Box<dyn Error>> {
    let mut config = BTreeMap::new();
    for (name, value) in &args.config {
        if config.insert(name.clone(), value.clone()).is_some() {
            return Err(format!("duplicate config override {name:?}").into());
        }
    }
    let options = pf_eval::EvaluateOptions {
        config,
        ..Default::default()
    };
    let evaluation = pf_eval::evaluate_with_options(&args.root, &options)?;
    for diagnostic in &evaluation.diagnostics {
        eprintln!(
            "{:?} {}: {}",
            diagnostic.level, diagnostic.at, diagnostic.message
        );
    }
    // A footprint is named as `load()` names a file, from the root sheet.
    let roots = pf_eval::ModuleRoots {
        project_root: args.root.parent().unwrap_or(Path::new(".")).to_owned(),
        std_root: pf_eval::standard_root()?,
        libraries: pf_eval::library_roots(&args.root, &options)?,
    };
    let read = |label: &str| -> Result<String, String> {
        let file = roots
            .resolve(label, &args.root)
            .map_err(|e| e.to_string())?;
        fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))
    };
    let boards = pf_board::zen::boards(&evaluation.design);
    if boards.is_empty() {
        println!("nothing to write: no layout sheet here says Board()");
        return Ok(ExitCode::SUCCESS);
    }
    let mut packages: BTreeMap<PathBuf, (String, pf_board::zen::Files)> = BTreeMap::new();
    for board in boards {
        let ty = board.ty.clone().unwrap_or_default();
        let sheet = evaluation
            .sheets
            .get(&ty)
            .ok_or_else(|| format!("{}: no sheet is known for {ty}", board.path))?;
        let dir = PathBuf::from(pf_board::package_dir(&sheet.to_string_lossy()));
        let files =
            pf_board::zen::package(&evaluation.design, &board.path, &evaluation.order, &read)?;
        match packages.get(&dir) {
            Some((other, written)) if *written != files => {
                return Err(format!(
                    "{} and {other} are boards of one sheet that come out different; {} holds one package",
                    board.path,
                    dir.display()
                )
                .into())
            }
            Some(_) => {}
            None => {
                packages.insert(dir, (board.path.clone(), files));
            }
        }
    }
    let mut changed = vec![];
    for (dir, (_, files)) in &packages {
        let stale = left_over(dir, files)?;
        if args.check {
            for (path, text) in files {
                let file = dir.join(path);
                match fs::read_to_string(&file) {
                    Err(_) => changed.push(format!("missing: {}", file.display())),
                    Ok(now) if now != *text => changed.push(format!("differs: {}", file.display())),
                    Ok(_) => {}
                }
            }
            changed.extend(
                stale
                    .iter()
                    .map(|file| format!("left over: {}", file.display())),
            );
            continue;
        }
        for (path, text) in files {
            let file = dir.join(path);
            if let Some(parent) = file.parent() {
                fs::create_dir_all(parent)?;
            }
            if fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
                fs::write(&file, text)?;
            }
        }
        for file in &stale {
            fs::remove_file(file)?;
        }
        println!("wrote {}: {} files", dir.display(), files.len());
    }
    if !changed.is_empty() {
        for line in &changed {
            println!("{line}");
        }
        return Ok(ExitCode::from(1));
    }
    if args.check {
        println!(
            "up to date: {} package{}",
            packages.len(),
            if packages.len() == 1 { "" } else { "s" }
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// The files an earlier `pf zen` wrote into a package that this one does
/// not: a `.zen` beside `pcb.toml`, a footprint in `footprints/`, a symbol
/// in `symbols.kicad_symdir/`.
fn left_over(dir: &Path, files: &pf_board::zen::Files) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut found = vec![];
    for (sub, extension) in [
        ("", "zen"),
        ("footprints", "kicad_mod"),
        ("symbols.kicad_symdir", "kicad_sym"),
    ] {
        let Ok(entries) = fs::read_dir(dir.join(sub)) else {
            continue;
        };
        for entry in entries {
            let path = entry?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let relative = if sub.is_empty() {
                name.into_owned()
            } else {
                format!("{sub}/{name}")
            };
            if path.extension().is_some_and(|e| e == extension) && !files.contains_key(&relative) {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

fn run() -> Result<ExitCode, Box<dyn Error>> {
    match Cli::parse().command {
        Command::Build(args) => build(&args)?,
        Command::Check(source) => print!("{}", pf_build::verdict(&report(&source)?)),
        Command::Netlist { source, domain } => {
            let built = report(&source)?;
            let domain = match domain {
                DomainArg::Electrical => Domain::Electrical,
                DomainArg::Fluidic => Domain::Fluidic,
                DomainArg::Network => Domain::Network,
            };
            println!(
                "{}",
                serde_json::to_string_pretty(&pf_build::netlist(&built, domain.as_str()))?
            );
        }
        Command::Findings(args) => println!("{}", findings(&args)?),
        Command::Bom(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_build::bom(&report(&source)?))?
        ),
        Command::Connections(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_build::connections(&report(&source)?))?
        ),
        Command::Terminations(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_build::termination_tables(&report(&source)?))?
        ),
        Command::Labels(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_build::label_lists(&report(&source)?))?
        ),
        Command::Cutlist(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_build::cutlist(&report(&source)?))?
        ),
        Command::Cables(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_build::cables(&report(&source)?))?
        ),
        Command::Lock(source) => lock(&source)?,
        Command::Zen(args) => return zen(&args),
        Command::Render(args) => draw(args)?,
        Command::Watch(args) => watch::watch(&args)?,
        Command::New { dir, no_open, open } => {
            println!("{}", workspace::new::new(&dir)?);
            if !no_open {
                workspace::develop(open.options(dir))?;
            }
        }
        Command::Develop { project, open } => workspace::develop(open.options(project))?,
        Command::Library(Library {
            command: Some(LibraryCommand::Model { file, svg, json }),
            ..
        }) => model::inspect(&file, svg.as_deref(), json)?,
        Command::Library(Library {
            command: None,
            project,
            json,
        }) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&pf_build::database::catalogue(&project)?)?
                );
            } else {
                print!("{}", pf_build::database::overview(&project)?)
            }
        }
        Command::Library(Library {
            command:
                Some(LibraryCommand::Find {
                    words,
                    kind,
                    maker,
                    all,
                    json,
                    project,
                }),
            ..
        }) => {
            let query = pf_build::finding::Query {
                words,
                kinds: kind,
                makers: maker,
                all,
            };
            match json {
                true => println!("{:#}", pf_build::database::find_json(&project, &query)?),
                false => print!("{}", pf_build::database::find(&project, &query)?),
            }
        }
        Command::Library(Library {
            command:
                Some(LibraryCommand::Show {
                    name,
                    json,
                    project,
                }),
            ..
        }) => match json {
            true => println!("{:#}", pf_build::database::show_json(&project, &name)?),
            false => print!("{}", pf_build::database::show(&project, &name)?),
        },
        Command::Library(Library {
            command: Some(LibraryCommand::Build { project }),
            ..
        }) => {
            let path = pf_build::database::path(&project);
            let written = pf_build::database::compile(&project)?;
            let path = path.canonicalize().unwrap_or(path);
            println!("wrote {}: {} types", path.display(), written.types);
            for unreadable in &written.unreadable {
                println!("not read, its types are missing: {unreadable}");
            }
            let ask = |query: &str| query.replace("?1", "'pf.TerminalBlock'");
            println!(
                "\nAsk it with sqlite3; built again, it holds the libraries as they are then.\n\n{}\n\
                 sqlite3 -header {} \"\n{}\"\n\nEvery part under a generic, and what they state of each of its \
                 attributes:\n\n{}\n\n{}",
                pf_build::database::SCHEMA,
                path.display(),
                pf_build::database::EXAMPLE,
                ask(pf_build::database::UNDER),
                ask(pf_build::database::STATED),
            );
        }
        Command::Library(Library {
            command:
                Some(LibraryCommand::Serve {
                    library,
                    serve,
                    editor,
                    t3,
                    agent,
                }),
            ..
        }) => explore::serve(
            &library,
            &serve,
            editor.as_deref(),
            sessions::Sessions { t3, agent },
        )?,
        Command::Library(Library {
            command: Some(LibraryCommand::Check { library, project }),
            ..
        }) => {
            let (report, read) = pf_build::check_library(&project, &library)?;
            print!("{report}");
            if !read {
                return Ok(ExitCode::FAILURE);
            }
        }
        Command::Library(Library {
            command: Some(LibraryCommand::Update { name, rev, project }),
            ..
        }) => {
            let manifest = pf_eval::library_manifest(&project.join("_")).ok_or_else(|| {
                format!("no pathfinder.json in {} or above it", project.display())
            })?;
            let (old, new) = pf_eval::sources::update(&manifest, &name, rev.as_deref())
                .map_err(|refused| format!("{}: {}", refused.at, refused.message))?;
            if old == new {
                println!("@{name} stays at {new}");
            } else {
                println!("@{name}: {old} -> {new}");
            }
        }
        Command::Lsp => pf_cli::lsp::serve()?,
        Command::Mcp { serve: address } => mcp::serve(&serve::address(&address), Path::new("."))?,
        Command::Diff { old, new } => {
            let found = pf_build::differences(&design(&old)?, &design(&new)?);
            for difference in &found {
                println!("{difference}");
            }
            println!(
                "{} difference{}",
                found.len(),
                if found.len() == 1 { "" } else { "s" }
            );
            if !found.is_empty() {
                return Ok(ExitCode::from(1));
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let ran = {
        let _span = pf_eval::timing::span("pf");
        run()
    };
    // Where the time went, after what the command said.
    if let Some(report) = pf_eval::timing::report() {
        eprint!("{report}");
    }
    match ran {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
