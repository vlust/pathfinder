//! A part type's front view, projected from the model its solid names, read
//! with the build and kept with it.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// WAGO's 2002-1204 (AP242, CC BY-ND 4.0, kept unchanged): its width along
/// the model's z, its height along x, the rail's face at y = 0.
const WAGO: &[u8] = include_bytes!("../../../tests/fixtures/step/2002-1204_HI.stp");

/// A slotted duct 120 mm long, as pf-library's `cd-40x60.py` makes one:
/// boxes only, its length along x, its width along y, out of the panel
/// along z, its back left corner at the origin.
const DUCT: &[u8] = include_bytes!("../../../tests/fixtures/step/cd-40x60-120.stp");

/// A cabinet of two blocks of a type with the WAGO model as its solid, and
/// one of a type whose solid is a file that is no model.
fn project() -> std::path::PathBuf {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("views-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("2002-1204.stp"), WAGO).unwrap();
    std::fs::write(root.join("duct.stp"), DUCT).unwrap();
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
# Mounting hardware that states its model: a duct bought by length, and an
# end bracket (WAGO's block, standing in for one).
DUCT = Part(kind = "wiring-duct", width = mm(40), depth = mm(60), solid = Solid("duct.stp"))
END = Part(kind = "end-bracket", width = mm(5.2), height = mm(48.45),
    solid = Solid("2002-1204.stp", right = (0, 0, 1), up = (1, 0, 0), origin = (mm(-28.55), mm(0), mm(0))))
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
        "load(\"@pf/layout.star\", \"LayoutPolicy\", \"Panel\", \"Rail\", \"Row\")\n\
         load(\"parts.star\", \"DUCT\", \"END\")\n\
         Panel(Rail(Row(x1, x2, x3, ends = None)))\n\
         Cabinet(name = \"CAB\", layout = LayoutPolicy(duct = DUCT, end = END))\n",
    )
    .unwrap();
    root
}

#[test]
fn a_type_with_a_solid_is_seen_from_the_front_and_one_that_does_not_read_is_said() {
    let root = project();
    let built = pf_build::load(&root.join("cabinet.star"), BTreeMap::new(), &[]).unwrap();
    // A view for each solid, by its file and frame: the block's, which the
    // end bracket states too and is one view, and the duct's.
    let views = &built.layouts.views;
    let files: Vec<&str> = views
        .keys()
        .map(|k| k.rsplit('/').next().unwrap())
        .collect();
    assert_eq!(files, ["2002-1204.stp", "duct.stp"]);
    let block = views
        .iter()
        .find(|(k, _)| k.ends_with("2002-1204.stp"))
        .unwrap()
        .1;
    assert_eq!(block.len(), 1);
    assert_eq!(
        (block[0].right, block[0].up),
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0])
    );
    let [left, bottom, right, top] = block[0].view.bounds;
    assert!(left.abs() < 0.05 && bottom.abs() < 0.05);
    assert!((right - 5.2).abs() < 0.05 && (top - 48.45).abs() < 0.05);
    assert!(block[0].view.path.starts_with('M'));
    // Its silhouette: closed outlines, holes and all.
    assert!(block[0].view.fill.starts_with('M') && block[0].view.fill.ends_with('Z'));
    // The broken model is a warning at its file, and its parts are boxes.
    let said: Vec<_> = (built.derived.diagnostics.iter())
        .filter(|d| d.message.contains("solid is not drawn"))
        .collect();
    assert_eq!(said.len(), 1, "{:?}", built.derived.diagnostics);
    assert!(said[0].at.ends_with("broken.stp"), "{}", said[0].at);
    assert!(said[0]
        .message
        .starts_with("t.Broken's solid is not drawn, and what states it is drawn as a box"));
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

/// The blocks on a plain panel at U2, 8 U tall, whose policy runs a duct
/// over and under the rail and down each side, and closes the row with
/// end brackets.
fn rack_with_hardware() -> std::path::PathBuf {
    let root = project();
    std::fs::write(
        root.join("cabinet.layout.star"),
        "load(\"@pf/layout.star\", \"LayoutPolicy\", \"Rail\", \"Row\")\n\
         load(\"@pf/rack.star\", \"Elevation\", \"U\", \"Unit\")\nload(\"parts.star\", \"DUCT\", \"END\")\n\
         Elevation(Part(kind = \"rack\", units = 12, depth = mm(400)),\n\
             front = [Unit(U(2), Part(kind = \"rack-panel\", units = 8), Rail(Row(x1, x2, x3)))])\n\
         Rack(name = \"R\", layout = LayoutPolicy(duct = DUCT, end = END))\n",
    )
    .unwrap();
    root
}

#[test]
fn a_racks_ducts_and_brackets_stand_as_their_models_cut_to_their_lengths() {
    let root = rack_with_hardware();
    let built = pf_build::load(&root.join("cabinet.star"), BTreeMap::new(), &[]).unwrap();
    let scene = &built.derived.scenes[0];
    let plate = &built.derived.racks[0].plates["front-U2"].arrangement;
    // Four ducts and the two brackets closing the row, each its model.
    assert_eq!((plate.ducts.len(), plate.items.len()), (4, 2));
    let hardware: Vec<&pf_scene::Item> = (scene.items.iter())
        .filter(|i| i.instance.is_none() && i.own.is_some())
        .collect();
    assert_eq!(hardware.len(), 6, "{:?}", scene.notes);
    // The 120 mm model is cut to a shorter duct and stretched to a longer.
    let lengths: Vec<f64> = plate.ducts.values().map(|d| d.length).collect();
    assert!(
        lengths.iter().any(|l| *l < 120.0) && lengths.iter().any(|l| *l > 120.0),
        "{lengths:?}"
    );
    // A model cut to length is its own mesh, one for each length, and
    // reaches along its duct exactly that far.
    let reach = |item: &pf_scene::Item| -> f64 {
        let mesh = &scene.meshes[item.meshes[0]];
        let bytes = decode(&mesh.positions);
        let xs = (bytes.as_chunks::<12>().0.iter())
            .map(|p| f32::from_le_bytes([p[0], p[1], p[2], p[3]]) as f64);
        xs.fold(f64::NEG_INFINITY, f64::max)
    };
    let mut reaches: Vec<f64> = hardware.iter().map(|i| reach(i)).collect();
    reaches.sort_by(f64::total_cmp);
    for length in &lengths {
        assert!(
            reaches.iter().any(|r| (r - length).abs() < 1e-3),
            "{length} in {reaches:?}"
        );
    }
}

/// Base64, as a scene's meshes are written.
fn decode(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let clean: Vec<u8> = text.bytes().filter(|c| *c != b'=').map(value).collect();
    clean
        .chunks(4)
        .flat_map(|q| {
            let n = q
                .iter()
                .enumerate()
                .fold(0u32, |n, (k, v)| n | (*v as u32) << (18 - 6 * k));
            [(n >> 16) as u8, (n >> 8) as u8, n as u8]
                .into_iter()
                .take(q.len() - 1)
        })
        .collect()
}
