//! A network: in a cabinet, a cord whose sheet states no length takes the
//! shortest it is sold in that covers its run, is billed as that length's
//! part, and a link no cord builds is open; between the bodies of a
//! system, a cord is a row of its cable list.
use std::path::PathBuf;

use pf_build::Outcome;

fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    for (path, source) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    root
}

const TYPES: &str = r#"
load("@pf/components.star", "Attribute", "ComponentType", "ConductorType", "Jack"); load("@pf/generics.star", "BUS_COUPLER", "CONDUCTOR", "CONTROLLER", "PANEL_CONNECTOR")
load("@pf/network.star", "CAT5E", "CordType", "FAST_ETHERNET", "M12_D", "RJ45")
Controller = ComponentType("t.Controller", parent = CONTROLLER, jacks = {"x1": Jack("X1", face = RJ45, speed = FAST_ETHERNET)},
    part = Part(width = mm(50), height = mm(100)))
Coupler = ComponentType("t.Coupler", parent = BUS_COUPLER,
    jacks = {"x1": Jack("X1", face = RJ45, speed = FAST_ETHERNET), "x2": Jack("X2", face = RJ45, speed = FAST_ETHERNET)},
    part = Part(width = mm(44), height = mm(100)))
Patch = CordType("t.Patch", ends = (RJ45, RJ45), category = CAT5E, shielded = True,
    sold = [(mm(500), "P-05"), (mm(1000), "P-10")],
    part = Part(manufacturer = "Acme"))
Feedthrough = ComponentType("t.Feedthrough", parent = PANEL_CONNECTOR,
    jacks = {"outside": Jack("M12", face = M12_D), "inside": Jack("RJ45", face = RJ45)},
    nets = [["M12", "RJ45"]], part = Part(width = mm(23), height = mm(25)))
Box = ComponentType("t.Box", jacks = {"x40": Jack("X40", face = M12_D)})
Field = CordType("t.Field", ends = (M12_D, M12_D), category = CAT5E, shielded = True,
    sold = [(mm(5000), "F-50"), (mm(10000), "F-100")],
    part = Part(manufacturer = "Acme"))
Wire = ConductorType("t.Wire", parent = CONDUCTOR,
    attributes = {"colour": Attribute(str, required = True), "gauge": Attribute(mm2, required = True)})
"#;

