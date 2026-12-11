//! Mechanical parts: a part with no connectivity standing on its own, a part
//! fitted to a component, and a part made rather than bought, from its
//! source, with a mesh for its model.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use pf_build::{Built, Outcome};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// An ASCII STL of one box, `size` in mm, its corner at the origin.
fn stl(size: [f64; 3]) -> String {
    let [x, y, z] = size;
    let v = [
        [0.0, 0.0, 0.0],
        [x, 0.0, 0.0],
        [x, y, 0.0],
        [0.0, y, 0.0],
        [0.0, 0.0, z],
        [x, 0.0, z],
        [x, y, z],
        [0.0, y, z],
    ];
    let faces = [
        [0, 3, 2, 1],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [1, 2, 6, 5],
        [3, 0, 4, 7],
    ];
    let mut text = String::from("solid box\n");
    for [a, b, c, d] in faces {
        for triangle in [[a, b, c], [a, c, d]] {
            text += "facet normal 0 0 0\nouter loop\n";
            for i in triangle {
                text += &format!("vertex {} {} {}\n", v[i][0], v[i][1], v[i][2]);
            }
            text += "endloop\nendfacet\n";
        }
    }
    text + "endsolid box\n"
}

const PARTS: &str = r#"
load("@pf/components.star", "ComponentType", "Fitted", "Made", "Pin", "Solid"); load("@pf/generics.star", "CONNECTOR", "MOUNTING", "TEST_INSTRUMENT"); load("@pf/components.star", "part_with")
# A printed stand, 150 x 10 x 100 mm, and a guard 142 x 12 x 15 mm, each
# modelled x across, y back, z up, its origin the back of its bottom left.
STAND = ComponentType("t.STAND", parent = MOUNTING, kind = "printed-stand", part = Part(width = mm(150), height = mm(10), depth = mm(100),
    solid = Solid("stand.stl", right = (1, 0, 0), up = (0, 0, 1), origin = (mm(0), mm(100), mm(0))),
    made = Made("stand.scad", process = "3D print, PETG")))
GUARD = ComponentType("t.GUARD", parent = MOUNTING, kind = "printed-guard", part = Part(width = mm(142), height = mm(12), depth = mm(15), colour = "orange",
    solid = Solid("guard.stl", right = (1, 0, 0), up = (0, 0, 1), origin = (mm(0), mm(15), mm(0))),
    made = Made("guard.scad", process = "3D print, PETG")))
# A bought cap every scope has, on its first port.
CAP = part_with(CONNECTOR, mpn = "CAP-1")
Scope = ComponentType("t.Scope", parent = TEST_INSTRUMENT, pins = {"a": Pin("A", optional = True)},
    part = Part(width = mm(142), height = mm(18.8), depth = mm(92)),
    fitted = [Fitted(CAP, role = "cap", at = "a")])
"#;

/// A rack whose shelf holds a stack of two scopes on a printed stand, the
/// lower scope with a guard fitted to its front.
fn project() -> std::path::PathBuf {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "mechanical-{}",
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    for (name, text) in [
        ("stand.scad", "cube([150, 100, 10]);\n".to_owned()),
        ("guard.scad", "cube([142, 15, 12]);\n".to_owned()),
        ("stand.stl", stl([150.0, 100.0, 10.0])),
        ("guard.stl", stl([142.0, 15.0, 12.0])),
        ("parts.star", PARTS.to_owned()),
    ] {
        std::fs::write(root.join(name), text).unwrap();
    }
    std::fs::write(
        root.join("rack.star"),
        r#"
load("@pf/components.star", "Fitted", "Mechanical")
load("parts.star", "GUARD", "STAND", "Scope")
m1 = Scope("M1", fitted = [Fitted(GUARD, role = "guard", offset = (mm(0), mm(0), mm(92)))])
m2 = Scope("M2")
h1 = Mechanical("H1", part = STAND, purpose = "stand under M1 and M2")
"#,
    )
    .unwrap();
    std::fs::write(
        root.join("rack.layout.star"),
        r#"
load("@pf/rack.star", "Elevation", "Stack", "U", "Unit"); load("@pf/generics.star", "ENCLOSURE", "RACK_PANEL"); load("@pf/components.star", "part_with")
Elevation(part_with(ENCLOSURE, units = 12, depth = mm(500)),
    front = [Unit(U(3), part_with(RACK_PANEL, units = 1, depth = mm(350)), Stack(h1, m1, m2))])
Rack(name = "R")
"#,
    )
    .unwrap();
    root
}

