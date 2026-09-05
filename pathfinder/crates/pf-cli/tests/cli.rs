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
