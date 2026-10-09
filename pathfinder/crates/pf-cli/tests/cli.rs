use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use pf_graph::Design;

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

#[test]
fn stand_build_writes_matching_json_and_self_contained_html() {
    let out = Output::new();
    let result = Command::new(env!("CARGO_BIN_EXE_pf"))
        .arg("build")
        .arg(stand())
        .arg("-o")
        .arg(&out.0)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let design: Design =
        serde_json::from_slice(&fs::read(out.0.join("design.json")).unwrap()).unwrap();
    assert_eq!(design.instances.len(), 59);
    design.validate().unwrap();
    let html = fs::read_to_string(out.0.join("index.html")).unwrap();
    let data = html
        .split("id=\"design\">")
        .nth(1)
        .unwrap()
        .split("</script>")
        .next()
        .unwrap();
    assert_eq!(serde_json::from_str::<Design>(data).unwrap(), design);
    assert!(!html.contains("__PF_"));
    assert!(!html.contains("<script src="));
    assert!(html.contains("id=\"canvas\""));
}

#[test]
fn html_cannot_be_terminated_by_authored_data() {
    let mut design: Design =
        serde_json::from_str(include_str!("../../../tests/fixtures/stand-1.json")).unwrap();
    // The template's own script count is the baseline; authored data must not add one.
    let expected = pf_cli::render_html(&design)
        .unwrap()
        .matches("</script>")
        .count();
    let payload = "</script><script>alert('injected')</script>&\u{2028}__PF_APP_JS__";
    design.instances[0].tag = Some(payload.into());
    let html = pf_cli::render_html(&design).unwrap();
    assert!(!html.contains("<script>alert"));
    assert_eq!(html.matches("</script>").count(), expected);
    let data = html
        .split("id=\"design\">")
        .nth(1)
        .unwrap()
        .split("</script>")
        .next()
        .unwrap();
    assert_eq!(serde_json::from_str::<Design>(data).unwrap(), design);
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
    let conflict = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["build", "plant.star", "--demo"])
        .output()
        .unwrap();
    assert!(!conflict.status.success());
}

#[test]
fn missing_source_fails_without_writing_artifacts() {
    let out = Output::new();
    let result = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["build", "plant.star", "-o"])
        .arg(&out.0)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("cannot read source"));
    assert!(!out.0.exists());
}

#[test]
fn starlark_build_writes_the_evaluated_graph_and_viewer() {
    let out = Output::new();
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/parts/SolenoidValve.star");
    let result = Command::new(env!("CARGO_BIN_EXE_pf"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(&out.0)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let graph: Design =
        serde_json::from_slice(&fs::read(out.0.join("design.json")).unwrap()).unwrap();
    assert_eq!(graph.ports.len(), 4);
    assert_eq!(graph.nodes.len(), 4);
    let html = fs::read_to_string(out.0.join("index.html")).unwrap();
    let data = html
        .split("id=\"design\">")
        .nth(1)
        .unwrap()
        .split("</script>")
        .next()
        .unwrap();
    assert_eq!(serde_json::from_str::<Design>(data).unwrap(), graph);
    assert!(html.contains("id=\"components\""));
}

#[test]
fn multi_file_plant_build_includes_assemblies_and_mated_faces() {
    let out = Output::new();
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/modules/plant.star");
    let result = Command::new(env!("CARGO_BIN_EXE_pf"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(&out.0)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let graph: Design =
        serde_json::from_slice(&fs::read(out.0.join("design.json")).unwrap()).unwrap();
    assert_eq!(graph.mates().len(), 2);
    assert_eq!(
        graph
            .instances
            .iter()
            .filter(|i| i.assembly.is_some())
            .count(),
        4
    );
    let node = graph
        .nodes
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
        "a = Net()\nb = Line()\nComponent('X', pins = {'a': a, 'b': b}, links = [link('a', 'b')])\n",
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_pf"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(&out.0)
        .output()
        .unwrap();
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("broken.star:3:"), "{stderr}");
    assert!(stderr.contains("different domains"));
    assert_eq!(
        fs::read_to_string(out.0.join("design.json")).unwrap(),
        "previous graph"
    );
    assert_eq!(
        fs::read_to_string(out.0.join("index.html")).unwrap(),
        "previous viewer"
    );
}

fn stand() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples/stand-1-configurable/plant.star")
}

fn cli(args: &[&str], source: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(args)
        .arg(source)
        .output()
        .unwrap()
}

#[test]
fn explicit_and_configurable_stands_preserve_physical_connectivity() {
    let explicit =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/stand-1/plant.star");
    let explicit = pf_eval::evaluate(&explicit).unwrap();
    let configurable = pf_eval::evaluate(&stand()).unwrap();

    let port_ids = |design: &Design| {
        let mut ids: Vec<_> = design.ports.iter().map(|port| port.id.clone()).collect();
        ids.sort();
        ids
    };
    assert_eq!(port_ids(&explicit), port_ids(&configurable));

    // Authored interface names may change net IDs. Connected physical port
    // membership is the stable electrical behavior consumers rely on.
    let groups = |design: &Design| {
        let mut groups: Vec<_> = design
            .nodes
            .iter()
            .map(|node| {
                let mut ports = node.ports.clone();
                ports.sort();
                ports
            })
            .collect();
        groups.sort();
        groups
    };
    assert_eq!(groups(&explicit), groups(&configurable));
    assert_eq!(pf_cli::bom(&explicit), pf_cli::bom(&configurable));
}

#[test]
fn harness_findings_match_for_source_and_saved_graph_inputs() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/harnessing/plant.star");
    let out = Output::new();
    let built = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["build", source.to_str().unwrap(), "-o"])
        .arg(&out.0)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );

    let from_source = cli(&["findings"], &source);
    let from_json = cli(&["findings"], &out.0.join("design.json"));
    assert!(from_source.status.success());
    assert!(
        from_json.status.success(),
        "{}",
        String::from_utf8_lossy(&from_json.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&from_source.stdout).unwrap(),
        serde_json::from_slice::<serde_json::Value>(&from_json.stdout).unwrap()
    );
}

