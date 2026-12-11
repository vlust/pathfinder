//! A termination is a type the library defines and a layout sheet states
//! on the port an end lands on, or on a lead's free end; it is recorded on
//! the ends it finishes.
use pf_eval::{evaluate, EvalError, Evaluation};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

const TYPES: &str = r#"
load("@pf/components.star", "Attribute", "ConductorType", "ComponentType"); load("@pf/generics.star", "CONTACT", "LUG"); load("@pf/components.star", "part_with"); load("@pf/generics.star", "CONDUCTOR")
load("@pf/terminations.star", "Bare", "Crimp", "Ferrule", "TwinFerrule", "Lug", "RingLug")
load("@pf/specs.star", "Landing")
Wire = ConductorType("t.Wire", parent = CONDUCTOR, attributes = {"gauge": Attribute(mm2, default = mm2(0.5))})
Thin = ConductorType("t.Thin", parent = CONDUCTOR, attributes = {"gauge": Attribute(awg, default = awg(24))})
FERRULE_05 = Ferrule(size = mm2(0.5), length = mm(8))
TWIN_FERRULE_05 = TwinFerrule(size = mm2(0.5), length = mm(8))
RING = Lug(part_with(LUG), gauge = [(awg(26), awg(22))])
RING_M5 = RingLug(stud = mm(5), gauge = (mm2(0.5), mm2(1)))
def Open(name, ports, **given):
    return Component(name, type = {"name": "test.Open(%s)" % ", ".join(sorted(ports)), "landing": {p: Landing() for p in ports}}, ports = ports, **given)
Plain = ComponentType("t.Plain", pins = ["p"])
CONTACT = Crimp(part_with(CONTACT, mpn = "C-1"), gauge = [mm2(0.5)])
Housing = ComponentType("t.Housing", pins = ["c"], landing = {"c": Landing(contact = CONTACT)})
"#;

