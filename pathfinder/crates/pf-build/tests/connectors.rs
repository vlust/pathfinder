//! Configured connectors: HEAVYCON and D38999 are a housing, an insert and
//! contacts chosen by value; what mates is derived by position; every
//! cavity is connected or spare.
use pf_aspects::{conductors, mates, Outcome};
use pf_eval::evaluate_source;
use pf_ir::Design;

const HEAD: &str = r#"
load("@hardware/heavycon.star", "Heavycon", "HC_STA_B10_BWD", "HC_STA_B10_HLFD", "HC_B10_I_UT_F",
     "HC_B10_I_CT_M", "HC_B16_I_UT_M")
load("@hardware/d38999.star", "D38999", "PLUG", "JAM_NUT", "A_9_35", "A_11_98", "SOCKETS", "PINS",
     "KEY_N", "KEY_A", "M85049_69_09N")
load("@hardware/cables.star", "TwoCore05", "Belden9842")
"#;

/// A harness of two sheets: `schematic`, which follows HEAD, and `layout`,
/// its layout sheet; written where the project's libraries are found.
fn harness(schematic: &str, layout: &str) -> Design {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "connectors-{}",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("plant.star"), format!("{HEAD}{schematic}")).unwrap();
    std::fs::write(root.join("plant.layout.star"), format!("{HEAD}{layout}")).unwrap();
    pf_eval::evaluate(&root.join("plant.star"))
        .unwrap_or_else(|e| panic!("{e}"))
        .design
}

static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn sheet(body: &str) -> Design {
    evaluate_source("plant.star", &format!("{HEAD}{body}"))
        .unwrap_or_else(|e| panic!("{e}"))
        .design
}

fn fails(body: &str, expected: &str) -> String {
    let error = evaluate_source("plant.star", &format!("{HEAD}{body}")).unwrap_err();
    assert!(
        error.diagnostic.message.contains(expected),
        "expected {expected:?} in: {error}"
    );
    error.diagnostic.at
}

#[test]
fn a_heavycon_is_a_housing_and_an_insert_and_a_misfit_stops_at_the_line() {
    let design = sheet(
        "a = Net('a')\n\
         Heavycon('X1', housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F, face1 = a, back1 = a)\n",
    );
    let x1 = design
        .instances
        .iter()
        .find(|i| i.path == "plant/X1")
        .unwrap();
    assert_eq!(x1.aspects["part"]["mpn"], "1648186");
    assert_eq!(x1.aspects["pf.parts"][0]["role"], "housing");
    assert_eq!(x1.aspects["pf.parts"][0]["part"]["mpn"], "1411322");
    // Eleven positions, each a face and a back joined by the contact.
    let ports = design
        .ports
        .iter()
        .filter(|p| p.instance == "plant/X1")
        .count();
    assert_eq!(ports, 22);
    let at = fails(
        "\nHeavycon('X1', housing = HC_STA_B10_BWD, insert = HC_B16_I_UT_M)\n",
        "housing HC-STA-B10-BWD-ELC-AL takes inserts B10, and insert HC-B 16-I-UT-M is B16; they do not fit",
    );
    assert!(at.starts_with("plant.star:8:"), "{at}");
}

