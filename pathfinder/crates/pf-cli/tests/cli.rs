use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use pf_assemblies::{mates, Assembly};
use pf_cli::Built;
use pf_ir::{Design, Node};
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
    pf_cli::derive(evaluated.design, evaluated.diagnostics).unwrap()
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
        .contains("built 75 instances, 156 ports, 141 nets, 14 nodes, 0 errors"));
    let saved = read(&out.0.join("design.json"));
    assert_eq!(saved["version"], 2);
    // One file: the three records and the types, and what was derived.
    for key in ["instances", "ports", "nets", "types", "derived"] {
        assert!(saved.get(key).is_some(), "{key}");
    }
    for key in ["nodes", "boundaries", "mates", "findings"] {
        assert!(saved["derived"][key].is_array(), "{key}");
    }
    let design: Design = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(design.instances.len(), 75);
    design.validate().unwrap();
    let html = fs::read_to_string(out.0.join("index.html")).unwrap();
    assert_eq!(inlined(&html, "design"), saved);
    assert!(!html.contains("__PF_"));
    assert!(!html.contains("<script src="));
    assert!(html.contains("id=\"canvas\""));
}

#[test]
fn html_cannot_be_terminated_by_authored_data() {
    let mut design = built(&stand(), &[]);
    // The template's own script count is the baseline; authored data must not add one.
    let expected = pf_cli::render_html(&design)
        .unwrap()
        .matches("</script>")
        .count();
    let payload = "</script><script>alert('injected')</script>&\u{2028}__PF_APP_JS__";
    design.design.instances[0]
        .attributes
        .insert("tag".into(), payload.into());
    let html = pf_cli::render_html(&design).unwrap();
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
    assert_eq!(node.ports.len(), 14);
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
        "a = Net()\nb = Line()\nComponent('X', pins = {'a': a, 'b': b}, nets = [['a', 'b']])\n",
    )
    .unwrap();
    let result = build(&source, &out.0, &[]);
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("broken.star:3:"), "{stderr}");
    assert!(stderr.contains("cannot join fluidic pin"));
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
    assert_eq!(pf_cli::bom(&explicit), pf_cli::bom(&configurable));
}

