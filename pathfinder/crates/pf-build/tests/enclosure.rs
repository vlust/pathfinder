//! A cabinet in its enclosure, as a build reads it with its libraries: the
//! leads its panel connectors are delivered with, held to the runs they
//! have to cover, the plate it takes, and the cables its glands pass.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use pf_aspects::{Finding, Outcome};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A panel connector whose wires come with it, made at three lengths by
/// one function, so the three are a family; terminal blocks; and an
/// enclosure that takes a plate ordered apart.
const PARTS: &str = r#"
load("@pf/components.star", "ComponentType"); load("@pf/generics.star", "CABLE_GLAND", "ENCLOSURE", "FEED_THROUGH_TERMINAL_BLOCK", "MOUNTING_PLATE", "PANEL_CONNECTOR"); load("@pf/components.star", "part_with")
load("@pf/specs.star", "Landing", "UNLIMITED")
load("@pf/harness.star", "CableType", "Conductor")

point = Landing(gauge = [(mm2(0.25), mm2(4))], insulation = UNLIMITED)
Socket = ComponentType("t.Socket", parent = PANEL_CONNECTOR, pins = {"back1": "1", "back2": "2"},
    part = Part(width = mm(18), height = mm(18)),
    landing = {"back1": point, "back2": point})
Block = ComponentType("t.Block", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = {"p1": "1", "p2": "2"}, nets = [["1", "2"]],
    part = Part(width = mm(5), height = mm(40)),
    landing = {"p1": point, "p2": point})

def _leads(length):
    return CableType("t.Leads_%d" % length,
        conductors = {"1": Conductor("BN", mm2(0.25)), "2": Conductor("WH", mm2(0.25))},
        moulded = True, part = Part(included_with = "SOCKET-%d" % length, length = mm(length)))

LEADS_200 = _leads(200)
LEADS_500 = _leads(500)
LEADS_1000 = _leads(1000)
LEADS_100 = CableType("t.Leads_100",
    conductors = {"1": Conductor("BN", mm2(0.25)), "2": Conductor("WH", mm2(0.25))},
    moulded = True, part = Part(length = mm(100)))

# A field cable and two glands, one that clamps it and one too small.
FIELD = CableType("t.Field",
    conductors = {"1": Conductor("BN", mm2(0.5)), "2": Conductor("WH", mm2(0.5))}, diameter = mm(9))
GLAND_M20 = part_with(CABLE_GLAND, mpn = "G20", cable = (mm(6), mm(12)), front = (mm(24), mm(24)))
GLAND_M12 = part_with(CABLE_GLAND, mpn = "G12", cable = (mm(3.5), mm(7)), front = (mm(15), mm(15)))

BOX = part_with(ENCLOSURE, width = mm(400), height = mm(600), depth = mm(200),
    mounting_panel = part_with(MOUNTING_PLATE, mpn = "PLATE-1", width = mm(350), height = mm(550)))
"#;

/// A cabinet of a socket on the enclosure's bottom whose two wires land on
/// two blocks on the plate's one rail, the wires stated in the layout sheet
/// as `leads`.
fn project(leads: &str) -> std::path::PathBuf {
    with_bottom(leads, "Row(x1)")
}