/// A connector on a wall is seen as its housing, so a housing's solid is
/// the solid of every connector made with it; anything else is refused at
/// the line.
#[test]
fn a_heavycon_takes_its_housings_solid() {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("connectors-housing-solid");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("bwd.stp"), "ISO-10303-21;\n").unwrap();
    std::fs::write(
        root.join("plant.star"),
        format!("{HEAD}{}", "load('@pf/connector.star', 'Housing')\nload('@pf/components.star', 'Solid')\n\
         BWD = Housing('phoenix.HEAVYCON-B', 'HC-STA-B10-BWD-ELC-AL', 'receptacle', takes = ['B10'],\n\
             part = HC_STA_B10_BWD['part'], solid = Solid('bwd.stp', origin = (mm(1.43), mm(5.32), mm(0))))\n\
         Heavycon('X1', housing = BWD, insert = HC_B10_I_UT_F)\n\
         Heavycon('X2', housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F)\n"),
    )
    .unwrap();
    let design = pf_eval::evaluate(&root.join("plant.star"))
        .unwrap_or_else(|e| panic!("{e}"))
        .design;
    let aspects = |path: &str| {
        &(design.instances.iter())
            .find(|i| i.path == path)
            .unwrap()
            .aspects
    };
    let solid = &aspects("plant/X1")["solid"];
    assert!(
        solid["file"].as_str().unwrap().ends_with("bwd.stp"),
        "{solid}"
    );
    assert_eq!(solid["origin"][0]["value"], 1.43);
    assert!(aspects("plant/X2").get("solid").is_none());
    fails(
        "\nload('@pf/connector.star', 'Housing')\n\
         Housing('phoenix.HEAVYCON-B', 'H', 'receptacle', takes = ['B10'], solid = 'bwd.stp')\n",
        "a housing's solid is its model, Solid(...); got string",
    );
}

#[test]
fn a_d38999_part_number_is_derived_and_a_spare_cavity_bills_its_contact_and_plug() {
    let design = sheet(
        "D38999('P1', style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_N,\n\
             backshell = M85049_69_09N, back1 = Net('a'), back2 = Net('b'), back3 = NotConnected(),\n\
             back4 = NotConnected(), back5 = NotConnected(), back6 = NotConnected(), screen = Net('s'))\n",
    );
    let p1 = design
        .instances
        .iter()
        .find(|i| i.path == "plant/P1")
        .unwrap();
    assert_eq!(p1.aspects["part"]["mpn"], "D38999/26FA35SN");
    let parts = p1.aspects["pf.parts"].as_array().unwrap();
    let at3: Vec<_> = (parts.iter())
        .filter(|p| p["at"] == "back.3")
        .map(|p| p["part"]["mpn"].as_str().unwrap())
        .collect();
    assert_eq!(at3, ["M39029/56-348", "MS27488-22-2"]);
    assert_eq!(parts[0]["part"]["mpn"], "M85049/69-09N");
    // The cavity brings its contact: the conductor alone, and the landing
    // states the contact and the conductors it takes.
    let landing = &design.types["d38999.D38999_26FA35SN"]["landing"]["back.1"];
    assert_eq!(landing["contact"]["parts"][0]["mpn"], "M39029/56-348");
    // A backshell that does not fit the shell stops at the line.
    fails(
        "\nD38999('P2', style = PLUG, arrangement = A_11_98, contacts = SOCKETS, key = KEY_N, backshell = M85049_69_09N)\n",
        "backshell M85049/69-09N fits shell size 9, and arrangement 11-98 is shell size 11",
    );
    // A conductor outside the contact's range fails the contact check.
    let mut design = harness(
        "n = Net('n')\n\
         p1 = D38999('P1', style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_N, back1 = n)\n\
         p2 = D38999('P2', style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_N, back1 = n)\n",
        "load('@hardware/cables.star', 'hookup_wire')\nload('@pf/colours.star', 'RD')\n\
         Thick = hookup_wire(RD, gauge = mm2(2.5))\nThick('W9', p1.back1, p2.back1, length = mm(300))\n",
    );
    pf_wiring::realize(&mut design).unwrap();
    let wires = conductors(&design).unwrap();
    let fit = pf_checks::fit(&design, &wires).unwrap();
    let back1 = fit
        .iter()
        .find(|f| f.id == "fit:plant/P1:1")
        .unwrap_or_else(|| panic!("{fit:?}"));
    assert_ne!(back1.outcome, Outcome::Pass, "{back1:?}");
}

