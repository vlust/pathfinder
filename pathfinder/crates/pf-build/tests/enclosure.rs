//! A cabinet in its enclosure, as a build reads it with its libraries: the
//! leads its panel connectors are delivered with, held to the runs they
//! have to cover, and the plate it takes.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use pf_aspects::{Finding, Outcome};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A panel connector whose wires come with it, made at three lengths by
/// one function, so the three are a family; terminal blocks; and an
/// enclosure that takes a plate ordered apart.
const PARTS: &str = r#"
load("@pf/components.star", "ComponentType")
load("@pf/specs.star", "Landing", "UNLIMITED")
load("@pf/harness.star", "CableType", "Conductor")

point = Landing(gauge = [(mm2(0.25), mm2(4))], insulation = UNLIMITED)
Socket = ComponentType("t.Socket", pins = {"back1": "1", "back2": "2"},
    part = Part(kind = "panel-connector", width = mm(18), height = mm(18)),
    landing = {"back1": point, "back2": point})
Block = ComponentType("t.Block", pins = {"p1": "1", "p2": "2"}, nets = [["1", "2"]],
    part = Part(kind = "through-terminal-block", width = mm(5), height = mm(40)),
    landing = {"p1": point, "p2": point})

def _leads(length):
    return CableType("t.Leads_%d" % length,
        conductors = {"1": Conductor("BN", mm2(0.25)), "2": Conductor("WH", mm2(0.25))},
        moulded = True, part = {"included_with": "SOCKET-%d" % length, "length": mm(length)})

LEADS_200 = _leads(200)
LEADS_500 = _leads(500)
LEADS_1000 = _leads(1000)
LEADS_100 = CableType("t.Leads_100",
    conductors = {"1": Conductor("BN", mm2(0.25)), "2": Conductor("WH", mm2(0.25))},
    moulded = True, part = {"length": mm(100)})

BOX = Part(kind = "enclosure", width = mm(400), height = mm(600), depth = mm(200),
    mounting_panel = Part(kind = "mounting-plate", mpn = "PLATE-1", width = mm(350), height = mm(550)))
"#;

/// A cabinet of a socket on the enclosure's bottom whose two wires land on
/// two blocks on the plate's one rail, the wires stated in the layout sheet
/// as `leads`.
fn project(leads: &str) -> std::path::PathBuf {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "enclosure-{}",
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("parts.star"), PARTS).unwrap();
    std::fs::write(
        root.join("cabinet.star"),
        "load('parts.star', 'Socket', 'Block')\na = Net('A')\nb = Net('B')\n\
         x1 = Socket('X1', back1 = a, back2 = b)\nx2 = Block('X2', p1 = a)\nx3 = Block('X3', p1 = b)\n",
    )
    .unwrap();
    std::fs::write(
        root.join("cabinet.layout.star"),
        format!(
            "load('parts.star', 'BOX', 'LEADS_100', 'LEADS_200', 'LEADS_500', 'LEADS_1000')\n\
             load('@pf/layout.star', 'Enclosure', 'Face', 'Panel', 'Rail', 'Row')\n\
             {leads}('W1', a1 = x1.back1, b1 = x2.p1, a2 = x1.back2, b2 = x3.p1)\n\
             Panel(Rail(Row(x2, x3)))\n\
             Enclosure(BOX, bottom = Face(Row(x1)))\n\
             Cabinet(name = 'CAB')\n"
        ),
    )
    .unwrap();
    root
}

fn findings(root: &std::path::Path, check: &str) -> Vec<Finding> {
    let built = pf_build::load(&root.join("cabinet.star"), BTreeMap::new(), &[]).unwrap();
    (built.derived.findings.into_iter())
        .filter(|f| f.check == check)
        .collect()
}

#[test]
fn a_lead_its_part_fixes_is_held_to_its_run_and_names_the_one_of_its_family_that_reaches() {
    let said = |leads: &str| -> Vec<(Outcome, String)> {
        (findings(&project(leads), "conductor-length").into_iter())
            .map(|f| (f.outcome, f.message))
            .collect()
    };
    // Too short: by how much, and the shortest of its family that reaches,
    // which is not the 500 mm one.
    assert_eq!(
        said("LEADS_200"),
        [
            (
                Outcome::Fail,
                "W1/1 is a 200 mm lead, as its part states, and has 724.5 mm to cover between X1 \
                 and X2: 524.5 mm short; LEADS_1000, of its family, is 1000 mm, delivered with \
                 SOCKET-1000"
                    .to_owned()
            ),
            (
                Outcome::Fail,
                "W1/2 is a 200 mm lead, as its part states, and has 729.5 mm to cover between X1 \
                 and X3: 529.5 mm short; LEADS_1000, of its family, is 1000 mm, delivered with \
                 SOCKET-1000"
                    .to_owned()
            ),
        ]
    );
    // Long enough, it reaches.
    let long = said("LEADS_1000");
    assert!(long.iter().all(|(o, _)| *o == Outcome::Pass), "{long:?}");
    assert!(long[0].1.ends_with("275.5 mm to spare"), "{long:?}");
    // A lead no function made has no family to name.
    let alone = said("LEADS_100");
    assert!(alone[0].1.ends_with("624.5 mm short"), "{alone:?}");
}

#[test]
fn a_plate_the_enclosure_takes_that_is_ordered_apart_is_on_the_bill() {
    let root = project("LEADS_1000");
    let built = pf_build::load(&root.join("cabinet.star"), BTreeMap::new(), &[]).unwrap();
    let bill = pf_build::bom(&built);
    let cab = (bill.as_array().unwrap().iter())
        .find(|a| a["assembly"] == "cabinet")
        .unwrap_or_else(|| panic!("{bill:#}"));
    let plate = (cab["items"].as_array().unwrap().iter())
        .find(|item| item["part"]["kind"] == "mounting-plate")
        .unwrap_or_else(|| panic!("{bill:#}"));
    assert_eq!(plate["part"]["mpn"], "PLATE-1");
    // One supplied with its enclosure states no order number of its own,
    // and is not ordered again.
    std::fs::write(
        root.join("parts.star"),
        PARTS.replace("mpn = \"PLATE-1\", ", ""),
    )
    .unwrap();
    let built = pf_build::load(&root.join("cabinet.star"), BTreeMap::new(), &[]).unwrap();
    let bill = pf_build::bom(&built);
    let plates = (bill[0]["items"].as_array().unwrap().iter())
        .filter(|item| item["part"]["kind"] == "mounting-plate")
        .count();
    assert_eq!(plates, 0, "{bill:#}");
}
