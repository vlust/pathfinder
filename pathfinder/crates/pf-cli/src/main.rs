use std::{error::Error, fs, path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};
use pf_graph::{Design, Level};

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

#[derive(Subcommand)]
enum Command {
    /// Write design.json and a self-contained index.html
    Build {
        /// Root .star file; modules resolve relative to their declaring file
        #[arg(required_unless_present = "demo", conflicts_with = "demo")]
        root: Option<PathBuf>,
        /// Build the built-in hand-written IR fixture to try the scaffold
        #[arg(long)]
        demo: bool,
        /// Output directory
        #[arg(short, long, default_value = "out")]
        output: PathBuf,
    },
}

fn run() -> Result<(), Box<dyn Error>> {
    let Cli { command } = Cli::parse();
    match command {
        Command::Build { root, demo, output } => {
            let mut design: Design = if demo {
                serde_json::from_str(include_str!("../../../tests/fixtures/demo.json"))?
            } else {
                pf_eval::evaluate(&root.expect("clap requires a root or --demo"))?
            };
            design.derive_nodes()?;
            let errors = design
                .diagnostics
                .iter()
                .filter(|d| d.level == Level::Error)
                .count();
            if errors != 0 {
                for diagnostic in &design.diagnostics {
                    eprintln!(
                        "{:?} {}: {}",
                        diagnostic.level, diagnostic.at, diagnostic.message
                    );
                }
                return Err(format!("build failed with {errors} errors").into());
            }
            let json = serde_json::to_string_pretty(&design)? + "\n";
            let html = pf_cli::render_html(&design)?;
            fs::create_dir_all(&output)?;
            fs::write(output.join("design.json"), json)?;
            fs::write(output.join("index.html"), html)?;
            println!(
                "built {} instances, {} ports, {} nets, {} segments, {} nodes, {errors} errors",
                design.instances.len(),
                design.ports.len(),
                design.nets.len(),
                design.segments.len(),
                design.nodes.len()
            );
            println!("viewer: {}", output.join("index.html").display());
        }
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