#[test]
fn two_d38999_mate_only_with_one_arrangement_opposite_contacts_and_one_key() {
    let check = |a: &str, b: &str| {
        let design = sheet(&format!(
            "x = Net('x')\nD38999('P1', style = PLUG, {a}, face1 = x)\n\
             D38999('J1', style = JAM_NUT, {b}, face1 = x)\n"
        ));
        let found = mates(&design).unwrap();
        let findings = pf_checks::mating(&design, &found).unwrap();
        findings
            .into_iter()
            .find(|f| f.check == "mating-interface")
            .unwrap()
    };
    let good = check(
        "arrangement = A_9_35, contacts = SOCKETS, key = KEY_N",
        "arrangement = A_9_35, contacts = PINS, key = KEY_N",
    );
    assert_eq!(good.outcome, Outcome::Pass, "{}", good.message);
    let keyed = check(
        "arrangement = A_9_35, contacts = SOCKETS, key = KEY_N",
        "arrangement = A_9_35, contacts = PINS, key = KEY_A",
    );
    // Each says why the two are a pair at all, and what a sheet writes
    // that does not mean them to be: two sockets whose faces share a net
    // are taken to plug into each other.
    let why = "J1 and P1 are taken to mate with each other, as their faces share x: a net on the \
               faces of two connectors is how a sheet says they plug together. If they do not, put each \
               face on a net of its own, the one it shares with what plugs into it, and join the two \
               behind it, on their back ports or through a part";
    assert_eq!(
        keyed.message,
        format!("the keying differs: plant/J1 is keyed A and plant/P1 N; {why}")
    );
    let same = check(
        "arrangement = A_9_35, contacts = SOCKETS, key = KEY_N",
        "arrangement = A_9_35, contacts = SOCKETS, key = KEY_N",
    );
    assert_eq!(
        same.message,
        format!(
            "the contacts are not opposite: plant/J1 and plant/P1 both have socket contacts; {why}"
        )
    );
}

#[test]
fn a_mate_pairs_cavities_by_position_and_every_cavity_is_connected_or_spare() {
    let design = sheet(
        "a = Net('a')\nb = Net('b')\n\
         Heavycon('X1', housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F, face1 = a, face2 = b,\n\
             back1 = a, back2 = b, back3 = NotConnected(), back4 = NotConnected(), back5 = NotConnected(),\n\
             back6 = NotConnected(), back7 = NotConnected(), back8 = NotConnected(), back9 = NotConnected(),\n\
             back10 = NotConnected(), backPE = NotConnected())\n\
         Heavycon('X2', housing = HC_STA_B10_HLFD, insert = HC_B10_I_CT_M, face1 = a, face2 = b,\n\
             back1 = a, back2 = b)\n",
    );
    let [mate] = &mates(&design).unwrap()[..] else {
        panic!("one mate")
    };
    // Eleven pairs by position, spare cavities too; two carry a net.
    assert_eq!(mate.pairs.len(), 11);
    assert_eq!(
        mate.pairs[0],
        ["plant/X1:face.1".to_owned(), "plant/X2:face.1".to_owned()]
    );
    assert_eq!(mate.nets, ["plant/net:a", "plant/net:b"]);
    let wires = conductors(&design).unwrap();
    let pinout = pf_checks::pinout(&design, &wires).unwrap();
    let left: Vec<_> = pinout.iter().map(|f| f.message.as_str()).collect();
    // X1 states every cavity; X2 leaves nine out.
    assert_eq!(left.len(), 9, "{left:?}");
    assert!(left
        .iter()
        .all(|m| m
            .ends_with("of X2 is neither connected nor spare: pass it a net, or NotConnected()")));
}