fn load(root: &std::path::Path) -> Built {
    pf_build::load(&root.join("rack.star"), BTreeMap::new(), &[]).unwrap_or_else(|e| panic!("{e}"))
}

/// What the bill lists for the rack: the bought lines' kinds, and the made
/// lines' kinds with what each is.
fn bill(built: &Built) -> (Vec<String>, Vec<(String, serde_json::Value)>) {
    let bill = pf_build::bom(built);
    let rack = (bill.as_array().unwrap().iter())
        .find(|a| a["assembly"] == "rack")
        .unwrap()
        .clone();
    let kind = |item: &serde_json::Value| item["part"]["kind"].as_str().unwrap().to_owned();
    let mut bought: Vec<_> = rack["items"].as_array().unwrap().iter().map(kind).collect();
    bought.sort();
    let made = (rack["made"].as_array().into_iter().flatten())
        .map(|item| {
            let what = item
                .get("instances")
                .or(item.get("parts"))
                .cloned()
                .unwrap();
            (kind(item), what)
        })
        .collect();
    (bought, made)
}

#[test]
fn a_printed_part_is_made_and_billed_apart_from_what_is_bought() {
    let built = load(&project());
    let (bought, made) = bill(&built);
    // The stand is an instance of its own, the guard M1's; both are made,
    // and so not ordered. The scopes, their caps and the rack's own
    // hardware are bought.
    assert_eq!(
        bought,
        ["connector", "enclosure", "rack-panel", "test-instrument"]
    );
    assert_eq!(
        made,
        [
            ("printed-stand".to_owned(), serde_json::json!(["rack/H1"])),
            (
                "printed-guard".to_owned(),
                serde_json::json!(["guard of rack/M1"])
            ),
        ]
    );
    // A made part's record says what it is made from, and how.
    let stand = &built.design.index().instance("rack/H1").unwrap().aspects["part"];
    assert_eq!(stand["made"]["process"], "3D print, PETG");
    assert!(stand["made"]["source"]
        .as_str()
        .unwrap()
        .ends_with("stand.scad"));
    // No check has anything to say about a part with no connectivity.
    for finding in &built.derived.findings {
        assert!(
            !(finding.id.contains("H1") && finding.outcome != Outcome::Pass),
            "{finding:?}"
        );
    }
}