#[test]
fn a_cord_in_a_cabinet_is_bought_in_the_length_that_covers_its_run() {
    let root = project(
        "network-cabinet",
        &[
            ("types.star", TYPES),
            (
                "plant.star",
                "\"\"\"A plant.\"\"\"\nModule(\"cabinet.star\")(name = \"CAB\")\n",
            ),
            (
                "cabinet.star",
                r#""""A cabinet."""
load("types.star", "Controller", "Coupler")
lan = Link("LAN")
bus = Link("BUS")
a1 = Controller("A1", x1 = lan)
k1 = Coupler("K1", x1 = lan, x2 = bus)
k2 = Coupler("K2", x1 = bus)
"#,
            ),
            (
                "cabinet.layout.star",
                r#""""How CAB is built."""
load("@pf/layout.star", "Panel", "Rail", "Row")
load("@pf/colours.star", "WH")
load("@pf/wiring.star", "WiringPolicy")
load("types.star", "Patch", "Wire")
Patch("W1", a1.x1, k1.x1)
Panel(Rail(Row(a1, k1, k2)))
Cabinet(name = "CAB", wiring = WiringPolicy(conductor = Wire, default_gauge = mm2(1.5), default_colour = WH))
"#,
            ),
        ],
    );
    let built = pf_build::load(&root.join("plant.star"), Default::default(), &[]).unwrap();
    let w1 = (built.design.connections.iter())
        .find(|c| c.id == "plant/CAB/connection:W1")
        .unwrap();
    // Its run is a few centimetres along the rail; it is bought as 500 mm.
    assert_eq!(
        w1.attributes["length"],
        serde_json::json!({"value": 500.0, "unit": "mm"})
    );
    let measured = (built.derived.findings.iter())
        .find(|f| f.id == "conductor-length:plant/CAB/connection:W1")
        .unwrap();
    assert!(
        measured
            .message
            .starts_with("W1 is bought as 500 mm, the shortest it is sold in"),
        "{}",
        measured.message
    );
    // The bill buys it by the order number of that length.
    let bill = pf_build::bom(&built);
    let cab = (bill.as_array().unwrap().iter())
        .find(|a| a["assembly"] == "plant/CAB")
        .unwrap();
    let cord = (cab["items"].as_array().unwrap().iter())
        .find(|item| item["part"]["kind"] == "cable-assembly")
        .unwrap();
    assert_eq!(cord["part"]["mpn"], "P-05");
    assert_eq!(cord["quantity"], 1);
    // Bought made: nobody cuts it, and nothing finishes its plugs, though
    // the cabinet's wiring is by policy.
    assert_eq!(pf_build::cutlist(&built), serde_json::json!([]));
    assert!(
        !(built.derived.findings.iter()).any(|f| f.check == "termination"),
        "{:?}",
        built.derived.findings
    );
    // BUS has no cord: the coupler and the second coupler are not joined.
    let open = (built.derived.findings.iter())
        .find(|f| f.check == "open" && f.subjects == ["plant/CAB/net:BUS"])
        .unwrap();
    assert_eq!(open.outcome, Outcome::Fail);
    assert_eq!(
        open.message,
        "BUS is not built in CAB: K1 and K2 are not joined"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_cord_between_two_bodies_is_a_row_of_the_systems_cable_list() {
    let root = project(
        "network-system",
        &[
            ("types.star", TYPES),
            (
                "plant.star",
                r#""""A plant."""
Cab = Module("cabinet.star")
Skid = Module("skid.star")
ecat = Link("ECAT")
cab = Cab(name = "CAB", ecat = ecat)
skid = Skid(name = "SKID", ecat = ecat)
"#,
            ),
            (
                "plant.layout.star",
                r#""""How the plant is built."""
load("types.star", "Field")
Field("WE2", cab.x9.outside, skid.a1.x40, length = mm(10000))
System(name = "PLANT")
"#,
            ),
            (
                "cabinet.star",
                r#""""A cabinet."""
load("types.star", "Feedthrough")
ecat = io(Link)
x9 = Feedthrough("X9", outside = ecat)
"#,
            ),
            (
                "cabinet.layout.star",
                r#""""How CAB is built."""
load("@pf/layout.star", "Panel", "Rail", "Row")
Panel(Rail(Row(x9)))
expose(x9.outside)
Cabinet(name = "CAB")
"#,
            ),
            (
                "skid.star",
                "\"\"\"A skid.\"\"\"\nload(\"types.star\", \"Box\")\necat = io(Link)\na1 = Box(\"A1\", x40 = ecat)\n",
            ),
            (
                "skid.layout.star",
                "\"\"\"How SKID is built.\"\"\"\nexpose(a1.x40)\nSkid(name = \"SKID\")\n",
            ),
        ],
    );
    let built = pf_build::load(&root.join("plant.star"), Default::default(), &[]).unwrap();
    let lists = pf_build::cables(&built);
    let row = (lists.as_array().unwrap().iter())
        .flat_map(|list| list["rows"].as_array().unwrap())
        .find(|row| row["designator"] == "WE2")
        .unwrap();
    assert_eq!(row["kind"], "cord");
    // The type is the length bought, by its order number.
    assert_eq!(row["type"], "Acme F-100");
    assert_eq!(
        row["length"],
        serde_json::json!({"value": 10000, "unit": "mm"})
    );
    assert_eq!(
        row["from"]["ports"],
        serde_json::json!(["plant/CAB/X9:M12"])
    );
    assert_eq!(
        row["to"][0]["ports"],
        serde_json::json!(["plant/SKID/A1:X40"])
    );
    std::fs::remove_dir_all(root).unwrap();
}