#[test]
fn a_face_takes_the_interface_of_its_mate_whole_and_a_field_that_is_no_cavity_stops_at_the_line() {
    const MATES: &str = "Wall = interface(pin1 = Net, pin2 = Net, PE = Net)\nPlate = interface(A = Net, C = Net)\n\
        Loop = interface(p = Net, n = Net)\nNested = interface(pin1 = Loop)\nOdd = interface(pinPE = Net)\n\
        wall = Wall('wall')\nplate = Plate('plate')\n";
    // A face given whole lands field by field, as though each cavity were
    // passed alone: the same ports on the same nets, and the same mates.
    let whole = sheet(&format!(
        "{MATES}\
         Heavycon('X1', housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F, face = wall)\n\
         Heavycon('X2', housing = HC_STA_B10_HLFD, insert = HC_B10_I_CT_M, face = wall)\n\
         D38999('P1', style = PLUG, arrangement = A_11_98, contacts = SOCKETS, key = KEY_N, face = plate)\n\
         D38999('J1', style = JAM_NUT, arrangement = A_11_98, contacts = PINS, key = KEY_N, face = plate)\n"
    ));
    let each = sheet(&format!(
        "{MATES}\
         Heavycon('X1', housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F,\n\
             face1 = wall.pin1, face2 = wall.pin2, facePE = wall.PE)\n\
         Heavycon('X2', housing = HC_STA_B10_HLFD, insert = HC_B10_I_CT_M,\n\
             face1 = wall.pin1, face2 = wall.pin2, facePE = wall.PE)\n\
         D38999('P1', style = PLUG, arrangement = A_11_98, contacts = SOCKETS, key = KEY_N,\n\
             faceA = plate.A, faceC = plate.C)\n\
         D38999('J1', style = JAM_NUT, arrangement = A_11_98, contacts = PINS, key = KEY_N,\n\
             faceA = plate.A, faceC = plate.C)\n"
    ));
    assert_eq!(whole.ports, each.ports);
    assert_eq!(whole.nets, each.nets);
    let nets: Vec<_> = mates(&whole)
        .unwrap()
        .iter()
        .map(|mate| mate.nets.clone())
        .collect();
    assert_eq!(
        nets,
        [
            vec!["plant/net:plate.A", "plant/net:plate.C"],
            vec![
                "plant/net:wall.PE",
                "plant/net:wall.pin1",
                "plant/net:wall.pin2"
            ]
        ]
    );
    // A face that is not its insert's cavities stops at the sheet line
    // that passed it.
    let x1 = "Heavycon('X1', housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F";
    for (given, expected) in [
        (
            "face = wall, face1 = plate.A",
            "X1: cavity 1 is given through both face and face1; a cavity is given once",
        ),
        (
            "face = plate",
            "X1: face is given an interface with a field A, and insert HC-B 10-I-UT-F has cavities 1, 2",
        ),
        (
            "face = Loop('l')",
            "a field of a mate's interface is a cavity, A, or pin1 for cavity 1",
        ),
        (
            "face = Odd('o')",
            "X1: face is given an interface with a field pinPE, and insert HC-B 10-I-UT-F has cavities 1, 2",
        ),
        (
            "face = Nested('n')",
            "X1: face is given an interface whose field pin1 is an interface itself; a cavity carries one net",
        ),
        (
            "face = Wall",
            "X1: face takes one instance of the interface its mate carries, whose fields are the cavities, such as lox; got the interface, not an instance of it",
        ),
        (
            "face = plate.A",
            "X1: face takes one instance of the interface its mate carries, whose fields are the cavities, such as lox; got a net",
        ),
    ] {
        let at = fails(&format!("{MATES}{x1}, {given})\n"), expected);
        assert!(at.starts_with("plant.star:14:"), "{given}: {at}");
    }
}

