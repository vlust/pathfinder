//! Exercise library declarations and project policy through ordinary sheets.
use pf_aspects::{Finding, Outcome};
use pf_ir::Design;
use std::sync::atomic::{AtomicUsize, Ordering};

const PARTS: &str = r#"
load("@pf/components.star", "ComponentType")
load("@pf/specs.star", "Landing")
point = Landing(source = "test point")
load("@pf/power.star", "Power", "Consumer", "DcSource", "FuseHolder", "Outputs", "PowerContact", "ReturnPath")
Supply = ComponentType("t.Supply", pins = ["p", "n"], aspects = Power(DcSource("p", "n", A(2))))
Coupler = ComponentType("t.Coupler", pins = ["a", "b"], nets = [["a", "b"]], landing = {"a": point},
    aspects = Power(PowerContact("a", "b", mA(900))))
Card = ComponentType("t.Card", pins = ["p", "n", "a", "b"],
    landing = {"a": point, "n": point}, aspects = Power(Outputs("p", "n", ["a", "b"], each = mA(500), total = mA(800))))
Lamp = ComponentType("t.Lamp", pins = ["p", "n"], landing = {"p": point, "n": point}, aspects = Power(Consumer("p", "n", mA(500))))
Mystery = ComponentType("t.Mystery", pins = ["p", "n"])
Shunt = ComponentType("t.Shunt", pins = ["p", "n"], aspects = Power(ReturnPath("p", "n")))
"#;

const FEED: &str = r#"
v = Net("24V")
g = Net("0V")
f = Net("FUSED")
p = Net("PC")
a = Net("OUT1")
b = Net("OUT2")
g1 = Supply("G1", p = v, n = g)
f1 = PT_4_HESI("F1", p1 = v, p2 = f, cartridge = link)
k1 = Coupler("K1", a = f, b = p)
k2 = Card("K2", p = p, n = g, a = a, b = b)
h1 = Lamp("H1", p = a, n = g)
"#;

fn sheet(body: &str) -> Design {
    with_layout(body, "", "None")
}

fn fused(body: &str) -> Design {
    with_layout(body, "", "SPT_5X20_T1A")
}

fn with_layout(body: &str, layout: &str, link: &str) -> Design {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("power-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("parts.star"), PARTS).unwrap();
    std::fs::write(
        root.join("plant.star"),
        format!(
            r#"
load("parts.star", "Supply", "Coupler", "Card", "Lamp", "Mystery", "Shunt")
load("@pf/power.star", "PowerStudy")
load("@hardware/phoenix.star","PT_4_HESI")
load("@hardware/schurter.star","SPT_5X20_T1A")
link = {link}
{FEED}
{body}
"#
        ),
    )
    .unwrap();
    std::fs::write(root.join("plant.layout.star"), layout).unwrap();
    pf_eval::evaluate(&root.join("plant.star"))
        .unwrap_or_else(|e| panic!("{e}"))
        .design
}

fn result<'a>(checks: &'a [Finding], id: &str, expected: Outcome) -> &'a Finding {
    let found = checks
        .iter()
        .find(|f| f.id == id)
        .unwrap_or_else(|| panic!("{id} absent in {checks:?}"));
    assert_eq!(found.outcome, expected, "{}", found.message);
    found
}

#[test]
fn shared_contact_and_bank_can_fail_while_every_channel_passes() {
    let design = fused(
        r#"
h2 = Lamp("H2", p = b, n = g)
h3 = Lamp("H3", p = f, n = g)
PowerStudy()
"#,
    );
    let built = pf_build::derive(design, vec![]).unwrap();
    let bom = pf_build::bom(&built);
    let links: Vec<_> = bom[0]["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["part"]["mpn"] == "0001.2504")
        .collect();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0]["quantity"], 1);
    assert_eq!(links[0]["fitted"][0]["component"], "plant/F1");
    let f = &built.derived.findings;
    for pin in ["a", "b"] {
        result(f, &format!("power-output:plant/K2:{pin}"), Outcome::Pass);
    }
    result(f, "power-bank:plant/K2:p", Outcome::Fail);
    let contact = result(f, "power-contact:plant/K1:b", Outcome::Fail);
    assert!(contact.message.contains("1000 mA / 900 mA"));
    assert!(!contact.coverage.contains(&"plant/H3".into()));
    let fuse = result(f, "power-fuse:plant/F1:2", Outcome::Fail);
    assert!(fuse.message.contains("1500 mA / 1000 mA"));
    let source = result(f, "power-source:plant/G1:p", Outcome::Pass);
    assert!(source.message.contains("1500 mA / 2000 mA"));
}

