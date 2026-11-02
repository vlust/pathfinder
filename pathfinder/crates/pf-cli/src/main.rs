use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Args, Parser, Subcommand, ValueEnum};
use pf_assemblies::Outcome;
use pf_cli::Built;
use pf_ir::Design;

mod serve;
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

#[derive(Clone, Copy, ValueEnum)]
enum DomainArg {
    Electrical,
    Fluidic,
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
        /// Connectivity in a state: PATH.STATE=BOOL, a relay `plant/K12.energised=true`
        /// or a valve `plant/HV-001.open=false`; repeat for several. Without it,
        /// what is always joined; with `--assume shipped`, the as-shipped state
        #[arg(long, value_name = "PATH.STATE=BOOL")]
        assume: Vec<String>,
    },
    /// Print the engineering check findings as JSON
    Findings(Source),
    /// Print a JSON bill of materials grouped by nearest assembly
    Bom(Source),
    /// Print physical electrical connection endpoints and conductor assignments
    Connections(Source),
    /// Print declared material cut lengths, once per physical instance
    Cutlist(Source),
    /// Pin the wiring a policy derives: write each sheet's .wiring.lock.json beside it
    Lock(Source),
    /// Rebuild on .star changes and serve the viewer live (Ctrl-C to stop)
    Watch(Watch),
    /// Serve the language server on stdio, for editor navigation and hover
    Lsp,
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
    let mut config = BTreeMap::new();
    for (name, value) in &source.config {
        if config.insert(name.clone(), value.clone()).is_some() {
            return Err(format!("duplicate config override {name:?}").into());
        }
    }
    let root = &source.root;
    let (design, diagnostics, layouts) = if root.extension().is_some_and(|ext| ext == "json") {
        if !config.is_empty() {
            return Err("--config requires a .star source".into());
        }
        // A saved design is its three records and its types. Whatever was
        // derived when it was written is dropped here and derived again.
        // The layout files it was built with are input, and are kept.
        #[derive(serde::Deserialize)]
        struct Saved {
            #[serde(flatten)]
            design: Design,
            #[serde(default)]
            layouts: pf_cli::Layouts,
        }
        let saved: Saved = serde_json::from_slice(&fs::read(root)?)?;
        (saved.design, vec![], saved.layouts)
    } else {
        let evaluated = pf_eval::evaluate_with_options(
            root,
            &pf_eval::EvaluateOptions {
                config,
                ..Default::default()
            },
        )?;
        let layouts = pf_cli::layouts(&evaluated)?;
        (evaluated.design, evaluated.diagnostics, layouts)
    };
    let mut layouts = layouts;
    for file in &source.input {
        let input = pf_cli::Input::parse(&fs::read_to_string(file)?)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        let name = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        layouts.inputs.insert(name, input);
    }
    // Source and saved inputs take the same path from here: the invariants
    // are checked and everything a consumer reads is derived.
    let built = pf_cli::derive_with(design, diagnostics, layouts)?;
    for diagnostic in &built.derived.diagnostics {
        eprintln!(
            "{:?} {}: {}",
            diagnostic.level, diagnostic.at, diagnostic.message
        );
    }
    Ok(built)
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
    let html = pf_cli::render_html_against(&built, previous)?;
    fs::create_dir_all(&build.output)?;
    // Rename complete files so HTTP polling never reads a partial JSON write.
    publish(&build.output.join("index.html"), &html)?;
    publish(&build.output.join("design.json"), &json)?;
    publish_status(&build.output, "ready", None)?;
    let design = &built.design;
    println!(
        "built {} instances, {} ports, {} nets, {} nodes, 0 errors",
        design.instances.len(),
        design.ports.len(),
        design.nets.len(),
        built.derived.nodes.len()
    );
    println!("viewer: {}", build.output.join("index.html").display());
    if let Some(previous) = previous {
        let delta = pf_ir::diff(&previous.design, design);
        println!(
            "diff: +{} / -{} / ~{} instances; +{} / -{} / ~{} ports",
            delta.instances.added.len(),
            delta.instances.removed.len(),
            delta.instances.changed.len(),
            delta.ports.added.len(),
            delta.ports.removed.len(),
            delta.ports.changed.len()
        );
    }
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
    if source.root.extension().is_some_and(|ext| ext == "json") {
        return Err(
            "pf lock reads a .star source: a lock is written beside the sheet it pins".into(),
        );
    }
    let evaluated = pf_eval::evaluate_with_options(
        &source.root,
        &pf_eval::EvaluateOptions {
            config: source.config.iter().cloned().collect(),
            ..Default::default()
        },
    )?;
    let sheets = evaluated.sheets.clone();
    let layouts = pf_cli::layouts(&evaluated)?;
    let built = pf_cli::derive_with(evaluated.design, evaluated.diagnostics, layouts)?;
    let mut written: BTreeMap<PathBuf, pf_wiring::Lock> = BTreeMap::new();
    for module in built
        .design
        .instances
        .iter()
        .filter(|i| i.aspects.contains_key("realized"))
    {
        let Some(sheet) = module.ty.as_ref().and_then(|ty| sheets.get(ty)) else {
            continue;
        };
        let name = pf_cli::lock_name(&sheet.file_name().unwrap_or_default().to_string_lossy());
        // One lock per sheet: every instance of it is wired by the same rule
        // from the same points, so the first one speaks for all.
        written
            .entry(sheet.with_file_name(name))
            .or_insert_with(|| pf_wiring::lock_of(&built.design, &module.path));
    }
    if written.is_empty() {
        println!("nothing to lock: no assembly here has a wiring policy");
    }
    for (file, lock) in written {
        fs::write(&file, serde_json::to_string_pretty(&lock)? + "\n")?;
        println!("locked {} wires: {}", lock.wires.len(), file.display());
    }
    Ok(())
}

