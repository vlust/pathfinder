//! A board laid out by `pcb`, read back against the sheet it was made from:
//! `tests/fixtures/board`, a plant with one board (`plant/N1`) whose
//! `node.pcb/layout/node.kicad_pcb` is placed, outlined and routed but for
//! LED_A, with a via, a ground zone on an inner layer, an arc track, a part
//! turned by 90° (U1) and one on the back (C1).
use std::path::{Path, PathBuf};

use pf_board::layout::{BoardLayout, Footprint, PadKind, Side};
use pf_build::{Built, Layouts, Outcome};
use pf_scene::{ItemKind, Scene};

const BOARD: &str = "plant/N1";

fn sheet() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/board/plant.star")
}

fn built() -> Built {
    pf_build::load(&sheet(), Default::default(), &[]).unwrap()
}

fn board(built: &Built) -> &BoardLayout {
    let [board] = built.derived.boards.as_slice() else {
        panic!("one board, not {}", built.derived.boards.len());
    };
    board
}

fn scene(built: &Built) -> &Scene {
    let [scene] = built.derived.scenes.as_slice() else {
        panic!("one scene, not {}", built.derived.scenes.len());
    };
    scene
}

fn footprint<'a>(board: &'a BoardLayout, reference: &str) -> &'a Footprint {
    (board.footprints.iter())
        .find(|f| f.reference == reference)
        .unwrap_or_else(|| panic!("no footprint {reference}"))
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

/// The build again, from the same design with its board file edited.
fn edited(built: &Built, edit: impl Fn(&str) -> String) -> Result<Built, pf_build::BuildError> {
    let mut layouts: Layouts = built.layouts.clone();
    for text in layouts.boards.values_mut() {
        let changed = edit(text);
        assert_ne!(&changed, text, "the edit changes the board file");
        *text = changed;
    }
    pf_build::build(built.design.clone(), vec![], layouts)
}

/// The text with the top-level item that contains `marker` left out.
fn without_item(text: &str, marker: &str) -> String {
    let at = text.find(marker).unwrap_or_else(|| panic!("no {marker}"));
    let start = text[..at].rfind("\n\t(").unwrap() + 1;
    let mut depth = 0;
    for (i, c) in text[start..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return format!("{}{}", &text[..start], &text[start + i + 1..]);
                }
            }
            _ => {}
        }
    }
    panic!("{marker} is in no closed item")
}

/// The text with `old` replaced by `new` inside the footprint whose
/// reference is `reference`.
fn in_footprint(text: &str, reference: &str, old: &str, new: &str) -> String {
    let at = text
        .find(&format!("\"Reference\" \"{reference}\""))
        .unwrap();
    let start = text[..at].rfind("\n\t(footprint").unwrap();
    let end = start + text[start + 1..].find("\n\t(").unwrap() + 1;
    let block = &text[start..end];
    assert!(block.contains(old), "{reference} has no {old}");
    format!(
        "{}{}{}",
        &text[..start],
        block.replacen(old, new, 1),
        &text[end..]
    )
}

/// The board's findings of one check, as (outcome, message).
fn found(built: &Built, check: &str) -> Vec<(Outcome, String)> {
    (built.derived.findings.iter())
        .filter(|f| f.check == check)
        .map(|f| (f.outcome, f.message.clone()))
        .collect()
}