#[test]
fn policy_tightens_one_budget_and_an_empty_holder_has_no_rating() {
    let design = sheet(r#"PowerStudy(reserve = {"output": percent(10)})"#);
    let f = pf_power::check(&design, &[]).unwrap();
    assert!(result(&f, "power-output:plant/K2:a", Outcome::Advisory)
        .message
        .contains("450 mA"));
    result(&f, "power-contact:plant/K1:b", Outcome::Pass);
    assert!(result(&f, "power-fuse:plant/F1:2", Outcome::Insufficient)
        .message
        .contains("missing fuse cartridge"));
    result(&f, "power-source:plant/G1:p", Outcome::Pass);
    assert!(pf_power::check(&sheet(""), &[]).unwrap().is_empty());
}

#[test]
fn unknowns_propagate_but_cannot_mask_an_overload() {
    let f = pf_power::check(
        &sheet(
            r#"
h2 = Lamp("H2", p = a, n = g)
h3 = Mystery("H3", p = a, n = g)
PowerStudy()
"#,
        ),
        &[],
    )
    .unwrap();
    let output = result(&f, "power-output:plant/K2:a", Outcome::Fail);
    assert!(output.message.contains("unknown draw at plant/H3:p"));
    result(&f, "power-source:plant/G1:p", Outcome::Insufficient);
}

#[test]
fn returns_follow_declared_inputs_only() {
    for (part, outcome) in [("Shunt", Outcome::Pass), ("Mystery", Outcome::Insufficient)] {
        let f = pf_power::check(
            &sheet(&format!(
                r#"
r = Net("ret")
h2 = Lamp("H2", p = b, n = r)
s = {part}("S", p = r, n = g)
PowerStudy()
"#
            )),
            &[],
        )
        .unwrap();
        result(&f, "power-output:plant/K2:b", outcome);
        result(&f, "power-source:plant/G1:p", outcome);
    }
}

#[test]
fn parallel_and_cyclic_feeds_are_not_assigned_an_arbitrary_split() {
    for extra in [
        r#"g2 = Supply("G2", p = v, n = g)"#,
        r#"f2 = PT_4_HESI("F2", p1 = f, p2 = v)"#,
    ] {
        let f = pf_power::check(&sheet(&format!("{extra}\nPowerStudy()")), &[]).unwrap();
        result(&f, "power-source:plant/G1:p", Outcome::Insufficient);
        result(&f, "power-output:plant/K2:a", Outcome::Insufficient);
    }
}

#[test]
fn rail_order_temperature_and_input_conversion_are_independent_of_field_loads() {
    // Six serial terminals at 170 mA typical each. Their bus draws 1020 mA.
    // The coupler's upstream input is 70 + 1020 / 4 = 325 mA.
    for (ambient, outcome) in [(55, Outcome::Insufficient), (56, Outcome::Advisory)] {
        let design = pf_eval::evaluate_source(
            "plant.star",
            &format!(
                r#"
load("@hardware/beckhoff.star","EK1100","EL6021","EL9011")
load("@hardware/phoenix.star","QUINT4_PS_1AC_24DC_5")
load("@pf/power.star","PowerStudy")
v = Net("24V")
g = Net("0V")
g1 = QUINT4_PS_1AC_24DC_5("G1", p = v, n = g)
k1 = EK1100("K1", us_p = v, us_n = g, up_p = v, up_n = g)
cards = [EL6021("K%d" % i) for i in range(2, 8)]
k8 = EL9011("K8")
PowerStudy(ambient = degC({ambient}))
"#
            ),
        )
        .unwrap_or_else(|e| panic!("{e}"))
        .design;
        let row: Vec<_> = (1..=8).map(|i| format!("plant/K{i}")).collect();
        let f = pf_power::check(&design, std::slice::from_ref(&row)).unwrap();
        let bus = result(&f, "power-bus:plant/K1", outcome);
        assert!(bus.message.contains("1020 mA"));
        assert!(result(&f, "power-source:plant/G1:+", Outcome::Insufficient)
            .message
            .contains("325 mA"));
        let broken = pf_power::check(&design, &[row[..4].to_vec(), row[4..].to_vec()]).unwrap();
        let bus = result(&broken, "power-bus:plant/K1", Outcome::Insufficient);
        assert!(bus.message.contains("510 mA") && bus.message.contains("incomplete"));
        result(&broken, "power-bus:plant/K5", Outcome::Insufficient);
    }
}

#[test]
fn dc_drop_uses_both_cores_and_requires_current_and_resistance() {
    // At 1 A, 9 m each way at 40 Ω/km drops 0.72 V, exactly 3% of 24 V.
    let design = with_layout(
        "",
        r#"
load("@hardware/cables.star","TwoCore05")
w = TwoCore05("W", length = mm(9000), a1 = k2.a, a2 = k2.n, b1 = h1.p, b2 = h1.n)
require("voltage-drop", at = w, max_percent = 3, voltage = V(24), current = mA(1000), resistance_per_km = ohm(40))
require("voltage-drop", at = w, max_percent = 3, voltage = V(24), current = A(2), resistance_per_km = ohm(40))
require("voltage-drop", at = w, max_percent = 3, voltage = V(24))
"#,
        "None",
    );
    let f = pf_checks::requirements(&design, &design.nodes().unwrap()).unwrap();
    assert!(result(&f, "voltage-drop:plant#0", Outcome::Pass)
        .message
        .contains("0.7200 V"));
    assert!(result(&f, "voltage-drop:plant#1", Outcome::Fail)
        .message
        .contains("6.000%"));
    assert!(result(&f, "voltage-drop:plant#2", Outcome::Insufficient)
        .message
        .contains("current in A, resistance_per_km"));
}

#[test]
fn the_nearest_fuse_ceiling_is_independent_of_draw_and_reserve() {
    let f = pf_power::check(
        &fused(
            r#"
load("@pf/power.star","RequireFuse")
RequireFuse(at = k1.a, maximum = A(1))
RequireFuse(at = k2.p, maximum = mA(750))
RequireFuse(at = k2.p, maximum = A(3))
RequireFuse(at = f1.p1, maximum = A(1))
RequireFuse(at = h1.p, maximum = A(1))
PowerStudy(reserve = {"fuse": percent(25)})
"#,
        ),
        &[],
    )
    .unwrap();
    result(&f, "power-fuse:plant/F1:2", Outcome::Pass);
    result(&f, "power-fuse-limit:plant/K1:a", Outcome::Pass);
    result(&f, "power-fuse-limit:plant/K2:p", Outcome::Fail);
    result(&f, "power-fuse-limit:plant/F1:1", Outcome::Fail);
    result(&f, "power-fuse-limit:plant/H1:p", Outcome::Insufficient);
}

#[test]
fn passive_spacing_is_independent_of_bus_current() {
    let design = pf_eval::evaluate_source(
        "plant.star",
        r#"
load("@hardware/beckhoff.star","EK1100","EL9187","EL6021","EL9011")
load("@pf/power.star","PowerStudy")
k1 = EK1100("K1")
cards = [EL9187("K%d" % i) for i in range(2, 5)]
active = EL6021("K5")
end = EL9011("K6")
PowerStudy(ambient = degC(40))
"#,
    )
    .unwrap_or_else(|e| panic!("{e}"))
    .design;
    let check = |order: [i32; 6]| {
        pf_power::check(
            &design,
            &[order.iter().map(|n| format!("plant/K{n}")).collect()],
        )
        .unwrap()
    };
    let f = check([1, 2, 3, 4, 5, 6]);
    result(&f, "power-bus-spacing:plant/K4", Outcome::Fail);
    let g = check([1, 2, 3, 5, 4, 6]);
    assert!(!g.iter().any(|f| f.check == "power-bus-spacing"));
    for row in [f, g] {
        assert!(result(&row, "power-bus:plant/K1", Outcome::Insufficient)
            .message
            .contains("170 mA"));
    }
}

#[test]
fn a_wire_can_require_a_smaller_fuse_than_the_terminal() {
    let design = with_layout(
        r#"
PowerStudy()
"#,
        r#"
load("@hardware/cables.star","HookupWire")
load("@pf/power.star","RequireFuse")
w = HookupWire("W", f1.p2, k1.a, colour = "RD", gauge = mm2(0.5))
RequireFuse(at = w, maximum = mA(750))
"#,
        "SPT_5X20_T1A",
    );
    let checks = pf_power::check(&design, &[]).unwrap();
    let finding = result(
        &checks,
        "power-fuse-limit:plant/connection:W",
        Outcome::Fail,
    );
    assert!(finding.coverage.contains(&"plant/F1".into()));
}

#[test]
fn the_catalogue_link_supplies_its_own_rating_and_must_fit_the_holder() {
    let source = r#"
load("@hardware/phoenix.star","PT_4_HESI")
load("@hardware/schurter.star","SPT_5X20_T4A")
load("@hardware/bourns.star","SF_1206S300")
load("@pf/power.star","PowerStudy")
f = PT_4_HESI("F", cartridge = SPT_5X20_T4A)
PowerStudy()
"#;
    let design = pf_eval::evaluate_source("plant.star", source)
        .unwrap()
        .design;
    let findings = pf_power::check(&design, &[]).unwrap();
    let fuse = result(&findings, "power-fuse:plant/F:2", Outcome::Insufficient);
    assert!(fuse.message.contains("4000 mA") && fuse.message.contains("0001.2510"));
    let bad = source.replace("cartridge = SPT_5X20_T4A", "cartridge = SF_1206S300");
    assert!(pf_eval::evaluate_source("plant.star", &bad)
        .unwrap_err()
        .to_string()
        .contains("does not fit"));
}

#[test]
fn current_paths_and_ratings_are_independent_of_policy() {
    let study = |policy| pf_power::analyse(&sheet(policy), &[]).unwrap();
    let normal = study("PowerStudy()");
    let reserved = study(r#"PowerStudy(reserve = {"output": percent(20)})"#);
    assert_eq!(normal.readings, reserved.readings);
    let at = |pin: &str| normal.readings.iter().find(|r| r.at == pin).unwrap();
    let lamp = at("plant/H1:p");
    assert_eq!(lamp.current_ma, Some(500.0));
    assert_eq!(
        lamp.upstream,
        ["plant/K2:a", "plant/K1:b", "plant/F1:2", "plant/G1:p"]
    );
    assert_eq!(at("plant/K2:a").rating_ma, Some(500.0));
    assert_eq!(at("plant/F1:2").rating_ma, None);
    result(&normal.findings, "power-output:plant/K2:a", Outcome::Pass);
    result(
        &reserved.findings,
        "power-output:plant/K2:a",
        Outcome::Advisory,
    );
}

#[test]
fn an_unresolved_return_cannot_establish_an_overload() {
    let study = pf_power::analyse(
        &sheet(
            r#"
r = Net("floating")
h2 = Lamp("H2", p = a, n = r)
PowerStudy()
"#,
        ),
        &[],
    )
    .unwrap();
    let output = result(
        &study.findings,
        "power-output:plant/K2:a",
        Outcome::Insufficient,
    );
    assert_eq!(output.subjects[0], "plant/K2:a");
    let channel = study
        .readings
        .iter()
        .find(|r| r.at == "plant/K2:a")
        .unwrap();
    assert_eq!(channel.current_ma, Some(1000.0));
    assert_eq!(channel.unresolved_ma, 500.0);
}