#[test]
fn stand_probe_count_expands_hardware_and_preserves_existing_connections() {
    let before = built(&stand(), &[]);
    let after = built(&stand(), &[("n_probes", json!(2))]);
    assert_eq!(before.design.instances.len(), 75);
    assert_eq!(before.derived.mates.len(), 1);
    assert_eq!(
        before
            .design
            .instances
            .iter()
            .filter(|i| i.aspects.contains_key("assembly"))
            .count(),
        4
    );
    for name in ["W101", "W102", "W103", "W104"] {
        assert!(before.design.instance(&format!("plant/{name}")).is_some());
    }
    let delta = pf_ir::diff(&before.design, &after.design);
    assert!(delta.instances.removed.is_empty());
    assert!(delta.ports.removed.is_empty());
    for path in [
        "plant/TT-102",
        "plant/W105",
        "plant/W105/1",
        "plant/W-FIELD-1/W1/9",
        "plant/CAB-1/X1/9",
        "plant/JB-1/X2/10",
    ] {
        assert!(delta.instances.added.contains(&path.into()), "{path}");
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
    assert_eq!(added.ports.len(), 16);
    // The fill valve has no unconditional path between inlet and outlet.
    let inlet = node(&before, "plant/FV-201:a");
    assert!(inlet.ports.contains(&"plant/PR-100:outlet".into()));
    assert!(!inlet.ports.contains(&"plant/FV-201:b".into()));
    // The tank is one volume: what is on one nozzle sees the others.
    assert!(connected(&before, "plant/PT-101:process", "plant/FV-201:b"));
    assert!(!connected(&before, "plant/TT-101:well", "plant/FV-201:b"));
    assert_eq!(after, built(&stand(), &[("n_probes", json!(2))]));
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
    assert_eq!(groups.len(), 4);
    let mut counted = Vec::new();
    for group in groups {
        for item in group["items"].as_array().unwrap() {
            let members = item["instances"].as_array().unwrap();
            assert_eq!(item["quantity"].as_u64().unwrap() as usize, members.len());
            counted.extend(members.iter().map(|v| v.as_str().unwrap().to_owned()));
            if item["part"]["kind"] == "solenoid-valve" {
                assert_eq!(group["assembly"], "plant");
                assert_eq!(item["quantity"], 2);
            }
            if item["part"]["kind"] == "spring-terminal" {
                assert!(matches!(
                    group["assembly"].as_str().unwrap(),
                    "plant/CAB-1" | "plant/JB-1"
                ));
                assert_eq!(item["quantity"], 8);
            }
        }
    }
    counted.sort();
    assert_eq!(
        counted,
        graph
            .design
            .instances
            .iter()
            .filter(|i| i.aspects.contains_key("part"))
            .map(|i| i.path.clone())
            .collect::<Vec<_>>()
    );
    // A cable is one line of the bill; its cores are what it is made of.
    assert!(counted.contains(&"plant/W-FIELD-1/W1".to_owned()));
    assert!(!counted
        .iter()
        .any(|path| path.starts_with("plant/W-FIELD-1/W1/")));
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
        "Component('C')\nwarn('pin 3 is still unassigned')\n",
    )
    .unwrap();
    let result = build(&source, &out.0.join("out"), &[]);
    assert!(result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("Warning") && stderr.contains("pin 3 is still unassigned"),
        "{stderr}"
    );
    let saved = read(&out.0.join("out/design.json"));
    assert_eq!(saved["derived"]["diagnostics"][0]["level"], "warning");
    assert_eq!(
        saved["derived"]["diagnostics"][0]["message"],
        "pin 3 is still unassigned"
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
        "Component('X', pins = {'a': Net('a'), 'b': Line('b')}, nets = [['a', 'b']])\n",
    )
    .unwrap();
    wait_until(|| {
        fs::read_to_string(&errors)
            .unwrap()
            .contains("cannot join fluidic pin")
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
    // Two terminals, two ferrules, two cores, a probe, a cable and its two.
    assert!(String::from_utf8_lossy(&result.stdout).contains("diff: +12"));
    let html = fs::read_to_string(out.0.join("index.html")).unwrap();
    assert_eq!(inlined(&html, "previous"), baseline);
    let current = read(&baseline_path);
    assert_eq!(current["instances"].as_array().unwrap().len(), 87);
    // Inlining a second authored payload cannot terminate scripts or expand tokens.
    let current_built = built(&stand(), &[("n_probes", json!(2))]);
    let mut hostile = built(&stand(), &[]);
    let expected = pf_cli::render_html_against(&current_built, Some(&hostile))
        .unwrap()
        .matches("</script>")
        .count();
    hostile.design.instances[0].attributes.insert(
        "tag".into(),
        "</script><script>alert(1)</script>__PF_DESIGN_JSON__".into(),
    );
    let safe = pf_cli::render_html_against(&current_built, Some(&hostile)).unwrap();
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
    assert_eq!(report, pf_cli::connections(&graph));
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
        .find(|row| row["component"] == "plant/W-FIELD-1/W1/3")
        .unwrap();
    // Each end is the one port the core reaches, not a list of candidates.
    assert_eq!(core["type"], "pf.Core");
    assert_eq!(core["a"]["port"], "plant/W-FIELD-1/W1/3:a");
    assert_eq!(core["b"]["pin"], "b");
    assert_eq!(core["attributes"]["circuit"], "fill_out");
    assert_eq!(core["attributes"]["colour"], "GN");
    let branch = pf_eval::evaluate_source("plant.star", "n = Net(\"supply\")\nComponent(\"X\", pins = {\"1\": n})\nComponent(\"Y\", pins = {\"1\": n})\nComponent(\"Z\", pins = {\"1\": n})").unwrap();
    let report = pf_cli::connections(&pf_cli::derive(branch.design, vec![]).unwrap());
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
    let cuts = pf_cli::cutlist(&graph);
    let rows = cuts.as_array().unwrap();
    assert_eq!(rows.len(), 16); // two cables, thirteen loose wires, one sleeve
    let row = |path: &str| {
        rows.iter()
            .find(|row| row["instance"] == path)
            .unwrap_or_else(|| panic!("no cut for {path}"))
    };
    // A cable is cut once. Its cores, screen and drain repeat its length and
    // are not cuts of their own.
    let cable = row("plant/DATA-LINK/W1");
    assert_eq!(cable["length"], json!({"value":2500,"unit":"mm"}));
    assert_eq!(cable["part"]["mpn"], "9842");
    assert!(rows.iter().all(|row| !row["instance"]
        .as_str()
        .unwrap()
        .starts_with("plant/DATA-LINK/W1/")));
    let short = row("plant/SPLIT-HARNESS/W5");
    assert_eq!(short["length"], json!({"value":900,"unit":"mm"}));
    let parts = pf_cli::bom(&graph);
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
    let connections = pf_cli::connections(&graph);
    let conductors = connections["conductors"].as_array().unwrap();
    let of = |path: &str| {
        conductors
            .iter()
            .find(|row| row["component"] == path)
            .unwrap_or_else(|| panic!("no conductor {path}"))
    };
    assert_eq!(of("plant/DATA-LINK/W1/S")["type"], "pf.Screen");
    assert_eq!(of("plant/DATA-LINK/W1/D")["attributes"]["shield"], "S");
    assert_eq!(of("plant/SPLIT-HARNESS/W5")["type"], "hardware.DemoWire05");
    let output = cli(&["cutlist"], &source);
    assert!(output.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        cuts
    );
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
        format!("load(\"@pf/components.star\", \"ComponentType\")\nDevice = ComponentType(\"Device\", pins = {{}}, part = Part(kind = \"{kind}\"))")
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
                        .is_some_and(|part| part["kind"] == kind)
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
fn check_reports_what_it_could_not_conclude_and_never_calls_it_validated() {
    // A requirement nobody checks is never a pass.
    let source = example("cabinet-io/plant.star");
    let output = cli(&["check"], &source);
    assert!(output.status.success(), "an unchecked design still builds");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("not validated: stated requirements were not checked"),
        "{text}"
    );
    assert!(
        text.contains("0 passed, 0 failed, 3 insufficient"),
        "{text}"
    );
    assert!(
        text.contains("plant states \"voltage-drop\", and no check engine present implements it"),
        "{text}"
    );
    assert!(!text.contains("all applicable checks passed"), "{text}");

    // A design that states nothing has had nothing applied to it, which is
    // not a pass either. Connector fit and wire fit are checks; no check
    // engine is part of this build.
    for quiet in ["harnessing/plant.star", "stand-1-configurable/plant.star"] {
        let text = String::from_utf8(cli(&["check"], &example(quiet)).stdout).unwrap();
        assert!(text.contains("no engineering checks applied"), "{text}");
        assert!(!text.contains("all applicable checks passed"), "{text}");
    }
    let findings = cli(&["findings"], &source);
    let rows: Value = serde_json::from_slice(&findings.stdout).unwrap();
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|row| row["outcome"] == "insufficient"));
    assert_eq!(rows[0]["subjects"].as_array().unwrap().len(), 4);
    assert_eq!(rows[1]["domains"], json!(["electrical"]));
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
    let expected: Value = serde_json::from_slice(&expected.stdout).unwrap();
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
    let actual: Value = serde_json::from_slice(&actual.stdout).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn showcase_routes_field_circuits_and_preserves_spares_across_revisions() {
    let source = example("stand-showcase/plant.star");
    let before = built(&source, &[]);
    for (field, card) in [
        ("plant/TT-101:1", "plant/CAB-1/K2:1"),
        ("plant/TT-101:2", "plant/CAB-1/K2:2"),
        ("plant/PT-101:1", "plant/CAB-1/K3:2"),
        ("plant/PT-101:2", "plant/CAB-1/K3:1"),
        ("plant/FV-201:A1", "plant/CAB-1/K4:1"),
        ("plant/VV-202:A1", "plant/CAB-1/K4:5"),
        ("plant/ZS-201:2", "plant/CAB-1/K5:1"),
    ] {
        assert!(connected(&before, field, card), "{field} must reach {card}");
    }
    assert!(!connected(&before, "plant/FV-201:a", "plant/FV-201:b"));
    assert!(!connected(&before, "plant/TT-101:1", "plant/TT-101:2"));
    // A fuse conducts as shipped, so the supply reaches what is behind it.
    assert!(connected(
        &before,
        "plant/CAB-1/X1.F1:1",
        "plant/CAB-1/X1.F1:2"
    ));
    assert!(connected(
        &before,
        "plant/PS-1:+",
        "plant/CAB-1/K1:Up +24 V"
    ));
    // Each Belden screen is landed at the cabinet end on the bond stud, and
    // its far end is at that potential with nothing else on it.
    assert!(connected(
        &before,
        "plant/W-FIELD-1/W1/S:b",
        "plant/W-FIELD-1/SHIELD-BOND:PE"
    ));
    assert_eq!(before.derived.mates.len(), 3);
    assert_eq!(mates(&before.design).unwrap(), before.derived.mates);

    let added = built(&source, &[("second_probe", json!(true))]);
    assert!(connected(&added, "plant/TT-102:1", "plant/CAB-1/K2:5"));
    assert!(connected(&added, "plant/TT-102:2", "plant/CAB-1/K2:6"));
    let original_rtd = before
        .derived
        .nodes
        .iter()
        .find(|n| n.ports.contains(&"plant/TT-101:1".into()))
        .unwrap();
    assert!(added
        .derived
        .nodes
        .iter()
        .any(|n| n.ports == original_rtd.ports));

    let revised = built(
        &source,
        &[
            ("include_position", json!(false)),
            ("CAB-1.vent_channel", json!(3)),
            ("W-FIELD-1.longer", json!(true)),
            ("larger_tank", json!(true)),
        ],
    );
    assert!(revised.design.instance("plant/ZS-201").is_none());
    assert!(!revised
        .design
        .instances
        .iter()
        .any(|i| i.path.starts_with("plant/W106")));
    assert!(connected(&revised, "plant/VV-202:A1", "plant/CAB-1/K4:2"));
    assert!(!connected(&revised, "plant/VV-202:A1", "plant/CAB-1/K4:5"));
    assert_ne!(pf_cli::bom(&before), pf_cli::bom(&revised));
    let cable = revised.design.instance("plant/W-FIELD-1/W1").unwrap();
    assert_eq!(cable.attributes["length"]["value"], 6500);
    let assembly: Assembly = pf_assemblies::aspect(
        revised.design.instance("plant/W-FIELD-1").unwrap(),
        "assembly",
    )
    .unwrap()
    .unwrap();
    assert_eq!(assembly.kind, pf_assemblies::AssemblyKind::Harness);
}
