//! Signals and channels, read through a build: what each pin carries, which
//! channel shows which signal, and what does not line up.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use pf_build::Built;

/// Two interfaces, a transmitter and a valve that state their signal, a
/// card that reads loops off a supply bridged to its power contact, a card
/// that drives coils returning to its 0 V, a supply, a two-point terminal,
/// a three-point rail, a three-way splice and a wire.
const PARTS: &str = r#"
load("@pf/components.star", "Channel", "ComponentType", "ConductorType", "Signal")
load("@pf/specs.star", "Landing", "UNLIMITED")

"""A two-wire 4-20 mA loop."""
Loop = interface(p = Net, n = Net)
"""A switched 24 V output and its return."""
Out = interface(out = Net, ret = Net)

_POINT = Landing(gauge = [(mm2(0.25), mm2(4))], insulation = UNLIMITED)

def _lands(*markings):
    return {marking: _POINT for marking in markings}

Transmitter = ComponentType("t.Transmitter",
    pins = {"p": "1", "n": "2", "loop": Signal(Loop, p = "1", n = "2", doc = "the loop")},
    landing = _lands("1", "2"))
Valve = ComponentType("t.Valve",
    pins = {"a": "A", "b": "B", "coil": Signal(Out, out = "A", ret = "B")},
    landing = _lands("A", "B"))
Inputs = ComponentType("t.Inputs",
    pins = {"supply": "P", "in1": "1", "s1": "2", "in2": "3", "s2": "4", "in3": "5", "s3": "6",
            "ch1": Channel(Loop, p = "2", n = "1", doc = "input 1"),
            "ch2": Channel(Loop, p = "4", n = "3"),
            "ch3": Channel(Loop, p = "6", n = "5")},
    nets = [["P", "2", "4", "6"]], landing = _lands("P", "1", "2", "3", "4", "5", "6"))
Outputs = ComponentType("t.Outputs",
    pins = {"o1": "1", "o2": "2", "zero": "0V",
            "ch1": Channel(Out, out = "1", ret = "0V"),
            "ch2": Channel(Out, out = "2", ret = "0V")},
    landing = _lands("1", "2", "0V"))
Supply = ComponentType("t.Supply", pins = {"plus": "+", "minus": "-"}, landing = _lands("+", "-"))
Point = ComponentType("t.Point", pins = {"a": "1", "b": "2"}, nets = [["1", "2"]],
    landing = _lands("1", "2"))
Rail = ComponentType("t.Rail", pins = {"a": "1", "b": "2", "c": "3"}, nets = [["1", "2", "3"]],
    landing = _lands("1", "2", "3"))
Splice = ComponentType("t.Splice", pins = {"b1": "B1", "b2": "B2", "b3": "B3"},
    nets = [["B1", "B2", "B3"]], landing = _lands("B1", "B2", "B3"))
Wire = ConductorType("t.Wire")
"#;

/// What a sheet loads to use the parts above.
const LOAD: &str =
    "load('parts.star', 'Loop', 'Out', 'Transmitter', 'Valve', 'Inputs', 'Outputs', \
    'Supply', 'Point', 'Rail', 'Splice', 'Wire')\n";

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A project of the parts above and `files`, each schematic loading them
/// and each layout sheet the wire; its root is the first file.
fn project(files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "pf-signals-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("parts.star"), PARTS).unwrap();
    for (name, body) in files {
        let load = if name.ends_with(".layout.star") {
            "load('parts.star', 'Wire')\n"
        } else {
            LOAD
        };
        std::fs::write(root.join(name), format!("{load}{body}")).unwrap();
    }
    root.join(files[0].0)
}

fn build_at(sheet: &Path) -> Built {
    pf_build::load(sheet, Default::default(), &[]).unwrap_or_else(|e| panic!("{e}"))
}

/// A plant of a schematic and its layout sheet.
fn build(schematic: &str, layout: &str) -> Built {
    build_at(&project(&[
        ("plant.star", schematic),
        ("plant.layout.star", layout),
    ]))
}

fn fails(body: &str) -> String {
    match pf_build::load(&project(&[("plant.star", body)]), Default::default(), &[]) {
        Ok(_) => panic!("built"),
        Err(error) => error.to_string(),
    }
}

/// What a pin or connection carries, as `signal field`, or `-`.
fn carries(built: &Built, id: &str) -> String {
    let id = format!("plant/{id}");
    match built.derived.carried.get(&id) {
        Some(c) => format!("{} {}", c.signal.trim_start_matches("plant/"), c.field),
        None => "-".to_owned(),
    }
}

