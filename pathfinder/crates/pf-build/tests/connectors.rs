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
        "a = Net('a')\nw = TwoCore05('W1', length = mm(1000))\n\
         Heavycon('X1', housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F, face1 = a, back1 = w.a1)\n",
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

#[test]
fn a_d38999_part_number_is_derived_and_a_spare_cavity_bills_its_contact_and_plug() {
    let design = sheet(
        "w = Belden9842('W3', length = mm(500))\n\
         D38999('P1', style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_N,\n\
             backshell = M85049_69_09N, back1 = w.a1, back2 = w.a2, back3 = NotConnected(),\n\
             back4 = NotConnected(), back5 = NotConnected(), back6 = NotConnected(), screen = w.aS)\n",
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
    let mut design = sheet(
        "load('@hardware/cables.star', 'hookup_wire')\nload('@pf/colours.star', 'RD')\n\
         Thick = hookup_wire(RD, gauge = mm2(2.5))\nw = Thick('W9', length = mm(300))\n\
         D38999('P1', style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_N, back1 = w)\n\
         D38999('P2', style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_N, back1 = w)\n",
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
    assert_eq!(
        keyed.message,
        "the keying differs: plant/J1 is keyed A and plant/P1 N"
    );
    let same = check(
        "arrangement = A_9_35, contacts = SOCKETS, key = KEY_N",
        "arrangement = A_9_35, contacts = SOCKETS, key = KEY_N",
    );
    assert_eq!(
        same.message,
        "the contacts are not opposite: plant/J1 and plant/P1 both have socket contacts"
    );
}

#[test]
fn a_mate_pairs_cavities_by_position_and_every_cavity_is_connected_or_spare() {
    let design = sheet(
        "a = Net('a')\nb = Net('b')\nw = TwoCore05('W1', length = mm(1000))\nv = TwoCore05('W2', length = mm(1000))\n\
         Heavycon('X1', housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F, face1 = a, face2 = b,\n\
             back1 = w.a1, back2 = w.a2, back3 = NotConnected(), back4 = NotConnected(), back5 = NotConnected(),\n\
             back6 = NotConnected(), back7 = NotConnected(), back8 = NotConnected(), back9 = NotConnected(),\n\
             back10 = NotConnected(), backPE = NotConnected())\n\
         Heavycon('X2', housing = HC_STA_B10_HLFD, insert = HC_B10_I_CT_M, face1 = a, face2 = b,\n\
             back1 = v.a1, back2 = v.a2)\n",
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
    assert!(left.iter().all(|m| m.ends_with(
        "of X2 is neither connected nor spare: pass it a net or a conductor, or NotConnected()"
    )));
}
