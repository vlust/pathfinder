use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Args, Parser, Subcommand, ValueEnum};
use pf_build::{Built, Domain};

mod serve;
mod sim;
mod watch;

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
}

#[derive(Args)]
struct SimBuild {
    #[command(flatten)]
    source: Source,
    /// Output directory
    #[arg(short, long, default_value = "out/sim")]
    output: PathBuf,
    /// How deep the electrical domain is simulated
    #[arg(long, value_enum, default_value = "off")]
    electrical: ElectricalArg,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum ElectricalArg {
    /// Not at all: the channels reach the fluid model through their circuits' scaling
    Off,
    /// As wired, every conductor an ideal join
    Ideal,
    /// As wired, every conductor its copper resistance
    Resistive,
}

/// What `pf sim` does with a design.
#[derive(Subcommand)]
enum Sim {
    /// Compile the design into a Modelica plant and the tables beside it
    Build(SimBuild),
    /// Run an experiment: the plant and every loop around it, each a process
    /// of its own on one bus
    Run(SimRun),
    /// Run a compiled plant as the clock of a bus
    Plant(SimPlant),
}

#[derive(Args)]
pub(crate) struct SimRun {
    /// The experiment, a .star file beside the plant
    experiment: PathBuf,
    /// The run directory; out/sim/<experiment name> by default
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// As fast as the plant steps, no gateway, ending with the sequence;
    /// exit 0 only when it passed
    #[arg(long)]
    headless: bool,
    /// Override the experiment's electrical depth
    #[arg(long, value_enum)]
    electrical: Option<ElectricalArg>,
    /// Override the experiment's pace, the real-time factor (0: as fast as it steps)
    #[arg(long)]
    pace: Option<f64>,
    /// Where the operator gateway listens
    #[arg(long, value_name = "ADDR", default_value = "127.0.0.1:8080")]
    serve: String,
    /// Run without the operator gateway
    #[arg(long)]
    no_serve: bool,
}

#[derive(Args)]
pub(crate) struct SimPlant {
    /// The directory a compile wrote: plant.json, Plant.mo, PF.mo
    dir: PathBuf,
    /// The bus to be the clock of
    #[arg(long)]
    bus: PathBuf,
    /// A participant to wait for, by name, before the first step; repeat
    #[arg(long, value_name = "NAME")]
    expect: Vec<String>,
    /// How long to wait for them, in seconds
    #[arg(long, default_value = "60")]
    wait: f64,
    /// Write what the plant did here as JSON when it ends
    #[arg(long, value_name = "FILE")]
    stats: Option<PathBuf>,
    /// The pid of the supervisor that owns the bus: the plant removes the
    /// bus when it ends and that process is gone
    #[arg(long, value_name = "PID")]
    owner: Option<u32>,
}

/// What `pf bus` does with a bus.
#[derive(Subcommand)]
pub(crate) enum BusCommand {
    /// Print the bus's own table: its clock, participants and every slot
    Dump {
        bus: PathBuf,
        /// Print it again every half second until Ctrl-C
        #[arg(long)]
        watch: bool,
    },
    /// Write one slot, as the participant "pf bus set"
    Set {
        bus: PathBuf,
        slot: String,
        /// A number, or true or false
        value: String,
    },
    /// Apply a table of rows once per tick as a lockstep participant
    Map {
        bus: PathBuf,
        #[arg(long)]
        name: String,
        #[arg(long)]
        phase: u8,
        /// The rows, a JSON array as io.json and signals.json hold them
        rows: PathBuf,
    },
    /// Run a table of control loops as one lockstep participant
    Control {
        bus: PathBuf,
        /// The loops, as control.json holds them
        table: PathBuf,
        #[arg(long, default_value = "control")]
        name: String,
        #[arg(long, default_value = "3")]
        phase: u8,
        /// Write what the loops did here as JSON when it ends
        #[arg(long, value_name = "FILE")]
        stats: Option<PathBuf>,
    },
    /// Play a sequence as a lockstep participant; exit 0 only when it passed
    Play {
        bus: PathBuf,
        /// The sequence, as sequence.json holds it
        sequence: PathBuf,
        #[arg(long, default_value = "sequence")]
        name: String,
        #[arg(long, default_value = "0")]
        phase: u8,
        /// Write the result here as JSON
        #[arg(long, value_name = "FILE")]
        result: Option<PathBuf>,
        /// Write a slot on the last turn, after the last step; repeat
        #[arg(long, value_name = "SLOT=VALUE", value_parser = parse_write)]
        at_end: Vec<(String, f64)>,
    },
    /// Record every frame, and every command with who gave it
    Record {
        bus: PathBuf,
        #[arg(long, value_name = "FILE")]
        frames: PathBuf,
        #[arg(long, value_name = "FILE")]
        commands: Option<PathBuf>,
        /// Record only slots that start with this; repeat
        #[arg(long, value_name = "PREFIX")]
        prefix: Vec<String>,
        /// Start at the oldest frame the ring holds
        #[arg(long)]
        backfill: bool,
        /// Write what was recorded here as JSON when it ends
        #[arg(long, value_name = "FILE")]
        stats: Option<PathBuf>,
    },
    /// Serve the operator gateway; prints "serving http://ADDR/" first
    Serve {
        bus: PathBuf,
        /// The directory static files are served from
        #[arg(long)]
        root: Option<PathBuf>,
        #[arg(long, default_value = "127.0.0.1:8080")]
        address: String,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum DomainArg {
    Electrical,
    Fluidic,
    Mechanical,
}

#[derive(Subcommand)]
enum Command {
    /// Write design.json and a self-contained index.html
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
    /// Print the engineering check findings as JSON
    Findings(Source),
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
    /// Port the wiring a policy derives: write each sheet's .wiring.lock.json beside it
    Lock(Source),
    /// Rebuild on .star changes and serve the viewer live (Ctrl-C to stop)
    Watch(Watch),
    /// Print what a project can use: each library, its files, and the types
    /// each file defines with their kind and the first line of their doc
    Library {
        /// The project's directory; the current one by default
        #[arg(default_value = ".")]
        project: PathBuf,
    },
    /// Serve the language server on stdio, for editor navigation and hover
    Lsp,
    /// Simulate a design: compile it into a plant Rumoca steps, and run
    /// experiments on it
    #[command(subcommand)]
    Sim(Sim),
    /// Take part in a bus: the loops a running system is made of, each a
    /// process of its own
    #[command(subcommand)]
    Bus(BusCommand),
    /// Compare two designs record by record and print every difference, by
    /// record and field; exit with 1 when they differ
    Diff {
        /// The design before: a design.json, or a root .star file to build
        old: PathBuf,
        /// The design after: a design.json, or a root .star file to build
        new: PathBuf,
    },
}

fn parse_write(raw: &str) -> Result<(String, f64), String> {
    let (slot, value) = raw.split_once('=').ok_or("expected SLOT=VALUE")?;
    Ok((slot.to_owned(), parse_value(value)?))
}

fn parse_value(raw: &str) -> Result<f64, String> {
    match raw {
        "true" => Ok(1.0),
        "false" => Ok(0.0),
        _ => raw
            .parse()
            .map_err(|_| format!("{raw:?} is not a number, true or false")),
    }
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
    let built = pf_build::load(&source.root, config(source)?, &source.input)?;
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
    build_against(build, previous.as_ref())
}

fn build_against(build: &Build, previous: Option<&Built>) -> Result<(), Box<dyn Error>> {
    let built = load(&build.source)?;
    if previous.is_some_and(|old| old.design.root != built.design.root) {
        return Err("comparison requires designs with the same root instance".into());
    }
    let json = serde_json::to_string_pretty(&built)? + "\n";
    let html = pf_build::render_html_against(&built, previous)?;
    fs::create_dir_all(&build.output)?;
    // Rename complete files so HTTP polling never reads a partial JSON write.
    publish(&build.output.join("index.html"), &html)?;
    publish(&build.output.join("design.json"), &json)?;
    publish_status(&build.output, "ready", None)?;
    print!("{}", pf_build::summary(&built, previous));
    println!("viewer: {}", build.output.join("index.html").display());
    Ok(())
}

/// Published separately from the last good graph so a failed source build can
/// never leave its old engineering results looking current.
fn publish_status(output: &Path, state: &str, error: Option<&str>) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(output)?;
    let revision = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos()
        .to_string();
    let status =
        serde_json::json!({"version":1, "state":state, "revision":revision, "error":error});
    publish(
        &output.join("build-status.json"),
        &serde_json::to_string(&status)?,
    )?;
    Ok(())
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

fn sim_build(args: &SimBuild) -> Result<(), Box<dyn Error>> {
    let built = load(&args.source)?;
    let options = pf_sim::Options {
        electrical: match args.electrical {
            ElectricalArg::Off => pf_sim::Electrical::Off,
            ElectricalArg::Ideal => pf_sim::Electrical::Ideal,
            ElectricalArg::Resistive => pf_sim::Electrical::Resistive,
        },
        ..Default::default()
    };
    let compiled = pf_sim::compile(&built, &options)?;
    compiled.write(&args.output)?;
    eprint!("{}", compiled.summary());
    eprintln!("plant: {}", args.output.join("Plant.mo").display());
    Ok(())
}

fn run() -> Result<ExitCode, Box<dyn Error>> {
    match Cli::parse().command {
        Command::Build(args) => build(&args)?,
        Command::Check(source) => print!("{}", pf_build::verdict(&load(&source)?)),
        Command::Netlist { source, domain } => {
            let built = load(&source)?;
            let domain = match domain {
                DomainArg::Electrical => Domain::Electrical,
                DomainArg::Fluidic => Domain::Fluidic,
                DomainArg::Mechanical => Domain::Mechanical,
            };
            println!(
                "{}",
                serde_json::to_string_pretty(&pf_build::netlist(&built, domain.as_str()))?
            );
        }
        Command::Findings(source) => println!(
            "{}",
            serde_json::to_string_pretty(&load(&source)?.derived.findings)?
        ),
        Command::Bom(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_build::bom(&load(&source)?))?
        ),
        Command::Connections(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_build::connections(&load(&source)?))?
        ),
        Command::Terminations(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_build::termination_tables(&load(&source)?))?
        ),
        Command::Labels(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_build::label_lists(&load(&source)?))?
        ),
        Command::Cutlist(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_build::cutlist(&load(&source)?))?
        ),
        Command::Cables(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_build::cables(&load(&source)?))?
        ),
        Command::Lock(source) => lock(&source)?,
        Command::Watch(args) => watch::watch(&args)?,
        Command::Library { project } => print!("{}", pf_build::library(&project)?),
        Command::Lsp => pf_cli::lsp::serve()?,
        Command::Sim(Sim::Build(args)) => sim_build(&args)?,
        Command::Sim(Sim::Run(args)) => return sim::run(&args),
        Command::Sim(Sim::Plant(args)) => sim::plant(&args)?,
        Command::Bus(command) => return sim::bus(command),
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
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
