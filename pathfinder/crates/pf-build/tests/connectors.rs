//! Configured connectors: HEAVYCON and D38999 are a housing, an insert and
//! contacts chosen by value; what mates is derived by position; every
//! cavity is connected or spare.
use pf_eval::evaluate_source;
use pf_ir::Design;

const HEAD: &str = r#"
load("@hardware/heavycon.star", "Heavycon", "HC_STA_B10_BWD", "HC_STA_B10_HLFD", "HC_B10_I_UT_F",
     "HC_B10_I_CT_M", "HC_B16_I_UT_M")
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
    assert!(at.starts_with("plant.star:6:"), "{at}");
}