#[test]
fn a_board_file_reads_back_with_its_layers_outline_and_copper() {
    let built = built();
    let board = board(&built);
    assert_eq!(board.assembly, BOARD);
    assert_eq!(board.file, "node.pcb/layout/node.kicad_pcb");
    assert_eq!(board.thickness, 1.6062);
    assert_eq!(board.copper, ["F.Cu", "In1.Cu", "In2.Cu", "B.Cu"]);
    // A rounded rectangle with a mounting hole in it.
    let holes: Vec<bool> = board.outline.iter().map(|c| c.hole).collect();
    assert_eq!(holes, [false, true]);
    let outer = &board.outline[0].points;
    let xs = outer.iter().map(|p| p[0]);
    let ys = outer.iter().map(|p| p[1]);
    assert_eq!(xs.clone().fold(f64::MAX, f64::min), 130.0);
    assert_eq!(xs.fold(f64::MIN, f64::max), 170.0);
    assert_eq!(ys.clone().fold(f64::MAX, f64::min), 85.0);
    assert_eq!(ys.fold(f64::MIN, f64::max), 115.0);
    assert!(board.unclosed.is_empty());

    assert_eq!(board.footprints.len(), 6);
    assert_eq!(board.tracks.len(), 17);
    assert_eq!(board.vias.len(), 8);
    let [zone] = board.zones.as_slice() else {
        panic!("one zone");
    };
    assert_eq!(zone.net.as_deref(), Some("GND"));
    assert!(!zone.fills.is_empty() && zone.fills.iter().all(|f| f.layer == "In1.Cu"));
    assert!(board
        .tracks
        .iter()
        .any(|t| matches!(t.shape, pf_board::layout::Shape::Arc { .. })));
    assert!(board.vias.iter().all(|v| v.layers == ["F.Cu", "B.Cu"]));
    // The board's own text, as KiCad justifies it.
    assert!((board.graphics.iter()).any(|g| matches!(
        &g.drawn.shape,
        pf_board::layout::Shape::Text { text, height, .. } if text == "NODE r1" && *height > 0.0
    )));
    // Every KiCad net is a node of the sheet.
    for net in &board.nets {
        let node = net.node.as_deref().unwrap();
        assert!(built.derived.nodes.iter().any(|n| n.id == node), "{node}");
    }
    assert!(board.unplaced.is_empty() && board.absent.is_empty());
}

#[test]
fn every_pad_is_the_port_its_number_marks_on_the_node_the_sheet_puts_it() {
    let built = built();
    let board = board(&built);
    // A footprint's path names the instance, dots and all: S1.C1.C is C1
    // inside the sense module.
    let c1 = footprint(board, "C1");
    assert_eq!(c1.path.as_deref(), Some("S1.C1.C"));
    assert_eq!(c1.instance.as_deref(), Some("plant/N1/S1/C1"));
    let mut pads = 0;
    for footprint in &board.footprints {
        let instance = footprint.instance.as_deref().unwrap();
        for pad in &footprint.pads {
            pads += 1;
            let port = pad.port.as_deref().unwrap();
            assert_eq!(port, format!("{instance}:{}", pad.number));
            let node = (built.derived.nodes.iter())
                .find(|n| n.ports.iter().any(|p| p == port))
                .unwrap();
            assert_eq!(pad.node.as_deref(), Some(node.id.as_str()));
        }
    }
    assert_eq!(pads, 2 + 2 + 2 + 2 + 8 + 2);
    // The LED's pins are named in the sheet and marked 1 and 2 on it: its
    // anode is pad 2.
    let d1 = footprint(board, "D1");
    let anode = d1.pads.iter().find(|p| p.number == "2").unwrap();
    assert_eq!(anode.node.as_deref(), Some("node:plant/N1/net:LED_A"));
    assert_eq!(anode.net.as_deref(), Some("LED_A"));
    // A through-hole header's pads are plated holes on every copper layer.
    let j1 = footprint(board, "J1");
    assert!(j1
        .pads
        .iter()
        .all(|p| p.kind == PadKind::ThruHole && p.plated));
    assert!(j1
        .pads
        .iter()
        .all(|p| p.layers.iter().filter(|l| l.ends_with(".Cu")).count() == 4));
}