#[test]
fn a_harness_states_its_sections_and_the_crate_derives_its_board_and_its_lengths() {
    let design = harness(
        "a = Net('a')\nb = Net('b')\nc = Net('c')\n\
         x1 = Heavycon('X1', housing = HC_STA_B10_HLFD, insert = HC_B10_I_CT_M, face1 = a, face2 = b, face3 = c)\n",
        "load('@pf/harness.star', 'Breakout', 'Section')\n\
         w1 = TwoCore05('W1', a1 = x1.back1, a2 = x1.back2)\n\
         w2 = TwoCore05('W2', length = mm(500), a1 = x1.back3)\n\
         b1 = Breakout('B1')\n\
         Section(x1, b1, mm(800))\nSection(b1, w1.b, mm(300))\nSection(b1, w2.b, mm(450))\n\
         NotConnected(w2.a2)\nNotConnected(w2.b2)\n\
         Harness(name = 'H1')\n",
    );
    let built = pf_build::derive(design, vec![]).unwrap();
    let harness = &built.derived.harnesses[0];
    // A node per point, a segment per section, in sheet order.
    assert_eq!(harness.segments.len(), 3);
    assert_eq!(harness.segments["S1"].from, "X1");
    assert_eq!(harness.segments["S1"].to, "B1");
    assert!(harness.nodes.contains_key("W1.b"));
    // The trunk carries both cables; each branch one.
    assert_eq!(harness.segments["S1"].members.len(), 2);
    assert_eq!(harness.segments["S2"].members[0].path, "plant/W1");
    // W1 states no length and takes its route's; W2 states 500 mm, and its
    // route is 1250: short.
    let w1 = built
        .design
        .instances
        .iter()
        .find(|i| i.path == "plant/W1")
        .unwrap();
    assert_eq!(w1.attributes["length"]["value"], 1100.0);
    let short = built
        .derived
        .findings
        .iter()
        .find(|f| f.id == "route-length:plant/W2")
        .unwrap();
    assert_eq!(short.outcome, Outcome::Fail, "{}", short.message);
    // The trunk is drawn from X1, the branches off it.
    assert_eq!(harness.nodes["X1"].at, [0.0, 0.0]);
    assert_eq!(harness.nodes["B1"].at, [240.0, 0.0]);
    assert_eq!(harness.segments["S1"].length, Some(800.0));
}