/// The layout sheet's line of `layout`'s first statement.
const FIRST: usize = 3;

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A plant of `schematic`, after two nets `supply` and `load_`, and its
/// layout sheet `layout`; both load every name of TYPES.
fn sheets(schematic: &str, layout: &str) -> Result<Evaluation, EvalError> {
    let root = std::env::temp_dir().join(format!(
        "pf-terminations-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    let load = "load('types.star', 'Wire', 'Thin', 'FERRULE_05', 'TWIN_FERRULE_05', 'RING', 'RING_M5', 'Bare', 'Open', 'Plain', 'Housing')\n";
    std::fs::write(root.join("types.star"), TYPES).unwrap();
    std::fs::write(
        root.join("plant.star"),
        format!("{load}supply = Net('supply')\nload_ = Net('load')\n{schematic}"),
    )
    .unwrap();
    std::fs::write(
        root.join("plant.layout.star"),
        format!("\"\"\"How it is built.\"\"\"\n{load}{layout}"),
    )
    .unwrap();
    let built = evaluate(&root.join("plant.star"));
    std::fs::remove_dir_all(&root).unwrap();
    built
}

fn design(schematic: &str, layout: &str) -> pf_ir::Design {
    sheets(schematic, layout)
        .unwrap_or_else(|e| panic!("{e}"))
        .design
}

fn fails(schematic: &str, layout: &str, expected: &str, line: usize) {
    let error = sheets(schematic, layout).unwrap_err();
    assert!(
        error.diagnostic.message.contains(expected),
        "expected {expected:?} in: {error}"
    );
    assert!(
        error
            .diagnostic
            .at
            .contains(&format!("plant.layout.star:{line}:")),
        "expected line {line}: {error}"
    );
}

/// Three parts on `supply`, each with one port a conductor lands on.
const XYZ: &str = "x = Open('X', ports = {'1': supply})\n\
                   y = Open('Y', ports = {'1': supply})\n\
                   z = Open('Z', ports = {'1': supply})\n";

#[test]
fn a_termination_on_the_port_an_end_lands_on_is_recorded_on_that_end_with_its_part() {
    let design = design(XYZ, "Wire('W', FERRULE_05(x['1']), Bare(y['1']))\n");
    let w = &design.connections[0];
    assert_eq!(
        w.aspects["terminations"],
        json!({
            "a": {"at": "plant/X:1", "form": "ferrule", "module": "plant", "origin": "authored",
                  "parts": [{"kind": "ferrule", "kinds": ["part", "wiring", "termination", "ferrule"], "gauge": {"value": 0.5, "unit": "mm2"},
                             "length": {"value": 8, "unit": "mm"}, "spec": "0.5 mm2"}]},
            "b": {"at": "plant/Y:1", "form": "bare", "module": "plant", "origin": "authored"},
        })
    );
    // Nothing else: no instance, port or net, and no statement of the module.
    assert_eq!(design.instances.len(), 4);
    assert!(!design.instances[0].aspects.contains_key("terminations"));
}

#[test]
fn a_termination_type_states_how_many_ends_and_which_sizes_it_takes() {
    fails(
        XYZ,
        "w = Wire('W', x['1'])\nTWIN_FERRULE_05(w)\n",
        "TWIN_FERRULE_05 takes 2 ends, and is given 1",
        FIRST + 1,
    );
    fails(
        XYZ,
        "w1 = Wire('W1', x['1'])\nw2 = Wire('W2', y['1'])\nFERRULE_05(w1, w2)\n",
        "FERRULE_05 takes 1 end, and is given 2",
        FIRST + 2,
    );
    fails(
        XYZ,
        "Thin('W', FERRULE_05(x['1']), y['1'])\n",
        "FERRULE_05 is for 0.5 mm2; W is 24 AWG, which it does not state it takes",
        FIRST,
    );
    // A lug for 26 to 22 AWG takes a 24 AWG drain; a size in another unit
    // is never converted.
    assert!(sheets(XYZ, "Thin('W', RING(x['1']), y['1'])\n").is_ok());
    fails(
        XYZ,
        "Wire('W', RING(x['1']), y['1'])\n",
        "is for 26–22 AWG; W is 0.5 mm2, which it does not state it takes",
        FIRST,
    );
}

#[test]
fn a_ring_lug_of_no_maker_is_named_by_its_stud_and_the_sizes_it_takes() {
    let design = design(XYZ, "Wire('W', RING_M5(x['1']), y['1'])\n");
    assert_eq!(
        design.connections[0].aspects["terminations"]["a"]["parts"],
        json!([{"kind": "lug", "kinds": ["part", "wiring", "termination", "lug"], "shape": "ring",
                "stud": "M5", "spec": "M5, 0.5 to 1 mm2"}])
    );
    fails(
        XYZ,
        "Thin('W', RING_M5(x['1']), y['1'])\n",
        "W is 24 AWG, which it does not state it takes",
        FIRST,
    );
}

#[test]
fn a_twin_ferrule_is_one_part_on_the_bill_for_its_two_ends() {
    let design = design(
        XYZ,
        "t = TWIN_FERRULE_05(x['1'])\nWire('W1', t, y['1'])\nWire('W2', t, z['1'])\n",
    );
    let wires = pf_aspects::conductors(&design).unwrap();
    let all = pf_aspects::terminations(&design, &wires).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(
        all[0].ends,
        ["plant/connection:W1#a", "plant/connection:W2#a"]
    );
    assert_eq!(all[0].parts.len(), 1);
}

#[test]
fn a_port_whose_type_states_no_landing_takes_a_net_only() {
    // A mating face, or any port its type states nothing about: a net, and
    // nothing a conductor could land on.
    let plain = "p = Plain('X', p = supply)\ny = Open('Y', ports = {'1': supply})\n";
    fails(
        plain,
        "Wire('W', p.p, y['1'])\n",
        "X: port p takes a net only: t.Plain states nothing a conductor could land on there",
        FIRST,
    );
    fails(
        plain,
        "Wire('W', FERRULE_05(p.p), y['1'])\n",
        "X: port p takes a net only: t.Plain states nothing a conductor could land on there",
        FIRST,
    );
    // A part with no type states nothing either.
    fails(
        "c = Component('X', ports = {'1': supply})\ny = Open('Y', ports = {'1': supply})\n",
        "Wire('W', c['1'], y['1'])\n",
        "X: port 1 takes a net only: X has no type to state that a conductor could land on it",
        FIRST,
    );
}

#[test]
fn a_port_whose_landing_states_a_contact_takes_the_conductor_alone() {
    let housing = "h = Housing('X', c = supply)\ny = Open('Y', ports = {'1': supply})\n";
    assert!(sheets(housing, "Wire('W', h.c, y['1'])\n").is_ok());
    // The connector brings its own contact: a termination stated there is
    // refused where it is given, and the error names the contact.
    fails(
        housing,
        "Wire('W', FERRULE_05(h.c), y['1'])\n",
        "X: port c brings its own crimp (C-1), so it takes no FERRULE_05: land the conductor there alone",
        FIRST,
    );
}
