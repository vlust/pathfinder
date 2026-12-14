use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use pf_build::{Built, Design, Node, Outcome};
use serde_json::{json, Value};

struct Output(PathBuf);

// Tests run in parallel threads, and two of them can read the same clock tick.
static NEXT: AtomicUsize = AtomicUsize::new(0);

impl Output {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!(
            "pf-cli-test-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )))
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if self.0.exists() {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
}

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples")
        .join(name)
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn stand() -> PathBuf {
    example("stand-1-configurable/plant.star")
}

fn cli(args: &[&str], source: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(args)
        .arg(source)
        .output()
        .unwrap()
}

fn build(source: &Path, out: &Path, extra: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_pf"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(out)
        .args(extra)
        .output()
        .unwrap()
}

/// Evaluate and derive the way the CLI does.
fn built(source: &Path, config: &[(&str, Value)]) -> Built {
    let options = pf_eval::EvaluateOptions {
        config: config
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
        ..Default::default()
    };
    let evaluated =
        pf_eval::evaluate_with_options(source, &options).unwrap_or_else(|error| panic!("{error}"));
    let layouts = pf_build::layouts(&evaluated).unwrap();
    pf_build::build(evaluated.design, evaluated.diagnostics, layouts).unwrap()
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// The JSON a build inlined into the viewer under `id`.
fn inlined(html: &str, id: &str) -> Value {
    let data = html
        .split(&format!("id=\"{id}\">"))
        .nth(1)
        .unwrap()
        .split("</script>")
        .next()
        .unwrap();
    serde_json::from_str(data).unwrap()
}

fn connected(built: &Built, a: &str, b: &str) -> bool {
    built
        .derived
        .nodes
        .iter()
        .any(|n| n.ports.iter().any(|p| p == a) && n.ports.iter().any(|p| p == b))
}

/// A copy of an example in `dir`, which reads the project's libraries from
/// where they are.
fn copy_of(example_name: &str, dir: &Path) -> PathBuf {
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let path = entry.unwrap().path();
            let target = to.join(path.file_name().unwrap());
            if path.is_dir() {
                copy(&path, &target);
            } else {
                fs::copy(&path, &target).unwrap();
            }
        }
    }
    let copy_dir = dir.join(example_name);
    copy(&example(example_name), &copy_dir);
    let root = example("..").canonicalize().unwrap();
    let mut manifest: Value =
        serde_json::from_str(&fs::read_to_string(root.join("pathfinder.json")).unwrap()).unwrap();
    for (_, library) in manifest["libraries"].as_object_mut().unwrap() {
        *library = json!(root.join(library.as_str().unwrap()));
    }
    fs::write(copy_dir.join("pathfinder.json"), manifest.to_string()).unwrap();
    copy_dir
}

#[test]
fn a_build_says_which_checks_failed_so_0_errors_is_never_read_as_a_pass() {
    // The reference cabinet on a plate too narrow for its top rail.
    let out = Output::new();
    let project = copy_of("explicit-panel", &out.0);
    let layout = project.join("cabinet.layout.star");
    let sheet = fs::read_to_string(&layout).unwrap();
    let plate = "plate = (mm(400), mm(600))";
    assert!(sheet.contains(plate));
    fs::write(&layout, sheet.replace(plate, "plate = (mm(300), mm(600))")).unwrap();
    let result = build(&project.join("plant.star"), &out.0.join("out"), &[]);
    assert!(
        result.status.success(),
        "a design whose checks fail still builds"
    );
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("0 errors\nchecks failed: "), "{text}");
    assert!(
        text.contains(
            "what rail R1 holds ends 220.7 mm along it, with R1.6, and the rail is 200 mm long"
        ),
        "{text}"
    );
    // What could not conclude is counted, and `pf check` lists it.
    assert!(!text.contains("Insufficient"), "{text}");
    assert!(text.contains("pf check lists the "), "{text}");
}

#[test]
fn stand_build_writes_matching_json_and_self_contained_html() {
    let out = Output::new();
    let result = build(&stand(), &out.0, &[]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout)
        .contains("built 44 instances, 96 ports, 81 nets, 30 connections, 14 nodes, 0 errors"));
    let saved = read(&out.0.join("design.json"));
    assert_eq!(saved["version"], 3);
    // One file: the four records and the types, and what was derived.
    for key in [
        "instances",
        "ports",
        "nets",
        "connections",
        "types",
        "derived",
    ] {
        assert!(saved.get(key).is_some(), "{key}");
    }
    for key in ["nodes", "boundaries", "mates", "findings"] {
        assert!(saved["derived"][key].is_array(), "{key}");
    }
    let design: Design = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(design.instances.len(), 44);
    design.validate().unwrap();
    let html = fs::read_to_string(out.0.join("index.html")).unwrap();
    assert_eq!(inlined(&html, "design"), saved);
    assert_eq!(inlined(&html, "bench"), read(&out.0.join("bench.json")));
    let work = fs::read_to_string(out.0.join("manufacturing.html")).unwrap();
    assert!(inlined(&work, "work")["bench"].is_array());
    assert!(!work.contains("__PF_"));
    assert!(!work.contains("<script src="));
    assert!(!html.contains("__PF_"));
    assert!(!html.contains("<script src="));
    assert!(html.contains("<link rel=\"icon\" type=\"image/svg+xml\" href=\"data:"));
    assert!(html.contains("id=\"canvas\""));
}

#[test]
fn html_cannot_be_terminated_by_authored_data() {
    let mut design = built(&stand(), &[]);
    // The template's own script count is the baseline; authored data must not add one.
    let expected = pf_build::render_html(&design)
        .unwrap()
        .matches("</script>")
        .count();
    let payload = "</script><script>alert('injected')</script>&\u{2028}__PF_APP_JS__";
    design.design.instances[0]
        .attributes
        .insert("tag".into(), payload.into());
    let html = pf_build::render_html(&design).unwrap();
    assert!(!html.contains("<script>alert"));
    assert_eq!(html.matches("</script>").count(), expected);
    assert_eq!(
        inlined(&html, "design"),
        serde_json::to_value(&design).unwrap()
    );
}

#[test]
fn help_and_argument_validation_are_available() {
    let help = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["build", "--help"])
        .output()
        .unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("--against"));
    let missing = Command::new(env!("CARGO_BIN_EXE_pf"))
        .arg("build")
        .output()
        .unwrap();
    assert!(!missing.status.success());
    for unknown in ["--demo", "--overlay"] {
        let conflict = Command::new(env!("CARGO_BIN_EXE_pf"))
            .args(["build", "plant.star", unknown])
            .output()
            .unwrap();
        assert!(!conflict.status.success());
    }
}

#[test]
fn missing_source_fails_without_writing_artifacts() {
    let out = Output::new();
    let result = build(Path::new("plant.star"), &out.0, &[]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("cannot read source"));
    assert!(!out.0.exists());
}

#[test]
fn starlark_build_writes_the_evaluated_graph_and_viewer() {
    let out = Output::new();
    let result = build(&fixture("parts/SolenoidValve.star"), &out.0, &[]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let saved = read(&out.0.join("design.json"));
    assert_eq!(saved["ports"].as_array().unwrap().len(), 4);
    assert_eq!(saved["derived"]["nodes"].as_array().unwrap().len(), 4);
    let html = fs::read_to_string(out.0.join("index.html")).unwrap();
    assert_eq!(inlined(&html, "design"), saved);
    assert!(html.contains("id=\"components\""));
}

#[test]
fn multi_file_plant_build_includes_assemblies_and_mated_faces() {
    let out = Output::new();
    let result = build(&fixture("modules/plant.star"), &out.0, &[]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let saved = read(&out.0.join("design.json"));
    assert_eq!(saved["derived"]["mates"].as_array().unwrap().len(), 2);
    let design: Design = serde_json::from_value(saved.clone()).unwrap();
    let assemblies = design
        .instances
        .iter()
        .filter(|i| i.aspects.contains_key("assembly"))
        .count();
    assert_eq!(assemblies, 4);
    let nodes: Vec<Node> = serde_json::from_value(saved["derived"]["nodes"].clone()).unwrap();
    let node = nodes
        .iter()
        .find(|n| n.ports.contains(&"plant/TT-101/TT:1".into()))
        .unwrap();
    assert_eq!(node.ports.len(), 10);
    assert!(node.ports.contains(&"plant/CAB-1/A_RTD:1".into()));
    let html = fs::read_to_string(out.0.join("index.html")).unwrap();
    assert!(html.contains("plant/CAB-1/A_RTD"));
}

#[test]
fn failed_evaluation_preserves_existing_build_artifacts() {
    let out = Output::new();
    fs::create_dir_all(&out.0).unwrap();
    fs::write(out.0.join("design.json"), "previous graph").unwrap();
    fs::write(out.0.join("index.html"), "previous viewer").unwrap();
    let source = out.0.join("broken.star");
    fs::write(
        &source,
        "a = Net()\nb = Line()\nComponent('X', ports = {'a': a, 'b': b}, nets = [['a', 'b']])\n",
    )
    .unwrap();
    let result = build(&source, &out.0, &[]);
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("broken.star:3:"), "{stderr}");
    assert!(stderr.contains("cannot join fluidic port"));
    assert_eq!(
        fs::read_to_string(out.0.join("design.json")).unwrap(),
        "previous graph"
    );
    assert_eq!(
        fs::read_to_string(out.0.join("index.html")).unwrap(),
        "previous viewer"
    );
}

#[test]
fn explicit_and_configurable_stands_preserve_physical_connectivity() {
    let explicit = built(&example("stand-1/plant.star"), &[]);
    let configurable = built(&stand(), &[]);

    let port_ids = |design: &Design| -> Vec<String> {
        design.ports.iter().map(|port| port.id.clone()).collect()
    };
    assert_eq!(port_ids(&explicit.design), port_ids(&configurable.design));

    // Authored interface names may change net IDs. Connected physical port
    // membership is the stable electrical behavior consumers rely on.
    let groups = |built: &Built| {
        let mut groups: Vec<_> = built
            .derived
            .nodes
            .iter()
            .map(|n| n.ports.clone())
            .collect();
        groups.sort();
        groups
    };
    assert_eq!(groups(&explicit), groups(&configurable));
    assert_eq!(pf_build::bom(&explicit), pf_build::bom(&configurable));
}

#[test]
fn stand_probe_count_expands_hardware_and_preserves_existing_connections() {
    let before = built(&stand(), &[]);
    let after = built(&stand(), &[("n_probes", json!(2))]);
    assert_eq!(before.design.instances.len(), 44);
    assert_eq!(before.derived.mates.len(), 1);
    assert_eq!(
        before
            .design
            .instances
            .iter()
            .filter(|i| i.aspects.contains_key("assembly"))
            .count(),
        // The plant, the cabinet, the junction box, the harness, and each
        // box's terminal strip.
        6
    );
    for name in ["W101", "W102", "W103", "W104"] {
        assert!(before.design.instance(&format!("plant/{name}")).is_some());
    }
    let delta = pf_build::diff(&before.design, &after.design);
    assert!(delta.instances.removed.is_empty());
    assert!(delta.ports.removed.is_empty());
    for path in [
        "plant/TT-102",
        "plant/W105",
        "plant/CAB-1/X1/9",
        "plant/JB-1/X2/10",
    ] {
        assert!(delta.instances.added.contains(&path.into()), "{path}");
    }
    assert!(delta.connections.removed.is_empty());
    for id in ["plant/connection:W105.1", "plant/W-FIELD-1/connection:W1.9"] {
        assert!(delta.connections.added.contains(&id.into()), "{id}");
    }
    assert!(delta.ports.added.contains(&"plant/CAB-1/A_RTD:3".into()));
    let node = |built: &Built, port: &str| -> Node {
        let found = built
            .derived
            .nodes
            .iter()
            .find(|n| n.ports.iter().any(|p| p == port));
        found.unwrap().clone()
    };
    for pin in ["1", "2"] {
        let port = format!("plant/CAB-1/A_RTD:{pin}");
        assert_eq!(node(&before, &port), node(&after, &port));
    }
    let added = node(&after, "plant/TT-102:1");
    assert!(added.ports.contains(&"plant/CAB-1/A_RTD:3".into()));
    assert_eq!(added.ports.len(), 10);
    // The fill valve joins nothing between inlet and outlet.
    let inlet = node(&before, "plant/FV-201:a");
    assert!(inlet.ports.contains(&"plant/PR-100:outlet".into()));
    assert!(!inlet.ports.contains(&"plant/FV-201:b".into()));
    // The tank is one volume: what is on one nozzle sees the others.
    assert!(connected(&before, "plant/PT-101:process", "plant/FV-201:b"));
    assert!(!connected(&before, "plant/TT-101:well", "plant/FV-201:b"));
    assert_eq!(after, built(&stand(), &[("n_probes", json!(2))]));
}

#[test]
fn a_finding_about_many_ports_names_two_and_counts_the_rest() {
    let result = cli(&["check"], &stand());
    let text = String::from_utf8(result.stdout).unwrap();
    let line = (text.lines())
        .find(|l| l.contains("nothing builds 8 nets"))
        .unwrap_or_else(|| panic!("{text}"));
    assert!(
        line.starts_with("  Insufficient plant/CAB-1/X1/3:a plant/CAB-1/X10:back.3 and 14 more — "),
        "{line}"
    );
}

#[test]
fn check_and_exports_share_validation_and_config() {
    let ok = cli(&["check", "--config", "n_probes=2"], &stand());
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    for value in [
        "n_probes=0",
        "n_probes=\"two\"",
        "typo=2",
        "n_probes=",
        "n_probes",
    ] {
        let result = cli(&["check", "--config", value], &stand());
        assert!(!result.status.success(), "{value}");
        assert!(!result.stderr.is_empty());
    }
    let duplicate = cli(
        &["check", "--config", "n_probes=1", "--config", "n_probes=2"],
        &stand(),
    );
    assert!(!duplicate.status.success());
    let graph = built(&stand(), &[]);
    for domain in ["electrical", "fluidic"] {
        let result = cli(&["netlist", "--domain", domain], &stand());
        assert!(result.status.success());
        let nodes: Vec<Node> = serde_json::from_slice(&result.stdout).unwrap();
        assert!(!nodes.is_empty());
        assert_eq!(
            nodes,
            graph
                .derived
                .nodes
                .iter()
                .filter(|n| n.domain == domain)
                .cloned()
                .collect::<Vec<_>>()
        );
    }
    let result = cli(&["bom"], &stand());
    assert!(result.status.success());
    let bom: Value = serde_json::from_slice(&result.stdout).unwrap();
    let groups = bom.as_array().unwrap();
    assert_eq!(groups.len(), 6);
    let mut counted = Vec::new();
    for group in groups {
        for item in group["items"].as_array().unwrap() {
            // A termination's part is no instance: it names its termination.
            if let Some(finished) = item["terminations"].as_array() {
                assert_eq!(item["quantity"].as_u64().unwrap() as usize, finished.len());
                continue;
            }
            let members = item["instances"].as_array().unwrap();
            assert_eq!(item["quantity"].as_u64().unwrap() as usize, members.len());
            counted.extend(members.iter().map(|v| v.as_str().unwrap().to_owned()));
            if item["part"]["kind"] == "solenoid-valve" {
                assert_eq!(group["assembly"], "plant");
                assert_eq!(item["quantity"], 2);
            }
            // A strip is billed as the unit it is built as.
            if item["part"]["kind"] == "spring-terminal" {
                assert!(matches!(
                    group["assembly"].as_str().unwrap(),
                    "plant/CAB-1/X1" | "plant/JB-1/X2"
                ));
                assert_eq!(item["quantity"], 8);
            }
        }
    }
    counted.sort();
    // Every part, and every conductor or pipe bought on its own, a tube.
    let mut parts: Vec<String> = (graph.design.instances.iter())
        .filter(|i| i.aspects.contains_key("part"))
        .map(|i| i.path.clone())
        .chain(
            (graph.design.connections.iter())
                .filter(|c| c.cable.is_none() && c.aspects.contains_key("part"))
                .map(|c| c.id.clone()),
        )
        .collect();
    parts.sort();
    assert_eq!(counted, parts);
    assert!(counted.contains(&"plant/connection:L-001".to_owned()));
    // A cable is one line of the bill; its conductors are what it is made of.
    assert!(counted.contains(&"plant/W-FIELD-1/W1".to_owned()));
    assert!(!counted
        .iter()
        .any(|path| path.starts_with("plant/W-FIELD-1/connection:W1.")));
}

#[test]
fn json_inputs_rederive_everything_and_fail_on_invalid_references() {
    let out = Output::new();
    fs::create_dir_all(&out.0).unwrap();
    let path = out.0.join("design.json");
    let graph = built(&stand(), &[]);
    // Only the records are read back: a saved design with no derived section,
    // or a stale or invented one, derives the same answers.
    let mut saved = serde_json::to_value(&graph).unwrap();
    for derived in [
        Value::Null,
        json!({"nodes": [{"id": "node:invented"}], "findings": "stale"}),
    ] {
        saved["derived"] = derived;
        fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
        let result = cli(&["netlist"], &path);
        assert!(result.status.success());
        let nodes: Vec<Node> = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(nodes.len(), 8);
    }
    assert!(!cli(&["check", "--config", "n_probes=2"], &path)
        .status
        .success());
    let mut design = graph.design.clone();
    design.ports[0].net = "missing".into();
    fs::write(&path, serde_json::to_vec(&design).unwrap()).unwrap();
    let broken = cli(&["bom"], &path);
    assert!(!broken.status.success());
    assert!(String::from_utf8_lossy(&broken.stderr).contains("unknown net missing"));
    // A design written by kernel v1 says so, and says what to do about it.
    let mut old = serde_json::to_value(&graph.design).unwrap();
    old["version"] = json!(1);
    fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
    let stale = cli(&["check"], &path);
    assert!(!stale.status.success());
    assert!(String::from_utf8_lossy(&stale.stderr).contains("rebuild the design from its source"));
}

#[test]
fn a_sheets_warnings_are_printed_and_carried_to_the_viewer() {
    let out = Output::new();
    fs::create_dir_all(&out.0).unwrap();
    let source = out.0.join("plant.star");
    fs::write(
        &source,
        "Component('C')\nwarn('port 3 is still unassigned')\n",
    )
    .unwrap();
    let result = build(&source, &out.0.join("out"), &[]);
    assert!(result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("Warning") && stderr.contains("port 3 is still unassigned"),
        "{stderr}"
    );
    let saved = read(&out.0.join("out/design.json"));
    assert_eq!(saved["derived"]["diagnostics"][0]["level"], "warning");
    assert_eq!(
        saved["derived"]["diagnostics"][0]["message"],
        "port 3 is still unassigned"
    );
    fs::write(&source, "check(False, 'not ready')\n").unwrap();
    let failed = cli(&["check"], &source);
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("not ready"));
}