#[test]
fn a_turned_part_and_a_part_on_the_back_have_their_pads_where_kicad_puts_them() {
    let built = built();
    let board = board(&built);
    // U1 at (150, 104) turned by 90°: pad 1, at (-5.325, -1.905) in the
    // footprint, lands at (148.095, 109.325), and each pad is turned with it.
    let u1 = footprint(board, "U1");
    assert_eq!(
        (u1.at, u1.rotation, u1.side),
        ([150.0, 104.0], 90.0, Side::Front)
    );
    let at = |f: &Footprint, n: &str| f.pads.iter().find(|p| p.number == n).unwrap().clone();
    assert!(near(at(u1, "1").at, [148.095, 109.325]));
    assert!(near(at(u1, "5").at, [151.905, 98.675]));
    assert!(u1.pads.iter().all(|p| p.rotation == 90.0));
    // C1 on the back at (140, 104), turned by 90°: its pads are on B.Cu,
    // mirrored, so pad 1 is below the origin where a front part's would
    // be above it.
    let c1 = footprint(board, "C1");
    assert_eq!(
        (c1.at, c1.rotation, c1.side),
        ([140.0, 104.0], 90.0, Side::Back)
    );
    assert!(near(at(c1, "1").at, [140.0, 104.775]));
    assert!(near(at(c1, "2").at, [140.0, 103.225]));
    for pad in &c1.pads {
        assert!(
            pad.layers.contains(&"B.Cu".to_owned()) && !pad.layers.contains(&"F.Cu".to_owned())
        );
    }
    assert!(c1.graphics.iter().all(|g| !g.layer.starts_with("F.")));
    // R2 turned half round: pad 1 is right of its origin.
    let r2 = footprint(board, "R2");
    assert!(near(at(r2, "1").at, [160.825, 100.0]));
}

#[test]
fn copper_joins_every_node_but_the_one_left_unrouted() {
    let built = built();
    let board = board(&built);
    // KiCad's DRC on this file: one unconnected item, R1.2 to D1.2.
    let [wire] = board.ratsnest.as_slice() else {
        panic!("one connection missing, not {:?}", board.ratsnest);
    };
    assert_eq!(wire.node, "node:plant/N1/net:LED_A");
    assert_eq!(wire.ports, ["plant/N1/D1:2", "plant/N1/R1:2"]);
    assert!(board.shorts.is_empty());
    let routing = (built.derived.findings.iter())
        .find(|f| f.check == "board-routing")
        .unwrap();
    assert_eq!(routing.outcome, Outcome::Fail);
    assert_eq!(
        routing.message,
        "LED_A is in 2 pieces of copper: 1 connection is missing (D1:2 to R1:2)"
    );
    assert_eq!(
        routing.subjects,
        ["plant/N1/net:LED_A", "plant/N1/D1:2", "plant/N1/R1:2"]
    );
    for check in [
        "board-netlist",
        "board-short",
        "board-outline",
        "board-placement",
    ] {
        let outcomes: Vec<Outcome> = found(&built, check).into_iter().map(|f| f.0).collect();
        assert_eq!(outcomes, [Outcome::Pass], "{check}");
    }
}

#[test]
fn routing_the_last_connection_joins_every_node() {
    let built = built();
    let routed = edited(&built, |text| {
        text.replacen(
            "\t(segment",
            "\t(segment (start 142.825 93) (end 148.7875 93) (width 0.25) (layer \"F.Cu\") (net \"LED_A\") (uuid \"00000000-0000-0000-0000-000000000001\"))\n\t(segment",
            1,
        )
    })
    .unwrap();
    assert!(board(&routed).ratsnest.is_empty());
    assert_eq!(found(&routed, "board-routing")[0].0, Outcome::Pass);
}

#[test]
fn a_pad_on_the_wrong_net_says_the_layout_is_behind_the_sheet() {
    let built = built();
    let behind = edited(&built, |text| {
        in_footprint(text, "R1", "(net \"LED_A\")", "(net \"VCC\")")
    })
    .unwrap();
    let netlist = found(&behind, "board-netlist");
    assert!(netlist.iter().all(|(outcome, _)| *outcome == Outcome::Fail));
    let messages: Vec<&str> = netlist.iter().map(|(_, m)| m.as_str()).collect();
    assert!(
        messages
            .iter()
            .any(|m| m.starts_with("net VCC joins ") && m.contains("R1:2 (LED_A)")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|m| m.starts_with("the sheet joins D1:2 and R1:2 on LED_A")),
        "{messages:?}"
    );
    assert!(messages
        .iter()
        .all(|m| m.contains("`pf zen` and then `pcb layout`")));
}

