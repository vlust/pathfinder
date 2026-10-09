use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Args, Parser, Subcommand, ValueEnum};
use pf_graph::{Design, Domain, Level, Outcome};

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
    /// Merge values supplied from outside the source (a layout, measured
    /// lengths) before derivation; repeat to apply several in order
    #[arg(long, value_name = "OVERLAY.JSON")]
    overlay: Vec<PathBuf>,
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
    },
    /// Print the engineering check findings as JSON
    Findings(Source),
    /// Print a JSON bill of materials grouped by nearest assembly
    Bom(Source),
    /// Print physical electrical connection endpoints and conductor assignments
    Connections(Source),
    /// Print declared material cut lengths, once per physical instance
    Cutlist(Source),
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

fn load(source: &Source) -> Result<Design, Box<dyn Error>> {
    let mut config = BTreeMap::new();
    for (name, value) in &source.config {
        if config.insert(name.clone(), value.clone()).is_some() {
            return Err(format!("duplicate config override {name:?}").into());
        }
    }
    let root = &source.root;
    let mut design: Design = if root.extension().is_some_and(|ext| ext == "json") {
        if !config.is_empty() {
            return Err("--config requires a .star source".into());
        }
        serde_json::from_slice(&fs::read(root)?)?
    } else {
        pf_eval::evaluate_with_options(
            root,
            &pf_eval::EvaluateOptions {
                config,
                ..Default::default()
            },
        )?
    };
    // Overlays land after evaluation and before derivation, so everything
    // derived and checked below sees the merged values.
    for path in &source.overlay {
        let overlay: pf_graph::Overlay = serde_json::from_slice(&fs::read(path)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        design.apply_overlay(&overlay, &path.display().to_string())?;
    }
    design.derive_nodes()?;
    // The offline viewer cannot run the boundary resolver, so each snapshot
    // carries its own resolved answer. Both sides of a comparison come through
    // here, and neither is resolved against the other's hardware.
    design.derive_boundaries()?;
    design.derive_read();
    // Harness checks are an optional consumer of the canonical graph. Apply
    // them here so .star and saved design.json inputs take the same path.
    pf_harness::review(&mut design);
    for diagnostic in &design.diagnostics {
        eprintln!(
            "{:?} {}: {}",
            diagnostic.level, diagnostic.at, diagnostic.message
        );
    }
    let errors = design
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .count();
    if errors != 0 {
        return Err(format!("validation failed with {errors} errors").into());
    }
    Ok(design)
}

fn baseline(build: &Build) -> Result<Option<Design>, Box<dyn Error>> {
    build
        .against
        .as_ref()
        .map(|path| {
            load(&Source {
                root: path.clone(),
                config: vec![],
                overlay: vec![],
            })
        })
        .transpose()
}

fn build(build: &Build) -> Result<(), Box<dyn Error>> {
    let previous = baseline(build)?;
    build_against(build, previous.as_ref())
}

fn build_against(build: &Build, previous: Option<&Design>) -> Result<(), Box<dyn Error>> {
    let design = load(&build.source)?;
    if previous.is_some_and(|old| old.root != design.root) {
        return Err("comparison requires designs with the same root instance".into());
    }
    let json = serde_json::to_string_pretty(&design)? + "\n";
    let html = pf_cli::render_html_against(&design, previous)?;
    fs::create_dir_all(&build.output)?;
    // Rename complete files so HTTP polling never reads a partial JSON write.
    publish(&build.output.join("index.html"), &html)?;
    publish(&build.output.join("design.json"), &json)?;
    publish_status(&build.output, "ready", None)?;
    println!(
        "built {} instances, {} ports, {} nets, {} links, {} nodes, 0 errors",
        design.instances.len(),
        design.ports.len(),
        design.nets.len(),
        design.links.len(),
        design.nodes.len()
    );
    println!("viewer: {}", build.output.join("index.html").display());
    if let Some(previous) = previous {
        let delta = pf_graph::diff(previous, &design);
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

fn run() -> Result<(), Box<dyn Error>> {
    match Cli::parse().command {
        Command::Build(args) => build(&args)?,
        Command::Check(source) => {
            let design = load(&source)?;
            let tally = design.tally();
            let count = |outcome| tally.get(&outcome).copied().unwrap_or(0);
            let (failed, unresolved) = (count(Outcome::Fail), count(Outcome::Insufficient));
            // A rule that could not be applied has not been passed, so a design
            // with open questions is never reported as a validated one.
            let verdict = if failed > 0 {
                "checks failed"
            } else if unresolved > 0 {
                "not validated: specifications are missing"
            } else if count(Outcome::Pass) == 0 {
                "no engineering checks applied"
            } else {
                "all applicable checks passed"
            };
            println!(
                "checked {}: {} instances, 0 errors\n{}: {} passed, {failed} failed, {unresolved} insufficient, {} not applicable",
                design.root,
                design.instances.len(),
                verdict,
                count(Outcome::Pass),
                count(Outcome::NotApplicable),
            );
            for finding in design
                .findings
                .iter()
                .filter(|f| matches!(f.outcome, Outcome::Fail | Outcome::Insufficient))
            {
                println!(
                    "  {:?} {} — {}",
                    finding.outcome,
                    finding.at.join(" "),
                    finding.message
                );
            }
        }
        Command::Netlist { source, domain } => {
            let design = load(&source)?;
            let domain = match domain {
                DomainArg::Electrical => Domain::Electrical,
                DomainArg::Fluidic => Domain::Fluidic,
            };
            println!(
                "{}",
                serde_json::to_string_pretty(&pf_cli::netlist(&design, domain))?
            );
        }
        Command::Findings(source) => println!(
            "{}",
            serde_json::to_string_pretty(&load(&source)?.findings)?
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
