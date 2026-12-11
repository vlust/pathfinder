//! The tree of types as a build reads it: a generic placed where no part
//! is chosen yet, and a module choosing from a library's series.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("pf-tree-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, files);
    root
}

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, source) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
}

fn load(root: &Path) -> Result<pf_build::Built, String> {
    pf_build::load(&root.join("plant.star"), BTreeMap::new(), &[]).map_err(|e| e.to_string())
}

/// Every type is placed by calling it, one with no ports too: its line is
/// on the bill marked not chosen, and one finding says so, once.
#[test]
fn a_generic_with_no_ports_is_placed_billed_not_chosen_and_said_once() {
    let root = project(
        "generic",
        &[
            ("pathfinder.json", "{}"),
            (
                "plant.star",
                "load(\"@pf/generics.star\", \"CONTACTOR\", \"Contactor3\")\n\
                 CONTACTOR(\"K0\")\nContactor3(\"K1\")\n",
            ),
        ],
    );
    let built = load(&root).unwrap_or_else(|e| panic!("{e}"));
    let bill = pf_build::bom(&built);
    let items: Vec<&serde_json::Value> = (bill.as_array().unwrap().iter())
        .flat_map(|assembly| assembly["items"].as_array().unwrap())
        .collect();
    let k0 = (items.iter())
        .find(|item| item["instances"] == serde_json::json!(["plant/K0"]))
        .unwrap_or_else(|| panic!("{bill:#}"));
    assert_eq!(k0["chosen"], false);
    assert_eq!(k0["part"]["kind"], "contactor");
    let said: Vec<&str> = (built.derived.findings.iter())
        .filter(|f| f.check == "chosen" && f.subjects == ["plant/K0"])
        .map(|f| f.message.as_str())
        .collect();
    assert_eq!(
        said,
        ["plant/K0 is a contactor, its part not chosen: put a library's part under pf.Contactor in its place"]
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// A part delivered with another, such as the leads a connector comes
/// with, names no part number and is chosen all the same: it is ordered
/// with that part, and nothing is left to put in its place.
#[test]
fn a_part_delivered_with_another_is_chosen() {
    let root = project(
        "included",
        &[
            ("pathfinder.json", "{}"),
            (
                "plant.star",
                "load(\"@pf/components.star\", \"ComponentType\")\n\
                 load(\"@pf/generics.star\", \"CABLE\")\n\
                 Leads = ComponentType(\"t.Leads\", parent = CABLE, part = Part(included_with = \"SOCKET-1\"))\n\
                 Leads(\"W1\")\nCABLE(\"W2\")\n",
            ),
        ],
    );
    let built = load(&root).unwrap_or_else(|e| panic!("{e}"));
    let said: Vec<&[String]> = (built.derived.findings.iter())
        .filter(|f| f.check == "chosen")
        .map(|f| f.subjects.as_slice())
        .collect();
    assert_eq!(said, [["plant/W2"]]);
    let _ = std::fs::remove_dir_all(&root);
}

/// A module chooses from a series a library exports: a part added to the
/// series is chosen, the module unchanged.
#[test]
fn a_part_added_to_a_series_is_chosen_with_the_module_unchanged() {
    let parts = |series: &str| {
        format!(
            "load(\"@pf/components.star\", \"ComponentType\")\nload(\"@pf/generics.star\", \"Contactor3\")\n\
             K9 = ComponentType(\"t.K9\", parent = Contactor3, part = Part(mpn = \"K-9\", rated_current = A(9)))\n\
             K18 = ComponentType(\"t.K18\", parent = Contactor3, part = Part(mpn = \"K-18\", rated_current = A(18)))\n\
             \"\"\"The series, smallest first.\"\"\"\nSERIES = [{series}]\n"
        )
    };
    let module = r#""""A contactor for a current."""
load("parts.star", "SERIES")
load("@pf/generics.star", "Contactor3")
load("@pf/ratings.star", "at_least", "choose", "shown", "stated")
"""The current it switches."""
current = config(A)
"""The contactor, where the sheet chooses it."""
contactor = config(Contactor3, default = None)
_k1 = choose("K1, the contactor", contactor, SERIES,
             lambda part: at_least(stated(part, "rated_current"), current), "a rated current of at least " + shown(current))
k1 = _k1("K1")
"#;
    let root = project(
        "series",
        &[
            ("pathfinder.json", "{}"),
            ("parts.star", &parts("K9")),
            ("feeder.star", module),
            (
                "plant.star",
                "Module(\"feeder.star\")(name = \"M1\", current = A(12))\n",
            ),
        ],
    );
    let refused = load(&root).err().unwrap();
    assert!(
        refused.contains(
            "K1, the contactor: none of t.K9 serves; it needs a rated current of at least 12 A"
        ),
        "{refused}"
    );
    write(&root, &[("parts.star", &parts("K9, K18"))]);
    let built = load(&root).unwrap_or_else(|e| panic!("{e}"));
    let k1 = built.design.instance("plant/M1/K1").unwrap();
    assert_eq!(k1.ty.as_deref(), Some("t.K18"));
    let _ = std::fs::remove_dir_all(&root);
}

/// Every type std offers says how a sheet uses it, written from the type
/// as it evaluated: its load line and one call passing what it requires.
/// Each evaluates, a type-making function's docstring example too.
#[test]
fn every_usage_the_standard_library_writes_evaluates() {
    let root = project("usages", &[("pathfinder.json", "{}")]);
    let (said, passed) = pf_build::check_library(&root, "@pf").unwrap_or_else(|e| panic!("{e}"));
    assert!(passed, "{said}");
    assert!(!said.contains("does not evaluate"), "{said}");
    let library = pf_eval::catalogue::named(&root, "@pf").unwrap();
    let usage = |name: &str| {
        (library.files.iter().flat_map(|f| &f.defines))
            .find(|d| d.name == name)
            .and_then(|d| d.usage.clone())
            .unwrap_or_else(|| panic!("{name} has no usage"))
    };
    assert_eq!(
        usage("Contactor3"),
        "load(\"@pf/generics.star\", \"Contactor3\")\nContactor3(\"K1\", l1 = Net(\"l1\"), t1 = Net(\"t1\"), \
         l2 = Net(\"l2\"), t2 = Net(\"t2\"), l3 = Net(\"l3\"), t3 = Net(\"t3\"), A1 = Net(\"A1\"), A2 = Net(\"A2\"))"
    );
    assert_eq!(
        usage("connector"),
        "load(\"@pf/generics.star\", \"connector\")\nconnector(8, \"male\")(\"X1\", face1 = Net(\"loop\"), back1 = Net(\"a1\"))"
    );
    let _ = std::fs::remove_dir_all(&root);
}
