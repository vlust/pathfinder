use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use pf_graph::Design;

struct Output(PathBuf);

impl Output {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!(
                "pf-cli-test-{}-{}",
                std::process::id(),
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
fn demo_build_writes_matching_json_and_self_contained_html() {
    let out = Output::new();
    let result = Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(["build", "--demo", "-o"])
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
    assert_eq!(design.instances.len(), 1);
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
    assert!(html.contains("JSON.parse(document.getElementById(\"design\").textContent)"));
}

#[test]
fn html_cannot_be_terminated_by_authored_data() {
    let mut design: Design =
        serde_json::from_str(include_str!("../../../tests/fixtures/demo.json")).unwrap();
    let payload = "</script><script>alert('injected')</script>&\u{2028}__PF_APP_JS__";
    design.instances[0].tag = Some(payload.into());
    let html = pf_cli::render_html(&design).unwrap();
    assert!(!html.contains("<script>alert"));
    assert_eq!(html.matches("</script>").count(), 2);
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
    assert!(String::from_utf8_lossy(&help.stdout).contains("--demo"));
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
    assert_eq!(graph.faces.len(), 2);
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
    fs::write(&source, "a = Net()\nb = Line()\nsegment(a, b)\n").unwrap();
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
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/stand-1/plant.star")
}

fn cli(args: &[&str], source: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_pf"))
        .args(args)
        .arg(source)
        .output()
        .unwrap()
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
    assert_eq!(before.instances.len(), 60);
    assert_eq!(before.faces.len(), 2);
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
            .any(|i| i.path == format!("plant/{name}/W")));
    }
    let delta = pf_graph::diff(&before, &after);
    assert!(delta.instances.removed.is_empty());
    assert!(delta.ports.removed.is_empty());
    for path in [
        "plant/TT-102/TT",
        "plant/W105/W",
        "plant/CAB-1/X1-rtd2_p",
        "plant/JB-1/X2-rtd2_n",
    ] {
        assert!(delta.instances.added.contains(&path.into()), "{path}");
    }
    assert!(delta
        .ports
        .added
        .contains(&"plant/CAB-1/A_RTD:ch2.p".into()));
    for pole in ["p", "n"] {
        let port = format!("plant/CAB-1/A_RTD:ch1.{pole}");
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
        .find(|n| n.ports.contains(&"plant/TT-102/TT:1".into()))
        .unwrap();
    assert!(added.ports.contains(&"plant/CAB-1/A_RTD:ch2.p".into()));
    assert_eq!(added.ports.len(), 18);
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
    let errors = project.0.join("errors.log");
    let watcher = Watcher(
        Command::new(env!("CARGO_BIN_EXE_pf"))
            .arg("watch")
            .arg(&root)
            .arg("-o")
            .arg(&output)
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
    fs::write(&child, "segment(Net(), Line())\n").unwrap();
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
    drop(watcher);
}