#[test]
fn a_formboard_file_beside_sections_only_pins_the_nodes_someone_moved() {
    let design = harness(
        "x1 = Heavycon('X1', housing = HC_STA_B10_HLFD, insert = HC_B10_I_CT_M)\n",
        "load('@pf/harness.star', 'Breakout', 'Section')\n\
         w1 = TwoCore05('W1', a1 = x1.back1, a2 = x1.back2)\n\
         b1 = Breakout('B1')\nSection(x1, b1, mm(800))\nSection(b1, w1.b, mm(300))\nHarness(name = 'H1')\n",
    );
    let pins =
        pf_harness::Formboard::parse(r#"{"units": "mm", "nodes": {"B1": {"at": [700, 120]}}}"#)
            .unwrap();
    let derived = pf_harness::sections::solve(&design, "plant", Some(&pins))
        .unwrap()
        .unwrap();
    assert_eq!(derived.board.nodes["B1"].at, [700.0, 120.0]);
    assert_eq!(derived.board.nodes["X1"].at, [0.0, 0.0]);
    // A file that states a section beside a sheet that states its own is
    // refused, and so is a pin no section reaches.
    let segment = pf_harness::Formboard::parse(
        r#"{"units": "mm", "nodes": {"B1": {"at": [0, 0]}, "X": {"at": [1, 0]}}, "segments": {"S1": {"from": "B1", "to": "X"}}}"#,
    )
    .unwrap();
    assert!(
        pf_harness::sections::solve(&design, "plant", Some(&segment))
            .unwrap()
            .is_err()
    );
    let stray = pf_harness::Formboard::parse(r#"{"units": "mm", "nodes": {"B9": {"at": [0, 0]}}}"#)
        .unwrap();
    let error = pf_harness::sections::solve(&design, "plant", Some(&stray))
        .unwrap()
        .unwrap_err();
    assert_eq!(
        error.0,
        "the formboard file pins B9, which no section of the sheet reaches"
    );
}

#[test]
fn a_harness_names_its_markers_once_and_every_label_text_is_derived_from_designators() {
    let design = harness(
        "w1 = Net('W1')\nw2 = Net('W2')\nw3 = [Net(['W3', n]) for n in ['1', '2']]\n\
         x1 = Heavycon('X1', housing = HC_STA_B10_HLFD, insert = HC_B10_I_CT_M, back1 = w1, back2 = w2,\n\
             back3 = w3[0], back4 = w3[1])\n\
         x2 = Heavycon('X2', housing = HC_STA_B10_HLFD, insert = HC_B10_I_CT_M, back1 = w1, back2 = w2,\n\
             back3 = w3[0], back4 = w3[1])\n",
        "load('@pf/harness.star', 'Labels', 'Section')\n\
         load('@hardware/cables.star', 'ThinWire', 'ThickWire')\n\
         load('@hardware/markers.star', 'TMS_SCE_1_4', 'TMS_SCE_1_8')\n\
         ThinWire('W1', x1.back1, x2.back1)\nThickWire('W2', x1.back2, x2.back2)\n\
         TwoCore05('W3', a1 = x1.back3, a2 = x1.back4, b1 = x2.back3, b2 = x2.back4)\n\
         Section(x1, x2, mm(600))\n\
         Labels(conductor = TMS_SCE_1_8, cable = TMS_SCE_1_4)\n\
         Harness(name = 'H1')\n",
    );
    let built = pf_build::derive(design, vec![]).unwrap();
    let harness = &built.derived.harnesses[0];
    let texts: Vec<&str> = harness.labels.iter().map(|l| l.text.as_str()).collect();
    // A conductor's label at each end names it and where it lands, a
    // cable's core by the cable and the core; a cable's at each end names
    // the cable.
    assert!(
        texts.contains(&"W1 X1-1") && texts.contains(&"W1 X2-1"),
        "{texts:?}"
    );
    assert!(texts.contains(&"W3/2 X2-4"), "{texts:?}");
    assert_eq!(texts.iter().filter(|t| **t == "W3").count(), 2, "{texts:?}");
    // Every label sits at the node of the part it lands on.
    assert!(harness
        .labels
        .iter()
        .filter(|l| l.text == "W1 X1-1")
        .all(|l| l.at.as_deref() == Some("X1")));
    // W2's insulation, 3.4 mm, is too thick for the 1/8 marker.
    let unfit: Vec<_> = built
        .derived
        .findings
        .iter()
        .filter(|f| f.check == "label-fit")
        .collect();
    assert_eq!(unfit.len(), 2, "{unfit:?}");
    assert!(
        unfit[0]
            .message
            .contains("TMS-SCE-1/8-2.0-9 fits 1.1 mm to 2.6 mm"),
        "{}",
        unfit[0].message
    );
    // The bill counts the markers.
    let bom = pf_build::bom(&built);
    let lines = bom
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["items"].as_array().unwrap());
    let eighth = lines
        .clone()
        .find(|l| l["part"]["mpn"] == "TMS-SCE-1/8-2.0-9")
        .unwrap();
    assert_eq!(eighth["quantity"], 8, "{eighth}");
}

#[test]
fn explicit_runs_and_service_loops_are_independent_of_the_diagram_and_cover() {
    let design = harness(
        "a = Net('a')\nb = Net('b')\nc = Net('c')\n\
         x1 = Heavycon('X1', housing = HC_STA_B10_HLFD, insert = HC_B10_I_CT_M, back1 = a, back2 = b, back3 = c)\n\
         x2 = Heavycon('X2', housing = HC_STA_B10_HLFD, insert = HC_B10_I_CT_M, back1 = a, back2 = b, back3 = c)\n",
        "load('@pf/harness.star', 'Breakout', 'Section')\n\
         load('@hardware/cables.star', 'ThinWire')\n\
         load('@hardware/sleeving.star', 'PTN0_25')\n\
         w = TwoCore05('W1', a1 = x1.back1, a2 = x1.back2, b1 = x2.back1, b2 = x2.back2)\n\
         lead = ThinWire('L', x1.back3, x2.back3, length = mm(420))\n\
         b1 = Breakout('B')\n\
         Section(x1, x2, mm(200), name = 'DIRECT')\n\
         Section(x1, b1, mm(300), name = 'TRUNK', label = 'Main leg', cover = PTN0_25, allowance = mm(30), carries = [w, lead])\n\
         Section(b1, x2, mm(100), allowance = mm(10), carries = [w, lead])\n\
         Harness(name = 'H')\n",
    );
    let built = pf_build::derive(design, vec![]).unwrap();
    let h = &built.derived.harnesses[0];
    assert_eq!(h.segments["TRUNK"].label.as_deref(), Some("Main leg"));
    assert_eq!(h.routes.len(), 2);
    for route in &h.routes {
        assert_eq!(route.segments, ["TRUNK", "S3"]);
        assert_eq!(route.length, Some(400.0));
        assert_eq!(route.allowance, Some(40.0));
    }
    assert!(built
        .derived
        .findings
        .iter()
        .any(|f| f.check == "route-length"
            && f.outcome == Outcome::Fail
            && f.message.contains("20 mm short")));
    let cuts = pf_build::cutlist(&built);
    let rows = cuts.as_array().unwrap();
    let cable = rows.iter().find(|r| r["instance"] == "plant/W1").unwrap();
    assert_eq!(cable["length"]["value"], 440.0);
    assert_eq!(cable["route"]["allowance"]["value"], 40.0);
    assert_eq!(
        rows.iter().find(|r| r["section"] == "TRUNK").unwrap()["length"]["value"],
        300.0
    );
    assert_eq!(
        rows.iter().find(|r| r["designator"] == "L").unwrap()["length"]["value"],
        420
    );
    let rebuilt = pf_build::derive(built.design, vec![]).unwrap();
    assert_eq!(rebuilt.derived.harnesses, built.derived.harnesses);
    assert_eq!(pf_build::cutlist(&rebuilt), cuts);
}

#[test]
fn the_box_needs_its_supply_on_the_input_even_when_the_output_is_bridged() {
    let check = |pins: &str| {
        let design = sheet(&format!(
            r#"
load("@hardware/beckhoff.star", "EP2028_0032", "ZK2030_1200_SOCKET")
a = Net()
b = Net()
c = Net()
d = Net()
e = Net()
ZK2030_1200_SOCKET("W.S", face1 = a, face2 = b, face3 = c, face4 = d, face5 = e)
EP2028_0032("A1", {pins})
"#
        ));
        let built = pf_build::derive(design, vec![]).unwrap();
        let mut findings = built
            .derived
            .findings
            .into_iter()
            .filter(|f| f.check == "supply-input");
        let finding = findings.next().unwrap();
        assert_eq!(finding.id, "supply-input:plant/A1:X60");
        assert!(findings.next().is_none());
        finding
    };
    let outlet = check("x611 = a, x612 = b, x613 = c, x614 = d, x615 = e");
    assert_eq!(outlet.outcome, Outcome::Fail);
    assert_eq!(outlet.subjects.len(), 5);
    assert!(outlet.message.contains("A1 supply input X60"));
    let partial = check("x601 = a, x602 = b, x603 = c, x604 = d, x605 = NotConnected()");
    assert_eq!(partial.outcome, Outcome::Fail);
    assert_eq!(partial.subjects, ["plant/A1:X60.5"]);
    assert_eq!(
        check("x601 = a, x602 = b, x603 = c, x604 = d, x605 = e").outcome,
        Outcome::Pass
    );
}