#[test]
fn copper_between_two_nodes_is_a_short() {
    let built = built();
    let shorted = edited(&built, |text| {
        text.replacen(
            "\t(segment",
            "\t(segment (start 147.2125 93) (end 148.7875 93) (width 0.2) (layer \"F.Cu\") (net \"GND\") (uuid \"00000000-0000-0000-0000-000000000002\"))\n\t(segment",
            1,
        )
    })
    .unwrap();
    let [short] = board(&shorted).shorts.as_slice() else {
        panic!("one short");
    };
    assert_eq!(
        short.nodes,
        ["node:plant/N1/net:GND", "node:plant/N1/net:LED_A"]
    );
    let finding = (shorted.derived.findings.iter())
        .find(|f| f.check == "board-short")
        .unwrap();
    assert_eq!(finding.outcome, Outcome::Fail);
    assert!(finding.message.starts_with("one piece of copper joins "));
    assert!(finding.message.ends_with("of GND and LED_A"));
    assert!(finding.subjects.contains(&"plant/N1/net:GND".to_owned()));
}

/// The methalox flight computer: its return nets meet at a net tie, four
/// pads the sheet says are one node, each on its own net of the board.
fn flight_computer() -> Built {
    let sheet = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/methalox/plant.star");
    pf_build::load(&sheet, Default::default(), &[]).unwrap()
}

#[test]
fn a_net_tie_is_one_node_on_several_nets_joined_by_its_own_copper() {
    let built = flight_computer();
    let tie = footprint(board(&built), "NT1");
    let nets: Vec<&str> = (tie.pads.iter())
        .map(|p| p.net.as_deref().unwrap())
        .collect();
    assert_eq!(
        nets,
        [
            "power_bus_n",
            "lox_valve_ret",
            "ch4_valve_ret",
            "power_coil_ret"
        ]
    );
    let node = tie.pads[0].node.as_ref().unwrap();
    assert!(tie.pads.iter().all(|p| p.node.as_ref() == Some(node)));
    for check in pf_board::check::CHECKS {
        let outcomes: Vec<Outcome> = found(&built, check).into_iter().map(|f| f.0).collect();
        let expected: &[Outcome] = if check == "board-layout" {
            &[]
        } else {
            &[Outcome::Pass]
        };
        assert_eq!(outcomes, expected, "{check}");
    }

    // Without the tie's copper its pads are four pieces of one node.
    let cut = edited(&built, |text| {
        in_footprint(
            text,
            "NT1",
            "(fill yes)\n\t\t\t(layer \"F.Cu\")",
            "(fill yes)\n\t\t\t(layer \"F.Fab\")",
        )
    })
    .unwrap();
    let [(outcome, message)] = found(&cut, "board-routing").try_into().unwrap();
    assert_eq!(outcome, Outcome::Fail);
    assert!(
        message.contains("is in 4 pieces of copper") && message.contains("NT1:1 to NT1:2"),
        "{message}"
    );

    // A pad of the tie on another pad's net is one net where the sheet has
    // two, though both are the same node.
    let merged = edited(&built, |text| {
        in_footprint(
            text,
            "NT1",
            "(net \"lox_valve_ret\")",
            "(net \"power_bus_n\")",
        )
    })
    .unwrap();
    let messages: Vec<String> = (found(&merged, "board-netlist").into_iter())
        .map(|(outcome, message)| {
            assert_eq!(outcome, Outcome::Fail);
            message
        })
        .collect();
    assert!(
        messages
            .iter()
            .any(|m| m.starts_with("net power_bus_n joins ") && m.contains("NT1:2 (")),
        "{messages:?}"
    );
}