/// Each channel's name and the signal it shows.
fn shown(built: &Built) -> Vec<(String, String)> {
    (built.derived.channels.iter())
        .map(|c| {
            let signal = c.signal.as_deref().unwrap_or("-");
            (
                c.id.trim_start_matches("plant/").to_owned(),
                signal.trim_start_matches("plant/").to_owned(),
            )
        })
        .collect()
}

/// Every finding of signals, as `check: message`.
fn findings(built: &Built) -> Vec<String> {
    (built.derived.findings.iter())
        .filter(|f| f.check.starts_with("signal"))
        .map(|f| format!("{}: {}", f.check, f.message))
        .collect()
}

/// Two transmitters fed from one card's bridged supply points through a
/// terminal each, the card's third channel left free, and the supply on its
/// power contact.
const SHARED: &str = r#"
n1 = Net("N1")
n2 = Net("N2")
n3 = Net("N3")
n4 = Net("N4")
n5 = Net("N5")
n6 = Net("N6")
n7 = Net("N7")
n8 = Net("N8")
n9 = Net("N9")
pt1 = Transmitter("PT1", p = n1, n = n3)
pt2 = Transmitter("PT2", p = n5, n = n7)
x1 = Point("X1", a = n1, b = n2)
x2 = Point("X2", a = n3, b = n4)
x3 = Point("X3", a = n5, b = n6)
x4 = Point("X4", a = n7, b = n8)
k1 = Inputs("K1", supply = n9, s1 = n2, in1 = n4, s2 = n6, in2 = n8)
g1 = Supply("G1", plus = n9)
"#;

/// The wires of [`SHARED`], one per net, between the two ports on it.
const SHARED_LAYOUT: &str = r#"
Wire("W1", pt1.p, x1.a)
Wire("W2", x1.b, k1.s1)
Wire("W3", pt1.n, x2.a)
Wire("W4", x2.b, k1.in1)
Wire("W5", pt2.p, x3.a)
Wire("W6", x3.b, k1.s2)
Wire("W7", pt2.n, x4.a)
Wire("W8", x4.b, k1.in2)
Wire("W9", k1.supply, g1.plus)
"#;

#[test]
fn two_transmitters_on_one_supply_each_read_their_own_up_to_the_card_and_the_rail_reads_nothing() {
    let built = build(SHARED, SHARED_LAYOUT);
    assert_eq!(
        shown(&built),
        [
            ("K1#ch1".into(), "PT1#loop".into()),
            ("K1#ch2".into(), "PT2#loop".into()),
            ("K1#ch3".into(), "-".into()),
        ]
    );
    for (id, expected) in [
        ("PT1:1", "PT1#loop p"),
        ("connection:W1", "PT1#loop p"),
        ("X1:1", "PT1#loop p"),
        ("X1:2", "PT1#loop p"),
        ("connection:W2", "PT1#loop p"),
        ("K1:2", "PT1#loop p"),
        ("K1:1", "PT1#loop n"),
        ("connection:W4", "PT1#loop n"),
        ("X3:2", "PT2#loop p"),
        ("K1:4", "PT2#loop p"),
        // The rail behind the points: the bridge, the free point, the power
        // contact and the supply are on no one's way.
        ("K1:6", "-"),
        ("K1:P", "-"),
        ("connection:W9", "-"),
        ("G1:+", "-"),
    ] {
        assert_eq!(carries(&built, id), expected, "{id}");
    }
    let pt1 = &built.derived.signals[0];
    assert_eq!((pt1.name.as_str(), pt1.interface.as_str()), ("PT1", "Loop"));
    assert_eq!(pt1.doc.as_deref(), Some("the loop"));
    let fields: Vec<&str> = pt1.fields.iter().map(|f| f.field.as_str()).collect();
    assert_eq!(fields, ["p", "n"]);
    // A free channel on a shared supply: nothing arrives at a point nobody
    // wired.
    assert_eq!(findings(&built), Vec::<String>::new());
}

#[test]
fn without_a_channel_to_read_them_two_transmitters_on_one_supply_carry_their_own_wire_only_where_it_is_theirs_alone(
) {
    // The same, with a plain bridged rail where the card was: nothing says
    // where one transmitter's way ends, so the points between read nothing,
    // and each one's own `n`, alone on its side, still reads.
    let built = build(
        r#"
a = Net("A")
b = Net("B")
c = Net("C")
pt1 = Transmitter("PT1", p = a, n = Net("n1"))
pt2 = Transmitter("PT2", p = b)
x1 = Rail("X1", a = a, b = b, c = c)
g1 = Supply("G1", plus = c)
"#,
        r#"
Wire("W1", pt1.p, x1.a)
Wire("W2", pt2.p, x1.b)
Wire("W3", x1.c, g1.plus)
"#,
    );
    for (id, expected) in [
        ("PT1:2", "PT1#loop n"),
        ("connection:W1", "-"),
        ("X1:3", "-"),
    ] {
        assert_eq!(carries(&built, id), expected, "{id}");
    }
    assert!(built.derived.channels.is_empty());
    assert_eq!(findings(&built), Vec::<String>::new());
}

