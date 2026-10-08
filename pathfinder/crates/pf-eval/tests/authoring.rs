use std::path::PathBuf;

#[test]
fn signal_cable_uses_authored_core_allocation_instead_of_interface_order() {
    let filename =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/stand-1/allocated.star");
    let design = pf_eval::evaluate_source(
        filename.to_str().unwrap(),
        r#"
load("@hardware/cables.star", "SignalCable")
load("@hardware/interfaces.star", "Rtd2Wire")
a = Rtd2Wire("a")
b = Rtd2Wire("b")
Component("X1", pins = {"1": a.p, "2": a.n})
Component("X2", pins = {"1": b.p, "2": b.n})
SignalCable(name = "W1", ITF = Rtd2Wire, A = a, B = b,
    length = mm(1000), core_map = {"p": "2", "n": "1"})
"#,
    )
    .unwrap();

    for (core, contact, circuit, colour) in [("2", "1", "p", "BN"), ("1", "2", "n", "WH")] {
        let cable_port = format!("allocated/W1/W:A.{core}");
        let node = design
            .nodes
            .iter()
            .find(|node| node.ports.contains(&cable_port))
            .unwrap();
        for port in [
            format!("allocated/W1/W:B.{core}"),
            format!("allocated/X1:{contact}"),
            format!("allocated/X2:{contact}"),
        ] {
            assert!(node.ports.contains(&port), "{core}: missing {port}");
        }
        assert_eq!(node.ports.len(), 4);
        let link = design
            .links
            .iter()
            .find(|link| link.component == "allocated/W1/W" && link.attrs["core"] == core)
            .unwrap();
        assert_eq!(link.a, format!("allocated/W1/W:A.{core}"));
        assert_eq!(link.attrs["circuit"], circuit);
        assert_eq!(link.attrs["colour"], colour);
    }
}
