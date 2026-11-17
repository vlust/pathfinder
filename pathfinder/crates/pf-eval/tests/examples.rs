//! Every example in the repository evaluates into a design that keeps the
//! kernel's invariants and whose shared aspects read.
use std::path::Path;

use pf_aspects::mates;
use pf_ir::InstanceKind;

const EXAMPLES: [&str; 11] = [
    "stand-1/plant.star",
    "stand-1-configurable/plant.star",
    "cabinet-io/plant.star",
    "harnessing/plant.star",
    "branched-harness/plant.star",
    "bom-review/plant.star",
    "validation-review/plant.star",
    "layout-placements/plant.star",
    "stand-showcase/plant.star",
    "relay-cabinet/plant.star",
    "explicit-panel/plant.star",
];

#[test]
fn every_example_evaluates_to_a_valid_design() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    for example in EXAMPLES {
        let design = pf_eval::evaluate(&root.join(example))
            .unwrap_or_else(|error| panic!("{example}: {error}"));
        design.validate().unwrap();
        pf_aspects::check(&design).unwrap();
        assert!(design.diagnostics.is_empty(), "{example}");
        // Every type an instance names by a record is in the table once.
        assert!(design.types.len() > 1, "{example}");
    }
}

#[test]
fn stand_1_has_the_record_counts_its_sheets_state() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/stand-1/plant.star");
    let design = pf_eval::evaluate(&path).unwrap();
    // W1 and W101 to W104 are one part each, and their 8 and 2
    // conductors are connections: no instance, no pin. A ferrule is how an
    // end is finished, a termination, so the lead ends add none either.
    assert_eq!(design.instances.len(), 44);
    assert_eq!(design.ports.len(), 96);
    assert_eq!(design.connections.len(), 22);
    let module = |owner: &str| design.instance(owner).unwrap().kind == InstanceKind::Module;
    let owned = design.nets.iter().filter(|net| module(&net.owner)).count();
    // One net of its own per terminal and connector port pair, and one for
    // the tank's volume. A valve seat and a regulator join nothing, and a
    // conductor or a tube has no net of its own.
    assert_eq!((owned, design.nets.len() - owned), (48, 33));
    // The node of ten ports from the valve coil to the output card,
    // through four parts' own nets; the conductor lands on the junction
    // box's terminal.
    let nodes = design.nodes().unwrap();
    let fill = nodes
        .iter()
        .find(|n| n.ports.contains(&"plant/FV-201:A1".to_owned()))
        .unwrap();
    assert_eq!(fill.ports.len(), 10);
    assert!(fill.ports.contains(&"plant/CAB-1/A_DO:1".to_owned()));
    assert!(fill.ports.contains(&"plant/W-FIELD-1/X1:back.3".to_owned()));
    assert_eq!(
        fill.nets
            .iter()
            .filter(|id| !module(&design.nets.iter().find(|n| n.id == **id).unwrap().owner))
            .count(),
        4
    );
    // One mated pair, derived: the cabinet's connector and the harness plug.
    let pairs = mates(&design).unwrap();
    assert_eq!(pairs.len(), 1);
    assert_eq!(
        pairs[0].connectors,
        ["plant/CAB-1/X10", "plant/W-FIELD-1/X1"]
    );
    // The boundary v1 needed expose() for.
    let boundaries = design.boundaries().unwrap();
    let x10 = boundaries
        .iter()
        .find(|b| b.module == "plant/CAB-1" && b.field == "x10.fill_out")
        .unwrap();
    assert_eq!(x10.inside, ["plant/CAB-1/X10:face.3"]);
    assert_eq!(x10.outside, ["plant/W-FIELD-1/X1:face.3"]);
    let field = boundaries
        .iter()
        .find(|b| b.module == "plant/JB-1" && b.field == "field.fill_out")
        .unwrap();
    assert_eq!(field.inside, ["plant/JB-1/X2/3:a"]);
    // The harness's lead is a conductor of its net, from the plug's back
    // pin: that pin is the port outside the junction box.
    assert_eq!(field.outside, ["plant/W-FIELD-1/X1:back.3"]);
}

#[test]
fn what_v1_refused_for_an_engineering_reason_now_builds_and_awaits_a_check() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/finding");
    // Two male connectors on one face: a pair as wired, and whether they fit
    // is the manufacturing check's finding.
    let design = pf_eval::evaluate(&root.join("connector-gender.star")).unwrap();
    assert_eq!(mates(&design).unwrap().len(), 1);
    // An io nobody connected outside the module: the boundary shows it, and
    // reporting it is the interface check's job.
    let design = pf_eval::evaluate(&root.join("unresolved-conductor.star")).unwrap();
    let boundaries = design.boundaries().unwrap();
    let n = boundaries.iter().find(|b| b.field == "rtd.n").unwrap();
    assert!(n.outside.is_empty() && n.inside.len() == 1);
}

#[test]
fn a_fuse_joins_nothing_so_the_supply_and_the_fused_rail_are_two_nodes() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/explicit-panel/plant.star");
    let design = pf_eval::evaluate(&path).unwrap();
    let nodes = design.nodes().unwrap();
    let node_of = |net: &str| {
        nodes
            .iter()
            .find(|n| n.nets.iter().any(|id| id == net))
            .unwrap_or_else(|| panic!("no node holds {net}"))
            .id
            .clone()
    };
    assert_ne!(
        node_of("plant/CAB-EX/net:+24V"),
        node_of("plant/CAB-EX/net:+24V-F")
    );
    // The fuse states no net of its own: nothing inside it joins its sides.
    assert!(!design.nets.iter().any(|n| n.owner == "plant/CAB-EX/F1"));
}
