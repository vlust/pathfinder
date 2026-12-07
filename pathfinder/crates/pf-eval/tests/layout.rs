//! A sheet and its layout sheet: the schematic makes the parts and the nets,
//! and `<sheet>.layout.star` beside it says how it is built, in its scope.
use pf_eval::{evaluate, EvalError, Evaluation};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Project(PathBuf);
impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!(
            "pf-layout-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let project = Self(root);
        for (path, source) in files {
            let path = project.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, source).unwrap();
        }
        project
    }
    fn build(&self, sheet: &str) -> Result<Evaluation, EvalError> {
        evaluate(&self.0.join(sheet))
    }
    fn design(&self) -> Evaluation {
        self.build("plant.star")
            .unwrap_or_else(|error| panic!("{error}"))
    }
    /// The error building `plant.star` stops with, checked to say
    /// `expected` and to stand at `at`, a file and line.
    fn fails(&self, expected: &str, at: &str) -> EvalError {
        let error = self.build("plant.star").unwrap_err();
        assert!(
            error.diagnostic.message.contains(expected),
            "expected {expected:?} in: {error}"
        );
        assert!(
            error.diagnostic.at.contains(at),
            "expected the error at {at}, not {}",
            error.diagnostic.at
        );
        error
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

/// A cabinet of two terminals on one net, and the plant that fits it.
const PLANT: &str = r#""""A plant."""
Cab = Module("cabinet.star")
Cab(name = "CAB-1")
"#;
const CABINET: &str = r#""""A cabinet."""
supply = Net()
x1 = Component("X1", ports = {"1": supply, "2": None})
x2 = Component("X2", ports = {"1": supply})
spares = [x1, x2]
"#;

#[test]
fn a_layout_sheet_states_how_its_schematic_is_built_in_its_scope() {
    let project = Project::new(&[
        ("plant.star", PLANT),
        ("cabinet.star", CABINET),
        (
            "cabinet.layout.star",
            r#""""CAB-1 as built."""
load("@pf/layout.star", "Panel", "Rail", "Row")

Panel(Rail(Row(x1, x2)))
Cabinet(name = "CAB-1")
"#,
        ),
    ]);
    let design = project.design();
    let cab = design.instance("plant/CAB-1").unwrap();
    assert_eq!(cab.aspects["assembly"]["kind"], "cabinet");
    let panel = &cab.aspects["requirements"][0];
    assert_eq!(panel["check"], "panel");
    assert_eq!(
        panel["at"],
        serde_json::json!(["plant/CAB-1/X1", "plant/CAB-1/X2"])
    );
    assert_eq!(
        design.layouts["cabinet.star"],
        project.0.join("cabinet.layout.star")
    );
}

#[test]
fn a_layout_sheet_is_evaluated_once_for_each_instance_of_its_schematic() {
    let project = Project::new(&[
        (
            "plant.star",
            r#""""A plant."""
Cab = Module("cabinet.star")
Cab(name = "CAB-1", unit = "CAB-1")
Cab(name = "CAB-2", unit = "CAB-2")
"#,
        ),
        (
            "cabinet.star",
            r#""""A cabinet."""
unit = config(str)
x1 = Component("X1", ports = {"1": None})
"#,
        ),
        ("cabinet.layout.star", "Cabinet(name = unit)\n"),
    ]);
    let design = project.design();
    for unit in ["CAB-1", "CAB-2"] {
        let cab = design.instance(&format!("plant/{unit}")).unwrap();
        assert_eq!(cab.aspects["assembly"]["name"], unit);
    }
}

#[test]
fn the_schematic_s_names_are_read_only_in_its_layout_sheet() {
    let project = Project::new(&[
        ("plant.star", PLANT),
        ("cabinet.star", CABINET),
        ("cabinet.layout.star", "\nspares.append(x1)\n"),
    ]);
    project.fails("Immutable", "cabinet.layout.star:2");
}

#[test]
fn a_layout_sheet_binds_no_name_its_schematic_binds() {
    let project = Project::new(&[
        ("plant.star", PLANT),
        ("cabinet.star", CABINET),
        (
            "cabinet.layout.star",
            "load(\"@pf/layout.star\", \"Row\")\nrow = Row(x1)\n\nx2 = x1\n",
        ),
    ]);
    project.fails("x2 is cabinet.star's (bound at", "cabinet.layout.star:4");
}

#[test]
fn a_layout_sheet_needs_its_schematic() {
    let project = Project::new(&[
        ("plant.star", PLANT),
        ("cabinet.star", CABINET),
        ("cabnet.layout.star", "Cabinet(name = \"CAB-1\")\n"),
    ]);
    project.fails(
        "cabnet.layout.star is the layout sheet of cabnet.star, and there is no cabnet.star",
        "cabnet.layout.star:1",
    );
}

#[test]
fn a_layout_sheet_is_no_sheet_of_its_own() {
    let project = Project::new(&[
        ("cabinet.star", CABINET),
        ("cabinet.layout.star", "Cabinet(name = \"CAB-1\")\n"),
    ]);
    let built = project.build("cabinet.layout.star").unwrap_err();
    assert!(
        (built.diagnostic.message)
            .contains("is a layout sheet: it is evaluated with its schematic, cabinet.star"),
        "{built}"
    );
    for (plant, at) in [
        ("Cab = Module(\"cabinet.layout.star\")\n", "plant.star:1"),
        ("load(\"cabinet.layout.star\", \"x\")\n", "plant.star:1"),
    ] {
        let project = Project::new(&[
            ("plant.star", plant),
            ("cabinet.star", CABINET),
            ("cabinet.layout.star", "Cabinet(name = \"CAB-1\")\n"),
        ]);
        project.fails("is a layout sheet", at);
    }
}

#[test]
fn a_layout_sheet_makes_no_net_and_puts_no_port_on_one() {
    let refused = [
        ("Net()", "a net is made in the schematic, cabinet.star"),
        ("Supply()", "a net is made in the schematic, cabinet.star"),
        (
            "net(Net, \"N\")",
            "a net is made in the schematic, cabinet.star",
        ),
        ("io(Net)", "io is declared in the schematic, cabinet.star"),
        (
            "config(int, default = 1)",
            "config is declared in the schematic, cabinet.star",
        ),
        (
            "Module(\"plant.star\")",
            "Module is the schematic's, cabinet.star",
        ),
        (
            "interface(p = Net)",
            "an interface is defined in the schematic, cabinet.star",
        ),
        (
            "Pair()",
            "an interface instance is made in the schematic, cabinet.star",
        ),
        (
            "Pair(p = supply, n = supply)",
            "an interface instance is made in the schematic",
        ),
        (
            "Component(\"X9\", ports = {\"1\": None})",
            "X9 has ports: a part with ports is made in the schematic, cabinet.star",
        ),
        (
            "Presentation(kind = \"cabinet\")",
            "Presentation is the schematic's, cabinet.star",
        ),
        (
            "Function(\"supply\", x1)",
            "Function is the schematic's, cabinet.star",
        ),
        (
            "Sub(name = \"M1\")",
            "a module is made in the schematic, cabinet.star",
        ),
    ];
    for (call, expected) in refused {
        let project = Project::new(&[
            ("plant.star", PLANT),
            (
                "cabinet.star",
                &format!(
                    "{CABINET}Supply = net(Net, netclass = \"dc24v\")\nPair = interface(p = Net, n = Net)\nSub = Module(\"sub.star\")\n"
                ),
            ),
            ("sub.star", "x = Component(\"X\", ports = {\"1\": None})\n"),
            ("cabinet.layout.star", &format!("\"\"\"How CAB-1 is built.\"\"\"\n{call}\n")),
        ]);
        project.fails(expected, "cabinet.layout.star:2");
    }
}
