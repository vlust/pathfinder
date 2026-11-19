//! A termination is a type the library defines and a sheet applies to the
//! ends it goes on; it is recorded on those ends where they are passed.
use pf_eval::{evaluate_source, EvalError, Evaluation};
use serde_json::json;

const TYPES: &str = r#"
load("@pf/components.star", "Attribute", "ConductorType")
load("@pf/terminations.star", "Bare", "Ferrule", "TwinFerrule", "Lug")
Wire = ConductorType("t.Wire", attributes = {"gauge": Attribute(mm2, default = mm2(0.5))})
Thin = ConductorType("t.Thin", attributes = {"gauge": Attribute(awg, default = awg(24))})
FERRULE_05 = Ferrule(size = mm2(0.5), length = mm(8))
TWIN_FERRULE_05 = TwinFerrule(size = mm2(0.5), length = mm(8))
RING = Lug(Part(kind = "ring-lug"), gauge = [(awg(26), awg(22))])
load("@pf/specs.star", "Landing")
def Open(name, ports, **given):
    return Component(name, type = {"name": "test.Open(%s)" % ", ".join(sorted(ports)), "landing": {p: Landing() for p in ports}}, ports = ports, **given)
supply = Net("supply")
load_ = Net("load")
"#;

/// The line of `body`'s first statement in the sheet.
const FIRST: usize = 14;

fn sheet(body: &str) -> Result<Evaluation, EvalError> {
    evaluate_source("plant.star", &format!("{TYPES}{body}"))
}

fn fails(body: &str, expected: &str, line: usize) {
    let error = sheet(body).unwrap_err();
    assert!(
        error.diagnostic.message.contains(expected),
        "expected {expected:?} in: {error}"
    );
    assert!(
        error
            .diagnostic
            .at
            .starts_with(&format!("plant.star:{line}:")),
        "expected line {line}: {error}"
    );
}

#[test]
fn a_termination_on_an_end_passed_into_a_port_is_recorded_on_that_end_with_its_part() {
    let design = sheet(
        "w = Wire('W')\n\
         x = Open('X', ports = {'1': FERRULE_05(w)})\n\
         y = Open('Y', ports = {'1': Bare(w)})\n",
    )
    .unwrap_or_else(|e| panic!("{e}"))
    .design;
    let w = &design.connections[0];
    assert_eq!(
        w.aspects["terminations"],
        json!({
            "a": {"at": "plant/X:1", "form": "ferrule", "module": "plant", "origin": "authored",
                  "parts": [{"kind": "ferrule", "gauge": {"value": 0.5, "unit": "mm2"},
                             "length": {"value": 8, "unit": "mm"}, "spec": "0.5 mm2"}]},
            "b": {"at": "plant/Y:1", "form": "bare", "module": "plant", "origin": "authored"},
        })
    );
    // Nothing else: no instance, port or net, and no statement of the module.
    assert_eq!(design.instances.len(), 3);
    assert!(!design.instances[0].aspects.contains_key("terminations"));
}

#[test]
fn a_termination_type_states_how_many_ends_and_which_sizes_it_takes() {
    fails(
        "w = Wire('W')\nt = TWIN_FERRULE_05(w)\n",
        "TWIN_FERRULE_05 takes 2 ends, and is given 1",
        FIRST + 1,
    );
    fails(
        "w1 = Wire('W1')\nw2 = Wire('W2')\nt = FERRULE_05(w1, w2)\n",
        "FERRULE_05 takes 1 end, and is given 2",
        FIRST + 2,
    );
    fails(
        "w = Thin('W')\nt = FERRULE_05(w)\n",
        "FERRULE_05 is for 0.5 mm2; W is 24 AWG, which it does not state it takes",
        FIRST + 1,
    );
    // A lug for 26 to 22 AWG takes a 24 AWG drain; a size in another unit
    // is never converted.
    assert!(sheet("w = Thin('W')\nOpen('E', ports = {'1': RING(w)})\n").is_ok());
    fails(
        "w = Wire('W')\nt = RING(w)\n",
        "is for 26–22 AWG; W is 0.5 mm2, which it does not state it takes",
        FIRST + 1,
    );
}