#[test]
fn a_valve_return_reads_the_valve_through_a_splice_up_to_where_the_returns_meet() {
    let built = build(
        r#"
out1 = Net("OUT1")
out2 = Net("OUT2")
ret1 = Net("RET1")
ret2 = Net("RET2")
ret = Net("RET")
zero = Net("0V")
minus = Net("M")
fv1 = Valve("FV1", a = out1, b = ret1)
fv2 = Valve("FV2", a = out2, b = ret2)
sp1 = Splice("SP1", b1 = ret1, b2 = ret2, b3 = ret)
x1 = Rail("X1", a = ret, b = zero, c = minus)
k2 = Outputs("K2", o1 = out1, o2 = out2, zero = zero)
g1 = Supply("G1", minus = minus)
"#,
        r#"
Wire("W1", fv1.a, k2.o1)
Wire("W2", fv2.a, k2.o2)
Wire("W3", fv1.b, sp1.b1)
Wire("W4", fv2.b, sp1.b2)
Wire("W5", sp1.b3, x1.a)
Wire("W6", x1.b, k2.zero)
Wire("W7", x1.c, g1.minus)
"#,
    );
    assert_eq!(
        shown(&built),
        [
            ("K2#ch1".into(), "FV1#coil".into()),
            ("K2#ch2".into(), "FV2#coil".into())
        ]
    );
    for (id, expected) in [
        ("connection:W1", "FV1#coil out"),
        ("K2:1", "FV1#coil out"),
        ("FV1:B", "FV1#coil ret"),
        ("connection:W3", "FV1#coil ret"),
        ("SP1:B1", "FV1#coil ret"),
        ("SP1:B2", "FV2#coil ret"),
        ("SP1:B3", "-"),
        ("connection:W5", "-"),
        ("X1:2", "-"),
        ("K2:0V", "-"),
        ("G1:-", "-"),
    ] {
        assert_eq!(carries(&built, id), expected, "{id}");
    }
    assert_eq!(findings(&built), Vec::<String>::new());
}

#[test]
fn what_does_not_line_up_is_a_finding_that_names_both() {
    // Two transmitters on one channel's points: it shows neither.
    let built = build(
        r#"
p = Net("p")
n = Net("n")
Transmitter("PT1", p = p, n = n)
Transmitter("PT2", p = p, n = n)
Inputs("K1", s1 = p, in1 = n)
"#,
        "",
    );
    assert_eq!(
        findings(&built),
        ["signal-several: K1 ch1 lines up with PT1 and PT2 alike: every field of each is on the channel's, so it shows none"]
    );
    assert!(built.derived.signals.iter().all(|s| s.channel.is_none()));

    // One transmitter on two channels' points: neither shows it.
    let built = build(
        r#"
p = Net("p")
n = Net("n")
Transmitter("PT1", p = p, n = n)
Inputs("K1", s1 = p, in1 = n, in2 = n)
"#,
        "",
    );
    assert_eq!(
        findings(&built),
        ["signal-several: PT1 lines up with K1 ch1 and K1 ch2 alike, so none of them shows it"]
    );

    // A valve wired to a loop input.
    let built = build(
        r#"
a = Net("A")
b = Net("B")
Valve("FV1", a = a, b = b)
Inputs("K1", s1 = a, in1 = b)
"#,
        "",
    );
    assert_eq!(
        findings(&built),
        ["signal-interface: FV1, a Out, arrives at K1 ch1, which takes Loop"]
    );

    // A loop whose return lands on the next channel's input reads there:
    // the supply points are one metal inside the card.
    let built = build(
        r#"
p = Net("P")
n = Net("N")
Transmitter("PT1", p = p, n = n)
Inputs("K1", s1 = p, in2 = n)
"#,
        "",
    );
    assert_eq!(findings(&built), Vec::<String>::new());
    assert_eq!(shown(&built)[1], ("K1#ch2".into(), "PT1#loop".into()));

    // A coil whose return goes to the supply, not to the card's 0 V.
    let built = build(
        r#"
a = Net("A")
b = Net("B")
Valve("FV1", a = a, b = b)
Outputs("K2", o1 = a)
Supply("G1", minus = b)
"#,
        "",
    );
    assert_eq!(
        findings(&built),
        ["signal-partly: FV1 arrives at K2 ch1 and lines up on out and not on ret"]
    );

    // Its output and return crossed over on the card.
    let built = build(
        r#"
a = Net("A")
b = Net("B")
Valve("FV1", a = a, b = b)
Outputs("K2", o1 = b, zero = a)
"#,
        "",
    );
    assert_eq!(
        findings(&built),
        [
            "signal-partly: FV1 arrives at K2 ch1 and lines up on no field: its ret arrives at the channel's out, its out arrives at the channel's ret",
            "signal-partly: FV1 arrives at K2 ch2 and lines up on no field: its out arrives at the channel's ret",
        ]
    );

    // Two parts, one tag.
    let built = build(
        r#"
Transmitter("PT1", tag = "PT-1")
Transmitter("PT2", tag = "PT-1")
"#,
        "",
    );
    assert_eq!(
        findings(&built),
        ["signal-name: 2 parts state a signal named PT-1: PT1 and PT2; give one of them another tag"]
    );
}

