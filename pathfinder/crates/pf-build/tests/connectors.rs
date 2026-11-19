//! Configured connectors: HEAVYCON and D38999 are a housing, an insert and
//! contacts chosen by value; what mates is derived by position; every
//! cavity is connected or spare.
use pf_aspects::{conductors, Outcome};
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