#[test]
fn a_twin_ferrule_is_one_termination_on_two_ends_of_one_net() {
    let design = sheet(
        "w1 = Wire('W1', supply)\nw2 = Wire('W2')\n\
         x = Open('X', ports = {'1': TWIN_FERRULE_05(w1, w2)})\n\
         Open('Y', ports = {'1': w1})\nOpen('Z', ports = {'1': w2})\n",
    )
    .unwrap_or_else(|e| panic!("{e}"))
    .design;
    // One net: the one W1 was stated on, which W2 joins.
    assert!(design
        .connections
        .iter()
        .all(|c| c.net == "plant/net:supply"));
    let wires = pf_aspects::conductors(&design).unwrap();
    let all = pf_aspects::terminations(&design, &wires).unwrap();
    // One part on the bill, for two ends.
    assert_eq!(all.len(), 1);
    assert_eq!(
        all[0].ends,
        ["plant/connection:W1#a", "plant/connection:W2#a"]
    );
    assert_eq!(all[0].parts.len(), 1);
    // Two conductors on two different stated nets are two nets.
    fails(
        "w1 = Wire('W1', supply)\nw2 = Wire('W2', load_)\nt = TWIN_FERRULE_05(w1, w2)\n",
        "TWIN_FERRULE_05 is given net supply and net load; a value is one net, and these are two",
        FIRST + 2,
    );
}

#[test]
fn a_termination_passed_nowhere_finishes_nothing_and_stops_at_its_line() {
    fails(
        "w = Wire('W')\nx = Open('X', ports = {'1': w})\nt = Bare(w)\n",
        "this termination is passed nowhere: it is on no port and no io",
        FIRST + 2,
    );
    fails(
        "t = FERRULE_05(supply)\nio_ = 1\nx = Net('x')\n",
        "this termination is passed nowhere",
        FIRST,
    );
}

#[test]
fn a_termination_on_a_net_is_said_at_the_port_it_is_passed_into() {
    let design = sheet("x = Open('X', ports = {'1': TWIN_FERRULE_05(supply)})\n")
        .unwrap_or_else(|e| panic!("{e}"))
        .design;
    assert_eq!(
        design.instances[0].aspects["terminations"],
        json!([{"form": "twin-ferrule", "at": "plant/X:1", "conductors": 2,
                "parts": [{"kind": "twin-ferrule", "gauge": {"value": 0.5, "unit": "mm2"},
                           "length": {"value": 8, "unit": "mm"}, "spec": "2 x 0.5 mm2"}]}])
    );
    assert_eq!(design.ports[0].net, "plant/net:supply");
    fails(
        "w = Wire('W')\nOpen('X', ports = {'1': FERRULE_05(w, supply)})\n",
        "FERRULE_05 is applied to 1 end and a net",
        FIRST + 1,
    );
}

#[test]
fn a_port_whose_type_states_no_landing_takes_a_net_only() {
    // A mating face, or any port its type states nothing about: a net, and
    // nothing a conductor could land on.
    let plain = "load('@pf/components.star', 'ComponentType')\n\
                 Plain = ComponentType('t.Plain', pins = ['p'])\n";
    assert!(sheet(&format!("{plain}Plain('X', p = supply)\n")).is_ok());
    fails(
        &format!("{plain}w = Wire('W')\nPlain('X', p = w)\n"),
        "X: port p takes a net only: t.Plain states nothing a conductor could land on there",
        FIRST + 3,
    );
    fails(
        &format!("{plain}w = Wire('W')\nPlain('X', p = FERRULE_05(w))\n"),
        "X: port p takes a net only: t.Plain states nothing a conductor could land on there",
        FIRST + 3,
    );
    // A part with no type states nothing either.
    fails(
        "w = Wire('W')\nComponent('X', ports = {'1': w})\n",
        "X: port 1 takes a net only: X has no type to state that a conductor could land on it",
        FIRST + 1,
    );
}

#[test]
fn a_port_whose_landing_states_a_contact_takes_the_conductor_alone() {
    let housing = "load('@pf/components.star', 'ComponentType')\n\
                   load('@pf/specs.star', 'Landing')\n\
                   load('@pf/terminations.star', 'Crimp')\n\
                   CONTACT = Crimp(Part(kind = 'contact', mpn = 'C-1'), gauge = [mm2(0.5)])\n\
                   Housing = ComponentType('t.Housing', pins = ['c'], landing = {'c': Landing(contact = CONTACT)})\n";
    assert!(sheet(&format!("{housing}w = Wire('W')\nHousing('X', c = w)\n")).is_ok());
    // The connector brings its own contact: a termination stated there is
    // refused where it is passed, and the error names the contact.
    fails(
        &format!("{housing}w = Wire('W')\nHousing('X', c = FERRULE_05(w))\n"),
        "X: port c brings its own crimp (C-1), so it takes no FERRULE_05: pass the conductor alone",
        FIRST + 6,
    );
}