#[test]
fn a_part_off_the_board_an_open_edge_and_no_edge_are_each_said() {
    let built = built();
    let moved = edited(&built, |text| {
        text.replacen("(at 160 100 180)", "(at 180 100 180)", 1)
    })
    .unwrap();
    assert_eq!(
        found(&moved, "board-outline"),
        [(
            Outcome::Fail,
            "R2 is not within the outline of plant/N1".to_owned()
        )]
    );

    let open = edited(&built, |text| without_item(text, "(start 130 113)")).unwrap();
    assert!(board(&open).outline.is_empty());
    let [(outcome, message)] = found(&open, "board-outline").try_into().unwrap();
    assert_eq!(outcome, Outcome::Fail);
    assert!(
        message.starts_with("the Edge.Cuts of plant/N1 is open at ("),
        "{message}"
    );
    assert!(message.contains("(130.000, 113.000)") || message.contains("(130.000, 87.000)"));
    assert!(scene(&open)
        .notes
        .iter()
        .any(|n| n.contains("no closed outline")));

    let none = edited(&built, |text| {
        text.replace("(layer \"Edge.Cuts\")", "(layer \"Dwgs.User\")")
    })
    .unwrap();
    assert!(board(&none).outline.is_empty() && board(&none).unclosed.is_empty());
    assert_eq!(
        found(&none, "board-outline"),
        [(
            Outcome::Insufficient,
            "plant/N1 has no outline: nothing is drawn on its Edge.Cuts".to_owned()
        )]
    );
}

#[test]
fn a_part_with_no_footprint_is_unplaced_and_a_footprint_of_nothing_is_absent() {
    let built = built();
    let unplaced = edited(&built, |text| without_item(text, "\"Reference\" \"D1\"")).unwrap();
    assert_eq!(board(&unplaced).unplaced, ["plant/N1/D1"]);
    let finding = (unplaced.derived.findings.iter())
        .find(|f| f.check == "board-placement")
        .unwrap();
    assert_eq!(finding.outcome, Outcome::Insufficient);
    assert_eq!(finding.subjects, ["plant/N1/D1"]);
    assert!(finding
        .message
        .starts_with("D1 has no footprint on the board"));

    // A footprint whose path names nothing in this build: said as a
    // warning at the file, and the part it was is unplaced.
    let absent = edited(&built, |text| {
        text.replacen("\"Path\" \"R1.R\"", "\"Path\" \"R9.R\"", 1)
    })
    .unwrap();
    let laid = board(&absent);
    assert_eq!(laid.unplaced, ["plant/N1/R1"]);
    assert_eq!(laid.absent.len(), 1);
    assert!(laid.absent[0].contains("R9.R"), "{}", laid.absent[0]);
    assert!((absent.derived.diagnostics.iter())
        .any(|d| d.at == "node.pcb/layout/node.kicad_pcb" && d.message.contains("R9.R")));
    assert!(footprint(laid, "R1").pads.iter().all(|p| p.port.is_none()));
}

#[test]
fn a_board_with_no_layout_builds_and_says_so() {
    let built = built();
    let bare = pf_build::build(built.design.clone(), vec![], Layouts::default()).unwrap();
    assert!(bare.derived.boards.is_empty() && bare.derived.scenes.is_empty());
    let [(outcome, message)] = found(&bare, "board-layout").try_into().unwrap();
    assert_eq!(outcome, Outcome::Insufficient);
    assert!(message.starts_with("plant/N1 has no layout yet (node.pcb/layout/node.kicad_pcb)"));
}

#[test]
fn what_the_board_file_does_not_say_plainly_fails_at_its_line() {
    let built = built();
    let error = edited(&built, |text| {
        in_footprint(
            text,
            "R1",
            "\t\t(property \"Path\" \"R1.R\"",
            "\t\t(frobnicate yes)\n\t\t(property \"Path\" \"R1.R\"",
        )
    })
    .unwrap_err()
    .to_string();
    let line = 1
        + (built.layouts.boards.values().next().unwrap())
            .lines()
            .position(|l| l.contains("\"Path\" \"R1.R\""))
            .unwrap();
    assert!(
        error.starts_with(&format!("node.pcb/layout/node.kicad_pcb: line {line}: ")),
        "{error}"
    );
    assert!(error.contains("frobnicate"), "{error}");
}