#[test]
fn a_signal_and_a_channel_are_stated_with_values_and_a_misuse_stops_at_the_sheet_line() {
    let types = "load('@pf/components.star', 'ComponentType', 'Signal', 'Channel')\n";
    for (body, expected) in [
        (
            "ComponentType('t.Bad', pins = {'x': Signal(Loop(p = Net('a'), n = Net('b')), p = '1', n = '2')})",
            "a signal is stated by a field part's type, Signal(Loop, ...) in its pins",
        ),
        (
            "ComponentType('t.Bad', pins = {'x': Signal(Loop, p = '1', q = '2')})",
            "a signal says which pin each field of Loop lands on, every field once: missing n; no field q",
        ),
        (
            "ComponentType('t.Bad', pins = {'x': Channel(Loop, p = '1', n = '2', name = 'in')})",
            "a type's channel is named by its parameter",
        ),
    ] {
        let error = fails(&format!("{types}{body}\n"));
        assert!(error.contains("plant.star:3:"), "{error}");
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn a_module_states_its_channels_over_its_nets_named_by_their_io_or_on_the_sheet() {
    // A card: one loop over an io, one over its own nets with a name.
    let card = "loop = io(Loop)\nfeed = io(Net)\nzero = Net('zero')\n\
        Channel(loop, doc = 'reads it')\nChannel(Loop(p = feed, n = zero), name = 'spare')\n\
        r1 = Supply('R1', plus = loop.p, minus = loop.n)\nSupply('R2', plus = feed, minus = zero)\n";
    let built = build_at(&project(&[
        (
            "plant.star",
            "Card = Module('card.star')\np = Net('p')\nn = Net('n')\n\
             pt1 = Transmitter('PT1', p = p, n = n)\na1 = Card('A1', loop = Loop(p = p, n = n), feed = Net('f'))\n",
        ),
        (
            "plant.layout.star",
            "Wire('W1', pt1.p, a1.r1.plus)\nWire('W2', pt1.n, a1.r1.minus)\n",
        ),
        ("card.star", card),
    ]));
    assert_eq!(
        shown(&built),
        [
            ("A1#loop".into(), "PT1#loop".into()),
            ("A1#spare".into(), "-".into())
        ]
    );
    let channel = &built.derived.channels[0];
    assert_eq!(channel.doc.as_deref(), Some("reads it"));
    assert!(channel
        .fields
        .iter()
        .all(|f| f.port.is_none() && f.net.is_some()));
    assert_eq!(carries(&built, "connection:W1"), "PT1#loop p");
    assert_eq!(carries(&built, "A1/R1:+"), "PT1#loop p");

    // One over nets that are no io needs a name, said at its line.
    for (line, expected) in [
        (
            "Channel(Loop(p = feed, n = zero))\n",
            "this Loop is no io of the module, so the channel needs a name",
        ),
        (
            "Channel(loop)\nChannel(Loop(p = feed, n = zero), name = 'loop')\n",
            "two channels of this module are called \"loop\"",
        ),
    ] {
        let error = match pf_build::load(
            &project(&[
                ("plant.star", "Card = Module('card.star')\nCard('A1', loop = Loop(p = Net('p'), n = Net('n')), feed = Net('f'))\n"),
                ("card.star", &format!("loop = io(Loop)\nfeed = io(Net)\nzero = Net('zero')\n{line}")),
            ]),
            Default::default(),
            &[],
        ) {
            Ok(_) => panic!("built"),
            Err(error) => error.to_string(),
        };
        assert!(error.contains("card.star:"), "{error}");
        assert!(error.contains(expected), "{error}");
    }
}

/// A harness of two wires from points to splices, mated to a transmitter
/// and a card in the plant.
const HARNESS: &str = "loop = io(Loop)\nend = io(Loop)\na = Net('a')\nb = Net('b')\n\
    x1 = Point('X1', a = a, b = loop.p)\nx2 = Point('X2', a = b, b = loop.n)\n\
    s1 = Splice('S1', b1 = a, b2 = end.p)\ns2 = Splice('S2', b1 = b, b2 = end.n)\n";

/// Its layout sheet: a wire on each of its own nets.
const HARNESS_LAYOUT: &str = "Wire('W1', x1.a, s1.b1)\nWire('W2', x2.a, s2.b1)\n\
    bind(loop, p = x1.b, n = x2.b)\nbind(end, p = s1.b2, n = s2.b2)\nHarness()\n";

#[test]
fn a_harness_built_alone_has_no_signals() {
    let plant = project(&[
        (
            "plant.star",
            "H = Module('harness.star')\np = Net('p')\nn = Net('n')\nq = Net('q')\nm = Net('m')\n\
             Transmitter('PT1', p = p, n = n)\nH('W', loop = Loop(p = p, n = n), end = Loop(p = q, n = m))\n\
             Inputs('K1', s1 = q, in1 = m)\n",
        ),
        ("harness.star", HARNESS),
        ("harness.layout.star", HARNESS_LAYOUT),
    ]);
    let built = build_at(&plant);
    assert_eq!(shown(&built)[0], ("K1#ch1".into(), "PT1#loop".into()));
    assert_eq!(carries(&built, "W/connection:W1"), "PT1#loop p");
    assert_eq!(carries(&built, "W/X2:1"), "PT1#loop n");
    let alone = build_at(&plant.with_file_name("harness.star"));
    assert!(alone.derived.signals.is_empty());
    assert!(alone.derived.channels.is_empty());
    assert!(alone.derived.carried.is_empty());
    assert_eq!(findings(&alone), Vec::<String>::new());
}

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples")
        .join(name)
}

#[test]
fn the_pilot_reads_every_signal_on_its_channel_and_each_pin_on_the_way() {
    let built = pf_build::load(&example("methalox/plant.star"), Default::default(), &[])
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(findings(&built), Vec::<String>::new());
    let shows = |signal: &str| {
        (built.derived.signals.iter())
            .find(|s| s.id == format!("plant/{signal}"))
            .and_then(|s| s.channel.clone())
            .unwrap_or_default()
    };
    assert_eq!(
        shows("VEHICLE/PT-101#loop"),
        "plant/VEHICLE/AV-1/A1/LOX-P#loop"
    );
    assert_eq!(
        shows("VEHICLE/FV-101#coil"),
        "plant/VEHICLE/AV-1/A1/LOX-V#out1"
    );
    assert_eq!(
        shows("VEHICLE/VV-102#coil"),
        "plant/VEHICLE/AV-1/A1/LOX-V#out2"
    );
    assert_eq!(
        shows("STATION/SKID-1/PT-301#loop"),
        "plant/STATION/CAB-1/K4#ch1"
    );
    assert!(built.derived.signals.iter().all(|s| s.channel.is_some()));
    for (id, expected) in [
        // A valve's return, through the harness's splice, up to where the
        // returns meet.
        ("VEHICLE/W-VEH-1/connection:W4", "VEHICLE/FV-101#coil ret"),
        ("VEHICLE/W-VEH-1/SP1:B1", "VEHICLE/FV-101#coil ret"),
        ("VEHICLE/W-VEH-1/connection:W7", "-"),
        // Two transmitters fed from the card's supply points.
        (
            "STATION/SKID-1/connection:W311.1",
            "STATION/SKID-1/PT-301#loop p",
        ),
        ("STATION/SKID-1/JB-1/X1.1:1", "STATION/SKID-1/PT-301#loop p"),
        (
            "STATION/CAB-1/connection:W20",
            "STATION/SKID-1/PT-301#loop p",
        ),
        ("STATION/CAB-1/K4:2", "STATION/SKID-1/PT-301#loop p"),
        ("STATION/CAB-1/K4:4", "STATION/SKID-1/PT-302#loop p"),
        ("STATION/CAB-1/K4:6", "-"),
        // A harness's connector pin reads the one device behind it.
        ("STATION/W-FLD-1/X1:face.1", "STATION/SKID-1/PT-301#loop p"),
        ("VEHICLE/W-VEH-1/P4:face.1", "VEHICLE/PT-101#loop p"),
    ] {
        assert_eq!(carries(&built, id), expected, "{id}");
    }
}