/// [`project`], with the enclosure's bottom face as `bottom`, where the
/// layout sheet has a field cable `w2` from X2 and X3 to the field.
fn with_bottom(leads: &str, bottom: &str) -> std::path::PathBuf {
    let field = match bottom.contains("w2") {
        true => "w2 = FIELD('W2', a1 = x2.p2, a2 = x3.p2)\n",
        false => "",
    };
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
            "load('parts.star', 'BOX', 'LEADS_100', 'LEADS_200', 'LEADS_500', 'LEADS_1000', 'FIELD', \
             'GLAND_M12', 'GLAND_M20')\n\
             load('@pf/layout.star', 'Enclosure', 'Face', 'Gland', 'Panel', 'Rail', 'Row')\n\
             {leads}('W1', a1 = x1.back1, b1 = x2.p1, a2 = x1.back2, b2 = x3.p1)\n\
             {field}\
             Panel(Rail(Row(x2, x3)))\n\
             Enclosure(BOX, bottom = Face({bottom}))\n\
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
    // Too short: by how much, and the shortest its function makes that reaches,
    // which is not the 500 mm one.
    assert_eq!(
        said("LEADS_200"),
        [
            (
                Outcome::Fail,
                "W1/1 is a 200 mm lead, as its part states, and has 724.5 mm to cover between X1 \
                 and X2: 524.5 mm short; LEADS_1000, made by the same function, is 1000 mm, delivered with \
                 SOCKET-1000"
                    .to_owned()
            ),
            (
                Outcome::Fail,
                "W1/2 is a 200 mm lead, as its part states, and has 729.5 mm to cover between X1 \
                 and X3: 529.5 mm short; LEADS_1000, made by the same function, is 1000 mm, delivered with \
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

#[test]
fn a_lead_delivered_with_its_connector_is_not_ordered_again() {
    let leads = |leads: &str| {
        let root = project(leads);
        let built = pf_build::load(&root.join("cabinet.star"), BTreeMap::new(), &[]).unwrap();
        let bill = pf_build::bom(&built);
        (bill[0]["items"].as_array().unwrap().iter())
            .filter(|item| item["part"]["length"].is_object())
            .count()
    };
    assert_eq!(leads("LEADS_1000"), 0);
    // One that names no part it comes with is bought.
    assert_eq!(leads("LEADS_100"), 1);
}

#[test]
fn a_gland_clamps_the_cable_the_sheet_says_passes_it() {
    let said = |bottom: &str| -> Vec<(Outcome, String)> {
        (findings(&with_bottom("LEADS_1000", bottom), "gland").into_iter())
            .map(|f| (f.outcome, f.message))
            .collect()
    };
    assert_eq!(
        said("Row(x1, Gland(GLAND_M20, w2))"),
        [(
            Outcome::Pass,
            "W2 is 9 mm across, and G20 on the bottom clamps 6 mm to 12 mm".to_owned()
        )]
    );
    assert_eq!(
        said("Row(x1, Gland(GLAND_M12, w2))"),
        [(
            Outcome::Fail,
            "W2 is 9 mm across, and G12 on the bottom clamps 3.5 mm to 7 mm: 2 mm too thick"
                .to_owned()
        )]
    );
    // One cable, one gland.
    let twice = said("Row(x1, Gland(GLAND_M20, w2), Gland(GLAND_M20, w2))");
    assert!(
        twice.contains(&(
            Outcome::Fail,
            "W2 is said to pass 2 glands, G20 on the bottom and G20 on the bottom: a cable passes one"
                .to_owned()
        )),
        "{twice:?}"
    );
    // The bill says which cable each gland takes.
    let root = with_bottom("LEADS_1000", "Row(x1, Gland(GLAND_M20, w2))");
    let built = pf_build::load(&root.join("cabinet.star"), BTreeMap::new(), &[]).unwrap();
    let bill = pf_build::bom(&built).to_string();
    assert!(
        bill.contains("bottom:1.2 for W2 on the bottom at"),
        "{bill}"
    );
}

#[test]
fn a_gland_takes_a_cable_and_says_so_at_the_sheet_line() {
    let root = with_bottom("LEADS_1000", "Row(x1, Gland(GLAND_M20, 'W2'))");
    let error = pf_build::load(&root.join("cabinet.star"), BTreeMap::new(), &[])
        .err()
        .unwrap()
        .to_string();
    assert!(
        error.contains("cabinet.layout.star:5")
            && error.contains("Gland takes the cable that passes it"),
        "{error}"
    );
}

/// A cabinet whose field cable W2 leaves it through a gland, on nets `a`
/// and `b` the schematic makes as `nets`, its layout sheet stating `far`
/// about the cable's far ends; and, beside it, `plant`, a plant sheet and
/// its layout sheet, for one that lands them.
fn leaving(nets: &str, far: &str, plant: Option<(&str, &str)>) -> std::path::PathBuf {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("leaving-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("parts.star"),
        format!(
            "{PARTS}\nload('@pf/components.star', 'Attribute', 'ConductorType'); \
             load('@pf/generics.star', 'CONDUCTOR')\n\
             Hookup = ConductorType('t.Hookup', parent = CONDUCTOR, attributes = {{\
             'colour': Attribute(str, default = 'BK'), 'gauge': Attribute(mm2, default = mm2(0.5))}})\n"
        ),
    )
    .unwrap();
    std::fs::write(
        root.join("cabinet.star"),
        format!(
            "load('parts.star', 'Block', 'Socket')\n{nets}\
             x1 = Socket('X1', back1 = NotConnected(), back2 = NotConnected())\n\
             x2 = Block('X2', p1 = a, p2 = a)\nx3 = Block('X3', p1 = b, p2 = b)\nx4 = Block('X4', p1 = a)\n"
        ),
    )
    .unwrap();
    std::fs::write(
        root.join("cabinet.layout.star"),
        format!(
            "load('parts.star', 'BOX', 'FIELD', 'GLAND_M20', 'Hookup')\n\
             load('@pf/layout.star', 'Enclosure', 'Face', 'Gland', 'Panel', 'Rail', 'Row')\n\
             load('@pf/wiring.star', 'WiringPolicy'); load('@pf/colours.star', 'BK')\n\
             w2 = FIELD('W2', length = mm(10000), a1 = x2.p2, a2 = x3.p2)\n\
             {far}\n\
             Panel(Rail(Row(x2, x3, x4)))\n\
             Enclosure(BOX, bottom = Face(Row(x1, Gland(GLAND_M20, w2))))\n\
             Cabinet(name = 'CAB', wiring = WiringPolicy(conductor = Hookup, default_gauge = mm2(0.5), \
             default_colour = BK))\n"
        ),
    )
    .unwrap();
    if let Some((sheet, layout)) = plant {
        std::fs::write(root.join("plant.star"), sheet).unwrap();
        std::fs::write(root.join("plant.layout.star"), layout).unwrap();
    }
    root
}

/// What a build says that is not a pass about W2's far ends, and whether
/// it still says its near ends are not finished: the cabinet's side is
/// checked as before.
fn far_findings(root: &std::path::Path, sheet: &str) -> (Vec<(String, String)>, bool) {
    let built = pf_build::load(&root.join(sheet), BTreeMap::new(), &[]).unwrap();
    let open: Vec<(String, String)> = (built.derived.findings.into_iter())
        .filter(|f| !matches!(f.outcome, Outcome::Pass | Outcome::NotApplicable))
        .map(|f| (f.check, f.message))
        .collect();
    let near = open.iter().any(|(_, m)| {
        m.contains("W2.1#a lands on") && m.contains("nothing says how it is finished")
    });
    let far = (open.into_iter())
        .filter(|(_, m)| {
            ["W2.1#b", "W2.2#b", "W2/1, end b", "W2/2, end b"]
                .iter()
                .any(|end| m.contains(end))
        })
        .collect();
    (far, near)
}

#[test]
fn a_cable_that_leaves_the_cabinet_says_so_once_and_its_far_ends_are_not_the_cabinets() {
    let io = "a = io(Net)\nb = io(Net)\n";
    // Exposed, on the cabinet's io: its far ends are leads the outside
    // lands, and the cabinet says nothing of them, end by end; its gland
    // is checked as before.
    let root = leaving(io, "expose(w2)", None);
    assert_eq!(far_findings(&root, "cabinet.star"), (vec![], true));
    assert_eq!(
        findings(&root, "gland")[0].message,
        "W2 is 9 mm across, and G20 on the bottom clamps 6 mm to 12 mm"
    );
    // Two cores that carry one io net out, as two sensor cables carry the
    // cabinet's 0 V, leave it apart: they do not meet in the cabinet.
    let root = leaving("a = io(Net)\nb = a\n", "expose(w2)", None);
    assert_eq!(far_findings(&root, "cabinet.star"), (vec![], true));
    // Left free on purpose, end by end, the same: nothing per end.
    let nets = "a = Net('A')\nb = Net('B')\n";
    let root = leaving(nets, "NotConnected(w2.b1)\nNotConnected(w2.b2)", None);
    assert_eq!(far_findings(&root, "cabinet.star"), (vec![], true));
    // Before either, each far end is said free.
    let root = leaving(nets, "", None);
    let (said, _) = far_findings(&root, "cabinet.star");
    assert_eq!(
        said,
        [
            (
                "open".to_owned(),
                "W2/1, end b, is free: the sheet passes it nowhere; land it on a port, or say it is \
                 free on purpose in the layout sheet, NotConnected(w.b1), w being the cable"
                    .to_owned()
            ),
            (
                "open".to_owned(),
                "W2/2, end b, is free: the sheet passes it nowhere; land it on a port, or say it is \
                 free on purpose in the layout sheet, NotConnected(w.b2), w being the cable"
                    .to_owned()
            ),
        ]
    );
    // Exposed on nets that are no io of the cabinet, the same: expose(w2)
    // alone is all a cabinet checked on its own says of a cable that
    // leaves it.
    let root = leaving(nets, "expose(w2)", None);
    assert_eq!(far_findings(&root, "cabinet.star"), (vec![], true));
    // A sheet above that lands such an end is told, at its line, that the
    // net is no io of the cabinet, and what the cabinet's schematic says.
    let root = leaving(
        nets,
        "expose(w2)",
        Some((
            "load('parts.star', 'Socket')\nCab = Module('cabinet.star')\na = Net('A')\n\
             cab = Cab(name = 'CAB')\nm1 = Socket('M1', back1 = a)\n",
            "land(cab.w2.b1, m1.back1)\nSystem(name = 'S')\n",
        )),
    );
    let error = pf_build::load(&root.join("plant.star"), BTreeMap::new(), &[])
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("plant.layout.star:1"), "{error}");
    assert!(
        error.contains(
            "W2/1, end b, leaves CAB on net A, which is no io of CAB: a sheet above reaches an \
             assembly only through its io, and lands a lead only on the net it leaves on. Declare A an \
             io in CAB's schematic, `name = io(Net)`, or of its net type, where it says \
             `name = Net(...)`, and pass CAB the net the port is on"
        ),
        "{error}"
    );
    // The same cabinet sheets, a module of a plant that lands the far ends
    // on its motor: they land there.
    let root = leaving(
        io,
        "expose(w2)",
        Some((
            "load('parts.star', 'Socket')\nCab = Module('cabinet.star')\na = Net('A')\nb = Net('B')\n\
             cab = Cab(name = 'CAB', a = a, b = b)\nm1 = Socket('M1', back1 = a, back2 = b)\n",
            "land(cab.w2.b1, m1.back1)\nland(cab.w2.b2, m1.back2)\nSystem(name = 'S')\n",
        )),
    );
    let built = pf_build::load(&root.join("plant.star"), BTreeMap::new(), &[]).unwrap();
    let conductors = pf_aspects::conductors(&built.design).unwrap();
    let lands = |id: &str| {
        (conductors.iter())
            .find(|c| c.id == id)
            .map(|c| c.b.lands.clone())
            .unwrap_or_else(|| panic!("{conductors:?}"))
    };
    assert!(!built
        .derived
        .findings
        .iter()
        .any(|f| f.check == "conductor-length" && f.id.contains("plant/CAB/connection:W2.")));
    assert_eq!(lands("plant/CAB/connection:W2.1"), ["plant/M1:1"]);
    assert_eq!(lands("plant/CAB/connection:W2.2"), ["plant/M1:2"]);
    // Landed, they are the plant's to finish, and checked there as any end.
    assert_eq!(
        far_findings(&root, "plant.star"),
        (
            ["1", "2"]
                .map(|n| (
                    "termination".to_owned(),
                    format!("plant/CAB/connection:W2.{n}#b lands on plant/M1:{n} and nothing says how it is finished")
                ))
                .to_vec(),
            true
        )
    );
}