#[test]
fn stand_probe_count_expands_hardware_and_preserves_existing_connections() {
    let before = pf_eval::evaluate(&stand()).unwrap();
    let after = pf_eval::evaluate_with_options(
        &stand(),
        &pf_eval::EvaluateOptions {
            config: [("n_probes".into(), serde_json::json!(2))].into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(before.instances.len(), 59);
    assert_eq!(before.mates().len(), 1);
    assert_eq!(
        before
            .instances
            .iter()
            .filter(|i| i.assembly.is_some())
            .count(),
        4
    );
    for name in ["W101", "W102", "W103", "W104"] {
        assert!(before
            .instances
            .iter()
            .any(|i| i.path == format!("plant/{name}")));
    }
    let delta = pf_graph::diff(&before, &after);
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
    assert!(delta.ports.added.contains(&"plant/CAB-1/A_RTD:3".into()));
    for pin in ["1", "2"] {
        let port = format!("plant/CAB-1/A_RTD:{pin}");
        let old = before
            .nodes
            .iter()
            .find(|n| n.ports.contains(&port))
            .unwrap();
        let new = after
            .nodes
            .iter()
            .find(|n| n.ports.contains(&port))
            .unwrap();
        assert_eq!(old, new);
    }
    let added = after
        .nodes
        .iter()
        .find(|n| n.ports.contains(&"plant/TT-102:1".into()))
        .unwrap();
    assert!(added.ports.contains(&"plant/CAB-1/A_RTD:3".into()));
    assert_eq!(added.ports.len(), 16);
    // The fill valve has no unconditional path between inlet and outlet.
    let inlet = before
        .nodes
        .iter()
        .find(|n| n.ports.contains(&"plant/FV-201:a".into()))
        .unwrap();
    assert!(inlet.ports.contains(&"plant/PR-100:outlet".into()));
    assert!(!inlet.ports.contains(&"plant/FV-201:b".into()));
    assert_eq!(
        after,
        pf_eval::evaluate_with_options(
            &stand(),
            &pf_eval::EvaluateOptions {
                config: [("n_probes".into(), serde_json::json!(2))].into(),
                ..Default::default()
            }
        )
        .unwrap()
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
    let graph = pf_eval::evaluate(&stand()).unwrap();
    for (label, domain) in [
        ("electrical", pf_graph::Domain::Electrical),
        ("fluidic", pf_graph::Domain::Fluidic),
    ] {
        let result = cli(&["netlist", "--domain", label], &stand());
        assert!(result.status.success());
        let nodes: Vec<pf_graph::Node> = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(
            nodes,
            graph
                .nodes
                .iter()
                .filter(|n| n.domain == domain)
                .cloned()
                .collect::<Vec<_>>()
        );
    }
    let result = cli(&["bom"], &stand());
    assert!(result.status.success());
    let bom: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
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
            .instances
            .iter()
            .filter(|i| i.part.is_some())
            .map(|i| i.path.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn json_inputs_rederive_nodes_and_fail_on_diagnostics_or_invalid_references() {
    let out = Output::new();
    fs::create_dir_all(&out.0).unwrap();
    let path = out.0.join("design.json");
    let mut graph = pf_eval::evaluate(&stand()).unwrap();
    graph.nodes.clear();
    fs::write(&path, serde_json::to_vec(&graph).unwrap()).unwrap();
    let result = cli(&["netlist"], &path);
    assert!(result.status.success());
    let nodes: Vec<pf_graph::Node> = serde_json::from_slice(&result.stdout).unwrap();
    assert!(!nodes.is_empty());
    assert!(!cli(&["check", "--config", "n_probes=2"], &path)
        .status
        .success());
    graph.diagnostics.push(pf_graph::Diagnostic {
        level: pf_graph::Level::Warning,
        at: "fixture".into(),
        message: "example warning".into(),
    });
    fs::write(&path, serde_json::to_vec(&graph).unwrap()).unwrap();
    let warning = cli(&["check"], &path);
    assert!(warning.status.success());
    assert!(String::from_utf8_lossy(&warning.stderr).contains("example warning"));
    graph.diagnostics[0].level = pf_graph::Level::Error;
    fs::write(&path, serde_json::to_vec(&graph).unwrap()).unwrap();
    assert!(!cli(&["check"], &path).status.success());
    graph.diagnostics.clear();
    graph.ports[0].net = "missing".into();
    fs::write(&path, serde_json::to_vec(&graph).unwrap()).unwrap();
    assert!(!cli(&["bom"], &path).status.success());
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
        serde_json::to_vec(&baseline).unwrap(),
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
        "Component('X', pins = {'a': Net(), 'b': Line()}, links = [link('a', 'b')])\n",
    )
    .unwrap();
    wait_until(|| {
        fs::read_to_string(&errors)
            .unwrap()
            .contains("different domains")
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
    let previous = html
        .split("id=\"previous\">")
        .nth(1)
        .unwrap()
        .split("</script>")
        .next()
        .unwrap();
    assert_eq!(serde_json::from_str::<Design>(previous).unwrap(), baseline);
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
    assert!(served.instances.iter().any(|i| i.path == "plant/first"));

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

    let status = || -> serde_json::Value {
        let (_, body) = request(&address, "/build-status.json");
        serde_json::from_slice(&body).unwrap()
    };
    assert_eq!(status()["state"], "ready");
    fs::write(&root, "not valid Starlark !!!").unwrap();
    wait_until(|| status()["state"] == "failed");
    assert!(status()["error"].as_str().is_some_and(|s| !s.is_empty()));
    let (_, body) = request(&address, "/design.json");
    let stale: Design = serde_json::from_slice(&body).unwrap();
    assert!(stale.instances.iter().any(|i| i.path == "plant/first"));

    fs::write(&root, "Component('second')\n").unwrap();
    wait_until(|| {
        let (_, body) = request(&address, "/design.json");
        serde_json::from_slice::<Design>(&body)
            .is_ok_and(|design| design.instances.iter().any(|i| i.path == "plant/second"))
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
    let actual = pf_eval::evaluate(&stand()).unwrap();
    // After reviewing an intended graph change, regenerate the golden with
    // PF_UPDATE_GOLDEN=1 and review its diff like any other source change.
    // The saved golden also carries the derived boundary read model, which the
    // viewer's tests read; loading ignores it, so the comparison below does too.
    if std::env::var_os("PF_UPDATE_GOLDEN").is_some() {
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/stand-1.json");
        let mut saved = actual.clone();
        saved.derive_boundaries().unwrap();
        saved.derive_read();
        fs::write(path, serde_json::to_string_pretty(&saved).unwrap() + "\n").unwrap();
    }
    let golden: Design =
        serde_json::from_str(include_str!("../../../tests/fixtures/stand-1.json")).unwrap();
    assert_eq!(
        actual, golden,
        "review the graph delta before updating tests/fixtures/stand-1.json"
    );
}

#[test]
fn against_reads_baseline_before_overwriting_and_preserves_output_on_bad_baseline() {
    let out = Output::new();
    let invoke = |extra: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .arg("build")
            .arg(stand())
            .arg("-o")
            .arg(&out.0)
            .args(extra)
            .output()
            .unwrap()
    };
    assert!(invoke(&[]).status.success());
    let baseline_path = out.0.join("design.json");
    let baseline: Design = serde_json::from_slice(&fs::read(&baseline_path).unwrap()).unwrap();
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
    assert!(String::from_utf8_lossy(&result.stdout).contains("diff: +8"));
    let html = fs::read_to_string(out.0.join("index.html")).unwrap();
    let old = html
        .split("id=\"previous\">")
        .nth(1)
        .unwrap()
        .split("</script>")
        .next()
        .unwrap();
    assert_eq!(serde_json::from_str::<Design>(old).unwrap(), baseline);
    let current: Design = serde_json::from_slice(&fs::read(&baseline_path).unwrap()).unwrap();
    assert_eq!(current.instances.len(), 67);
    // Inlining a second authored payload cannot terminate scripts or expand tokens.
    let expected = pf_cli::render_html_against(&current, Some(&baseline))
        .unwrap()
        .matches("</script>")
        .count();
    let mut hostile = baseline.clone();
    hostile.instances[0].tag = Some("</script><script>alert(1)</script>__PF_DESIGN_JSON__".into());
    let safe = pf_cli::render_html_against(&current, Some(&hostile)).unwrap();
    assert_eq!(safe.matches("</script>").count(), expected);
    let old = safe
        .split("id=\"previous\">")
        .nth(1)
        .unwrap()
        .split("</script>")
        .next()
        .unwrap();
    assert_eq!(serde_json::from_str::<Design>(old).unwrap(), hostile);
    assert!(
        !invoke(&["--against", out.0.join("missing.json").to_str().unwrap()])
            .status
            .success()
    );
    assert_eq!(fs::read_to_string(out.0.join("index.html")).unwrap(), html);
    assert_eq!(
        serde_json::from_slice::<Design>(&fs::read(&baseline_path).unwrap()).unwrap(),
        current
    );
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
    let graph = pf_eval::evaluate(&stand()).unwrap();
    let output = cli(&["connections"], &stand());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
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
    let core = report["conductors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["component"] == "plant/W-FIELD-1/W1" && row["attributes"]["core"] == "3")
        .unwrap();
    // Each end is the one port the core reaches, not a list of candidates.
    assert_eq!(core["role"], "conductor");
    assert_eq!(core["a"]["pin"], "A.3");
    assert_eq!(core["b"]["pin"], "B.3");
    assert_eq!(core["attributes"]["circuit"], "fill_out");
    assert_eq!(core["attributes"]["colour"], "GN");
    let branch = pf_eval::evaluate_source("plant.star", "n = Net(\"supply\")\nComponent(\"X\", pins = {\"1\": n})\nComponent(\"Y\", pins = {\"1\": n})\nComponent(\"Z\", pins = {\"1\": n})").unwrap();
    let report = pf_cli::connections(&branch);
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
    let positions = serde_json::json!({"loop_p":"3", "loop_n":"2", "fill_out":"1", "fill_ret":"4", "vent_out":"5", "vent_ret":"6", "rtd1_p":"7", "rtd1_n":"8"});
    let graph = pf_eval::evaluate_with_options(
        &stand(),
        &pf_eval::EvaluateOptions {
            config: [("CAB-1.positions".into(), positions.clone())].into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        graph
            .ports
            .iter()
            .find(|p| p.id == "plant/CAB-1/X1/1:a")
            .unwrap()
            .net,
        "plant/CAB-1/net:back.fill_out"
    );
    assert_eq!(
        graph
            .ports
            .iter()
            .find(|p| p.id == "plant/CAB-1/X10:back.3")
            .unwrap()
            .net,
        "plant/CAB-1/net:back.fill_out"
    );
    let mut positions = positions;
    positions["fill_out"] = serde_json::json!("10");
    let mut options = pf_eval::EvaluateOptions {
        config: [("CAB-1.positions".into(), positions)].into(),
        ..Default::default()
    };
    assert!(pf_eval::evaluate_with_options(&stand(), &options)
        .unwrap_err()
        .to_string()
        .contains("outside strip capacity"));
    options
        .config
        .insert("CAB-1.n_terminals".into(), serde_json::json!(10));
    let graph = pf_eval::evaluate_with_options(&stand(), &options).unwrap();
    for spare in ["1", "9"] {
        let a = format!("plant/CAB-1/X1/{spare}:a");
        let b = format!("plant/CAB-1/X1/{spare}:b");
        let node = graph.nodes.iter().find(|n| n.ports.contains(&a)).unwrap();
        assert_eq!(
            node.ports,
            [a, b],
            "spare terminals retain physical continuity"
        );
    }
}

#[test]
fn harness_exports_keep_cable_cut_lengths_separate_from_core_and_drain_lengths() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/harnessing/plant.star");
    let graph = pf_eval::evaluate(&source).unwrap();
    let cuts = pf_cli::cutlist(&graph);
    let rows = cuts.as_array().unwrap();
    assert_eq!(rows.len(), 16); // two cables, thirteen loose wires, one sleeve
    let row = |path: &str| {
        rows.iter()
            .find(|row| row["instance"] == path)
            .unwrap_or_else(|| panic!("no cut for {path}"))
    };
    let cable = row("plant/DATA-LINK/W1");
    assert_eq!(
        cable["length"],
        serde_json::json!({"value":2500,"unit":"mm"})
    );
    assert!(cable["route"].is_null(), "nobody routed DATA-LINK");
    // A cut is what someone orders and a route is what the harness has to
    // cross. Both are reported, and neither is derived from the other: W5 is
    // cut short of its own run, and the cut list says both numbers plainly.
    let short = row("plant/SPLIT-HARNESS/W5");
    assert_eq!(
        short["length"],
        serde_json::json!({"value":900,"unit":"mm"})
    );
    assert_eq!(
        short["route"],
        serde_json::json!({"assembly": "plant/SPLIT-HARNESS", "sections": ["S1", "S3"],
            "length": {"value": 1100.0, "unit": "mm"}})
    );
    assert!(
        row("plant/SPLIT-HARNESS/W6")["route"].is_null(),
        "hardware no section carries has no route to report"
    );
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
    assert_eq!(
        red["total_length"],
        serde_json::json!({"value":1200.0,"unit":"mm"})
    );
    let connections = pf_cli::connections(&graph);
    let kinds: Vec<_> = connections["conductors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"shield"));
    assert!(kinds.contains(&"drain"));
    let output = cli(&["cutlist"], &source);
    assert!(output.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap(),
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
                    instance.part.as_ref().is_some_and(|part| {
                        part.attrs.get("kind") == Some(&serde_json::json!(kind))
                    })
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
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/harnessing/plant.star");
    let output = cli(&["check"], &source);
    assert!(output.status.success(), "an incomplete design still builds");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("checks failed"), "{text}");
    assert!(text.contains("insufficient"), "{text}");
    // The wrong key is refused even though the contact counts and genders line up.
    assert!(
        text.contains("demo-4/plug/B does not state that it mates with"),
        "{text}"
    );
    // Gauge alone does not clear a contact.
    assert!(
        text.contains("the conductor states no insulation diameter"),
        "{text}"
    );

    // The stand states no mating interfaces at all. That is not a pass.
    let stand = cli(&["check"], &stand());
    let text = String::from_utf8(stand.stdout).unwrap();
    assert!(
        text.contains("not validated: specifications are missing"),
        "{text}"
    );
    assert!(!text.contains("all applicable checks passed"), "{text}");

    let findings = cli(&["findings"], &source);
    let rows: serde_json::Value = serde_json::from_slice(&findings.stdout).unwrap();
    assert!(rows
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["outcome"] == "not-applicable"));
}

#[test]
fn source_and_saved_graph_rebuild_the_same_harness_findings() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/harnessing/plant.star");
    let mut design = pf_eval::evaluate(&source).unwrap();
    assert!(
        design
            .findings
            .iter()
            .all(|f| !f.check.starts_with("route-")),
        "the standalone evaluator does not depend on harness analysis"
    );
    let expected = cli(&["findings"], &source);
    assert!(expected.status.success());
    let expected: serde_json::Value = serde_json::from_slice(&expected.stdout).unwrap();
    assert!(expected
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["check"] == "route-length"));

    // Serialized derived findings are untrusted; stale records must be replaced.
    design.findings = vec![pf_graph::Finding {
        id: "route-length:stale".into(),
        check: "route-length".into(),
        outcome: pf_graph::Outcome::Pass,
        at: vec![],
        message: "stale finding".into(),
        subjects: vec![],
        coverage: vec![],
        domains: vec![],
    }];
    let temp = Output::new();
    fs::create_dir_all(&temp.0).unwrap();
    let saved = temp.0.join("design.json");
    fs::write(&saved, serde_json::to_vec(&design).unwrap()).unwrap();
    let actual = cli(&["findings"], &saved);
    assert!(
        actual.status.success(),
        "{}",
        String::from_utf8_lossy(&actual.stderr)
    );
    let actual: serde_json::Value = serde_json::from_slice(&actual.stdout).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn showcase_routes_field_circuits_and_preserves_spares_across_revisions() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples/stand-showcase/plant.star");
    let before = pf_eval::evaluate(&source).unwrap();
    let connected = |design: &Design, a: &str, b: &str| {
        design
            .nodes
            .iter()
            .any(|n| n.ports.iter().any(|p| p == a) && n.ports.iter().any(|p| p == b))
    };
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
    assert!(!connected(
        &before,
        "plant/CAB-1/X1.F1:1",
        "plant/CAB-1/X1.F1:2"
    ));
    assert!(before
        .findings
        .iter()
        .all(|f| f.outcome != pf_graph::Outcome::Fail));
    assert_eq!(before.mates().len(), 3);

    let added = pf_eval::evaluate_with_options(
        &source,
        &pf_eval::EvaluateOptions {
            config: [("second_probe".into(), serde_json::json!(true))].into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(connected(&added, "plant/TT-102:1", "plant/CAB-1/K2:5"));
    assert!(connected(&added, "plant/TT-102:2", "plant/CAB-1/K2:6"));
    let original_rtd = before
        .nodes
        .iter()
        .find(|n| n.ports.contains(&"plant/TT-101:1".into()))
        .unwrap();
    assert!(added.nodes.iter().any(|n| n.ports == original_rtd.ports));

    let revised = pf_eval::evaluate_with_options(
        &source,
        &pf_eval::EvaluateOptions {
            config: [
                ("include_position".into(), serde_json::json!(false)),
                ("CAB-1.vent_channel".into(), serde_json::json!(3)),
                ("W-FIELD-1.longer".into(), serde_json::json!(true)),
                ("larger_tank".into(), serde_json::json!(true)),
            ]
            .into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!revised.instances.iter().any(|i| i.path == "plant/ZS-201"));
    assert!(!revised
        .instances
        .iter()
        .any(|i| i.path.starts_with("plant/W106")));
    assert!(connected(&revised, "plant/VV-202:A1", "plant/CAB-1/K4:2"));
    assert!(!connected(&revised, "plant/VV-202:A1", "plant/CAB-1/K4:5"));
    assert!(revised
        .findings
        .iter()
        .all(|f| f.outcome != pf_graph::Outcome::Fail));
    assert_ne!(pf_cli::bom(&before), pf_cli::bom(&revised));
}

#[test]
fn an_overlay_merges_before_derivation_and_records_its_source() {
    let out = Output::new();
    fs::create_dir_all(&out.0).unwrap();
    let overlay = out.0.join("bench.json");
    fs::write(
        &overlay,
        r#"{"source": "bench measurement", "instances": {"W-FIELD-1/W1": {"attributes": {"length": {"value": 17500, "unit": "mm"}}}}}"#,
    )
    .unwrap();
    let build = |name: &str| {
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .arg("build")
            .arg(stand())
            .arg("--overlay")
            .arg(&overlay)
            .arg("-o")
            .arg(out.0.join(name))
            .output()
            .unwrap()
    };
    let result = build("site");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let design: Design =
        serde_json::from_slice(&fs::read(out.0.join("site/design.json")).unwrap()).unwrap();
    let cable = design
        .instances
        .iter()
        .find(|i| i.path == "plant/W-FIELD-1/W1")
        .unwrap();
    assert_eq!(cable.attributes["length"]["value"], 17500);
    assert_eq!(
        cable.provenance["attributes.length"].by,
        "bench measurement"
    );
    fs::write(
        &overlay,
        r#"{"instances": {"NOWHERE": {"attributes": {"x": 1}}}}"#,
    )
    .unwrap();
    let result = build("bad");
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("overlay instance"));
}