struct Watcher(std::process::Child);
impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_until(mut condition: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !condition() {
        assert!(
            std::time::Instant::now() < deadline,
            "watch condition timed out"
        );
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}

#[test]
fn watch_rebuilds_dependencies_and_recovers_from_broken_and_deleted_files() {
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    let root = project.0.join("plant.star");
    let child = project.0.join("child.star");
    fs::write(&root, "Child=Module('child.star')\nChild(name='C')\n").unwrap();
    // Start with a missing dependency, then repair it without restarting watch.
    let output = project.0.join("out");
    fs::create_dir_all(&output).unwrap();
    let baseline = pf_eval::evaluate_source("plant.star", "Component('baseline')").unwrap();
    fs::write(
        output.join("design.json"),
        serde_json::to_vec(&baseline.design).unwrap(),
    )
    .unwrap();
    let errors = project.0.join("errors.log");
    let watcher = Watcher(
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .arg("watch")
            .arg(&root)
            .arg("-o")
            .arg(&output)
            .arg("--against")
            .arg(output.join("design.json"))
            .stdout(std::process::Stdio::null())
            .stderr(fs::File::create(&errors).unwrap())
            .spawn()
            .unwrap(),
    );
    wait_until(|| fs::read_to_string(&errors).unwrap().contains("watching"));
    fs::write(&child, "Component('first')\n").unwrap();
    let json = output.join("design.json");
    wait_until(|| fs::read_to_string(&json).is_ok_and(|s| s.contains("plant/C/first")));
    let previous = fs::read(&json).unwrap();
    fs::write(
        &child,
        "Component('X', ports = {'a': Net('a'), 'b': Line('b')}, nets = [['a', 'b']])\n",
    )
    .unwrap();
    wait_until(|| {
        fs::read_to_string(&errors)
            .unwrap()
            .contains("cannot join fluidic port")
    });
    assert_eq!(fs::read(&json).unwrap(), previous);
    fs::write(&child, "Component('second')\n").unwrap();
    wait_until(|| fs::read_to_string(&json).is_ok_and(|s| s.contains("plant/C/second")));
    let previous = fs::read(&json).unwrap();
    let log_len = fs::read(&errors).unwrap().len();
    fs::remove_file(&child).unwrap();
    wait_until(|| fs::read(&errors).unwrap().len() > log_len);
    assert_eq!(fs::read(&json).unwrap(), previous);
    fs::write(&child, "Component('third')\n").unwrap();
    wait_until(|| fs::read_to_string(&json).is_ok_and(|s| s.contains("plant/C/third")));
    let html = fs::read_to_string(output.join("index.html")).unwrap();
    let previous: Design = serde_json::from_value(inlined(&html, "previous")).unwrap();
    assert_eq!(previous, baseline.design);
    drop(watcher);
}

/// Minimal HTTP client: request one path, return the status line and the body.
fn request(address: &str, target: &str) -> (String, Vec<u8>) {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(address).unwrap();
    write!(stream, "GET {target} HTTP/1.1\r\nHost: {address}\r\n\r\n").unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    let split = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("headers end");
    let head = String::from_utf8_lossy(&response[..split]).into_owned();
    (head, response[split + 4..].to_vec())
}

#[test]
fn develop_reopens_only_intact_pages_whose_inputs_still_match() {
    let dir = Output::new();
    let project = dir.0.join("project");
    let parts = dir.0.join("parts");
    let cache = dir.0.join("cache");
    fs::create_dir_all(project.join("one")).unwrap();
    fs::create_dir_all(project.join("two")).unwrap();
    fs::create_dir_all(&parts).unwrap();
    fs::write(
        project.join("pathfinder.json"),
        r#"{"designs":{"one":"one/one.star","two":"two/two.star"},"libraries":{"parts":"../parts"}}"#,
    )
    .unwrap();
    fs::write(
        parts.join("pathfinder.json"),
        r#"{"libraries":{"parts":"."}}"#,
    )
    .unwrap();
    fs::write(parts.join("one.star"), "value = 1\n").unwrap();
    fs::write(project.join("one/one.star"), "Component('first')\n").unwrap();
    fs::write(project.join("two/two.star"), "Component('other')\n").unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(&dir.0)
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-q"]);
    git(&["add", "project", "parts"]);
    git(&["commit", "-qm", "Initial designs"]);
    let restart = || {
        let errors = dir.0.join("log");
        let _server = Watcher(
            Command::new(env!("CARGO_BIN_EXE_pf"))
                .arg("develop")
                .arg(&project)
                .args(["--serve", "127.0.0.1:0", "--no-browser"])
                .env("PF_CACHE", &cache)
                .stderr(fs::File::create(&errors).unwrap())
                .spawn()
                .unwrap(),
        );
        wait_until(|| {
            fs::read_to_string(&errors)
                .unwrap()
                .contains("serving http://")
        });
        let log = fs::read_to_string(&errors).unwrap();
        let address = log
            .split_once("serving http://")
            .unwrap()
            .1
            .split('/')
            .next()
            .unwrap();
        wait_until(|| {
            let state: Value =
                serde_json::from_slice(&request(address, "/workspace/state").1).unwrap();
            let designs = state["designs"].as_array().unwrap();
            assert!(state["trouble"].is_null(), "{state}");
            assert!(designs.iter().all(|d| d["state"] != "failed"), "{state}");
            designs.len() == 2
                && designs
                    .iter()
                    .all(|d| d["state"] == "ready" && d["changes"].is_object())
        });
    };
    restart();
    let output = fs::read_dir(cache.join("workspaces"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let first = output.join("design-one/design.json");
    let other = output.join("design-two/design.json");
    let comparison = output.join("design-one/changes.json");
    let catalogue = output.join("library-parts/library.json");
    let modified = |file: &Path| fs::metadata(file).unwrap().modified().unwrap();
    for file in [&first, &other, &catalogue, &comparison] {
        fs::File::open(file)
            .unwrap()
            .set_modified(UNIX_EPOCH)
            .unwrap();
    }
    restart();
    for file in [&first, &other, &catalogue, &comparison] {
        assert_eq!(modified(file), UNIX_EPOCH, "rewrote {}", file.display());
    }

    // Repair an interrupted publish even when evaluation comes from the cache.
    fs::write(&first, "{").unwrap();
    restart();
    assert!(fs::read_to_string(&first).unwrap().contains("first"));
    assert_eq!(modified(&other), UNIX_EPOCH);

    // An edit of the same length while stopped, and a new catalogue entry.
    fs::write(project.join("one/one.star"), "Component('third')\n").unwrap();
    fs::write(parts.join("extra.star"), "value = 2\n").unwrap();
    restart();
    assert!(fs::read_to_string(&first).unwrap().contains("third"));
    let changes: Value = serde_json::from_slice(&fs::read(&comparison).unwrap()).unwrap();
    assert!(!changes["records"].as_array().unwrap().is_empty());
    assert!(fs::read_to_string(&catalogue)
        .unwrap()
        .contains("extra.star"));
    assert_eq!(modified(&other), UNIX_EPOCH);
}

#[test]
fn watch_serves_the_viewer_and_republishes_the_graph_it_rebuilds() {
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    let root = project.0.join("plant.star");
    fs::write(&root, "Component('first')\n").unwrap();
    let output = project.0.join("out");
    let errors = project.0.join("errors.log");
    // Port 0 lets the operating system choose, so the test never needs a free port.
    let watcher = Watcher(
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .arg("watch")
            .arg(&root)
            .arg("-o")
            .arg(&output)
            .arg("--serve")
            .arg("127.0.0.1:0")
            .stdout(std::process::Stdio::null())
            .stderr(fs::File::create(&errors).unwrap())
            .spawn()
            .unwrap(),
    );
    wait_until(|| {
        fs::read_to_string(&errors)
            .unwrap()
            .contains("serving http://")
    });
    let log = fs::read_to_string(&errors).unwrap();
    let address = log
        .split("serving http://")
        .nth(1)
        .unwrap()
        .split('/')
        .next()
        .unwrap()
        .to_owned();

    let (head, body) = request(&address, "/");
    assert!(head.starts_with("HTTP/1.1 200 OK"), "{head}");
    assert!(head.contains("Content-Type: text/html"), "{head}");
    // A live viewer must never be handed a cached graph.
    assert!(head.contains("Cache-Control: no-store"), "{head}");
    assert_eq!(body, fs::read(output.join("index.html")).unwrap());

    let (head, body) = request(&address, "/design.json");
    assert!(head.starts_with("HTTP/1.1 200 OK"), "{head}");
    assert!(head.contains("Content-Type: application/json"), "{head}");
    let served: Design = serde_json::from_slice(&body).unwrap();
    assert!(served.instance("plant/first").is_some());

    // The output directory is not a web root: nothing outside it is reachable.
    for target in [
        "/../Cargo.toml",
        "/..%2fCargo.toml",
        "/sub/dir.json",
        "/missing.json",
    ] {
        let (head, _) = request(&address, target);
        assert!(head.starts_with("HTTP/1.1 404"), "{target}: {head}");
    }

    let status = || -> Value {
        let (_, body) = request(&address, "/build-status.json");
        serde_json::from_slice(&body).unwrap()
    };
    assert_eq!(status()["state"], "ready");
    fs::write(&root, "not valid Starlark !!!").unwrap();
    wait_until(|| status()["state"] == "failed");
    assert!(status()["error"].as_str().is_some_and(|s| !s.is_empty()));
    let (_, body) = request(&address, "/design.json");
    let stale: Design = serde_json::from_slice(&body).unwrap();
    assert!(stale.instance("plant/first").is_some());

    fs::write(&root, "Component('second')\n").unwrap();
    wait_until(|| {
        let (_, body) = request(&address, "/design.json");
        serde_json::from_slice::<Design>(&body)
            .is_ok_and(|design| design.instance("plant/second").is_some())
            && status()["state"] == "ready"
    });
    drop(watcher);
}

/// A request with a method, headers and a body, as a browser or curl sends it.
fn send(
    address: &str,
    method: &str,
    target: &str,
    headers: &[&str],
    body: &str,
) -> (String, Value) {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(address).unwrap();
    write!(stream, "{method} {target} HTTP/1.1\r\nHost: {address}\r\n").unwrap();
    for header in headers {
        write!(stream, "{header}\r\n").unwrap();
    }
    write!(stream, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    let split = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("headers end");
    let head = String::from_utf8_lossy(&response[..split]).into_owned();
    (
        head,
        serde_json::from_slice(&response[split + 4..]).unwrap_or(Value::Null),
    )
}

/// `pf watch` of a one-part project with `args`, with a stand-in for T3
/// Code's CLI on its path: it records how it was called and the prompt it
/// read, and prints a launched thread as `t3 thread start --json` does,
/// with no link, and a thread with its link as `t3 thread show --json` does.
fn watch_with_t3(project: &Path, args: &[&str]) -> (Watcher, String) {
    use std::os::unix::fs::PermissionsExt;
    let bin = project.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let t3 = bin.join("t3");
    fs::write(
        &t3,
        format!(
            "#!/bin/sh\nif [ \"$2\" = show ]; then printf '{{\"thread\":{{\"threadId\":\"thread-1\",\"link\":\"https://t3.example/thread-1\"}}}}\\n'; exit; fi\nprintf '%s\\n' \"$@\" > '{log}.args'\ncat > '{log}.prompt'\nprintf '{{\"threadId\":\"thread-1\"}}\\n'\n",
            log = project.join("t3").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&t3, fs::Permissions::from_mode(0o755)).unwrap();
    let root = project.join("plant.star");
    fs::write(&root, "Component('K1')\n").unwrap();
    let errors = project.join("errors.log");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let watcher = Watcher(
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .args(["watch"])
            .arg(&root)
            .arg("-o")
            .arg(project.join("out"))
            .args(["--serve", "127.0.0.1:0"])
            .args(args)
            .env("PATH", path)
            // Only the editor a test names opens anything.
            .env_remove("VISUAL")
            .env_remove("EDITOR")
            .env_remove("PF_EDITOR")
            .stdout(std::process::Stdio::null())
            .stderr(fs::File::create(&errors).unwrap())
            .spawn()
            .unwrap(),
    );
    wait_until(|| {
        fs::read_to_string(&errors)
            .unwrap()
            .contains("serving http://")
    });
    let log = fs::read_to_string(&errors).unwrap();
    let address = log
        .split("serving http://")
        .nth(1)
        .unwrap()
        .split('/')
        .next()
        .unwrap()
        .to_owned();
    (watcher, address)
}

#[test]
fn watch_keeps_the_viewers_comments_and_starts_a_t3_thread_from_them() {
    let project = Output::new();
    let (watcher, address) = watch_with_t3(&project.0, &["--t3", "here", "--agent", "codex"]);
    let origin = format!("Origin: http://{address}");
    let json = "Content-Type: application/json";

    let (head, listed) = send(&address, "GET", "/comments", &[], "");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(listed["comments"], json!([]));
    assert_eq!(listed["sessions"], json!({"t3": "here", "agent": "codex"}));

    let comment = r#"{"text":"Is K1 rated for this?","on":{"kind":"instance","path":"plant/K1","sheet":"plant.star"}}"#;
    // A page of another origin, or a form that cannot send JSON, writes nothing.
    let (head, _) = send(
        &address,
        "POST",
        "/comments",
        &["Origin: http://evil.example", json],
        comment,
    );
    assert!(head.starts_with("HTTP/1.1 403"), "{head}");
    let (head, _) = send(
        &address,
        "POST",
        "/comments",
        &[&origin, "Content-Type: text/plain"],
        comment,
    );
    assert!(head.starts_with("HTTP/1.1 415"), "{head}");
    assert!(!project.0.join("plant.comments.json").exists());

    let (head, written) = send(&address, "POST", "/comments", &[&origin, json], comment);
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(
        (written["id"].as_u64(), written["state"].as_str()),
        (Some(1), Some("open"))
    );
    // Kept beside the root sheet, where a person can read and commit it.
    let kept: Value =
        serde_json::from_str(&fs::read_to_string(project.0.join("plant.comments.json")).unwrap())
            .unwrap();
    assert_eq!(kept["comments"][0]["on"]["path"], "plant/K1");

    let (head, started) = send(
        &address,
        "POST",
        "/comments/sessions",
        &[&origin, json],
        r#"{"comments":[1],"via":"t3"}"#,
    );
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(
        started,
        json!({"thread": "thread-1", "link": "https://t3.example/thread-1"})
    );
    let args = fs::read_to_string(project.0.join("t3.args")).unwrap();
    let args: Vec<_> = args.lines().collect();
    assert_eq!(
        args[..5],
        [
            "thread",
            "start",
            "--json",
            "--title",
            "Comment on plant/K1"
        ]
    );
    assert_eq!(
        args[5..],
        [project.0.to_str().unwrap(), "-"],
        "here: in the watched folder"
    );
    let prompt = fs::read_to_string(project.0.join("t3.prompt")).unwrap();
    assert!(
        prompt.contains("1. On `plant/K1`, written in `plant.star`:\n> Is K1 rated for this?"),
        "{prompt}"
    );

    let (_, listed) = send(&address, "GET", "/comments", &[], "");
    assert_eq!(listed["comments"][0]["state"], "sent");
    assert_eq!(
        listed["comments"][0]["session"],
        json!({"via": "t3", "thread": "thread-1", "link": "https://t3.example/thread-1"})
    );

    // A copied command starts the agent chosen on the prompt this server
    // writes, so it works from any terminal.
    let (_, copied) = send(
        &address,
        "POST",
        "/comments/sessions",
        &[&origin, json],
        r#"{"comments":[1],"via":"command"}"#,
    );
    let command = copied["command"].as_str().unwrap();
    assert!(
        command.ends_with(&format!(
            "codex \"$(curl -fsS 'http://{address}/comments/prompt?ids=1')\""
        )),
        "{command}"
    );
    let (head, body) = request(&address, "/comments/prompt?ids=1");
    assert!(head.contains("Content-Type: text/plain"), "{head}");
    assert_eq!(String::from_utf8(body).unwrap(), prompt);

    let (_, resolved) = send(
        &address,
        "POST",
        "/comments/1",
        &[&origin, json],
        r#"{"state":"resolved"}"#,
    );
    assert_eq!(resolved["state"], "resolved");
    let (head, _) = send(&address, "DELETE", "/comments/1", &[&origin, json], "");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let (head, _) = send(&address, "DELETE", "/comments/1", &[&origin, json], "");
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");
    drop(watcher);
}

#[test]
fn watch_opens_a_file_the_page_shows_in_the_readers_editor_and_no_other() {
    use std::os::unix::fs::PermissionsExt;
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    let editor = project.0.join("editor");
    let log = project.0.join("opened");
    fs::write(
        &editor,
        format!(
            "#!/bin/sh\nif [ \"$2\" = 999 ]; then echo 'no line 999' >&2; exit 3; fi\nprintf '%s\\n' \"$@\" > '{}'\n",
            log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&editor, fs::Permissions::from_mode(0o755)).unwrap();
    let command = format!("{} {{file}} {{line}} {{column}}", editor.display());
    let (watcher, address) = watch_with_t3(&project.0, &["--editor", &command]);
    let origin = format!("Origin: http://{address}");
    let json = "Content-Type: application/json";

    let (head, said) = send(&address, "GET", "/editor", &[], "");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(said, json!({"name": "editor"}));
    // A page of another origin opens nothing, nor does a form.
    let at = r#"{"file":"plant.star","line":1,"column":3}"#;
    let (head, _) = send(
        &address,
        "POST",
        "/editor",
        &["Origin: http://evil.example", json],
        at,
    );
    assert!(head.starts_with("HTTP/1.1 403"), "{head}");
    let (head, _) = send(&address, "POST", "/editor", &[&origin], at);
    assert!(head.starts_with("HTTP/1.1 415"), "{head}");
    assert!(!log.exists());
    // Only a file the page shows, by the name the page knows it by.
    for file in ["../plant.star", "/etc/passwd", "editor", "missing.star"] {
        let body = json!({"file": file, "line": 1}).to_string();
        let (head, said) = send(&address, "POST", "/editor", &[&origin, json], &body);
        assert!(head.starts_with("HTTP/1.1 404"), "{file}: {head}");
        assert_eq!(said["error"], format!("the page shows no file {file:?}"));
    }
    assert!(!log.exists());
    let (head, said) = send(&address, "POST", "/editor", &[&origin, json], at);
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(said, json!({"opened": "plant.star", "line": 1}));
    let sheet = project.0.join("plant.star").canonicalize().unwrap();
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        format!("{}\n1\n3\n", sheet.display())
    );
    // What the editor says when it cannot is what the reader is told.
    let (head, said) = send(
        &address,
        "POST",
        "/editor",
        &[&origin, json],
        r#"{"file":"plant.star","line":999}"#,
    );
    assert!(head.starts_with("HTTP/1.1 502"), "{head}");
    assert_eq!(said["error"], "editor could not open it: no line 999");
    drop(watcher);

    // Without --editor, and no editor with a window in the environment, the
    // page is told there is none.
    let project = Output::new();
    let (watcher, address) = watch_with_t3(&project.0, &[]);
    let (head, _) = send(&address, "GET", "/editor", &[], "");
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");
    drop(watcher);
}

#[test]
fn a_t3_thread_in_a_worktree_starts_from_the_branch_checked_out() {
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&project.0)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-q", "-b", "sheets"]);
    let (watcher, address) = watch_with_t3(&project.0, &["--t3", "worktree"]);
    let origin = format!("Origin: http://{address}");
    let json = "Content-Type: application/json";
    let comment = r#"{"text":"Split this.","on":{"kind":"net","id":"plant/net:a","label":"a"}}"#;
    send(&address, "POST", "/comments", &[&origin, json], comment);
    let (head, _) = send(
        &address,
        "POST",
        "/comments/sessions",
        &[&origin, json],
        r#"{"comments":[1],"via":"t3"}"#,
    );
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let args = fs::read_to_string(project.0.join("t3.args")).unwrap();
    let args: Vec<_> = args.lines().collect();
    assert_eq!(
        args[5..],
        ["--worktree", "sheets", project.0.to_str().unwrap(), "-"]
    );
    drop(watcher);
}

#[test]
fn each_sheet_names_the_lines_that_make_each_of_its_instances() {
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    fs::write(
        project.0.join("plant.star"),
        "Child = Module(\"child.star\")\n\ndef pair(name):\n    Component(name)\n\nComponent(\n    \"K1\",\n)\n_ = [pair(\"X%d\" % n) for n in range(2)]\nChild(name = \"C\")\nChild(name = \"D\")\n",
    )
    .unwrap();
    fs::write(project.0.join("child.star"), "\nComponent(\"R1\")\n").unwrap();
    let output = project.0.join("out");
    let built = cli(
        &["build", "-o", output.to_str().unwrap()],
        &project.0.join("plant.star"),
    );
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let sources = read(&output.join("sources.json"));
    // A statement is named by its lines, and a helper's instance by the
    // line that called it: that is the line the sheet's reader wrote.
    assert_eq!(
        sources["plant.star"]["writes"],
        json!([
            {"from": 6, "to": 8, "name": "K1"},
            {"from": 9, "to": 9, "name": "X0"},
            {"from": 9, "to": 9, "name": "X1"},
            {"from": 10, "to": 10, "name": "C"},
            {"from": 11, "to": 11, "name": "D"},
        ])
    );
    // Two modules of one type hold the same names, written once.
    assert_eq!(
        sources["child.star"]["writes"],
        json!([{"from": 2, "to": 2, "name": "R1"}])
    );
}

#[test]
fn a_layout_sheet_is_kept_beside_its_schematic_and_its_names_lead_into_it() {
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    fs::write(
        project.0.join("plant.star"),
        "a = Net(\"a\")\nx1 = Component(\"X1\", ports = {\"1\": a})\n",
    )
    .unwrap();
    fs::write(
        project.0.join("plant.layout.star"),
        "\"\"\"How it is built.\"\"\"\nComponent(\"FRAME\")\nbuilt = [x1]\n",
    )
    .unwrap();
    let output = project.0.join("out");
    let built = cli(
        &["build", "-o", output.to_str().unwrap()],
        &project.0.join("plant.star"),
    );
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let sources = read(&output.join("sources.json"));
    // The schematic names its layout sheet, which is kept by its own label
    // with the instances it makes.
    assert_eq!(sources["plant.star"]["layout"], "plant.layout.star");
    let layout = &sources["plant.layout.star"];
    assert_eq!(layout["file"], "plant.layout.star");
    assert!(layout["text"].as_str().unwrap().contains("FRAME"));
    assert_eq!(
        layout["writes"],
        json!([{"from": 2, "to": 2, "name": "FRAME"}])
    );
    assert_eq!(
        sources["plant.star"]["writes"],
        json!([{"from": 2, "to": 2, "name": "X1"}])
    );
    // A name it reads from the schematic leads to the line that binds it.
    assert!(
        layout["names"]
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name == &json!([3, 9, 11, "plant.star", 2, 0])),
        "{}",
        layout["names"]
    );
}

#[test]
fn a_sheet_built_by_its_bare_name_keeps_where_its_names_lead() {
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    fs::write(
        project.0.join("plant.star"),
        "a = Net(\"a\")\nx1 = Component(\"X1\", ports = {\"1\": a})\n",
    )
    .unwrap();
    // From the project's folder, as `pf watch plant.star` is run there: the
    // root has no folder in its path.
    let built = Command::new(env!("CARGO_BIN_EXE_pf"))
        .current_dir(&project.0)
        .args(["build", "plant.star", "-o", "out"])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let sources = read(&project.0.join("out/sources.json"));
    // The sheet is kept once, by the label its module's type has, with its
    // names: `a` on line 2 leads to line 1.
    let names = &sources["plant.star"]["names"];
    assert!(
        names
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name[3] == "plant.star" && name[0] == 2 && name[4] == 1),
        "{names}"
    );
    assert!(
        sources
            .as_object()
            .unwrap()
            .keys()
            .all(|label| !Path::new(label).is_absolute()),
        "{:?}",
        sources.as_object().unwrap().keys().collect::<Vec<_>>()
    );
}

#[test]
fn watch_without_serving_still_rebuilds() {
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    let root = project.0.join("plant.star");
    fs::write(&root, "Component('first')\n").unwrap();
    let output = project.0.join("out");
    let errors = project.0.join("errors.log");
    let watcher = Watcher(
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .arg("watch")
            .arg(&root)
            .arg("-o")
            .arg(&output)
            .arg("--no-serve")
            .stdout(std::process::Stdio::null())
            .stderr(fs::File::create(&errors).unwrap())
            .spawn()
            .unwrap(),
    );
    wait_until(|| fs::read_to_string(&errors).unwrap().contains("watching"));
    assert!(!fs::read_to_string(&errors).unwrap().contains("serving"));
    fs::write(&root, "Component('second')\n").unwrap();
    wait_until(|| {
        fs::read_to_string(output.join("design.json")).is_ok_and(|s| s.contains("plant/second"))
    });
    drop(watcher);
}

#[test]
fn stand_matches_reviewed_golden_graph() {
    let actual = built(&stand(), &[]);
    // After reviewing an intended change, regenerate the golden with
    // PF_UPDATE_GOLDEN=1 and review its diff like any other source change.
    // The golden is a build's whole output, records and derivations, because
    // the viewer's tests read it too.
    let path = fixture("stand-1.json");
    if std::env::var_os("PF_UPDATE_GOLDEN").is_some() {
        fs::write(&path, serde_json::to_string_pretty(&actual).unwrap() + "\n").unwrap();
    }
    assert_eq!(
        serde_json::to_value(&actual).unwrap(),
        read(&path),
        "review the delta before updating tests/fixtures/stand-1.json"
    );
}

#[test]
fn against_reads_baseline_before_overwriting_and_preserves_output_on_bad_baseline() {
    let out = Output::new();
    let invoke = |extra: &[&str]| build(&stand(), &out.0, extra);
    assert!(invoke(&[]).status.success());
    let baseline_path = out.0.join("design.json");
    let baseline = read(&baseline_path);
    let result = invoke(&[
        "--config",
        "n_probes=2",
        "--against",
        baseline_path.to_str().unwrap(),
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    // Two terminals, a probe, a cable, and the junction box's and the
    // cabinet's two more: conductors are connections, and a ferrule is a
    // termination, not an instance.
    assert!(String::from_utf8_lossy(&result.stdout).contains("diff: +6"));
    let html = fs::read_to_string(out.0.join("index.html")).unwrap();
    assert_eq!(inlined(&html, "previous"), baseline);
    let current = read(&baseline_path);
    assert_eq!(current["instances"].as_array().unwrap().len(), 50);
    // Inlining a second authored payload cannot terminate scripts or expand tokens.
    let current_built = built(&stand(), &[("n_probes", json!(2))]);
    let mut hostile = built(&stand(), &[]);
    let expected = pf_build::render_html_against(&current_built, Some(&hostile))
        .unwrap()
        .matches("</script>")
        .count();
    hostile.design.instances[0].attributes.insert(
        "tag".into(),
        "</script><script>alert(1)</script>__PF_DESIGN_JSON__".into(),
    );
    let safe = pf_build::render_html_against(&current_built, Some(&hostile)).unwrap();
    assert_eq!(safe.matches("</script>").count(), expected);
    assert_eq!(
        inlined(&safe, "previous"),
        serde_json::to_value(&hostile).unwrap()
    );
    assert!(
        !invoke(&["--against", out.0.join("missing.json").to_str().unwrap()])
            .status
            .success()
    );
    assert_eq!(fs::read_to_string(out.0.join("index.html")).unwrap(), html);
    assert_eq!(read(&baseline_path), current);
}

#[test]
fn scoped_config_reports_terminal_allocation_at_source() {
    let result = cli(
        &[
            "check",
            "--config",
            "n_probes=2",
            "--config",
            "CAB-1.n_terminals=8",
        ],
        &stand(),
    );
    assert!(!result.status.success());
    let message = String::from_utf8_lossy(&result.stderr);
    assert!(message.contains("cabinet.star:"), "{message}");
    assert!(
        message.contains("X1 has 8 terminals, allocation needs 10"),
        "{message}"
    );
    let result = cli(
        &[
            "check",
            "--config",
            "n_probes=2",
            "--config",
            "CAB-1.n_terminals=12",
        ],
        &stand(),
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn connection_report_preserves_direct_endpoints_core_identity_and_branches() {
    let graph = built(&stand(), &[]);
    let output = cli(&["connections"], &stand());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report, pf_build::connections(&graph));
    let connection = report["connections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["net"] == "plant/CAB-1/net:back.fill_out")
        .unwrap();
    assert_eq!(connection["status"], "point_to_point");
    let ports: Vec<_> = connection["endpoints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["port"].as_str().unwrap())
        .collect();
    assert_eq!(ports, ["plant/CAB-1/X1/3:a", "plant/CAB-1/X10:back.3"]);
    // A net a component owns is not a connection between parts.
    assert!(report["connections"]
        .as_array()
        .unwrap()
        .iter()
        .all(|row| !row["net"].as_str().unwrap().starts_with("plant/CAB-1/X10/")));
    let core = report["conductors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["conductor"] == "plant/W-FIELD-1/connection:W1.3")
        .unwrap();
    // One row per conductor: from what one end lands on to what the other
    // does, with the conductor's own facts.
    assert_eq!(core["type"], "hardware.DinCable8x05");
    assert_eq!(core["designator"], "W1/3");
    assert_eq!(core["cable"], "plant/W-FIELD-1/W1");
    assert_eq!(core["from"]["end"], "a");
    assert_eq!(
        core["from"]["lands"],
        json!([{"port": "plant/W-FIELD-1/X1:back.3", "instance": "plant/W-FIELD-1/X1", "name": "back.3"}])
    );
    // The lead is a flying lead: where it lands is where its net is reached
    // outside the harness, the junction box's terminal. Its ferrule is how
    // the end is finished, not a part in between.
    assert_eq!(core["to"]["at"], json!({"io": "jb.fill_out"}));
    assert_eq!(core["to"]["net"], "plant/net:field.fill_out");
    assert_eq!(core["to"]["lands"][0]["port"], "plant/JB-1/X2/3:a");
    assert!(core["attributes"].get("circuit").is_none());
    assert_eq!(core["attributes"]["colour"], "GN");
    let branch = pf_eval::evaluate_source("plant.star", "n = Net(\"supply\")\nComponent(\"X\", ports = {\"1\": n})\nComponent(\"Y\", ports = {\"1\": n})\nComponent(\"Z\", ports = {\"1\": n})").unwrap();
    let report = pf_build::connections(&pf_build::derive(branch.design, vec![]).unwrap());
    assert_eq!(report["connections"].as_array().unwrap().len(), 1);
    assert_eq!(
        report["connections"][0]["status"],
        "junction_requires_routing"
    );
    assert_eq!(
        report["connections"][0]["endpoints"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    // A conductor is a connection. Two pins and a net between them is a
    // terminal, with or without a length.
    assert!(report["conductors"].as_array().unwrap().is_empty());
    let link = pf_eval::evaluate_source(
        "plant.star",
        "Component(\"K\", ports = {\"1\": None, \"2\": None}, nets = [[\"1\", \"2\"]], attributes = {\"length\": mm(40)})",
    )
    .unwrap();
    let report = pf_build::connections(&pf_build::derive(link.design, vec![]).unwrap());
    assert!(report["conductors"].as_array().unwrap().is_empty());
}

#[test]
fn strip_positions_and_connector_pins_can_be_allocated_independently() {
    let positions = json!({"loop_p":"3", "loop_n":"2", "fill_out":"1", "fill_ret":"4", "vent_out":"5", "vent_ret":"6", "rtd1_p":"7", "rtd1_n":"8"});
    let graph = built(&stand(), &[("CAB-1.positions", positions.clone())]);
    let net_of = |port: &str| -> String {
        let found = graph.design.ports.iter().find(|p| p.id == port).unwrap();
        found.net.clone()
    };
    assert_eq!(
        net_of("plant/CAB-1/X1/1:a"),
        "plant/CAB-1/net:back.fill_out"
    );
    assert_eq!(
        net_of("plant/CAB-1/X10:back.3"),
        "plant/CAB-1/net:back.fill_out"
    );
    let mut positions = positions;
    positions["fill_out"] = json!("10");
    let mut options = pf_eval::EvaluateOptions {
        config: [("CAB-1.positions".into(), positions)].into(),
        ..Default::default()
    };
    assert!(pf_eval::evaluate_with_options(&stand(), &options)
        .unwrap_err()
        .to_string()
        .contains("outside strip capacity"));
    options.config.insert("CAB-1.n_terminals".into(), json!(10));
    let graph = pf_eval::evaluate_with_options(&stand(), &options).unwrap();
    let nodes = graph.nodes().unwrap();
    for spare in ["1", "9"] {
        let a = format!("plant/CAB-1/X1/{spare}:a");
        let b = format!("plant/CAB-1/X1/{spare}:b");
        let node = nodes.iter().find(|n| n.ports.contains(&a)).unwrap();
        assert_eq!(
            node.ports,
            [a, b],
            "spare terminals retain physical continuity"
        );
    }
}

#[test]
fn harness_exports_keep_cable_cut_lengths_separate_from_core_and_drain_lengths() {
    let source = example("harnessing/plant.star");
    let graph = built(&source, &[]);
    let cuts = pf_build::cutlist(&graph);
    let rows = cuts.as_array().unwrap();
    assert_eq!(rows.len(), 16); // two cables, thirteen loose conductors, one sleeve
    let row = |path: &str| {
        rows.iter()
            .find(|row| row["instance"] == path || row["connection"] == path)
            .unwrap_or_else(|| panic!("no cut for {path}"))
    };
    // A cable is cut once. Its conductors and screen repeat its length and
    // are not cuts of their own.
    let cable = row("plant/DATA-LINK/W1");
    assert_eq!(cable["length"], json!({"value":2500,"unit":"mm"}));
    assert_eq!(cable["part"]["mpn"], "9842");
    assert!(rows.iter().all(|row| !row["connection"]
        .as_str()
        .unwrap_or_default()
        .starts_with("plant/DATA-LINK/connection:W1.")));
    let short = row("plant/SPLIT-HARNESS/connection:W5");
    assert_eq!(short["length"], json!({"value":900,"unit":"mm"}));
    let parts = pf_build::bom(&graph);
    let breakout = parts
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["assembly"] == "plant/POWER-BREAKOUT")
        .unwrap();
    let red = breakout["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["quantity"] == 3)
        .unwrap();
    assert_eq!(red["total_length"], json!({"value":1200.0,"unit":"mm"}));
    let connections = pf_build::connections(&graph);
    let conductors = connections["conductors"].as_array().unwrap();
    let of = |path: &str| {
        conductors
            .iter()
            .find(|row| row["conductor"] == path)
            .unwrap_or_else(|| panic!("no conductor {path}"))
    };
    // A screen is a conductor of its cable, landed by its drain.
    let screen = of("plant/DATA-LINK/connection:W1.S");
    assert_eq!(screen["designator"], "W1/S");
    assert_eq!(screen["attributes"]["drain"], "D");
    assert_eq!(
        of("plant/SPLIT-HARNESS/connection:W5")["type"],
        "hardware.DemoWire05"
    );
    let output = cli(&["cutlist"], &source);
    assert!(output.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        cuts
    );
    // The termination tables and the label lists print as the cut list does.
    for (command, expected) in [
        ("terminations", pf_build::termination_tables(&graph)),
        ("labels", pf_build::label_lists(&graph)),
    ] {
        let output = cli(&[command], &source);
        assert!(output.status.success(), "{command}");
        assert_eq!(
            serde_json::from_slice::<Value>(&output.stdout).unwrap(),
            expected,
            "{command}"
        );
    }
}

#[test]
fn watch_rebuilds_when_a_shared_library_changes() {
    let project = Output::new();
    fs::create_dir_all(project.0.join("shared")).unwrap();
    fs::create_dir_all(project.0.join("assembly")).unwrap();
    fs::write(
        project.0.join("pathfinder.json"),
        r#"{"libraries":{"parts":"shared"}}"#,
    )
    .unwrap();
    let library = project.0.join("shared/parts.star");
    let definition = |kind: &str| {
        format!("load(\"@pf/components.star\", \"ComponentType\")\nload(\"@pf/generics.star\", \"PART\")\nDevice = ComponentType(\"Device\", parent = PART, part = Part(designation = \"{kind}\"))")
    };
    fs::write(&library, definition("first")).unwrap();
    let source = project.0.join("assembly/plant.star");
    fs::write(
        &source,
        "load(\"@parts/parts.star\", \"Device\")\nDevice(\"D\")",
    )
    .unwrap();
    let output = project.0.join("out");
    let mut child = Command::new(env!("CARGO_BIN_EXE_pf"))
        .arg("watch")
        .arg(&source)
        .arg("-o")
        .arg(&output)
        .arg("--no-serve")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let matches = |kind: &str| {
        fs::read(output.join("design.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Design>(&bytes).ok())
            .is_some_and(|graph| {
                graph.instances.iter().any(|instance| {
                    instance
                        .aspects
                        .get("part")
                        .is_some_and(|part| part["designation"] == kind)
                })
            })
    };
    let result = std::panic::catch_unwind(|| {
        wait_until(|| matches("first"));
        fs::write(&library, definition("second")).unwrap();
        wait_until(|| matches("second"));
    });
    let _ = child.kill();
    let _ = child.wait();
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}

#[test]
fn a_library_from_another_repository_is_pinned_to_a_commit() {
    let project = Output::new();
    let (repo, cache) = (project.0.join("repo"), project.0.join("cache"));
    fs::create_dir_all(repo.join("lib")).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(&repo)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    let definition = |kind: &str| {
        format!("load(\"@pf/components.star\", \"ComponentType\")\nload(\"@pf/generics.star\", \"PART\")\nDevice = ComponentType(\"Device\", parent = PART, part = Part(designation = \"{kind}\"))")
    };
    let commit = |kind: &str| {
        fs::write(repo.join("lib/parts.star"), definition(kind)).unwrap();
        git(&["add", "."]);
        git(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-qm",
            kind,
        ]);
        git(&["rev-parse", "HEAD"])
    };
    git(&["init", "-q", "-b", "main"]);
    let first = commit("first");
    let second = commit("second");

    let design = project.0.join("design");
    fs::create_dir_all(&design).unwrap();
    let url = format!("file://{}", repo.display());
    let manifest = design.join("pathfinder.json");
    fs::write(
        &manifest,
        format!("{{\"libraries\": {{\"parts\": {{\"git\": \"{url}\", \"rev\": \"{first}\", \"path\": \"lib\"}}}}}}"),
    )
    .unwrap();
    let source = design.join("plant.star");
    fs::write(
        &source,
        "load(\"@parts/parts.star\", \"Device\")\nDevice(\"D\")",
    )
    .unwrap();
    let pf = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .args(args)
            .env("PF_CACHE", &cache)
            .current_dir(&design)
            .output()
            .unwrap()
    };
    let kind = || {
        let out = pf(&["bom", source.to_str().unwrap()]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8(out.stdout).unwrap();
        ["first", "second"]
            .into_iter()
            .find(|kind| text.contains(&format!("\"{kind}\"")))
            .unwrap()
    };

    // The pinned commit is built, not the repository's latest.
    assert_eq!(kind(), "first");
    assert!(
        cache.join("git").read_dir().unwrap().next().is_some(),
        "checked out into the cache"
    );

    // Update moves the pin to the remote's HEAD, and rewrites only the rev.
    let out = pf(&["library", "update", "parts"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(fs::read_to_string(&manifest).unwrap().contains(&second));
    assert_eq!(kind(), "second");

    // A working copy named locally wins, and is read as it is on disk.
    fs::write(
        design.join("pathfinder.local.json"),
        r#"{"libraries": {"parts": "../repo/lib"}}"#,
    )
    .unwrap();
    fs::write(repo.join("lib/parts.star"), definition("first")).unwrap();
    assert_eq!(kind(), "first");
    fs::remove_file(design.join("pathfinder.local.json")).unwrap();

    // A repository this machine cannot read is named at the manifest line.
    fs::write(
        &manifest,
        format!("{{\"libraries\": {{\n  \"parts\": {{\"git\": \"file:///nowhere/at/all\", \"rev\": \"{first}\"}}}}}}"),
    )
    .unwrap();
    let out = pf(&["check", source.to_str().unwrap()]);
    assert!(!out.status.success());
    let said = String::from_utf8_lossy(&out.stderr) + String::from_utf8_lossy(&out.stdout);
    assert!(said.contains("pathfinder.json:2:"), "{said}");
    assert!(
        said.contains("cannot read file:///nowhere/at/all"),
        "{said}"
    );
    assert!(said.contains("pathfinder.local.json"), "{said}");
}

#[test]
fn a_project_checks_a_library_it_loads_by_its_name() {
    let out = Output::new();
    let (project, library) = (out.0.join("project"), out.0.join("parts"));
    fs::create_dir_all(&project).unwrap();
    fs::create_dir_all(&library).unwrap();
    fs::write(
        library.join("pathfinder.json"),
        r#"{"libraries": {"parts": "."}}"#,
    )
    .unwrap();
    fs::write(
        library.join("fuses.star"),
        "load(\"@pf/components.star\", \"ComponentType\")\n\
         Fuse = ComponentType(\"acme.Fuse\", pins = [\"1\", \"2\"], doc = \"A fuse.\")\n",
    )
    .unwrap();
    fs::write(
        project.join("pathfinder.json"),
        r#"{"libraries": {"parts": "../parts"}}"#,
    )
    .unwrap();
    let pf = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .args(args)
            .current_dir(&project)
            .output()
            .unwrap()
    };
    for name in ["parts", "@parts"] {
        let result = pf(&["library", "check", name]);
        let text = String::from_utf8(result.stdout).unwrap();
        assert!(result.status.success(), "{text}");
        assert!(text.contains("1 types"), "{text}");
    }
    // The project's own directory is no library; what it loads is listed.
    let result = pf(&["library", "check"]);
    assert!(!result.status.success());
    let said = String::from_utf8_lossy(&result.stderr);
    assert!(
        said.contains(
            "no pathfinder.json names this directory as a library: a library names itself \
             in its own, {\"libraries\": {\"<name>\": \".\"}}; the project here loads @pf, \
             @parts: name one, as `pf library check @parts`"
        ),
        "{said}"
    );
    let result = pf(&["library", "check", "valves"]);
    assert!(!result.status.success());
    let said = String::from_utf8_lossy(&result.stderr);
    assert!(
        said.contains(
            "loads no library by that name, and it is no directory: it loads @pf, @parts"
        ),
        "{said}"
    );
    // From elsewhere, --project says whose libraries.
    let result = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["library", "check", "parts", "--project"])
        .arg(&project)
        .current_dir(&out.0)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn a_library_says_what_each_part_was_read_from_and_what_it_does_not_state() {
    let library = Output::new();
    fs::create_dir_all(&library.0).unwrap();
    fs::write(
        library.0.join("pathfinder.json"),
        r#"{"libraries": {"parts": "."}}"#,
    )
    .unwrap();
    fs::write(
        library.0.join("relays.star"),
        r#"load("@pf/components.star", "ComponentType", "Datasheet"); load("@pf/generics.star", "FUSE", "RELAY")
Relay = ComponentType("acme.Relay", parent = RELAY, pins = {"a1": "A1", "a2": "A2"},
    part = Part(manufacturer = "Acme", mpn = "R-24"),
    datasheet = Datasheet("https://example.com/r-24", read = "2026-11-14",
        unread = {"height": "the page gives none"}),
    doc = "A relay.")
Fuse = ComponentType("acme.Fuse", parent = FUSE, pins = ["1", "2"],
    part = Part(manufacturer = "Acme", mpn = "F-3"), doc = "A fuse.")
"#,
    )
    .unwrap();
    let pf = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .args(args)
            .current_dir(&library.0)
            .output()
            .unwrap()
    };
    let out = pf(&["library", "check"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success(), "{text}");
    assert!(
        text.contains(
            "@parts/relays.star:2: Relay: its source does not state height: the page gives none"
        ),
        "{text}"
    );
    assert!(
        text.contains("@parts/relays.star:7: Fuse has a part number and no datasheet"),
        "{text}"
    );
    assert!(
        text.contains("2 types, 1 with a datasheet, 1 with the day it was read, 1 values unread"),
        "{text}"
    );

    // Search reads makers and part numbers, every word at once.
    let text = String::from_utf8(pf(&["library", "find", "acme", "r-24"]).stdout).unwrap();
    assert!(
        text.starts_with("@parts/relays.star:2  Relay  relay  Acme R-24  A relay."),
        "{text}"
    );
    assert!(!text.contains("Fuse"), "{text}");
    // Where no type holds every word, those that hold most of them are
    // listed, each with the words it lacks.
    let text = String::from_utf8(pf(&["library", "find", "r-24", "24vdc"]).stdout).unwrap();
    assert_eq!(
        text,
        "no type holds every word; 1 holds some of them:\n\
         @parts/relays.star:2  Relay  relay  Acme R-24  A relay.  (lacks 24vdc)\n"
    );
    // Those that lack fewest come first.
    let text =
        String::from_utf8(pf(&["library", "find", "acme", "relay", "24vdc"]).stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("no type holds every word; "), "{text}");
    assert!(lines[1].ends_with("(lacks 24vdc)"), "{text}");
    assert!(lines[3].ends_with(", 24vdc)"), "{text}");
    let text = String::from_utf8(pf(&["library", "find", "xyzzy"]).stdout).unwrap();
    assert_eq!(
        text,
        "no type of the libraries this project loads holds \"xyzzy\"\n"
    );

    // The catalogue carries the record: link, day, and what was not read.
    let json: Value = serde_json::from_slice(&pf(&["library", "--json"]).stdout).unwrap();
    let parts = json
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["name"] == "@parts")
        .unwrap();
    let relay = &parts["files"][0]["defines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["name"] == "Relay")
        .unwrap();
    assert_eq!(relay["line"], 2);
    assert_eq!(
        relay["record"]["type"]["datasheet"],
        "https://example.com/r-24"
    );
    assert_eq!(
        relay["record"]["type"]["sourced"],
        json!({"read": "2026-11-14", "unread": {"height": "the page gives none"}})
    );

    // A file that does not load says the line of it that stopped it, even
    // where what refused it is the standard library or a helper of the file.
    fs::write(
        library.0.join("bad.star"),
        r#"load("@pf/components.star", "ComponentType")
def _make(mpn, doc):
    return ComponentType("acme." + mpn, pins = {"u": "T1/U"}, doc = doc)
U = _make("U", "a")
"#,
    )
    .unwrap();
    fs::write(
        library.0.join("twice.star"),
        r#"load("@pf/components.star", "ComponentType")
def _make(mpn, doc):
    return ComponentType("acme." + mpn, pins = {"p": "1"}, doc = doc)

D = _make("D", "x", doc = "y")
"#,
    )
    .unwrap();
    fs::write(
        library.0.join("earth.star"),
        r#"load("@pf/components.star", "ComponentType")
Drive = ComponentType("acme.Drive",
    pins = {"pe": "PE", "motor_pe": "PE"}, doc = "A drive.")
"#,
    )
    .unwrap();
    let out = pf(&["library", "check"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!out.status.success(), "{text}");
    assert!(
        text.contains(
            "@parts/bad.star:3: cannot be read: fail: a pin's marking cannot hold /, which a port's name \
             keeps for its path: write \"T1/U\" as \"T1-U\", and keep the printed text in its doc, \
             Pin(\"T1-U\", doc = \"marked T1/U\")\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("@parts/twice.star:5: cannot be read: Argument `doc` occurs more than once"),
        "{text}"
    );
    assert!(
        text.contains(
            "@parts/earth.star:2: cannot be read: fail: acme.Drive: pins pe and motor_pe are both marked \"PE\""
        ),
        "{text}"
    );
    assert!(!text.contains("std/components.star"), "{text}");
    for file in ["bad.star", "twice.star", "earth.star"] {
        fs::remove_file(library.0.join(file)).unwrap();
    }

    // A day that is no day is refused where it is written, and the file fails the check.
    let source = fs::read_to_string(library.0.join("relays.star")).unwrap();
    fs::write(
        library.0.join("relays.star"),
        source.replace("2026-11-14", "14.11.2026"),
    )
    .unwrap();
    let out = pf(&["library", "check"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!out.status.success(), "{text}");
    assert!(
        text.contains("read is the day the values were read, \"YYYY-MM-DD\""),
        "{text}"
    );
}

#[test]
fn a_project_builds_a_database_of_every_part_its_libraries_hold_as_evaluated() {
    let library = Output::new();
    fs::create_dir_all(&library.0).unwrap();
    fs::write(
        library.0.join("pathfinder.json"),
        r#"{"libraries": {"parts": "."}}"#,
    )
    .unwrap();
    // Two blocks of one family, their clamping point stated once for
    // both, in AWG and in mm2; a resistor in kilohms.
    fs::write(
        library.0.join("blocks.star"),
        r#"load("@pf/components.star", "ComponentType", "Datasheet"); load("@pf/generics.star", "RESISTOR", "TERMINAL_BLOCK")
load("@pf/specs.star", "Form", "Landing")
load("@pf/terminations.star", "Bare")

_POINT = Landing(gauge = [(awg(24), awg(12))],
    forms = [Form(Bare, stranding = "solid"), Form(Bare, stranding = "fine", gauge = [(mm2(0.5), mm2(2.5))])])

def _block(mpn, width):
    return ComponentType("acme.B" + mpn, parent = TERMINAL_BLOCK, pins = {"a": "1", "b": "2"},
        part = Part(manufacturer = "Acme", mpn = mpn, width = mm(width)),
        datasheet = Datasheet("https://example.com/" + mpn, read = "2026-12-01",
            unread = {"depth": "the page gives none"}),
        landing = {"a": _POINT, "b": _POINT},
        doc = "A terminal block.")

B5 = _block("B-5", 5.2)
B8 = _block("B-8", 8.2)
R1 = ComponentType("acme.R1", parent = RESISTOR, pins = ["1", "2"],
    part = Part(manufacturer = "Acme", mpn = "R-1", value = kohm(14.7)),
    doc = "A resistor.")

load("@pf/components.star", "makes")
def block_of(width):
    """A block `width` mm wide.

    Args:
      width: how wide, in mm.

    Examples:

    ```python
    block_of(6)("X1", a = Net("l1"), b = Net("l2"))
    ```
    """
    return _block("B-%d" % width, width)
block_of = makes(TERMINAL_BLOCK, block_of)
"#,
    )
    .unwrap();
    fs::write(library.0.join("bad.star"), "X = undefined_name\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["library", "build"])
        .current_dir(&library.0)
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // It says where it is, what it holds and how it is asked.
    let path = library.0.join("out/library.sqlite");
    assert!(
        text.starts_with(&format!(
            "wrote {}: ",
            path.canonicalize().unwrap().display()
        )),
        "{text}"
    );
    assert!(
        text.contains("not read, its types are missing: @parts/bad.star:1: "),
        "{text}"
    );
    assert!(text.contains("CREATE TABLE sizes ("), "{text}");
    assert!(text.contains("sqlite3 -header "), "{text}");

    let db = rusqlite::Connection::open(&path).unwrap();
    let rows = |sql: &str| -> Vec<Vec<String>> {
        let mut statement = db.prepare(sql).unwrap();
        let columns = statement.column_count();
        statement
            .query_map([], |row| {
                (0..columns)
                    .map(|i| {
                        Ok(match row.get_ref(i)? {
                            rusqlite::types::ValueRef::Null => "null".to_owned(),
                            rusqlite::types::ValueRef::Integer(n) => n.to_string(),
                            rusqlite::types::ValueRef::Real(x) => x.to_string(),
                            rusqlite::types::ValueRef::Text(t) => {
                                String::from_utf8_lossy(t).into_owned()
                            }
                            rusqlite::types::ValueRef::Blob(_) => "blob".to_owned(),
                        })
                    })
                    .collect()
            })
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    let rows = |sql: &str| -> Vec<String> { rows(sql).iter().map(|r| r.join("|")).collect() };
    // A type is found by what the helper made of it, and loaded as it says.
    assert_eq!(
        rows(
            "SELECT name, load, kind, maker, made_by, source, datasheet \
             FROM types WHERE json_extract(part, '$.width.value') > 6"
        ),
        [
            "B8|load(\"@parts/blocks.star\", \"B8\")|terminal-block|Acme|_block|@parts/blocks.star:17|https://example.com/B-8"
        ]
    );
    // A quantity is in the unit of its kind, with what was written.
    assert_eq!(
        rows(
            "SELECT json_extract(part, '$.value.value'), json_extract(part, '$.value.unit'), \
             json_extract(part, '$.value.stated') FROM types WHERE name = 'R1'"
        ),
        ["14700|Ω|14.7 kΩ"]
    );
    // What each pin takes, the shared landing read for both, AWG as mm2.
    assert_eq!(
        rows(
            "SELECT p.port, p.pin, p.conductors FROM ports p JOIN types t ON t.id = p.type \
             WHERE t.name = 'B5'"
        ),
        ["a|1|1", "b|2|1"]
    );
    assert_eq!(
        rows(
            "SELECT termination, stranding, conductors, min, max, stated FROM sizes s \
             JOIN types t ON t.id = s.type WHERE t.name = 'B5' AND pin = '1'"
        ),
        [
            "null|null|1|0.2|4|24 to 12 AWG",
            "bare|solid|1|0.2|4|24 to 12 AWG",
            "bare|fine|1|0.5|2.5|0.5 to 2.5 mm2",
        ]
    );
    // A block that takes 2.5 mm2 fine-stranded, narrowest first.
    assert_eq!(
        rows(
            "SELECT DISTINCT t.name FROM types t JOIN sizes s ON s.type = t.id \
             WHERE s.stranding = 'fine' AND 2.5 BETWEEN s.min AND s.max \
             ORDER BY json_extract(t.part, '$.width.value')"
        ),
        ["B5", "B8"]
    );
    assert_eq!(
        rows("SELECT value, why FROM unread u JOIN types t ON t.id = u.type WHERE t.name = 'B5'"),
        ["depth|the page gives none"]
    );
    // Every part under a generic, by the path of types it is under.
    assert_eq!(
        rows(
            "SELECT t.name FROM types g JOIN types t ON t.path LIKE g.path || '/%' \
             WHERE g.type = 'pf.TerminalBlock' AND t.mpn IS NOT NULL ORDER BY t.name"
        ),
        ["B5", "B8"]
    );
    // What a part states of each value its types declare, and who declares it.
    assert_eq!(
        rows(
            "SELECT a.attribute, a.declared, a.state FROM attributes a JOIN types t ON t.id = a.type \
             WHERE t.name = 'B5' AND a.sort = 'value' AND a.state != 'open' ORDER BY a.attribute"
        ),
        [
            "depth|pf.Part|unread",
            "manufacturer|pf.Part|fixed",
            "mpn|pf.Part|fixed",
            "width|pf.Part|fixed"
        ]
    );
    // A function that makes types stands under the type its types are
    // under, with each parameter and, as its usage, the call its docstring
    // gives.
    assert_eq!(
        rows("SELECT name, what, parent, kind, usage FROM types WHERE what = 'function' AND source LIKE '@parts/%'"),
        ["block_of|function|pf.TerminalBlock|terminal-block|load(\"@parts/blocks.star\", \"block_of\")\n\
          block_of(6)(\"X1\", a = Net(\"l1\"), b = Net(\"l2\"))"]
    );
    assert_eq!(
        rows(
            "SELECT p.parameter, p.doc FROM parameters p JOIN types t ON t.id = p.type \
             WHERE t.name = 'block_of'"
        ),
        ["width|how wide, in mm."]
    );
    assert_eq!(
        rows(&pf_build::database::UNDER.replace("?1", "'pf.TerminalBlock'"))
            .iter()
            .map(|r| r.split('|').nth(1).unwrap().to_owned())
            .collect::<Vec<_>>(),
        ["acme.BB-5", "acme.BB-8", "block_of"]
    );
    // `show` and `find` list it under that type, with the lines to paste.
    let pf = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_pf"))
            .args(args)
            .current_dir(&library.0)
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let text = pf(&["library", "show", "pf.TerminalBlock"]);
    assert!(
        text.lines()
            .any(|l| l.starts_with("under it ") && l.contains("block_of(...)")),
        "{text}"
    );
    let text = pf(&["library", "show", "block_of"]);
    assert!(
        text.starts_with("block_of  load(\"@parts/blocks.star\", \"block_of\")\n"),
        "{text}"
    );
    for line in [
        "under  pf.Part > pf.TerminalBlock",
        "block_of(6)(\"X1\", a = Net(\"l1\"), b = Net(\"l2\"))",
        "width  how wide, in mm.",
    ] {
        assert!(text.lines().any(|l| l.trim() == line), "{line:?} in {text}");
    }
    let text = pf(&[
        "library",
        "find",
        "--kind",
        "pf.TerminalBlock",
        "--maker",
        "acme",
    ]);
    assert!(text.contains("_block"), "{text}");
    let text = pf(&["library", "find", "--kind", "pf.TerminalBlock", "block"]);
    assert!(text.contains("  block_of  terminal-block  "), "{text}");
    assert_eq!(
        rows("SELECT library, file, line FROM unreadable"),
        ["@parts|bad.star|1"]
    );
}

#[test]
fn a_search_ranks_parts_groups_each_family_and_reads_one_type_whole() {
    let library = Output::new();
    fs::create_dir_all(&library.0).unwrap();
    fs::write(
        library.0.join("pathfinder.json"),
        r#"{"libraries": {"parts": "."}}"#,
    )
    .unwrap();
    fs::write(
        library.0.join("contactors.star"),
        r#"load("@pf/components.star", "ComponentType", "Datasheet"); load("@pf/generics.star", "CONTACTOR", "END_COVER", "POWER_SUPPLY"); load("@pf/components.star", "part_with")
load("@pf/specs.star", "Form", "Landing")
load("@pf/terminations.star", "Bare"); load("@pf/ratings.star", "AC", "DC")

def _k(size, coil, current):
    code = "K%d-%s" % (size, coil.replace(" ", ""))
    supply = DC(voltage = V(24)) if coil == "24 V DC" else AC(voltage = V(230))
    return ComponentType("acme." + code, parent = CONTACTOR,
        pins = {"A1": "A1", "A2": "A2", "l1": "1", "t1": "2"},
        part = Part(manufacturer = "Acme", mpn = code, series = "K",
            coil = [supply], rated_current = A(current), width = mm(45)),
        datasheet = Datasheet("https://example.com/k", read = "2026-12-01",
            unread = {"depth": "the page gives none"}),
        landing = {"1": Landing(strip = (mm(8), mm(8)),
            forms = [Form(Bare, stranding = "solid", gauge = [(mm2(1), mm2(4))])])},
        doc = "Contactor, three poles, %d A at AC-3, %s coil." % (current, coil))

K18_230 = _k(18, "230 V AC", 18)
K9_24 = _k(9, "24 V DC", 9)
K18_24 = _k(18, "24 V DC", 18)
K9_230 = _k(9, "230 V AC", 9)
C1 = ComponentType("other.C1", parent = CONTACTOR, pins = ["1", "2"],
    part = Part(manufacturer = "Other", mpn = "C1"),
    doc = "A contactor of another maker.")
PSU = ComponentType("acme.PSU", parent = POWER_SUPPLY, pins = {"p": "+", "m": "-"},
    part = Part(manufacturer = "Acme", mpn = "P-24", output = [DC(voltage = V(24), current = A(5))]),
    doc = "Power supply, 24 V DC, 5 A.")
COVER = part_with(END_COVER, manufacturer = "Acme", mpn = "EC-1")

def contactor_symbol():
    """How a contactor is drawn."""
    return None
"#,
    )
    .unwrap();
    let pf = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_pf"))
            .args(args)
            .current_dir(&library.0)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let squeezed = |line: &str| line.split_whitespace().collect::<Vec<_>>().join(" ");

    // A family made by one helper is one block: the helper, where it is,
    // what its types share, and a line a type with the values that tell
    // them apart, in the order of those values; what the helper's types
    // do not differ in is no column.
    // The types of the tree it is under come first, the most general
    // first: a sheet places them where no part is chosen yet.
    let text = pf(&["library", "find", "contactor"]);
    let lines: Vec<String> = text.lines().map(squeezed).collect();
    assert!(lines[0].starts_with("@pf/generics.star:"), "{text}");
    assert!(lines[0].contains(" CONTACTOR contactor "), "{text}");
    let at = (lines.iter())
        .position(|l| {
            l == "@parts/contactors.star:5 _k contactor Acme K 4 types Contactor, three poles"
        })
        .unwrap_or_else(|| panic!("{text}"));
    let lines = &lines[at..];
    // A coil's voltage tells them apart, not the kind of current beside it.
    assert_eq!(lines[1], "rated_current coil.1.voltage", "{text}");
    assert_eq!(
        lines[2..6],
        [
            "K9_24 K9-24VDC 9 A 24 V",
            "K9_230 K9-230VAC 9 A 230 V",
            "K18_24 K18-24VDC 18 A 24 V",
            "K18_230 K18-230VAC 18 A 230 V",
        ],
        "{text}"
    );
    // A part of the kind sought before a function named for it.
    assert!(
        lines[6].starts_with("@parts/contactors.star:22 C1 contactor Other C1"),
        "{text}"
    );
    let all = pf(&["library", "find", "contactor", "--all"]);
    assert!(all.contains("contactor_symbol  function"), "{all}");

    // A number and its unit are one word; a word may be in any value.
    let text = pf(&["library", "find", "24v"]);
    assert!(text.contains("PSU  power-supply"), "{text}");
    assert!(text.contains("2 of 4 types"), "{text}");
    assert!(!text.contains("K9_230"), "{text}");

    // By kind, a word of one, and by maker, with no words at all.
    let text = pf(&["library", "find", "--kind", "contactor", "--maker", "other"]);
    assert_eq!(
        text,
        "@parts/contactors.star:22  C1  contactor  Other C1  A contactor of another maker.\n"
    );
    // A word of a kind finds it, and the generics under that word.
    let text = pf(&["library", "find", "--kind", "supply"]);
    assert!(
        text.lines()
            .any(|l| l.starts_with("@parts/contactors.star:25  PSU  power-supply")),
        "{text}"
    );
    assert!(text.contains("PowerSupply1P  power-supply"), "{text}");
    assert!(!text.contains("  contactor  "), "{text}");
    // A part, `Part(...)`, is found by its kind and maker like a type.
    let text = pf(&["library", "find", "cover", "acme"]);
    assert_eq!(
        text,
        "@parts/contactors.star:28  COVER  end-cover  Acme EC-1  (no doc)\n"
    );

    // One type whole: how a sheet loads it, its family, doc, values,
    // datasheet and what it leaves unread, its pins by parameter, and
    // what its terminals take.
    let text = pf(&["library", "show", "K9-24VDC"]);
    let lines: Vec<String> = text.lines().map(squeezed).collect();
    assert_eq!(
        lines[..4],
        [
            "K9_24 load(\"@parts/contactors.star\", \"K9_24\")",
            "K9_24(\"K1\", A1 = Net(\"A1\"), A2 = Net(\"A2\"), l1 = Net(\"l1\"), t1 = Net(\"t1\"))",
            "@parts/contactors.star:19 acme.K9-24VDC contactor Acme K9-24VDC",
            "made by _k @parts/contactors.star:5 with K18_230, K18_24, K9_230",
        ],
        "{text}"
    );
    for line in [
        "Contactor, three poles, 9 A at AC-3, 24 V DC coil.",
        "coil 24 V DC",
        "width 45 mm",
        "datasheet https://example.com/k read 2026-12-01",
        "depth the page gives none",
        "pins (4)",
        "A1 A1",
        "l1 1",
        "1 solid bare 1 to 4 mm²; strip 8 mm",
    ] {
        assert!(lines.iter().any(|l| l == line), "{line:?} in {text}");
    }
    // A name no type has: what a search for it finds.
    let text = pf(&["library", "show", "K9"]);
    assert!(
        text.starts_with("no type is named K9; a search for it finds:\n"),
        "{text}"
    );
    assert!(text.contains("K9_24"), "{text}");

    // A search with no words and no kind or maker is refused.
    let out = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["library", "find"])
        .current_dir(&library.0)
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn the_library_explorer_serves_one_library_and_follows_its_changes() {
    let library = Output::new();
    fs::create_dir_all(library.0.join("datasheets/R-24")).unwrap();
    fs::write(
        library.0.join("pathfinder.json"),
        r#"{"libraries": {"parts": "."}}"#,
    )
    .unwrap();
    fs::write(library.0.join("datasheets/R-24/source.md"), "# R-24\n").unwrap();
    let relay = |unread: &str| {
        format!(
            "load(\"@pf/components.star\", \"ComponentType\", \"Datasheet\")\nload(\"@pf/generics.star\", \"RELAY\")\nRelay = ComponentType(\"acme.Relay\", parent = RELAY, pins = [\"A1\", \"A2\"],\n    part = Part(manufacturer = \"Acme\", mpn = \"R-24\"),\n    datasheet = Datasheet(\"https://example.com/r-24\", read = \"2026-11-14\", unread = {{{unread}}}))\n"
        )
    };
    fs::write(library.0.join("relays.star"), relay("")).unwrap();
    // A board part whose footprint the library keeps, with its model.
    fs::create_dir_all(library.0.join("footprints")).unwrap();
    fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../libraries/hardware/footprints/SOT-23.kicad_mod"
        ),
        library.0.join("footprints/SOT-23.kicad_mod"),
    )
    .unwrap();
    fs::write(
        library.0.join("tvs.star"),
        "load(\"@pf/board.star\", \"Footprint\")\nload(\"@pf/components.star\", \"ComponentType\")\nTvs = ComponentType(\"acme.Tvs\", pins = {\"a\": \"1\", \"b\": \"2\", \"c\": \"3\"},\n    footprint = Footprint(\"@parts/footprints/SOT-23.kicad_mod\"))\n",
    )
    .unwrap();
    // A cabinet part with the maker's model as its solid: here the model
    // the footprint embeds, taken out of it.
    let footprint = fs::read_to_string(library.0.join("footprints/SOT-23.kicad_mod")).unwrap();
    let layout = pf_board::layout::footprint("SOT-23.kicad_mod", &footprint).unwrap();
    fs::create_dir_all(library.0.join("solids")).unwrap();
    fs::write(
        library.0.join("solids/box.step"),
        &layout.models["SOT-23.step"],
    )
    .unwrap();
    fs::write(
        library.0.join("boxes.star"),
        "load(\"@pf/components.star\", \"ComponentType\", \"OnWall\", \"Solid\")\nBox = ComponentType(\"acme.Box\", pins = [\"1\"], solid = Solid(\"solids/box.step\"), mount = OnWall())\n",
    )
    .unwrap();
    // A live library check generates throwaway sheets here.
    fs::create_dir_all(library.0.join("out/usages")).unwrap();
    fs::write(library.0.join("out/usages/u0.star"), "unfinished(").unwrap();
    // A mounting part keeps its solid in Part, with no component solid.
    fs::write(
        library.0.join("stock.star"),
        r#"load("@pf/components.star", "Solid", "part_with")
load("@pf/generics.star", "MOUNTING_PLATE")
Plate = part_with(MOUNTING_PLATE, manufacturer = "Acme", mpn = "P-10", solid = Solid("solids/box.step"))
"#,
    )
    .unwrap();
    let errors = library.0.join("errors.log");
    let _server = Watcher(
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .args(["library", "serve"])
            .arg(&library.0)
            // Its pages are written under the test's own folder, removed with it.
            .env("TMPDIR", &library.0)
            .args(["--serve", "127.0.0.1:0"])
            .env_remove("VISUAL")
            .env_remove("EDITOR")
            .env_remove("PF_EDITOR")
            .stdout(std::process::Stdio::null())
            .stderr(fs::File::create(&errors).unwrap())
            .spawn()
            .unwrap(),
    );
    wait_until(|| fs::read_to_string(&errors).unwrap().contains("at http://"));
    let log = fs::read_to_string(&errors).unwrap();
    let address = log
        .split("at http://")
        .nth(1)
        .unwrap()
        .split('/')
        .next()
        .unwrap()
        .to_owned();
    let get = |target: &str| {
        let (head, body) = request(&address, target);
        (
            head,
            serde_json::from_slice::<Value>(&body).unwrap_or(Value::Null),
        )
    };

    let (head, page) = request(&address, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(String::from_utf8(page)
        .unwrap()
        .contains(r#"<nav class="catalogue" aria-label="Types">"#));
    let (_, status) = get("/library-status.json");
    assert_eq!(status["state"], "ready");
    assert_eq!(
        status["counts"],
        json!({"types": 3, "read": 1, "unread": 0, "missing": 0, "failed": 0})
    );
    let (_, catalogue) = get("/library.json");
    assert_eq!(catalogue["name"], "@parts");
    assert_eq!(catalogue["files"][1]["defines"][0]["name"], "Relay");
    assert_eq!(catalogue["datasheets"], json!({"R-24": ["source.md"]}));
    // Each file as the viewer's Source view reads a sheet: its text, and
    // where its names lead, the standard library's files among them.
    let (_, sources) = get("/sources.json");
    let relays = &sources["@parts/relays.star"];
    assert_eq!(relays["file"], "@parts/relays.star");
    assert!(relays["text"].as_str().unwrap().contains("acme.Relay"));
    assert!(relays["names"]
        .as_array()
        .unwrap()
        .iter()
        .any(|name| name[3] == "@pf/components.star"));
    assert!(sources["@pf/components.star"]["text"].is_string());

    // The footprint a type names is read on its own, its layout and its
    // scene, with the model it embeds as a part.
    let footprint = &catalogue["footprints"]["@parts/footprints/SOT-23.kicad_mod"];
    assert_eq!(footprint["solid"], true);
    let (_, read) = get(&format!("/{}", footprint["file"].as_str().unwrap()));
    assert_eq!(
        read["layout"]["footprints"][0]["pads"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert!(read["scene"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["kind"] == "part"));

    // A type's solid is seen on what carries it: this one on a plate.
    let solid = &catalogue["solids"]["boxes.star:Box"];
    let output = fs::read_dir(&library.0)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|dir| dir.join("library.json").exists())
        .unwrap();
    let scene_file = output.join(solid["file"].as_str().unwrap());
    let front_file = output.join(solid["front"].as_str().unwrap());
    assert!(
        !scene_file.exists() && !front_file.exists(),
        "opening a library should not tessellate every part"
    );
    let (_, read) = get(&format!("/{}", solid["file"].as_str().unwrap()));
    assert!(
        scene_file.is_file() && front_file.is_file(),
        "one request prepares both views"
    );
    let kinds: Vec<&Value> = (read["scene"]["items"].as_array().unwrap().iter())
        .map(|item| &item["kind"])
        .collect();
    assert_eq!(kinds, [&json!("body"), &json!("part")]);

    // Changing the carrier must not change the projected part.
    let plate = &catalogue["solids"]["stock.star:Plate"];
    let (_, alone) = get(&format!("/{}", plate["file"].as_str().unwrap()));
    assert_eq!(alone["scene"]["items"].as_array().unwrap().len(), 1);
    let front = |solid: &Value| get(&format!("/{}", solid["front"].as_str().unwrap())).1;
    let projected = front(solid);
    assert!(projected["front"]["runs"].as_u64().unwrap() > 0);
    assert_eq!(
        projected["front"]["bounds"],
        front(plate)["front"]["bounds"]
    );

    // A kept datasheet is served, and nothing outside datasheets/ is.
    let (head, body) = request(&address, "/datasheets/R-24/source.md");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(body, b"# R-24\n");
    for target in [
        "/datasheets/R-24/..%2F..%2Fpathfinder.json",
        "/datasheets/../pathfinder.json",
        "/relays.star",
    ] {
        assert!(
            request(&address, target).0.starts_with("HTTP/1.1 404"),
            "{target}"
        );
    }

    // External builds are visible without re-evaluating the source.
    assert_eq!(catalogue["database"], "out/library.sqlite");
    let db = rusqlite::Connection::open(library.0.join("out/library.sqlite")).unwrap();
    assert_eq!(
        db.execute(
            "UPDATE types SET usage = 'compiled usage' WHERE library = '@parts' AND name = 'Relay'",
            []
        )
        .unwrap(),
        1
    );
    drop(db);
    wait_until(|| get("/library.json").1["files"][1]["defines"][0]["usage"] == "compiled usage");

    // A change to the library is read again: a new version, new counts.
    fs::write(
        library.0.join("relays.star"),
        relay("\"height\": \"the page gives none\""),
    )
    .unwrap();
    wait_until(|| get("/library-status.json").1["counts"]["unread"] == 1);
    assert_ne!(get("/library-status.json").1["version"], status["version"]);
    // A file that does not read is a file with an error, and the page stays up.
    fs::write(library.0.join("relays.star"), "Relay = (\n").unwrap();
    wait_until(|| get("/library-status.json").1["counts"]["failed"] == 1);
    assert!(get("/library.json").1["files"][1]["error"].is_string());
}

#[test]
fn the_library_explorer_starts_a_session_to_add_a_part() {
    use std::os::unix::fs::PermissionsExt;
    let library = Output::new();
    let bin = library.0.join("bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(
        library.0.join("pathfinder.json"),
        r#"{"libraries": {"parts": "."}}"#,
    )
    .unwrap();
    fs::write(library.0.join("relays.star"), "load(\"@pf/components.star\", \"ComponentType\")\nRelay = ComponentType(\"acme.Relay\", pins = [\"A1\"])\n").unwrap();
    // A stand-in for T3 Code's CLI: it keeps how it was called and the prompt.
    let t3 = bin.join("t3");
    fs::write(
        &t3,
        format!(
            "#!/bin/sh\nif [ \"$2\" = show ]; then printf '{{\"thread\":{{\"link\":\"https://t3.example/thread-7\"}}}}\\n'; exit; fi\nprintf '%s\\n' \"$@\" > '{log}.args'\ncat > '{log}.prompt'\nprintf '{{\"threadId\":\"thread-7\"}}\\n'\n",
            log = library.0.join("t3").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&t3, fs::Permissions::from_mode(0o755)).unwrap();
    let errors = library.0.join("errors.log");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let _server = Watcher(
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .args(["library", "serve"])
            .arg(&library.0)
            // Its pages are written under the test's own folder, removed with it.
            .env("TMPDIR", &library.0)
            .args(["--serve", "127.0.0.1:0", "--t3", "here", "--agent", "codex"])
            .env("PATH", path)
            .stdout(std::process::Stdio::null())
            .stderr(fs::File::create(&errors).unwrap())
            .spawn()
            .unwrap(),
    );
    wait_until(|| fs::read_to_string(&errors).unwrap().contains("at http://"));
    let log = fs::read_to_string(&errors).unwrap();
    let address = log
        .split("at http://")
        .nth(1)
        .unwrap()
        .split('/')
        .next()
        .unwrap()
        .to_owned();
    let origin = format!("Origin: http://{address}");
    let json_type = "Content-Type: application/json";

    let (_, listed) = send(&address, "GET", "/requests", &[], "");
    assert_eq!(
        listed,
        json!({"requests": [], "sessions": {"t3": "here", "agent": "codex"}})
    );
    // Only this machine's page asks.
    let add = r#"{"text": "https://example.com/r-24\nthe 24 V coil", "via": "t3"}"#;
    let (head, _) = send(
        &address,
        "POST",
        "/requests",
        &["Origin: http://evil.example", json_type],
        add,
    );
    assert!(head.starts_with("HTTP/1.1 403"), "{head}");

    let (head, started) = send(&address, "POST", "/requests", &[&origin, json_type], add);
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(
        (started["thread"].as_str(), started["link"].as_str()),
        (Some("thread-7"), Some("https://t3.example/thread-7"))
    );
    let args = fs::read_to_string(library.0.join("t3.args")).unwrap();
    assert!(
        args.contains("Add to @parts: https://example.com/r-24"),
        "{args}"
    );
    let prompt = fs::read_to_string(library.0.join("t3.prompt")).unwrap();
    assert!(
        prompt.starts_with("Add a part to the Pathfinder library @parts"),
        "{prompt}"
    );
    assert!(
        prompt.contains("Use the adding-parts skill.") && prompt.contains("> the 24 V coil"),
        "{prompt}"
    );

    // A repair by copied command; its prompt is read back from the server.
    let repair = r#"{"text": "the coil voltage looks wrong", "repair": {"file": "relays.star", "name": "Relay"}, "via": "command"}"#;
    let (_, copied) = send(&address, "POST", "/requests", &[&origin, json_type], repair);
    assert!(
        copied["command"].as_str().unwrap().contains(&format!(
            "codex \"$(curl -fsS 'http://{address}/requests/prompt?id=2')\""
        )),
        "{copied}"
    );
    let (_, body) = request(&address, "/requests/prompt?id=2");
    assert!(String::from_utf8(body)
        .unwrap()
        .starts_with("Repair `Relay` in the Pathfinder library @parts"));

    // Kept beside the library, each with its session.
    let kept: Value =
        serde_json::from_str(&fs::read_to_string(library.0.join("requests.json")).unwrap())
            .unwrap();
    assert_eq!(
        kept["requests"][0]["session"],
        json!({"via": "t3", "thread": "thread-7", "link": "https://t3.example/thread-7"})
    );
    assert_eq!(
        kept["requests"][1]["repair"],
        json!({"file": "relays.star", "name": "Relay"})
    );
    let (head, _) = send(&address, "DELETE", "/requests/1", &[&origin, json_type], "");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(
        send(&address, "GET", "/requests", &[], "").1["requests"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn check_reports_what_it_could_not_conclude_and_never_calls_it_validated() {
    // Missing load and resistance data prevent a voltage-drop verdict.
    let source = example("cabinet-io/plant.star");
    let output = cli(&["check"], &source);
    assert!(output.status.success(), "an unchecked design still builds");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("not validated: some checks could not conclude"),
        "{text}"
    );
    assert!(
        text.contains("52 passed, 0 failed, 27 insufficient, 44 not applicable"),
        "{text}"
    );
    assert!(
        text.contains(
            "plant/W103 voltage-drop needs current in A, resistance_per_km in ohms per core"
        ),
        "{text}"
    );
    assert!(!text.contains("all applicable checks passed"), "{text}");

    // Connector fit and wire fit are checks too: a pair whose housings do not
    // name each other fails, and a cavity no wire reaches is not applicable.
    let reviewed = cli(&["check"], &example("validation-review/plant.star"));
    let text = String::from_utf8(reviewed.stdout).unwrap();
    assert!(
        text.contains("checks failed: 1 passed, 1 failed, 4 insufficient, 11 not applicable"),
        "{text}"
    );
    assert!(
        text.contains("the keying differs: plant/A/X is keyed B and plant/B/X A"),
        "{text}"
    );

    // A harness nobody laid out is an open question, said once per harness;
    // a cabinet that states no conductor and has no policy leaves its nets
    // open, which is a failure.
    let text = String::from_utf8(cli(&["check"], &stand()).stdout).unwrap();
    assert!(
        text.contains("checks failed: 0 passed, 16 failed"),
        "{text}"
    );
    assert!(
        text.contains("back.loop_p is not built in CAB-1: X1/1 and X10 are not joined"),
        "{text}"
    );
    assert!(
        text.contains("plant/W-FIELD-1 has no formboard (harness.formboard.json), so where its 8 conductors run is not recorded"),
        "{text}"
    );
    let findings = cli(&["findings"], &source);
    let rows: Value =
        serde_json::from_slice::<Value>(&findings.stdout).unwrap()["findings"].clone();
    // The three stated requirements come first, the schematic's before its
    // layout sheet's; what the cabinet's layout concluded follows them.
    // The limit on cable length and the isolation of two nodes are
    // verified. The DC pair has no stated resistance or load current.
    let rows = &rows.as_array().unwrap()[..3];
    let stated: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row["check"].as_str().unwrap(),
                row["outcome"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        stated,
        [
            ("isolated", "pass"),
            ("max-length", "pass"),
            ("voltage-drop", "insufficient")
        ]
    );
    assert_eq!(rows[1]["message"], "every subject is at most 5000 mm");
    assert_eq!(rows[1]["subjects"].as_array().unwrap().len(), 4);
    assert_eq!(rows[0]["domains"], json!(["electrical"]));
}

#[test]
fn source_and_saved_design_rebuild_the_same_findings() {
    let source = example("cabinet-io/plant.star");
    let out = Output::new();
    let result = build(&source, &out.0, &[]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let expected = cli(&["findings"], &source);
    assert!(expected.status.success());
    let expected: Value =
        serde_json::from_slice::<Value>(&expected.stdout).unwrap()["findings"].clone();
    assert_eq!(
        read(&out.0.join("design.json"))["derived"]["findings"],
        expected
    );

    // Saved findings are untrusted; stale records are replaced, not read.
    let saved = out.0.join("design.json");
    let mut design = read(&saved);
    design["derived"]["findings"] = json!([{"id": "isolated:stale", "check": "isolated",
        "outcome": "pass", "subjects": [], "message": "stale finding"}]);
    fs::write(&saved, serde_json::to_vec(&design).unwrap()).unwrap();
    let actual = cli(&["findings"], &saved);
    assert!(
        actual.status.success(),
        "{}",
        String::from_utf8_lossy(&actual.stderr)
    );
    let actual: Value =
        serde_json::from_slice::<Value>(&actual.stdout).unwrap()["findings"].clone();
    assert_eq!(actual, expected);
}

#[test]
fn findings_are_counted_by_check_and_outcome_before_those_asked_for() {
    let source = example("explicit-panel/plant.star");
    let all: Value = serde_json::from_slice(&cli(&["findings"], &source).stdout).unwrap();
    // The count comes first, over every finding, by check and outcome.
    let text = String::from_utf8(cli(&["findings"], &source).stdout).unwrap();
    assert!(text.trim_start().starts_with("{\n  \"summary\""), "{text}");
    let summary = all["summary"].as_object().unwrap();
    let counted: u64 = (summary.values())
        .flat_map(|outcomes| outcomes.as_object().unwrap().values())
        .map(|n| n.as_u64().unwrap())
        .sum();
    assert_eq!(counted as usize, all["findings"].as_array().unwrap().len());
    assert_eq!(all["summary"]["rail-fill"], json!({"pass": 3}));
    // Asked for one check and one outcome, it lists only those, and still
    // counts them all.
    let asked = cli(
        &["findings", "--check", "fit", "--outcome", "pass"],
        &source,
    );
    let asked: Value = serde_json::from_slice(&asked.stdout).unwrap();
    assert_eq!(asked["summary"], all["summary"]);
    let listed = asked["findings"].as_array().unwrap();
    assert_eq!(
        listed.len() as u64,
        all["summary"]["fit"]["pass"].as_u64().unwrap()
    );
    assert!(listed
        .iter()
        .all(|f| f["check"] == "fit" && f["outcome"] == "pass"));
    // A check the design has no finding of names the ones it has.
    let unknown = cli(&["findings", "--check", "wirng"], &source);
    assert!(!unknown.status.success());
    let said = String::from_utf8_lossy(&unknown.stderr);
    assert!(
        said.contains(
            "no finding is of check wirng; this design's checks are bond, chosen, conductor-length, fit,"
        ),
        "{said}"
    );
}

#[test]
fn the_pilot_routes_its_circuits_across_assemblies_and_earths_each_screen_its_own_way() {
    let source = example("methalox/plant.star");
    let before = built(&source, &[]);
    let power = |id: &str| before.derived.findings.iter().find(|f| f.id == id).unwrap();
    let fuse = power("power-fuse:plant/STATION/CAB-1/F1:2");
    assert_eq!(fuse.outcome, pf_build::Outcome::Insufficient);
    assert!(fuse.message.contains("missing fuse cartridge"));
    assert!(fuse
        .message
        .contains("unknown draw at plant/STATION/SKID-1/H1"));
    assert!(fuse.message.contains("4266.333 mA subtotal"));
    let ceiling = power("power-fuse-limit:plant/STATION/CAB-1/K1:Up +24 V");
    assert_eq!(ceiling.outcome, pf_build::Outcome::Insufficient);
    assert!(ceiling.message.contains("10000 mA"));
    assert!(ceiling.message.contains("F1:2 has no stated cartridge"));
    let channel = power("power-output:plant/STATION/CAB-1/K3:1");
    assert_eq!(channel.outcome, pf_build::Outcome::Pass);
    assert!(channel.message.contains("25 mA / 500 mA"));
    assert!(channel
        .message
        .contains("K1:+24 V ← plant/STATION/CAB-1/F1:2"));
    let contacts = power("power-contact:plant/STATION/CAB-1/K1:+24 V");
    assert!(contacts.message.contains("82 mA"));
    assert!(contacts.coverage.iter().all(|i| !i.contains("FV-30")));
    let bus = power("power-bus:plant/STATION/CAB-1/K1");
    assert_eq!(bus.outcome, pf_build::Outcome::Insufficient);
    assert!(bus.message.contains("500 mA estimated"));
    // The box's input takes both supplies after F1, two returns and FE.
    for (pin, terminal) in [
        (1, "G1:-"),
        (2, "G1:-"),
        (3, "X0.PE:1"),
        (4, "F1:2"),
        (5, "F1:2"),
    ] {
        assert!(
            connected(
                &before,
                &format!("plant/STATION/SKID-1/A1:X60.{pin}"),
                &format!("plant/STATION/CAB-1/{terminal}")
            ),
            "X60.{pin} must reach {terminal}"
        );
    }
    assert!(before
        .derived
        .findings
        .iter()
        .any(|f| f.id == "supply-input:plant/STATION/SKID-1/A1:X60"
            && f.outcome == pf_build::Outcome::Pass));
    // Each tank device reaches its pin of the flight computer's header
    // through its own plug, the harness and the avionics box's receptacle,
    // and on the board the part that reads or drives it.
    for (device, card) in [
        ("plant/VEHICLE/PT-101:face.1", "plant/VEHICLE/AV-1/A1/J1:1"),
        (
            "plant/VEHICLE/PT-101:face.1",
            "plant/VEHICLE/AV-1/A1/LOX-P/U1:1",
        ),
        ("plant/VEHICLE/TT-101:face.1", "plant/VEHICLE/AV-1/A1/J1:3"),
        ("plant/VEHICLE/FV-101:face.A", "plant/VEHICLE/AV-1/A1/J1:5"),
        (
            "plant/VEHICLE/FV-101:face.A",
            "plant/VEHICLE/AV-1/A1/LOX-V/U1:1",
        ),
    ] {
        assert!(
            connected(&before, device, card),
            "{device} must reach {card}"
        );
    }
    // The charge current crosses four assemblies: from the station's charger,
    // through the cabinet's strip and wall connector, the umbilical and the
    // vehicle harness, to the battery box's receptacle.
    assert!(connected(
        &before,
        "plant/STATION/CAB-1/G2:+",
        "plant/VEHICLE/BAT-1/J1:face.L"
    ));
    // A valve joins nothing, and a fuse neither.
    assert!(!connected(
        &before,
        "plant/VEHICLE/FV-101:a",
        "plant/VEHICLE/FV-101:b"
    ));
    assert!(!connected(
        &before,
        "plant/STATION/CAB-1/F1:1",
        "plant/STATION/CAB-1/F1:2"
    ));
    // The screens end each their own way: a sensor pair's in its plug's
    // backshell, on the device's body, and cut back at the avionics; the
    // RS-485 screen at the avionics through a cavity, and at the umbilical
    // plate in a splice to a ground lead, which lands on the structure's stud
    // in a ring lug.
    let conductor = |id: &str| {
        (before.derived.conductors.iter())
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("no conductor {id}"))
    };
    let w1 = conductor("plant/VEHICLE/W-VEH-1/connection:W1.S");
    assert_eq!(w1.a.lands, ["plant/VEHICLE/W-VEH-1/P4:screen"]);
    assert!(w1.b.lands.is_empty());
    let w27 = conductor("plant/VEHICLE/W-VEH-1/connection:W27.S");
    assert_eq!(w27.a.lands, ["plant/VEHICLE/W-VEH-1/SP3:A"]);
    assert_eq!(w27.b.lands, ["plant/VEHICLE/W-VEH-1/P3:back.G"]);
    let lead = conductor("plant/VEHICLE/W-VEH-1/connection:W29");
    assert_eq!(lead.b.lands, ["plant/VEHICLE/GND-1:PE"]);
    let finish = |end: &str| {
        (before.derived.terminations.iter())
            .find(|t| t.ends.iter().any(|e| e == end))
            .map(|t| t.form.as_str())
    };
    assert_eq!(
        finish("plant/VEHICLE/W-VEH-1/connection:W29#b"),
        Some("lug")
    );
    assert!(connected(
        &before,
        "plant/VEHICLE/W-VEH-1/SP3:A",
        "plant/VEHICLE/GND-1:PE"
    ));
    // Every port of a plug's mating face has a `mate` connection to the
    // connector it plugs into.
    assert_eq!(before.derived.mates.len(), 22);
    for (plug, socket, cavities) in [
        (
            "plant/STATION/W-FLD-1/X1",
            "plant/STATION/CAB-1/X10",
            ["1", "2", "3", "4"],
        ),
        // A transmitter's cordset socket carries its loop on 1 and 3.
        (
            "plant/STATION/SKID-1/W311.S",
            "plant/STATION/SKID-1/PT-301",
            ["1", "3", "1", "3"],
        ),
        // P4's cavities 3 to 6 are spare, and carry no net to mate.
        (
            "plant/VEHICLE/W-VEH-1/P4",
            "plant/VEHICLE/PT-101",
            ["1", "2", "1", "2"],
        ),
    ] {
        for n in cavities {
            let (from, to) = (format!("{plug}:face.{n}"), format!("{socket}:face.{n}"));
            let mated = (before.design.connections.iter())
                .filter(|c| c.by == "mate")
                .any(|c| {
                    let ends = [c.a.port(), c.b.port()];
                    ends.contains(&Some(from.as_str())) && ends.contains(&Some(to.as_str()))
                });
            assert!(mated, "{from} mates {to}");
        }
    }
    let harness = before.design.instance("plant/VEHICLE/W-VEH-1").unwrap();
    assert_eq!(harness.aspects["assembly"]["kind"], "harness");
}

/// Each node's ports: the circuit as its points see it, whoever wired it.
/// A conductor has no ports, so nothing has to be left out.
fn points(built: &Built) -> std::collections::BTreeSet<Vec<String>> {
    (built.derived.nodes.iter())
        .map(|node| node.ports.clone())
        .filter(|ports| !ports.is_empty())
        .collect()
}

#[test]
fn cabinet_io_is_wired_by_rule_into_the_circuit_its_hand_wired_sheet_has() {
    let derived = built(&example("cabinet-io/plant.star"), &[]);
    let authored = built(&fixture("cabinet-io-authored/plant.star"), &[]);
    // The sheet states no wire, and the policy derives the thirteen the
    // hand-wired cabinet has, joining exactly the same points.
    assert_eq!(points(&derived), points(&authored));
    let wires: Vec<&pf_build::Connection> = (derived.design.connections.iter())
        .filter(|c| {
            c.origin
                == Some(pf_build::Provenance::Derived {
                    tool: "pf-wiring".into(),
                })
        })
        .collect();
    assert_eq!(wires.len(), 13);
    let colour = |c: &&pf_build::Connection| c.attributes["colour"].as_str().unwrap().to_owned();
    let mut count = std::collections::BTreeMap::new();
    for wire in &wires {
        *count.entry(colour(wire)).or_insert(0) += 1;
    }
    // Colour follows the node. The transmitter's lead is fed from the
    // +24 V point of its terminal, so it is red where the hand-drawn sheet
    // made it white, because it is "the loop".
    assert_eq!(
        count,
        [
            ("BU".to_owned(), 3),
            ("RD".to_owned(), 5),
            ("WH".to_owned(), 5)
        ]
        .into()
    );
    // Every wire has a length, estimated from the cabinet's layout.
    for wire in &derived.derived.conductors {
        assert!(wire.attributes.contains_key("length"), "{}", wire.id);
    }
    assert!(!derived.derived.findings.iter().any(|f| f.check == "wiring"));
    // A saved build is wired again from its sheet's nets: the derived
    // wires are put back to the logical nets first, so nothing doubles.
    let out = Output::new();
    fs::create_dir_all(&out.0).unwrap();
    let path = out.0.join("design.json");
    fs::write(&path, serde_json::to_vec(&derived).unwrap()).unwrap();
    let again: Vec<Node> = serde_json::from_slice(&cli(&["netlist"], &path).stdout).unwrap();
    assert_eq!(
        again.len(),
        derived
            .derived
            .nodes
            .iter()
            .filter(|n| n.domain == "electrical")
            .count()
    );
}

#[test]
fn an_input_fills_what_the_source_left_open_and_never_overrides_what_it_wrote() {
    let out = Output::new();
    fs::create_dir_all(&out.0).unwrap();
    let file = out.0.join("as-built.json");
    fs::write(
        &file,
        json!({"source": "as-built survey", "values": {
            "plant/CAB-IO/connection:W1": {"length": {"value": 160, "unit": "mm"}},
            "plant/W101": {"length": {"value": 9000, "unit": "mm"}},
            "plant/GONE": {"length": {"value": 1, "unit": "mm"}}}})
        .to_string(),
    )
    .unwrap();
    let source = example("cabinet-io/plant.star");
    let build = out.0.join("build");
    let output = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["build", "--input"])
        .arg(&file)
        .arg(&source)
        .arg("-o")
        .arg(&build)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // A path the build lacks is a warning: one file serves configurations.
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("as-built.json: plant/GONE is not in this build"));
    let graph = read(&build.join("design.json"));
    let w1 = graph["connections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "plant/CAB-IO/connection:W1")
        .unwrap();
    // The derived wire's length was left open, so the input fills it, before
    // the layout could derive one.
    assert_eq!(
        w1["attributes"]["length"],
        json!({"value": 160, "unit": "mm"})
    );
    assert_eq!(
        w1["provenance"]["length"],
        json!({"origin": "input", "source": "as-built survey"})
    );
    // The cable's length is the sheet's, and the disagreement is a finding.
    let findings = graph["derived"]["findings"].as_array().unwrap();
    let disagree = findings
        .iter()
        .find(|f| f["check"] == "attribute-source")
        .unwrap();
    assert_eq!(disagree["outcome"], "fail");
    assert!(
        disagree["message"]
            .as_str()
            .unwrap()
            .starts_with("length is "),
        "{disagree}"
    );
    // The input is kept with the build, so a saved build is held to it too.
    assert!(graph["layouts"]["inputs"]["as-built.json"].is_object());
}

#[test]
fn pf_lock_writes_the_wiring_beside_the_sheet_and_nothing_where_there_is_no_policy() {
    let out = Output::new();
    let sheet = out.0.join("cab");
    fs::create_dir_all(&sheet).unwrap();
    for file in [
        "plant.star",
        "plant.layout.star",
        "cabinet.star",
        "cabinet.layout.star",
        "cabinet.layout.json",
    ] {
        fs::copy(example("cabinet-io").join(file), sheet.join(file)).unwrap();
    }
    fs::create_dir_all(sheet.join("lib")).unwrap();
    for file in ["interfaces.star", "wiring.star"] {
        fs::copy(
            example("cabinet-io/lib").join(file),
            sheet.join("lib").join(file),
        )
        .unwrap();
    }
    let mut manifest = read(&example("../pathfinder.json"));
    for (_, path) in manifest["libraries"].as_object_mut().unwrap() {
        *path = json!(example("..")
            .join(path.as_str().unwrap())
            .canonicalize()
            .unwrap());
    }
    fs::write(sheet.join("pathfinder.json"), manifest.to_string()).unwrap();
    // Each connection by its id: its ends, colour and gauge.
    let spans = |graph: &Built| -> Vec<(String, String, String, Value, Value)> {
        (graph.design.connections.iter())
            .map(|c| {
                let end = |e: &pf_build::End| e.port().unwrap_or_default().to_owned();
                (
                    c.id.clone(),
                    end(&c.a),
                    end(&c.b),
                    c.attributes["colour"].clone(),
                    c.attributes["gauge"].clone(),
                )
            })
            .collect()
    };
    let unlocked = spans(&built(&sheet.join("plant.star"), &[]));
    let locked = cli(&["lock"], &sheet.join("plant.star"));
    assert!(
        locked.status.success(),
        "{}",
        String::from_utf8_lossy(&locked.stderr)
    );
    assert!(String::from_utf8_lossy(&locked.stdout).contains("locked 13 conductors"));
    let lock = read(&sheet.join("cabinet.wiring.lock.json"));
    assert_eq!(lock["conductors"].as_array().unwrap().len(), 13);
    // Held to its own lock, the cabinet builds with nothing to report, and
    // the lock is kept with the build as input.
    let graph = built(&sheet.join("plant.star"), &[]);
    assert!(!graph
        .derived
        .findings
        .iter()
        .any(|f| f.check == "wiring-lock"));
    assert!(graph.layouts.locks.contains_key("cabinet.star"));
    // A locked design builds to the same connections.
    assert_eq!(spans(&graph), unlocked);
    let quiet = cli(&["lock"], &stand());
    assert!(String::from_utf8_lossy(&quiet.stdout).contains("nothing to lock"));
    assert!(!cli(&["lock"], &fixture("stand-1.json")).status.success());
}

#[test]
fn a_relay_contact_and_a_valve_seat_are_open_ends() {
    // The design knows no state: a trace stops at a relay's contacts and at
    // a valve's seat, whichever way they are fitted.
    let joined = |graph: &Built, a: &str, b: &str| {
        graph
            .derived
            .nodes
            .iter()
            .any(|n| n.ports.contains(&a.to_owned()) && n.ports.contains(&b.to_owned()))
    };
    let relays = built(&example("relay-cabinet/plant.star"), &[]);
    for port in ["12", "14"] {
        assert!(!joined(
            &relays,
            "plant/CAB-RL/KA1:11",
            &format!("plant/CAB-RL/KA1:{port}")
        ));
    }
    let stand = built(&example("stand-1/plant.star"), &[]);
    assert!(!joined(&stand, "plant/FV-201:a", "plant/FV-201:b"));
    assert!(!joined(&stand, "plant/HV-001:a", "plant/HV-001:b"));
    // A regulator joins nothing either: two pressures, two nodes.
    assert!(!joined(&stand, "plant/PR-100:inlet", "plant/PR-100:outlet"));
}

#[test]
fn a_cabinet_sheet_builds_on_its_own_with_its_layout() {
    // Built alone, the sheet is the root and is named after its file; the
    // layout beside it names the cabinet as the plant does, and still applies.
    for sheet in ["cabinet", "empty", "nested-cabinet"] {
        let output = cli(
            &["check"],
            &example(&format!("layout-placements/{sheet}.star")),
        );
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn a_harness_is_routed_on_the_formboard_beside_its_sheet() {
    // The split harness has a board; its four neighbours have none.
    let source = example("harnessing/plant.star");
    let graph = built(&source, &[]);
    let harnesses = &graph.derived.harnesses;
    assert_eq!(harnesses.len(), 1);
    let split = &harnesses[0];
    assert_eq!(split.assembly, "plant/SPLIT-HARNESS");
    assert_eq!(
        split.segments["S1"].carries,
        ["W1", "W4", "W5", "W6"].map(|wire| format!("plant/SPLIT-HARNESS/connection:{wire}"))
    );
    assert!(graph.layouts.formboards.contains_key("split-harness.star"));
    let finding = |id: &str| {
        let found = graph.derived.findings.iter().find(|f| f.id == id);
        found.unwrap_or_else(|| panic!("no finding {id}"))
    };
    let short = finding("route-length:plant/SPLIT-HARNESS/connection:W5");
    assert_eq!(short.outcome, Outcome::Fail);
    assert_eq!(
        short.message,
        "W5 is cut 900 mm and routed 1100 mm: 200 mm short"
    );
    assert_eq!(
        finding("route-membership:plant/DATA-LINK").outcome,
        Outcome::Insufficient
    );
    // Which conductor is in which cavity is read from each crimp contact's own net.
    let fit = |cavity: &str| finding(&format!("fit:plant/MATED-PAIR/X1:{cavity}"));
    assert_eq!(fit("1").outcome, Outcome::Pass);
    assert_eq!(
        fit("2").message,
        "cavity 2: 2.5 mm2 is not among the accepted sizes (0.5 mm2, 0.75 mm2); 3.4 mm insulation is outside the accepted 1.3–2.1 mm"
    );
    assert_eq!(fit("3").outcome, Outcome::Insufficient);
    assert_eq!(fit("4").message, "no contact is stated for cavity 4");
    let text = String::from_utf8(cli(&["check"], &source).stdout).unwrap();
    assert!(
        text.contains("checks failed: 13 passed, 3 failed, 127 insufficient"),
        "{text}"
    );
    assert!(
        text.contains("Fail plant/SPLIT-HARNESS/connection:W5"),
        "{text}"
    );

    // The cut list and the connection table say where each cut runs.
    let cuts = pf_build::cutlist(&graph);
    let cut = |path: &str| {
        cuts.as_array()
            .unwrap()
            .iter()
            .find(|row| row["instance"] == path || row["connection"] == path)
            .unwrap()
    };
    assert_eq!(
        cut("plant/SPLIT-HARNESS/connection:W5")["route"],
        json!({"segments": ["S1", "S3"], "length": {"value": 1100.0, "unit": "mm"}})
    );
    assert_eq!(cut("plant/DATA-LINK/W1").get("route"), None);
    let table = pf_build::connections(&graph);
    let row = table["conductors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["conductor"] == "plant/SPLIT-HARNESS/connection:W1")
        .unwrap();
    assert_eq!(row["route"]["segments"], json!(["S1", "S4"]));

    // A cable is one route for all its conductors, with its free end where
    // the board places the cable itself.
    let pilot = built(&example("methalox/plant.star"), &[]);
    let vehicle = (pilot.derived.harnesses.iter())
        .find(|h| h.assembly == "plant/VEHICLE/W-VEH-1")
        .unwrap();
    let w1 = vehicle
        .routes
        .iter()
        .find(|r| r.carrier == "plant/VEHICLE/W-VEH-1/W1")
        .unwrap();
    assert_eq!(w1.conductors.len(), 3, "a pair and its screen");
    assert_eq!(
        (w1.from.as_deref(), w1.to.as_deref()),
        (Some("P4"), Some("P1"))
    );
    // Its route runs S5, the trunk and S1: 300 + 1800 + 200 mm; it states
    // 2600 mm, which is cut.
    assert_eq!((w1.length, w1.cut), (Some(2300.0), Some(2600.0)));
    assert_eq!(vehicle.segments["S4"].carries.len(), 18);

    // The board is input, kept in the build, so a saved build derives the
    // same routes without the file.
    let output = Output::new();
    let saved = output.0.join("design.json");
    fs::create_dir_all(&output.0).unwrap();
    fs::write(&saved, serde_json::to_string(&graph).unwrap()).unwrap();
    let again = cli(&["findings"], &saved);
    assert!(
        again.status.success(),
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&again.stdout).unwrap()["findings"],
        serde_json::to_value(&graph.derived.findings).unwrap()
    );
}

#[test]
fn a_formboard_that_does_not_read_fails_by_name_and_a_missing_instance_is_a_warning() {
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    let root = project.0.join("plant.star");
    fs::write(
        &root,
        "x = Component(\"X1\", type = {\"name\": \"t.X\", \"landing\": {\"1\": {\"conductors\": 1}}}, ports = {\"1\": Net(\"W1\")})\n",
    )
    .unwrap();
    fs::write(
        project.0.join("plant.layout.star"),
        "load(\"@pf/components.star\", \"ConductorType\")\nConductorType(\"t.Wire\")(\"W1\", x[\"1\"])\nHarness()\n",
    )
    .unwrap();
    let board = project.0.join("plant.formboard.json");
    let build = |file: &str| {
        fs::write(&board, file).unwrap();
        let output = cli(&["check"], &root);
        (
            output.status.success(),
            String::from_utf8(output.stderr).unwrap(),
        )
    };
    let (ok, error) = build(
        r#"{"units": "mm", "nodes": {"N": {"instance": "X9", "at": [0, 0]}}, "segments": {}}"#,
    );
    // The same board serves every configuration of its sheet, so a node
    // for something this build left out is said and not refused.
    assert!(ok, "{error}");
    assert!(
        error.contains(
            "Warning plant.formboard.json: node N places X9, which plant does not contain"
        ),
        "{error}"
    );
    let (ok, error) = build(r#"{"units": "mm", "nodes": {}, "segments": {}, "carries": []}"#);
    assert!(!ok);
    assert!(
        error.contains("plant.formboard.json") && error.contains("unknown field `carries`"),
        "{error}"
    );
    let (ok, error) = build(
        r#"{"units": "mm", "nodes": {"N": {"instance": "X1", "at": [0, 0]}}, "segments": {}}"#,
    );
    assert!(ok, "{error}");
}

#[test]
fn a_cabinet_is_read_against_the_layout_beside_its_sheet() {
    let graph = built(&example("cabinet-io/plant.star"), &[]);
    let cabinets = &graph.derived.arrangements;
    assert_eq!(cabinets.len(), 1);
    let cab = &cabinets[0];
    assert_eq!(cab.assembly, "plant/CAB-IO");
    // Sixteen blocks side by side by their own datasheet widths, between
    // two end brackets of 9.5 mm.
    assert_eq!(cab.rails["R2"].used, Some(103.2));
    assert_eq!(cab.rails["R2"].part.as_ref().unwrap()["mpn"], "0801733");
    assert_eq!(cab.items.len(), 4);
    // The jumper bar sits in the five blocks it commons; the enclosure is
    // not on the panel.
    assert_eq!(cab.unplaced, ["plant/CAB-IO/ENCLOSURE"]);
    assert_eq!(cab.placed["plant/CAB-IO/X1.J"].on.len(), 5);
    let finding = |id: &str| {
        let found = graph.derived.findings.iter().find(|f| f.id == id);
        found.unwrap_or_else(|| panic!("no finding {id}"))
    };
    // A wire the policy derived has no stated length: it takes the layout's,
    // from the terminal it lands on at X1.L, through duct D2, to K1.
    let w1 = (graph.design.connections.iter())
        .find(|c| c.id == "plant/CAB-IO/connection:W1")
        .unwrap();
    assert_eq!(
        w1.attributes["length"],
        json!({"value": 179.5, "unit": "mm"})
    );
    let route = (cab.estimates.iter())
        .find(|e| e.conductor == "plant/CAB-IO/connection:W1")
        .unwrap();
    assert_eq!(route.ducts, ["D2"]);
    assert_eq!(
        finding("conductor-length:plant/CAB-IO/connection:W1").outcome,
        Outcome::Pass
    );
    // A wire the sheet states is held to the way it has to go.
    let authored = built(&fixture("cabinet-io-authored/plant.star"), &[]);
    let stated = authored
        .derived
        .findings
        .iter()
        .find(|f| f.id == "conductor-length:plant/CAB-IO/connection:W-K1")
        .unwrap();
    assert_eq!(
        stated.message,
        "W-K1 is 250 mm and has 197 mm to cover between X1.L and K1: 53 mm to spare"
    );
    // Every part states its size, so the rail's fill and the panel's
    // clearance are both known.
    assert_eq!(finding("rail-fill:plant/CAB-IO#R1").outcome, Outcome::Pass);
    assert_eq!(finding("panel-fit:plant/CAB-IO").outcome, Outcome::Pass);
    // The layout's mounting hardware is on the assembly's bill.
    let bill = pf_build::bom(&graph);
    let cabinet = bill
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["assembly"] == "plant/CAB-IO")
        .unwrap();
    let rails = cabinet["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["part"]["mpn"] == "0801733")
        .unwrap();
    assert_eq!(
        (
            rails["quantity"].clone(),
            rails["total_length"]["value"].clone()
        ),
        (json!(2), json!(1000.0))
    );
    assert_eq!(rails["mounted"], json!(["rail R1", "rail R2"]));
    // Every ferrule says where it ends up: the conductor and the port.
    let ferrules = cabinet["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["part"]["kind"] == "ferrule")
        .unwrap();
    let fitted = &ferrules["fitted"][0];
    assert!(fitted["conductors"][0]
        .as_str()
        .unwrap()
        .starts_with("plant/CAB-IO/connection:W"));
    assert!(fitted["component"]
        .as_str()
        .unwrap()
        .starts_with("plant/CAB-IO/"));
    assert!(graph.layouts.placements.contains_key("cabinet.star"));

    // A layout says what it leaves out. A board has no crate, so no layout.
    let review = built(&example("layout-placements/plant.star"), &[]);
    let at = |path: &str| {
        review
            .derived
            .arrangements
            .iter()
            .find(|a| a.assembly == path)
    };
    assert_eq!(
        at("plant/CAB-1").unwrap().unplaced,
        ["plant/CAB-1/UNPLACED"]
    );
    assert_eq!(
        at("plant/NESTED").unwrap().unplaced,
        ["plant/NESTED/BANK/X2"]
    );
    assert!(at("plant/EMPTY").unwrap().placed.is_empty());
    assert!(at("plant/PCB-PLACED").is_none() && at("plant/CAB-1/PCB-1").is_none());
}

#[test]
fn a_layout_beside_a_sheet_whose_kind_has_no_crate_fails_the_build() {
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    let root = project.0.join("plant.star");
    fs::write(&root, "").unwrap();
    fs::write(project.0.join("plant.layout.star"), "Board()\n").unwrap();
    fs::write(project.0.join("plant.layout.json"), r#"{"units": "mm"}"#).unwrap();
    let output = cli(&["check"], &root);
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        said.contains("plant.layout.json")
            && said.contains(
                "plant.star builds a board, and no crate reads a .layout.json for a board"
            ),
        "{said}"
    );
    // A formboard beside a cabinet is the wrong file for its crate.
    fs::remove_file(project.0.join("plant.layout.json")).unwrap();
    fs::write(project.0.join("plant.layout.star"), "Cabinet()\n").unwrap();
    fs::write(project.0.join("plant.formboard.json"), "{}").unwrap();
    let said = String::from_utf8_lossy(&cli(&["check"], &root).stderr).into_owned();
    assert!(
        said.contains("builds a cabinet, and no crate reads a .formboard.json for a cabinet"),
        "{said}"
    );
}

#[test]
fn a_panel_stated_outside_a_cabinet_is_not_verified() {
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    let root = project.0.join("plant.star");
    fs::write(&root, "k = Component(\"K1\")\n").unwrap();
    fs::write(
        project.0.join("plant.layout.star"),
        "load(\"@pf/layout.star\", \"Panel\", \"Rail\")\nPanel(Rail(k))\nBoard()\n",
    )
    .unwrap();
    let graph = built(&root, &[]);
    let panel = graph
        .derived
        .findings
        .iter()
        .find(|f| f.check == "panel")
        .unwrap();
    assert_eq!(panel.outcome, Outcome::Insufficient);
    assert!(
        panel
            .message
            .contains("no check engine present implements it"),
        "{}",
        panel.message
    );
    assert!(graph.derived.arrangements.is_empty());
}

#[test]
fn a_length_nobody_stated_is_derived_from_the_layout_and_says_so() {
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    let root = project.0.join("plant.star");
    fs::write(&root, "load(\"@pf/components.star\", \"ConductorType\", \"ComponentType\", \"Setting\")\n\
        load(\"@pf/generics.star\", \"CONDUCTOR\", \"TERMINAL_BLOCK\")\n\
        Block = ComponentType(\"t.Block\", parent = TERMINAL_BLOCK, pins = [\"p\"], part = Part(width = mm(10)), landing = {\"p\": {\"conductors\": 1}})\n\
        Wire = ConductorType(\"t.Wire\", parent = CONDUCTOR, settings = {\"length\": Setting(mm)})\n\
        w1 = Net(\"W1\")\na = Block(\"A\", p = w1)\nb = Block(\"B\", p = w1)\n").unwrap();
    fs::write(
        project.0.join("plant.layout.star"),
        "Wire(\"W1\", a.p, b.p)\nCabinet()\n",
    )
    .unwrap();
    fs::write(
        project.0.join("plant.layout.json"),
        r#"{"units": "mm",
        "rails": {"R": {"at": [0, 0], "length": 200, "holds": ["A", {"gap": 110}, "B"]}}}"#,
    )
    .unwrap();
    let graph = built(&root, &[]);
    let wire = (graph.design.connections.iter())
        .find(|c| c.id == "plant/connection:W1")
        .unwrap();
    assert_eq!(
        wire.attributes["length"],
        json!({"value": 120.0, "unit": "mm"})
    );
    assert_eq!(
        serde_json::to_value(&wire.provenance).unwrap(),
        json!({"length": {"origin": "derived", "tool": "pf-cabinet"}})
    );
    // Everything downstream reads it as the wire's length.
    assert_eq!(
        pf_build::cutlist(&graph)[0]["length"],
        json!({"value": 120.0, "unit": "mm"})
    );
    assert_eq!(
        pf_build::connections(&graph)["conductors"][0]["attributes"]["length"]["value"],
        120.0
    );
    let finding = |id: &str| graph.derived.findings.iter().find(|f| f.id == id).unwrap();
    assert_eq!(
        finding("conductor-length:plant/connection:W1").outcome,
        Outcome::Pass
    );
    // The blocks state a width and no height: how much rail they take is
    // known, and whether they clear each other on the panel is not.
    assert_eq!(
        finding("panel-fit:plant").message,
        "A states no height, B states no height, so whether anything overlaps is not known"
    );

    // A saved build carries the value and the layout. Built again it is the
    // same build: the value is derived afresh, never read as authored.
    let saved = project.0.join("design.json");
    fs::write(&saved, serde_json::to_string(&graph).unwrap()).unwrap();
    let output = Output::new();
    let again = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["build"])
        .arg(&saved)
        .arg("-o")
        .arg(&output.0)
        .output()
        .unwrap();
    assert!(
        again.status.success(),
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
    assert_eq!(
        read(&output.0.join("design.json")),
        serde_json::to_value(&graph).unwrap()
    );

    // A layout that places what this build left out says so and builds.
    // One that does not read fails, and names the file.
    fs::write(
        project.0.join("plant.layout.json"),
        r#"{"units": "mm", "placements": {"Z": {"at": [0, 0]}}}"#,
    )
    .unwrap();
    let warned = cli(&["check"], &root);
    let error = String::from_utf8(warned.stderr).unwrap();
    assert!(warned.status.success(), "{error}");
    assert!(
        error.contains("Warning plant.layout.json: Z is placed, and plant does not contain it"),
        "{error}"
    );
    fs::write(
        project.0.join("plant.layout.json"),
        r#"{"units": "furlongs", "placements": {}}"#,
    )
    .unwrap();
    let failed = cli(&["check"], &root);
    let error = String::from_utf8(failed.stderr).unwrap();
    assert!(!failed.status.success());
    assert!(
        error.contains("plant.layout.json") && error.contains("a layout is measured, in mm"),
        "{error}"
    );
}

#[test]
fn a_cabinet_with_no_layout_file_is_laid_out_from_the_panel_its_sheet_states() {
    let graph = built(&example("relay-cabinet/plant.star"), &[]);
    let cab = (graph.derived.arrangements.iter())
        .find(|a| a.assembly == "plant/CAB-RL")
        .unwrap();
    assert!(cab
        .source
        .as_deref()
        .is_some_and(|s| s.starts_with("Solved by pf-cabinet from the Panel")));
    assert!(cab.unplaced.is_empty());
    // The bus block in the order the sheet states, after the supply side.
    let r1 = &cab.rails["R1"].holds;
    let at = |name: &str| {
        r1.iter()
            .position(|h| h == &format!("plant/CAB-RL/{name}"))
            .unwrap()
    };
    assert!(at("X0.PE") < at("G1") && at("G1") < at("F1") && at("F1") < at("K1"));
    assert_eq!(
        [at("K2"), at("K3"), at("K4")],
        [at("K1") + 1, at("K1") + 2, at("K1") + 3]
    );
    let panel = (graph.derived.findings.iter())
        .find(|f| f.check == "panel")
        .unwrap();
    assert_eq!(panel.outcome, Outcome::Pass);
    // A requirement pf-cabinet answers is not reported as unchecked.
    assert!(!graph
        .derived
        .findings
        .iter()
        .any(|f| f.message.contains("no check engine") && f.check == "panel"));

    // A layout file beside the sheet wins, and is held to the panel.
    let out = Output::new();
    let sheet = out.0.join("cab");
    fs::create_dir_all(sheet.join("lib")).unwrap();
    for file in [
        "plant.star",
        "plant.layout.star",
        "cabinet.star",
        "cabinet.layout.star",
        "lib/interfaces.star",
        "lib/wiring.star",
        "lib/layout.star",
    ] {
        fs::copy(example("relay-cabinet").join(file), sheet.join(file)).unwrap();
    }
    let mut manifest = read(&example("../pathfinder.json"));
    for (_, path) in manifest["libraries"].as_object_mut().unwrap() {
        *path = json!(example("..")
            .join(path.as_str().unwrap())
            .canonicalize()
            .unwrap());
    }
    fs::write(sheet.join("pathfinder.json"), manifest.to_string()).unwrap();
    fs::write(
        sheet.join("cabinet.layout.json"),
        r#"{"units": "mm", "rails": {
            "R1": {"at": [30, 100], "length": 340, "holds": ["G1", "X0.L", "X0.N", "X0.PE", "F1", "K1", "K2", "K3", "K4"]},
            "R2": {"at": [30, 250], "length": 340, "holds": ["KA1", "KA2", "KA3", "KA4",
                "X1.P1", "X1.P2", "X1.P3", "X1.P4", "X1.P5", "X1.P6", "X1.M1", "X1.M2", "X1.M3", "X1.M4", "X1.M5", "X1.M6"]},
            "R3": {"at": [30, 400], "length": 340, "holds": ["X2.1", "X2.2", "X2.3", "X2.4", "X2.5", "X2.6", "X2.7", "X2.8",
                "X3.1", "X3.2", "X3.3", "X3.4", "X3.5", "X3.6", "X3.7", "X3.8"]}}}"#,
    )
    .unwrap();
    let pinned = built(&sheet.join("plant.star"), &[]);
    let panel = (pinned.derived.findings.iter())
        .find(|f| f.check == "panel")
        .unwrap();
    assert_eq!(panel.outcome, Outcome::Fail);
    assert!(
        panel
            .message
            .starts_with("rail 1 of the panel the sheet states holds X0.L, X0.N, X0.PE, G1, F1"),
        "{}",
        panel.message
    );
}

#[test]
fn pf_library_says_what_each_library_has_by_kind_and_who_makes_it() {
    let project = example("relay-cabinet");
    let output = Command::new(env!("CARGO_BIN_EXE_pf"))
        .arg("library")
        .current_dir(&project)
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // @pf, @hardware and the project's own lib/, in that order.
    let at = |name: &str| {
        text.find(&format!("{name}  "))
            .unwrap_or_else(|| panic!("{name}"))
    };
    assert!(at("@pf") < at("@hardware") && at("@hardware") < at("//lib"));
    // Per kind, a line: a part's own kind, else what the type is, with how
    // many and who makes them.
    let hardware = &text[at("@hardware")..at("//lib")];
    let line = |kind: &str| {
        (hardware.lines())
            .find(|l| l.split_whitespace().next() == Some(kind))
            .unwrap_or_else(|| panic!("{kind} is listed in {hardware}"))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(line("bus-coupler"), "bus-coupler 1 Beckhoff");
    assert!(line("interface").starts_with("interface "), "{text}");
    assert!(line("termination").starts_with("termination "), "{text}");
    // A line a kind, not a line a type.
    assert!(!text.contains("EK1100"), "{text}");
}

#[test]
fn explicit_panel_is_wired_on_the_nets_its_sheet_states() {
    let source = example("explicit-panel/plant.star");
    // Each net by id, with its ports.
    let ports_of = |design: &Design| -> std::collections::BTreeMap<String, Vec<String>> {
        let mut out: std::collections::BTreeMap<String, Vec<String>> = (design.nets.iter())
            .map(|net| (net.id.clone(), vec![]))
            .collect();
        for port in &design.ports {
            out.entry(port.net.clone())
                .or_default()
                .push(port.id.clone());
        }
        for ports in out.values_mut() {
            ports.sort();
        }
        out
    };
    let sheet = pf_eval::evaluate(&source).unwrap().design;
    let graph = built(&source, &[]);
    // Only a sheet changes a net: after wiring, every net it stated is there
    // with the same id and the same ports, and the policy added none.
    assert_eq!(ports_of(&graph.design), ports_of(&sheet));
    // The layout sheet states one wire, the fuse's feed to the +24 V
    // distribution, by the two ports it joins and heavier than the rest.
    let w1 = (graph.design.connections.iter())
        .find(|c| c.name() == "W1")
        .unwrap();
    assert_eq!(w1.origin, None);
    assert_eq!(
        (
            w1.a.port(),
            w1.b.port(),
            w1.attributes["gauge"]["value"].as_f64()
        ),
        (
            Some("plant/CAB-EX/F1:2"),
            Some("plant/CAB-EX/X1.P1:1"),
            Some(1.5)
        )
    );
    // The policy finishes its net around it and derives the rest, numbered
    // after it: the three where the mains enters land on the strip block the
    // sheet passes each mains field into first, so the outside conductor
    // lands there and the policy wires onward through the filter to the
    // supply, and earths both from the PE block's two clamps. On a bridged
    // rail each wire takes the nearest free clamp, since the sheet puts
    // every block on its net. The PE rail joins X0.PE and X0.PE2, so PE
    // lands on either; 0 V and PE each reach their side of X1.B, the bond.
    let mut wires: Vec<(String, String, String, String, f64)> = (graph.design.connections.iter())
        .filter(|c| {
            c.origin
                == Some(pf_build::Provenance::Derived {
                    tool: "pf-wiring".into(),
                })
        })
        .map(|c| {
            let relative = |end: &pf_build::End| end.port().unwrap().replace("plant/CAB-EX/", "");
            (
                c.name().to_owned(),
                relative(&c.a),
                relative(&c.b),
                c.attributes["colour"].as_str().unwrap().to_owned(),
                c.attributes["gauge"]["value"].as_f64().unwrap(),
            )
        })
        .collect();
    wires.sort_by(|x, y| x.0.cmp(&y.0));
    // Mains and earth are sized by their class, G1's unfused +24 V by the
    // sheet's `Wired`, and the rest is the policy's default.
    let expected: Vec<(String, String, String, String, f64)> = [
        ("W10", "X1.M2:2", "X1.B:1", "BU", 0.75),
        ("W11", "X2.2:2", "K2:1", "WH", 0.75),
        ("W12", "X2.4:2", "K2:5", "WH", 0.75),
        ("W13", "G1:L", "Z1:L'", "BK", 1.5),
        ("W14", "G1:N", "Z1:N'", "BU", 1.5),
        ("W15", "X0.L:1", "Z1:L", "BK", 1.5),
        ("W16", "X0.N:1", "Z1:N", "BU", 1.5),
        ("W17", "X0.PE2:1", "G1:PE", "GNYE", 1.5),
        ("W18", "X0.PE2:2", "X1.B:2", "GNYE", 1.5),
        ("W19", "X0.PE:1", "Z1:PE", "GNYE", 1.5),
        ("W2", "F1:1", "G1:+", "RD", 1.5),
        ("W3", "X1.P3:1", "K1:Up +24 V", "RD", 0.75),
        ("W4", "X1.P3:2", "K1:Us +24 V", "RD", 0.75),
        ("W5", "X1.P1:2", "X2.1:2", "RD", 0.75),
        ("W6", "X1.P2:1", "X2.3:2", "RD", 0.75),
        ("W7", "X1.M2:1", "G1:-", "BU", 0.75),
        ("W8", "X1.M3:1", "K1:Up 0 V", "BU", 0.75),
        ("W9", "X1.M3:2", "K1:Us 0 V", "BU", 0.75),
    ]
    .map(|(n, a, b, c, g)| (n.into(), a.into(), b.into(), c.into(), g))
    .to_vec();
    assert_eq!(wires, expected);
    // Nothing in the cabinet is left open.
    assert_eq!(
        (graph.derived.findings.iter())
            .filter(|f| f.check == "open")
            .map(|f| f.message.as_str())
            .collect::<Vec<_>>(),
        Vec::<&str>::new()
    );
}

#[test]
fn watch_rebuilds_when_a_sheets_hint_file_changes() {
    let project = Output::new();
    fs::create_dir_all(&project.0).unwrap();
    let root = project.0.join("plant.star");
    fs::write(
        &root,
        "Component('first', ports = {'p': None})\nComponent('second', ports = {'p': None})\n",
    )
    .unwrap();
    let hints = project.0.join("plant.flow.json");
    fs::write(&hints, r#"{"fluidic": {"chains": [["first", "second"]]}}"#).unwrap();
    let output = project.0.join("out");
    let errors = project.0.join("errors.log");
    let watcher = Watcher(
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .arg("watch")
            .arg(&root)
            .arg("-o")
            .arg(&output)
            .arg("--no-serve")
            .stdout(std::process::Stdio::null())
            .stderr(fs::File::create(&errors).unwrap())
            .spawn()
            .unwrap(),
    );
    let chain = || -> Option<serde_json::Value> {
        let built: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(output.join("design.json")).ok()?).ok()?;
        Some(built["layouts"]["flows"]["plant.star"]["fluidic"]["chains"][0].clone())
    };
    wait_until(|| chain() == Some(serde_json::json!(["first", "second"])));
    // A changed hint file is rebuilt, and the page that polls the build
    // redraws its Schematic from it.
    fs::write(&hints, r#"{"fluidic": {"chains": [["second", "first"]]}}"#).unwrap();
    wait_until(|| chain() == Some(serde_json::json!(["second", "first"])));
    drop(watcher);
}

#[test]
fn diff_compares_a_saved_design_with_a_sheet_and_exits_one_when_they_differ() {
    let out = Output::new();
    let sheet = example("relay-cabinet/plant.star");
    assert!(build(&sheet, &out.0, &[]).status.success());
    let saved = out.0.join("design.json");
    let same = cli(&["diff", saved.to_str().unwrap()], &sheet);
    assert_eq!(
        (
            same.status.code(),
            String::from_utf8_lossy(&same.stdout).as_ref()
        ),
        (Some(0), "0 differences\n")
    );

    let mut design = read(&saved);
    design["instances"][0]["attributes"]["tag"] = json!("changed");
    let changed = out.0.join("changed.json");
    fs::write(&changed, design.to_string()).unwrap();
    let path = design["instances"][0]["path"].as_str().unwrap().to_owned();
    let differs = cli(&["diff", saved.to_str().unwrap()], &changed);
    let stdout = String::from_utf8_lossy(&differs.stdout);
    assert_eq!(differs.status.code(), Some(1), "{stdout}");
    assert!(
        stdout.starts_with(&format!("instance {path}: attributes.tag: ")),
        "{stdout}"
    );
    assert!(
        stdout.ends_with("-> \"changed\"\n1 difference\n"),
        "{stdout}"
    );
}

#[test]
fn a_contact_the_housing_brings_is_on_its_bill_once_per_wired_cavity() {
    let bom = cli(&["bom"], &example("harnessing/plant.star"));
    assert!(bom.status.success());
    let groups: Value = serde_json::from_slice(&bom.stdout).unwrap();
    let mated = (groups.as_array().unwrap().iter())
        .find(|g| g["assembly"] == "plant/MATED-PAIR")
        .unwrap();
    let contacts: Vec<&Value> = (mated["items"].as_array().unwrap().iter())
        .filter(|item| item["part"]["kind"] == "contact")
        .collect();
    // W1 to W3 are passed alone into cavities 1 to 3 of the demo plug,
    // which crimps its own contact on each; cavity 4 is not wired.
    assert_eq!(contacts.len(), 1);
    assert_eq!(contacts[0]["quantity"], 3);
    let fitted: Vec<&str> = (contacts[0]["fitted"].as_array().unwrap().iter())
        .map(|f| f["at"].as_str().unwrap())
        .collect();
    assert_eq!(
        fitted,
        [
            "plant/MATED-PAIR/X1:back.1",
            "plant/MATED-PAIR/X1:back.2",
            "plant/MATED-PAIR/X1:back.3"
        ]
    );
}

/// `pf render` with the Chrome `PF_BROWSER` names, or None where it names
/// none: a picture needs a browser, as the viewer's browser suites do.
fn render(source: &Path, args: &[&str]) -> Option<std::process::Output> {
    let Some(browser) = std::env::var_os("PF_BROWSER") else {
        eprintln!("skipped: set PF_BROWSER to a Chrome to render");
        return None;
    };
    Some(
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .arg("render")
            .arg(source)
            .args(args)
            .env("PF_BROWSER", browser)
            .output()
            .unwrap(),
    )
}

#[test]
fn rendering_a_snapshot_preserves_the_published_build() {
    let out = Output::new();
    let dir = &out.0;
    assert!(build(&example("explicit-panel/plant.star"), dir, &[])
        .status
        .success());
    let saved = dir.join("design.json");
    let files = [
        "design.json",
        "sources.json",
        "index.html",
        "build-status.json",
    ];
    let before = files.map(|name| fs::read(dir.join(name)).unwrap());
    let Some(output) = render(
        &saved,
        &[
            "-o",
            dir.to_str().unwrap(),
            "--view",
            "3d",
            "--size",
            "600x500",
        ],
    ) else {
        return;
    };
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for (name, bytes) in files.into_iter().zip(before) {
        assert!(fs::read(dir.join(name)).unwrap() == bytes, "{name} changed");
    }
    assert!(dir.join("render/plant/CAB-EX/3d-front.png").is_file());
}

#[test]
fn render_draws_each_view_of_the_scope_and_every_assembly_in_it() {
    let out = Output::new();
    let images = out.0.join("pictures");
    let source = example("explicit-panel/plant.star");
    let args = [
        "-o",
        out.0.to_str().unwrap(),
        "--images",
        images.to_str().unwrap(),
        "--size",
        "800x600",
    ];
    let Some(output) = render(&source, &args) else {
        return;
    };
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    // The build's summary, then each picture's path, a scope's together.
    let stdout = String::from_utf8_lossy(&output.stdout);
    let written: Vec<&str> = stdout.lines().filter(|l| l.ends_with(".png")).collect();
    // Neither sheet names a function, so each is one block of its own,
    // drawn whole at the scale that reads beside its overview.
    let expected = [
        "plant/schematic-electrical.png",
        "plant/schematic-electrical/plant.png",
        "plant/schematic-network.png",
        "plant/schematic-network/plant.png",
        "plant/layout.png",
        "plant/CAB-EX/schematic-electrical.png",
        "plant/CAB-EX/schematic-electrical/CAB-EX.png",
        "plant/CAB-EX/schematic-network.png",
        "plant/CAB-EX/schematic-network/CAB-EX.png",
        "plant/CAB-EX/layout.png",
        "plant/CAB-EX/3d-front.png",
        "plant/CAB-EX/3d-iso.png",
    ];
    assert_eq!(
        written,
        expected
            .iter()
            .map(|one| images.join(one).display().to_string())
            .collect::<Vec<_>>()
    );
    for one in expected {
        let png = fs::read(images.join(one)).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "{one} is a PNG");
        // A blank 800 by 600 picture compresses to about 2 kB; each of these
        // draws something. A block is as large as it is drawn, the network
        // sheet's one box smaller than that.
        let block = one.contains("/schematic-electrical/") || one.contains("/schematic-network/");
        if !block {
            assert_eq!(png_size(&png), (800, 600), "{one} is as large as asked");
        }
        let least = if block { 3_000 } else { 6_000 };
        assert!(png.len() > least, "{one} is {} bytes", png.len());
    }
}

/// A PNG's width and height, from its header.
fn png_size(png: &[u8]) -> (u32, u32) {
    let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (side(16), side(20))
}

#[test]
fn render_draws_each_block_of_a_schematic_alone_at_one_scale() {
    let out = Output::new();
    let images = out.0.join("pictures");
    let source = example("rack-19/plant.star");
    let dir = out.0.to_str().unwrap();
    let pictures = images.to_str().unwrap();
    let args = [
        "-o",
        dir,
        "--images",
        pictures,
        "--view",
        "schematic",
        "--size",
        "800x600",
    ];
    let Some(output) = render(&source, &args) else {
        return;
    };
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let written: Vec<&str> = stdout.lines().filter(|l| l.ends_with(".png")).collect();
    // The rack's sheet names three functions: one picture each, called by
    // the function, beside the sheet's overview.
    let expected = [
        "plant/schematic-electrical.png",
        "plant/schematic-electrical/plant.png",
        "plant/RACK-19/schematic-electrical.png",
        "plant/RACK-19/schematic-electrical/Mains_in.png",
        "plant/RACK-19/schematic-electrical/24_V_supply.png",
        "plant/RACK-19/schematic-electrical/Scopes.png",
    ];
    assert_eq!(
        written,
        expected
            .iter()
            .map(|one| images.join(one).display().to_string())
            .collect::<Vec<_>>()
    );
    let size = |one: &str| png_size(&fs::read(images.join(one)).unwrap());
    assert_eq!(size("plant/RACK-19/schematic-electrical.png"), (800, 600));
    let blocks = &expected[3..];
    let sizes: Vec<(u32, u32)> = blocks.iter().map(|one| size(one)).collect();
    // Each block is as large as it is drawn, not fitted into the picture
    // asked for; the supply's four terminals, its supply and its fuse are
    // wider than the overview gives the whole rack.
    assert!(sizes.windows(2).all(|two| two[0] != two[1]), "{sizes:?}");
    assert!(sizes[1].0 > 800, "{sizes:?}");
    // One block alone, with another size asked for: the block is drawn at
    // the same scale, so its picture is the same size, and nothing else
    // is drawn.
    let again = out.0.join("again");
    let args = [
        "-o",
        dir,
        "--images",
        again.to_str().unwrap(),
        "--size",
        "1400x900",
        "--block",
        "24 v supply",
    ];
    let output = render(&source, &args).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let written: Vec<&str> = stdout.lines().filter(|l| l.ends_with(".png")).collect();
    let block = "plant/RACK-19/schematic-electrical/24_V_supply.png";
    assert_eq!(written, [again.join(block).display().to_string()]);
    assert_eq!(png_size(&fs::read(again.join(block)).unwrap()), sizes[1]);
    // Every shot of a sheet is cut from the one drawing of it: drawn after
    // the overview and the mains block or alone, the block is the same
    // picture.
    assert!(
        fs::read(again.join(block)).unwrap() == fs::read(images.join(block)).unwrap(),
        "the block is drawn as it was among the others"
    );
    // A block no sheet has is an error that lists those there are.
    let args = ["-o", dir, "--scope", "plant/RACK-19", "--block", "Supply"];
    let output = render(&source, &args).unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("No sheet in plant/RACK-19 has a block called Supply")
            && stderr.contains(
                "Mains in (plant/RACK-19), 24 V supply (plant/RACK-19), Scopes (plant/RACK-19)"
            ),
        "{stderr}"
    );
}

#[test]
fn render_says_which_scopes_there_are_and_why_a_view_does_not_apply() {
    let out = Output::new();
    let source = example("explicit-panel/plant.star");
    let dir = out.0.to_str().unwrap();
    let Some(output) = render(&source, &["-o", dir, "--scope", "plant/CAB"]) else {
        return;
    };
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("plant/CAB is not an instance of this design")
            && stderr.contains("plant/CAB-EX"),
        "{stderr}"
    );
    let output = render(
        &source,
        &["-o", dir, "--scope", "plant/ZS-1", "--view", "3d"],
    )
    .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("3D applies to nothing in plant/ZS-1: The build made no 3D scene of this"),
        "{stderr}"
    );
    assert!(!out.0.join("render").exists(), "nothing is drawn");
}

/// A `pf` copied out of its checkout loads the `@pf` it was built with:
/// from its own copy, unpacked into the cache, never from the `std/` it was
/// built from, which may since have moved on or gone.
#[test]
fn a_copied_binary_loads_the_standard_library_it_carries() {
    let out = Output::new();
    let (bin, cache, project) = (out.0.join("bin"), out.0.join("cache"), out.0.join("p"));
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&project).unwrap();
    // Beside the build, so a hard link stands in for the copy and the
    // binary is not written again into a small temporary directory.
    let elsewhere = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("pf-copied-{}", std::process::id()));
    let _ = fs::remove_file(&elsewhere);
    fs::hard_link(env!("CARGO_BIN_EXE_pf"), &elsewhere)
        .or_else(|_| fs::copy(env!("CARGO_BIN_EXE_pf"), &elsewhere).map(|_| ()))
        .unwrap();
    fs::write(
        project.join("plant.star"),
        "\"\"\"A board with one resistor.\"\"\"\n\
         load(\"@pf/board.star\", \"Resistor\")\n\
         a = Net()\nb = Net()\n\
         r1 = Resistor(\"R1\", value = kohm(10), p1 = a, p2 = b)\n",
    )
    .unwrap();
    let pf = |args: &[&str]| {
        Command::new(&elsewhere)
            .args(args)
            .current_dir(&project)
            .env("PF_CACHE", &cache)
            .env_remove("PF_STD")
            .output()
            .unwrap()
    };
    let checked = pf(&["check", "plant.star"]);
    let shown = pf(&["library", "show", "Resistor"]);
    let listed = pf(&["library"]);
    let _ = fs::remove_file(&elsewhere);
    assert!(
        checked.status.success(),
        "{}",
        String::from_utf8_lossy(&checked.stderr)
    );
    // `@pf` is the unpacked copy, and a file of it is named as a sheet
    // loads it, whatever directory it was read from.
    let listed = String::from_utf8(listed.stdout).unwrap();
    let root = listed
        .lines()
        .find_map(|line| line.strip_prefix("@pf "))
        .and_then(|line| line.split_whitespace().next())
        .unwrap_or_else(|| panic!("{listed}"));
    let cache = cache.canonicalize().unwrap();
    assert!(Path::new(root).starts_with(cache.join("std")), "{listed}");
    assert!(Path::new(root).join("prelude.star").is_file());
    let shown = String::from_utf8(shown.stdout).unwrap();
    assert!(shown.contains("@pf/board.star:"), "{shown}");
    assert!(!shown.contains(&*cache.to_string_lossy()), "{shown}");
}

/// `PF_STD` names a standard library to read in place of the one `pf`
/// carries, such as the checkout's while it is being changed, and `pf
/// watch` rebuilds when a file of it changes. Naming nothing is refused.
#[test]
fn pf_std_reads_and_watches_another_standard_library() {
    let out = Output::new();
    let std_dir = out.0.join("std");
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let path = entry.unwrap().path();
            let target = to.join(path.file_name().unwrap());
            if path.is_dir() {
                copy(&path, &target);
            } else {
                fs::copy(&path, &target).unwrap();
            }
        }
    }
    copy(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../std"),
        &std_dir,
    );
    let added = std_dir.join("added.star");
    let definition = |kind: &str| {
        format!("load(\"@pf/components.star\", \"ComponentType\")\nload(\"@pf/generics.star\", \"PART\")\nDevice = ComponentType(\"Device\", parent = PART, part = Part(designation = \"{kind}\"))")
    };
    fs::write(&added, definition("first")).unwrap();
    let source = out.0.join("plant.star");
    fs::write(
        &source,
        "load(\"@pf/added.star\", \"Device\")\nDevice(\"D\")",
    )
    .unwrap();

    let nothing = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["check"])
        .arg(&source)
        .env("PF_STD", out.0.join("nowhere"))
        .output()
        .unwrap();
    assert!(!nothing.status.success());
    let stderr = String::from_utf8(nothing.stderr).unwrap();
    assert!(
        stderr.contains("PF_STD=") && stderr.contains("not a directory"),
        "{stderr}"
    );

    let output = out.0.join("out");
    let mut child = Command::new(env!("CARGO_BIN_EXE_pf"))
        .arg("watch")
        .arg(&source)
        .arg("-o")
        .arg(&output)
        .arg("--no-serve")
        .env("PF_STD", &std_dir)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let matches = |kind: &str| {
        fs::read(output.join("design.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Design>(&bytes).ok())
            .is_some_and(|graph| {
                graph.instances.iter().any(|instance| {
                    instance
                        .aspects
                        .get("part")
                        .is_some_and(|part| part["designation"] == kind)
                })
            })
    };
    let result = std::panic::catch_unwind(|| {
        wait_until(|| matches("first"));
        fs::write(&added, definition("second")).unwrap();
        wait_until(|| matches("second"));
    });
    let _ = child.kill();
    let _ = child.wait();
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}

/// A second run reads back what the first worked out: a model's front view
/// and the libraries, each kept by what it was made from. `PF_TIMES` shows
/// which steps ran, so the test holds the second run to reading back.
#[test]
fn a_second_run_reads_back_the_views_and_libraries_the_first_worked_out() {
    let project = Output::new();
    let (root, cache) = (project.0.join("design"), project.0.join("cache"));
    fs::create_dir_all(&root).unwrap();
    fs::copy(fixture("step/2002-1204_HI.stp"), root.join("2002-1204.stp")).unwrap();
    fs::write(
        root.join("cabinet.star"),
        r#"load("@pf/components.star", "ComponentType", "OnRail", "Solid"); load("@pf/generics.star", "FEED_THROUGH_TERMINAL_BLOCK")
Block = ComponentType("t.Block", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = {"p": ["1", "2"]}, nets = [["1", "2"]],
    part = Part(width = mm(5.2), height = mm(48.45)),
    solid = Solid("2002-1204.stp", right = (0, 0, 1), up = (1, 0, 0), origin = (mm(-28.55), mm(0), mm(0))),
    mount = OnRail(mm(24)))
feed = Net("FEED")
Block("X1", p = feed)
Block("X2", p = feed)
"#,
    )
    .unwrap();
    let times = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_pf"))
            .args(args)
            .env("PF_CACHE", &cache)
            .env("PF_TIMES", "1")
            .current_dir(&root)
            .output()
            .unwrap();
        let stdout = String::from_utf8(out.stdout).unwrap();
        let stderr = String::from_utf8(out.stderr).unwrap();
        // Each step by name, with how many times it ran.
        let steps: std::collections::BTreeMap<String, usize> = (stderr.lines())
            .filter_map(|line| line.split_once(" ms  "))
            .map(|(_, step)| match step.trim().split_once("  (") {
                Some((name, runs)) => (
                    name.to_owned(),
                    runs.split(' ').next().unwrap().parse().unwrap(),
                ),
                None => (step.trim().to_owned(), 1),
            })
            .collect();
        (stdout, steps, stderr)
    };
    let check = ["check", "cabinet.star"];
    let (first, ran, report) = times(&check);
    assert_eq!(ran.get("front view"), Some(&1), "{report}");
    assert_eq!(ran.get("model read"), Some(&1), "{report}");
    let (second, ran, report) = times(&check);
    assert_eq!(second, first, "the same answer");
    assert_eq!(ran.get("front view"), Some(&0), "{report}");
    assert_eq!(ran.get("model read"), None, "{report}");

    assert_eq!(ran.get("evaluation reused"), Some(&1), "{report}");
    let sheet = root.join("cabinet.star");
    let source = fs::read_to_string(&sheet).unwrap();
    // A cached graph cannot hide a change, even to a same-length file.
    fs::write(&sheet, source.replace("X2", "X1")).unwrap();
    let (_, ran, report) = times(&check);
    assert!(!ran.contains_key("evaluation reused"), "{report}");
    fs::write(&sheet, source).unwrap();

    let find = ["library", "find", "terminal"];
    let (first, ran, report) = times(&find);
    assert_eq!(ran.get("libraries read"), Some(&1), "{report}");
    let (second, ran, report) = times(&find);
    assert_eq!(second, first, "the same answer");
    assert_eq!(ran.get("libraries read"), None, "{report}");
    assert_eq!(ran.get("libraries read back"), Some(&1), "{report}");
}

#[test]
fn the_library_measures_a_vendor_file_without_a_project() {
    let out = Output::new();
    fs::create_dir_all(&out.0).unwrap();
    let file = out.0.join("part.stl");
    fs::write(&file,"solid a\nfacet normal 0 0 1\nouter loop\nvertex -2 1 4\nvertex 10 1 4\nvertex 10 21 5\nendloop\nendfacet\nendsolid a\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_pf"))
        .current_dir(&out.0)
        .args([
            "library",
            "model",
            "part.stl",
            "--svg",
            "views.svg",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["min"], json!([-2., 1., 4.]));
    assert_eq!(report["size"], json!([12., 20., 1.]));
    assert_eq!(report["triangles"], 1);
    let svg = fs::read_to_string(out.0.join("views.svg")).unwrap();
    assert!(svg.contains("-Z   right -X   up +Y"));
    assert_eq!(svg.matches("<path ").count(), 6);
}