fn run() -> Result<(), Box<dyn Error>> {
    match Cli::parse().command {
        Command::Build(args) => build(&args)?,
        Command::Check(source) => {
            let built = load(&source)?;
            let findings = &built.derived.findings;
            let count = |outcome| findings.iter().filter(|f| f.outcome == outcome).count();
            let (failed, unresolved) = (count(Outcome::Fail), count(Outcome::Insufficient));
            // A rule that could not be applied has not been passed, so a design
            // with open questions is never reported as a validated one.
            let verdict = if failed > 0 {
                "checks failed"
            } else if unresolved > 0 {
                "not validated: some checks could not conclude"
            } else if count(Outcome::Pass) == 0 {
                "no engineering checks applied"
            } else {
                "all applicable checks passed"
            };
            println!(
                "checked {}: {} instances, 0 errors\n{}: {} passed, {failed} failed, {unresolved} insufficient, {} not applicable",
                built.design.root,
                built.design.instances.len(),
                verdict,
                count(Outcome::Pass),
                count(Outcome::NotApplicable),
            );
            for finding in findings
                .iter()
                .filter(|f| matches!(f.outcome, Outcome::Fail | Outcome::Insufficient))
            {
                println!(
                    "  {:?} {} — {}",
                    finding.outcome,
                    finding.subjects.join(" "),
                    finding.message
                );
            }
        }
        Command::Netlist {
            source,
            domain,
            assume,
        } => {
            let built = load(&source)?;
            let domain = match domain {
                DomainArg::Electrical => pf_assemblies::Domain::Electrical,
                DomainArg::Fluidic => pf_assemblies::Domain::Fluidic,
            };
            if assume.is_empty() {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&pf_cli::netlist(&built, domain.as_str()))?
                );
            } else {
                let mut assumptions = pf_assemblies::Assumptions::new();
                for one in assume.iter().filter(|a| *a != "shipped") {
                    let (key, value) = one
                        .split_once('=')
                        .ok_or("--assume takes PATH.STATE=BOOL")?;
                    let (path, state) = key
                        .rsplit_once('.')
                        .ok_or("--assume takes PATH.STATE=BOOL")?;
                    let value: bool = value
                        .parse()
                        .map_err(|_| format!("--assume {one}: true or false"))?;
                    assumptions
                        .entry(path.to_owned())
                        .or_default()
                        .insert(state.to_owned(), value);
                }
                let nodes = pf_cli::netlist_under(&built, domain.as_str(), &assumptions)?;
                println!("{}", serde_json::to_string_pretty(&nodes)?);
            }
        }
        Command::Findings(source) => println!(
            "{}",
            serde_json::to_string_pretty(&load(&source)?.derived.findings)?
        ),
        Command::Bom(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_cli::bom(&load(&source)?))?
        ),
        Command::Connections(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_cli::connections(&load(&source)?))?
        ),
        Command::Cutlist(source) => println!(
            "{}",
            serde_json::to_string_pretty(&pf_cli::cutlist(&load(&source)?))?
        ),
        Command::Lock(source) => lock(&source)?,
        Command::Watch(args) => watch::watch(&args)?,
        Command::Lsp => pf_cli::lsp::serve()?,
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
