//! A part type's front view, projected from the model its solid names, read
//! with the build and kept with it.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// WAGO's 2002-1204 (AP242, CC BY-ND 4.0, kept unchanged): its width along
/// the model's z, its height along x, the rail's face at y = 0.
const WAGO: &[u8] = include_bytes!("../../../tests/fixtures/step/2002-1204_HI.stp");

/// A cabinet of two blocks of a type with the WAGO model as its solid, and
/// one of a type whose solid is a file that is no model.
fn project() -> std::path::PathBuf {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("views-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("2002-1204.stp"), WAGO).unwrap();
    std::fs::write(root.join("broken.stp"), "ISO-10303-21;\nnot a model\n").unwrap();
    std::fs::write(
        root.join("parts.star"),
        r#"
load("@pf/components.star", "ComponentType", "OnRail", "Solid")
Block = ComponentType("t.Block", pins = {"p": ["1", "2"]}, nets = [["1", "2"]],
    part = Part(kind = "through-terminal-block", width = mm(5.2), height = mm(48.45)),
    solid = Solid("2002-1204.stp", right = (0, 0, 1), up = (1, 0, 0), origin = (mm(-28.55), mm(0), mm(0))),
    mount = OnRail(mm(24)))
Broken = ComponentType("t.Broken", pins = {"p": "1"},
    part = Part(kind = "through-terminal-block", width = mm(5.2), height = mm(48.45)),
    solid = Solid("broken.stp"), mount = OnRail(mm(24)))
"#,
    )
    .unwrap();
    std::fs::write(
        root.join("cabinet.star"),
        "load(\"parts.star\", \"Block\", \"Broken\")\nfeed = Net(\"FEED\")\n\
         x1 = Block(\"X1\", p = feed)\nx2 = Block(\"X2\", p = feed)\nx3 = Broken(\"X3\", p = feed)\n",
    )
    .unwrap();
    std::fs::write(
        root.join("cabinet.layout.star"),
        "load(\"@pf/layout.star\", \"Panel\", \"Rail\", \"Row\")\n\
         Panel(Rail(Row(x1, x2, x3, ends = None)))\nCabinet(name = \"CAB\")\n",
    )
    .unwrap();
    root
}

#[test]
fn a_type_with_a_solid_is_seen_from_the_front_and_one_that_does_not_read_is_said() {
    let root = project();
    let built = pf_build::load(&root.join("cabinet.star"), BTreeMap::new(), &[]).unwrap();
    let views = &built.layouts.views;
    assert_eq!(views.keys().collect::<Vec<_>>(), ["t.Block"]);
    let [left, bottom, right, top] = views["t.Block"].bounds;
    assert!(left.abs() < 0.05 && bottom.abs() < 0.05);
    assert!((right - 5.2).abs() < 0.05 && (top - 48.45).abs() < 0.05);
    assert!(views["t.Block"].path.starts_with('M'));
    // The broken model is a warning at its file, and its parts are boxes.
    let said: Vec<_> = (built.derived.diagnostics.iter())
        .filter(|d| d.message.contains("solid is not drawn"))
        .collect();
    assert_eq!(said.len(), 1, "{:?}", built.derived.diagnostics);
    assert!(said[0].at.ends_with("broken.stp"), "{}", said[0].at);
    assert!(said[0]
        .message
        .starts_with("t.Broken's solid is not drawn, and its parts are drawn as boxes"));
}

#[test]
fn a_saved_build_draws_the_view_it_was_built_with() {
    let root = project();
    let built = pf_build::load(&root.join("cabinet.star"), BTreeMap::new(), &[]).unwrap();
    let saved = root.join("design.json");
    std::fs::write(&saved, serde_json::to_string(&built).unwrap()).unwrap();
    // The model is gone; the saved build still has what was read from it.
    std::fs::remove_file(root.join("2002-1204.stp")).unwrap();
    let again = pf_build::load(&saved, BTreeMap::new(), &[]).unwrap();
    assert_eq!(again.layouts.views, built.layouts.views);
}

/// The same blocks in a rack, on a panel's rail at U5.
fn rack() -> std::path::PathBuf {
    let root = project();
    std::fs::write(
        root.join("cabinet.layout.star"),
        "load(\"@pf/layout.star\", \"Rail\", \"Row\")\nload(\"@pf/rack.star\", \"Elevation\", \"U\", \"Unit\")\n\
         Elevation(Part(kind = \"rack\", units = 12, depth = mm(400)),\n\
             front = [Unit(U(5), Part(kind = \"rack-din-panel\", units = 3, rails = [mm(66)]), Rail(Row(x1, x2, x3, ends = None)))])\n\
         Rack(name = \"R\")\n",
    )
    .unwrap();
    root
}

#[test]
fn a_part_with_a_solid_stands_in_a_racks_scene_as_its_model() {
    let root = rack();
    let built = pf_build::load(&root.join("cabinet.star"), BTreeMap::new(), &[]).unwrap();
    let scene = &built.derived.scenes[0];
    let item = |path: &str| {
        scene
            .items
            .iter()
            .find(|i| i.instance.as_deref() == Some(path))
            .unwrap()
    };
    // Three little-endian u32 indices a triangle, as base64: four
    // characters for every three bytes.
    let triangles = |item: &pf_scene::Item| -> usize {
        (item.meshes.iter())
            .map(|&m| scene.meshes[m].indices.len() * 3 / 4 / 12)
            .sum()
    };
    // X1 and X2 are WAGO's model, placed by their solid; X3's does not read,
    // and it is its box.
    for path in ["cabinet/X1", "cabinet/X2"] {
        assert!(item(path).own.is_some(), "{path}");
        assert!(triangles(item(path)) > 4000, "{path}");
    }
    assert_eq!(item("cabinet/X3").own, None);
    assert_eq!(triangles(item("cabinet/X3")), 12);
    // The model's origin, the block's bottom left on the rail's face, is
    // where the panel puts X1's body: 30 mm in from the opening's left on a
    // rail 66 mm below the panel's top, 7.5 mm in front of the panel.
    let placed = pf_scene::transform::apply(&item("cabinet/X1").transform, [-28.55, 0.0, 0.0]);
    let rack = &built.derived.racks[0];
    let body = &rack.plates["front-U5"].arrangement.placed["cabinet/X1"];
    let corner = rack.plates["front-U5"]
        .frame
        .point([body.at[0] - 2.6, body.at[1] + 48.45 / 2.0]);
    let expected = [corner[0], corner[2] - 7.5, corner[1]];
    for k in 0..3 {
        assert!(
            (placed[k] - expected[k]).abs() < 1e-6,
            "{placed:?} {expected:?}"
        );
    }
    // A saved build has no model to stand in it, and says so.
    let saved = root.join("design.json");
    std::fs::write(&saved, serde_json::to_string(&built).unwrap()).unwrap();
    let again = pf_build::load(&saved, BTreeMap::new(), &[]).unwrap();
    assert!(again.derived.scenes[0]
        .items
        .iter()
        .all(|i| i.own.is_none()));
    assert_eq!(
        again.derived.scenes[0].notes.first().map(String::as_str),
        Some("X1, X2, X3 state a solid this build did not read, and are drawn as boxes")
    );
}
