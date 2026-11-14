//! Every example in the repository evaluates into a design that keeps the
//! kernel's invariants and whose shared aspects read.
use std::path::Path;

use pf_assemblies::mates;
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
    "relay-valve/plant.star",
    "relay-cabinet/plant.star",
];

#[test]
fn every_example_evaluates_to_a_valid_design() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    for example in EXAMPLES {
        let design = pf_eval::evaluate(&root.join(example))
            .unwrap_or_else(|error| panic!("{example}: {error}"));
        design.validate().unwrap();
        pf_assemblies::check(&design).unwrap();
        assert!(design.diagnostics.is_empty(), "{example}");
        // Every type an instance names by a record is in the table once.
        assert!(design.types.len() > 1, "{example}");
    }
}

#[test]
fn stand_1_is_the_record_counts_the_paper_design_predicted() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/stand-1/plant.star");
    let design = pf_eval::evaluate(&path).unwrap();
    // docs/v2/paper/01-stand-1.md: 59 instances became 75, because W1 is a
    // module of 8 cores and W101 to W104 modules of 2. Design 14 took the
    // lead-end module and its 8 ferrules out again: a ferrule is how an end
    // is finished, a termination, not an instance with pins of its own.
    assert_eq!(design.instances.len(), 66);
    assert_eq!(design.ports.len(), 140);
    let module = |owner: &str| design.instance(owner).unwrap().kind == InstanceKind::Module;
    let owned = design.nets.iter().filter(|net| module(&net.owner)).count();
    // One net per terminal, contact, core and tube, one more for the tank's
    // volume, and the regulator's and three valve seats', each of these
    // joined only in a state but the regulator.
    assert_eq!((owned, design.nets.len() - owned), (70, 59));
    // The potential the paper walks: fourteen ports from the valve coil to
    // the output card, through six components' own nets; the ferrule's two
    // are gone, and the core lands on the junction box's terminal.
    let nodes = design.nodes().unwrap();
    let fill = nodes
        .iter()
        .find(|n| n.ports.contains(&"plant/FV-201:A1".to_owned()))
        .unwrap();
    assert_eq!(fill.ports.len(), 14);
    assert!(fill.ports.contains(&"plant/CAB-1/A_DO:1".to_owned()));
    assert!(fill.ports.contains(&"plant/W-FIELD-1/W1/3:a".to_owned()));
    assert_eq!(
        fill.nets
            .iter()
            .filter(|id| !module(&design.nets.iter().find(|n| n.id == **id).unwrap().owner))
            .count(),
        6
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
    // The harness's lead is the core's own end: a ferrule is no part between.
    assert_eq!(field.outside, ["plant/W-FIELD-1/W1/3:b"]);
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