#[test]
fn a_standalone_part_stands_in_its_stack_and_a_fitted_one_with_its_host() {
    let built = load(&project());
    let rack = &built.derived.racks[0];
    // The stand is the bottom of the stack, and M1 stands on it.
    let stack = &rack.shelves["front-U3"].stacks[0];
    let paths: Vec<&str> = stack.parts.iter().map(|p| p.path.as_str()).collect();
    assert_eq!(paths, ["rack/H1", "rack/M1", "rack/M2"]);
    let (h1, m1) = (&stack.parts[0], &stack.parts[1]);
    assert!((m1.at[1] - m1.size[1].unwrap() / 2.0 - (h1.at[1] + 5.0)).abs() < 1e-6);
    // In the scene the stand is its mesh, twelve triangles, and M1 is its
    // box with the guard's mesh beside it, 15 mm in front of it.
    let scene = &built.derived.scenes[0];
    let items = |path: &str| -> Vec<&pf_scene::Item> {
        (scene.items.iter())
            .filter(|i| i.instance.as_deref() == Some(path))
            .collect()
    };
    let corner =
        |item: &pf_scene::Item| pf_scene::transform::apply(&item.transform, [0.0, 0.0, 0.0]);
    let [stand] = items("rack/H1")[..] else {
        panic!("one item for H1")
    };
    assert!(stand.own.is_some());
    // The guard is drawn before its host.
    let [guard, body] = items("rack/M1")[..] else {
        panic!("two items for M1")
    };
    assert!(body.own.is_none() && guard.own.is_some());
    // The guard's model point at its front bottom left is 15 mm in front
    // of M1's front, at its left and its bottom: the scene's x is the
    // rack's, its y the rack's z, back, and its z the rack's y, up.
    let [w, h, d] = m1.size.map(Option::unwrap);
    let front = [
        m1.at[0] - w / 2.0,
        m1.at[2] - d / 2.0 - 15.0,
        m1.at[1] - h / 2.0,
    ];
    let placed = corner(guard);
    for k in 0..3 {
        assert!((placed[k] - front[k]).abs() < 1e-6, "{placed:?} {front:?}");
    }
    // The guard says it is fitted, and in what role, so a view of M1 alone
    // can show it apart; the stand is its own instance.
    assert_eq!(guard.fitted.as_deref(), Some("guard"));
    assert_eq!(stand.fitted, None);
    // Alone, M1 stands as in the rack, its up the scene's z, and the guard
    // where it is fitted: the same point, at M1's left and its bottom, is
    // 15 mm in front of M1's front, 92 mm from its back.
    let own = pf_scene::transform::apply(&guard.own.unwrap(), [0.0, 0.0, 0.0]);
    for (k, want) in [0.0, 107.0, 0.0].into_iter().enumerate() {
        assert!((own[k] - want).abs() < 1e-6, "{own:?}");
    }
    // An STL states no colour: the guard is drawn in its part's, the stand,
    // which states none, in the grey of a model with none.
    let colour = |item: &pf_scene::Item| scene.meshes[item.meshes[0]].color;
    assert_eq!(colour(guard), [0.9, 0.48, 0.13, 1.0]);
    assert_ne!(colour(stand), colour(guard));
    // Both models are read for the Layout too, as the front views of their
    // files.
    let files: Vec<&str> = (built.layouts.views.keys())
        .map(|k| k.rsplit('/').next().unwrap())
        .collect();
    assert_eq!(files, ["guard.stl", "stand.stl"]);
}

#[test]
fn a_model_older_than_the_source_it_is_made_from_is_insufficient() {
    let root = project();
    // As checked out, the model and its source are as new as each other.
    let built = load(&root);
    assert!(built.layouts.behind.is_empty());
    assert!(!built
        .derived
        .findings
        .iter()
        .any(|f| f.check == "made-model"));
    // The stand's source is changed and its model is not made again.
    let later = SystemTime::now() + Duration::from_secs(60);
    std::fs::File::options()
        .append(true)
        .open(root.join("stand.scad"))
        .unwrap()
        .set_modified(later)
        .unwrap();
    let built = load(&root);
    let finding = (built.derived.findings.iter())
        .find(|f| f.check == "made-model")
        .unwrap();
    assert_eq!(finding.outcome, Outcome::Insufficient);
    assert!(finding.id.ends_with("stand.stl"), "{}", finding.id);
    assert!(
        finding.message.starts_with("rack/H1's model ")
            && finding
                .message
                .ends_with("stand.scad, which it is made from: make it again"),
        "{}",
        finding.message
    );
    // Made again, it is as new as its source.
    std::fs::File::options()
        .append(true)
        .open(root.join("stand.stl"))
        .unwrap()
        .set_modified(later)
        .unwrap();
    assert!(load(&root).layouts.behind.is_empty());
}

#[test]
fn what_a_mechanical_part_states_wrongly_says_so() {
    let root = project();
    for (sheet, said) in [
        (
            "load(\"@pf/components.star\", \"Mechanical\")\nMechanical(\"H1\", part = \"stand\")\n",
            "Mechanical takes a part's type",
        ),
        (
            "load(\"@pf/components.star\", \"Made\")\nMade(\"stand.scad\", process = \" \")\n",
            "Made needs a process",
        ),
        (
            "load(\"@pf/components.star\", \"Fitted\")\nload(\"parts.star\", \"GUARD\")\n\
             Fitted(GUARD, role = \"guard\", right = (1, 0, 0), up = (1, 0, 0))\n",
            "are not at right angles",
        ),
        (
            "load(\"@pf/components.star\", \"Solid\")\nSolid(\"stand.obj\")\n",
            "or an STL mesh, .stl",
        ),
    ] {
        std::fs::write(root.join("wrong.star"), sheet).unwrap();
        let error = pf_build::load(&root.join("wrong.star"), BTreeMap::new(), &[])
            .err()
            .unwrap_or_else(|| panic!("{sheet} builds"))
            .to_string();
        assert!(error.contains(said), "{error}");
    }
}