#[test]
fn a_saved_build_reads_its_board_file_again_from_itself() {
    let built = built();
    let dir = std::env::temp_dir().join(format!("pf-build-board-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let saved = dir.join("design.json");
    std::fs::write(&saved, serde_json::to_vec(&built).unwrap()).unwrap();
    let again = pf_build::load(&saved, Default::default(), &[]).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(again.layouts.boards, built.layouts.boards);
    assert_eq!(again.derived.boards, built.derived.boards);
    assert_eq!(again.derived.scenes, built.derived.scenes);
}

#[test]
fn the_scene_is_the_body_copper_by_node_marking_and_each_part_placed() {
    let built = built();
    let scene = scene(&built);
    let board = board(&built);
    assert_eq!(scene.assembly, BOARD);
    assert!(scene.notes.is_empty(), "{:?}", scene.notes);
    let of = |kind| scene.items.iter().filter(move |i| i.kind == kind);
    assert_eq!(of(ItemKind::Body).count(), 1);
    assert_eq!(of(ItemKind::Marking).count(), 2);
    // One copper item per node per outer layer, inner layers left out.
    for item in of(ItemKind::Copper) {
        assert!(matches!(item.layer.as_deref(), Some("F.Cu" | "B.Cu")));
        assert!(item.node.is_some());
    }
    let copper = |node: &str, layer: &str| {
        of(ItemKind::Copper)
            .find(|i| i.node.as_deref() == Some(node) && i.layer.as_deref() == Some(layer))
    };
    assert!(copper("node:plant/N1/net:VCC", "F.Cu").is_some());
    assert!(copper("node:plant/N1/net:VCC", "B.Cu").is_some());
    assert!(copper("node:plant/N1/net:LED_A", "B.Cu").is_none());
    let led = copper("node:plant/N1/net:LED_A", "F.Cu").unwrap();
    for &mesh in &led.meshes {
        assert!(!scene.meshes[mesh].indices.is_empty());
    }

    // Each footprint is a part, the instance it is; a model used twice is
    // stored once.
    let parts: Vec<&str> = of(ItemKind::Part)
        .map(|i| i.instance.as_deref().unwrap())
        .collect();
    assert_eq!(parts.len(), board.footprints.len());
    assert!(parts.contains(&"plant/N1/S1/C1"));
    let r1 = of(ItemKind::Part)
        .find(|i| i.instance.as_deref() == Some("plant/N1/R1"))
        .unwrap();
    let r2 = of(ItemKind::Part)
        .find(|i| i.instance.as_deref() == Some("plant/N1/S1/R2"))
        .unwrap();
    assert_eq!(r1.meshes, r2.meshes);

    // The scene is y up: KiCad's (140, 104) is (140, -104). C1 hangs under
    // the board, upside down; U1 stands on it, turned a quarter round.
    let part = |instance: &str| {
        of(ItemKind::Part)
            .find(|i| i.instance.as_deref() == Some(instance))
            .unwrap()
    };
    let c1 = part("plant/N1/S1/C1").transform;
    assert!((c1[12] - 140.0).abs() < 1e-9 && (c1[13] + 104.0).abs() < 1e-9);
    assert!(c1[14] < -board.thickness);
    assert!(c1[10] < 0.0, "z turned down");
    let u1 = part("plant/N1/U1").transform;
    assert!((u1[12] - 150.0).abs() < 1e-9 && (u1[13] + 104.0).abs() < 1e-9 && u1[14] > 0.0);
    // Its x axis points along the scene's y.
    assert!(u1[0].abs() < 1e-9 && (u1[1] - 1.0).abs() < 1e-9);
    // Alone, each part stands on its footprint's origin, unturned and its
    // top up, whichever side of the board it is placed on: its placing is
    // what turns it, and nothing else carries one.
    for instance in ["plant/N1/S1/C1", "plant/N1/U1"] {
        let own = part(instance).own.expect("a placed part has its own frame");
        assert_eq!(own, pf_scene::transform::IDENTITY, "{instance}");
    }
    assert!(scene
        .items
        .iter()
        .filter(|i| i.kind != ItemKind::Part)
        .all(|i| i.own.is_none()));

    let [min, max] = scene.bounds;
    assert_eq!(
        [min[0], min[1], max[0], max[1]],
        [130.0, -115.0, 170.0, -85.0]
    );
    assert!(min[2] < -board.thickness && max[2] > 0.0);
}