/// Scopes in printed trays, stacked on a shelf with a lid on top: the rig's
/// PicoScopes, each 92 wide, 18.8 tall and 142 deep, sitting 2.4 mm above
/// the floor of a tray 119 wide, 23.7 tall and 185.6 deep.
#[test]
fn a_part_stacks_with_what_is_fitted_to_it() {
    let root = project();
    std::fs::write(
        root.join("rack.star"),
        r#"
load("@pf/components.star", "ComponentType", "Fitted", "Mechanical", "Pin"); load("@pf/generics.star", "MOUNTING", "TEST_INSTRUMENT")
TRAY = ComponentType("t.TRAY", parent = MOUNTING, part = Part(width = mm(119), height = mm(23.7), depth = mm(185.6)))
LID = ComponentType("t.LID", parent = MOUNTING, part = Part(width = mm(119), height = mm(3), depth = mm(185.6)))
Scope = ComponentType("t.Pico", parent = TEST_INSTRUMENT, pins = {"a": Pin("A", optional = True)},
    part = Part(width = mm(92), height = mm(18.8), depth = mm(142)),
    fitted = [Fitted(TRAY, role = "printed tray", offset = (mm(-13.5), mm(-2.4), mm(-52.3)))])
m1 = Scope("M1")
m2 = Scope("M2")
m3 = Scope("M3")
lid = Mechanical("H2", part = LID)
"#,
    )
    .unwrap();
    std::fs::write(
        root.join("rack.layout.star"),
        r#"
load("@pf/rack.star", "Elevation", "Stack", "U", "Unit"); load("@pf/generics.star", "ENCLOSURE", "RACK_PANEL"); load("@pf/components.star", "part_with")
Elevation(part_with(ENCLOSURE, units = 12, depth = mm(500)),
    front = [Unit(U(3), part_with(RACK_PANEL, units = 1, depth = mm(350)), Stack(m1, m2, m3, lid))])
Rack(name = "R")
"#,
    )
    .unwrap();
    let built = load(&root);
    let stack = &built.derived.racks[0].shelves["front-U3"].stacks[0];
    // Each tray stands on the one below, the lowest on the shelf, and its
    // scope 2.4 mm above its floor; the lid on the top tray.
    let bottoms: Vec<f64> = stack.parts.iter().map(|p| p.bottom).collect();
    for (bottom, expected) in bottoms.iter().zip([2.4, 26.1, 49.8, 71.1]) {
        assert!((bottom - expected).abs() < 1e-9, "{bottoms:?}");
    }
    // A scope is 13.5 mm in from its tray's left, which is the stack's.
    // In depth the trays and the lid are flush at their backs, 194.3 mm
    // behind the shelf's front: a scope's back 52.3 mm in front of its
    // tray's, and its front, 8.7 mm past its tray's, at the shelf's front.
    // The rack's z is back from the front posts, where the shelf's front is.
    let (m1, lid) = (&stack.parts[0], &stack.parts[3]);
    assert!((m1.at[0] - 46.0 - (lid.at[0] - 59.5) - 13.5).abs() < 1e-9);
    assert!((m1.at[2] - 71.0).abs() < 1e-9, "{:?}", m1.at);
    assert!((m1.at[2] + 71.0 + 52.3 - 194.3).abs() < 1e-9);
    assert!((lid.at[2] + 92.8 - 194.3).abs() < 1e-9, "{:?}", lid.at);
    let fit = (built.derived.findings.iter())
        .find(|f| f.check == "shelf-fit")
        .unwrap();
    assert_eq!(fit.outcome, Outcome::Pass, "{}", fit.message);
    assert!(
        fit.message.contains("the tallest 74.1 mm"),
        "{}",
        fit.message
    );
}
