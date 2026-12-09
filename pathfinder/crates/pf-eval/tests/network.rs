//! A network: jacks a type states, links a schematic makes between two of
//! them, and the cord a layout sheet plugs into both. What a sheet can get
//! wrong stops the build at its line.
use pf_eval::{evaluate, EvalError, Evaluation};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Project(PathBuf);
impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!(
            "pf-network-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let project = Self(root);
        for (path, source) in files {
            let path = project.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, source).unwrap();
        }
        project
    }
    fn build(&self) -> Result<Evaluation, EvalError> {
        evaluate(&self.0.join("plant.star"))
    }
    fn design(&self) -> Evaluation {
        self.build().unwrap_or_else(|error| panic!("{error}"))
    }
    /// The error the build stops with, checked to say `expected` and to
    /// stand at `at`, a file and line.
    fn fails(&self, expected: &str, at: &str) {
        let error = self.build().unwrap_err();
        assert!(
            error.diagnostic.message.contains(expected),
            "expected {expected:?} in: {error}"
        );
        assert!(
            error.diagnostic.at.contains(at),
            "expected the error at {at}, not {}",
            error.diagnostic.at
        );
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A library: a controller, a coupler whose EtherCAT in must be linked, a
/// wall feedthrough from an M12 D-coded socket outside to an RJ45 inside,
/// a 10 Gigabit server, a terminal, and a Cat.5e patch cord sold in three
/// lengths.
const TYPES: &str = r#"
load("@pf/components.star", "ComponentType", "Jack")
load("@pf/network.star", "CAT5E", "CordType", "FAST_ETHERNET", "GIGABIT", "M12_D", "RJ45", "TEN_GIGABIT")
Controller = ComponentType("t.Controller", jacks = {"x1": Jack("X1", face = RJ45, speed = GIGABIT, shielded = True)})
Coupler = ComponentType("t.Coupler",
    jacks = {"x1": Jack("X1", face = RJ45, speed = FAST_ETHERNET, shielded = True, required = True, doc = "EtherCAT in"),
             "x2": Jack("X2", face = RJ45, speed = FAST_ETHERNET, shielded = True, doc = "EtherCAT out")})
Feedthrough = ComponentType("t.Feedthrough",
    jacks = {"outside": Jack("1", face = M12_D, shielded = True), "inside": Jack("2", face = RJ45, shielded = True)},
    nets = [["1", "2"]])
Server = ComponentType("t.Server", jacks = {"x1": Jack("X1", face = RJ45, speed = TEN_GIGABIT)})
Terminal = ComponentType("t.Terminal", pins = ["1"])
Patch = CordType("t.Patch", ends = (RJ45, RJ45), category = CAT5E, shielded = True,
    sold = [(mm(1000), "P-10"), (mm(500), "P-05"), (mm(2000), "P-20")],
    part = Part(kind = "patch-cord", manufacturer = "Acme"))
"#;

/// A plant of one cabinet, whose schematic is `schematic` below the
/// links it makes and whose layout sheet states `layout`.
fn cabinet(schematic: &str, layout: &str) -> Project {
    Project::new(&[
        ("types.star", TYPES),
        (
            "plant.star",
            "\"\"\"A plant.\"\"\"\nCab = Module(\"cabinet.star\")\nCab(name = \"CAB-1\")\n",
        ),
        (
            "cabinet.star",
            &format!(
                "\"\"\"A cabinet.\"\"\"\nload(\"types.star\", \"Controller\", \"Coupler\", \"Feedthrough\", \"Server\", \"Terminal\")\nlan = Link(\"LAN\")\nbus = Link(\"BUS\")\n{schematic}"
            ),
        ),
        (
            "cabinet.layout.star",
            &format!("\"\"\"How CAB-1 is built.\"\"\"\nload(\"types.star\", \"Patch\")\n{layout}Cabinet(name = \"CAB-1\")\n"),
        ),
    ])
}

/// The controller and the coupler on LAN, the coupler's out and the
/// feedthrough's inside on BUS.
const LINKED: &str = "a1 = Controller(\"A1\", x1 = lan)\nk1 = Coupler(\"K1\", x1 = lan, x2 = bus)\nx9 = Feedthrough(\"X9\", inside = bus)\n";

fn connection<'a>(design: &'a Evaluation, name: &str) -> &'a pf_ir::Connection {
    let id = format!("plant/CAB-1/connection:{name}");
    (design.connections.iter())
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("no {id}"))
}

#[test]
fn a_cord_plugs_into_the_two_jacks_of_one_link() {
    let design = cabinet(
        LINKED,
        "Patch(\"W1\", a1.x1, k1.x1, length = mm(1000))\nPatch(\"W2\", k1.x2, x9.inside)\n",
    )
    .design();
    let w1 = connection(&design, "W1");
    assert_eq!(
        (w1.a.port(), w1.b.port(), w1.by.as_str()),
        (
            Some("plant/CAB-1/A1:X1"),
            Some("plant/CAB-1/K1:X1"),
            "cord"
        )
    );
    assert_eq!(w1.net, "plant/CAB-1/net:LAN");
    let net = (design.nets.iter()).find(|n| n.id == w1.net).unwrap();
    assert_eq!(net.domain, "network");
    assert_eq!(w1.attributes["length"]["value"], 1000);
    // The part it is billed as is the one its length is sold as.
    let billed = pf_aspects::billed(&design, w1).unwrap();
    assert_eq!(billed["mpn"], "P-10");
    // A cord with no length stated is the family, until a layout gives one.
    let w2 = connection(&design, "W2");
    assert!(!w2.attributes.contains_key("length"));
    assert_eq!(pf_aspects::billed(&design, w2).unwrap()["mpn"], serde_json::Value::Null);
    // The jack is a port of its type, with its face.
    let coupler = &design.types["t.Coupler"]["ports"]["X1"];
    assert_eq!(coupler["domain"], "network");
    assert_eq!(coupler["jack"]["face"]["name"], "RJ45");
    assert_eq!(coupler["required"], true);
}

#[test]
fn a_length_a_cord_is_not_sold_in_stops_the_build_at_its_line() {
    cabinet(LINKED, "\nPatch(\"W1\", a1.x1, k1.x1, length = mm(1500))\n").fails(
        "W1 is sold in 500 mm, 1.0 m, 2.0 m; 1.5 m is not one of them",
        "cabinet.layout.star:4",
    );
}

#[test]
fn a_plug_that_does_not_mate_the_jack_stops_the_build_at_its_line() {
    let schematic = format!("{LINKED}field = Link(\"FIELD\")\nx8 = Feedthrough(\"X8\", outside = field)\nx7 = Feedthrough(\"X7\", outside = field)\n");
    cabinet(&schematic, "\nPatch(\"W3\", x8.outside, x7.outside)\n").fails(
        "W3 does not plug into X8:1: its end a is an RJ45 plug, and the jack is an M12 D-coded socket",
        "cabinet.layout.star:4",
    );
}

#[test]
fn a_jack_takes_one_cord() {
    cabinet(
        LINKED,
        "Patch(\"W1\", a1.x1, k1.x1)\n\nPatch(\"W9\", a1.x1, k1.x1)\n",
    )
    .fails(
        "A1:X1 already takes W1: a jack takes one cord",
        "cabinet.layout.star:5",
    );
}

#[test]
fn a_link_joins_two_jacks() {
    let schematic = format!("{LINKED}\nk2 = Coupler(\"K2\", x1 = lan)\n");
    cabinet(&schematic, "").fails(
        "K2: jack X1 is given link LAN, which already joins A1:X1 and K1:X1: a link joins two jacks",
        "cabinet.star:9",
    );
}

#[test]
fn a_jack_its_type_says_must_be_linked_is_linked() {
    cabinet("\nk1 = Coupler(\"K1\")\n", "").fails(
        "t.Coupler: missing required jack x1 (marked X1)",
        "cabinet.star:6",
    );
}

#[test]
fn a_jack_takes_a_link_and_nothing_else() {
    let schematic = "supply = Net(\"SUPPLY\")\n\nk1 = Coupler(\"K1\", x1 = supply)\n";
    cabinet(schematic, "").fails(
        "t.Coupler: jack X1 is given an electrical net; it takes a link, jack, cord, an end of one, or a termination on one, in the network domain",
        "cabinet.star:7",
    );
    // A cord's end on a pin is refused before the nets are compared.
    let schematic = "supply = Net(\"SUPPLY\")\nx1 = Terminal(\"X1\", pins = {\"1\": supply})\nx2 = Terminal(\"X2\", pins = {\"1\": supply})\n";
    cabinet(schematic, "\nPatch(\"W1\", x1[\"1\"], x2[\"1\"])\n").fails(
        "is no jack: a cord plugs into a jack a type states, Jack(...)",
        "cabinet.layout.star:4",
    );
}

#[test]
fn a_cord_whose_category_does_not_carry_its_jacks_stops_the_build() {
    let schematic = "fast = Link(\"FAST\")\ns1 = Server(\"S1\", x1 = fast)\ns2 = Server(\"S2\", x1 = fast)\n";
    cabinet(schematic, "\nPatch(\"W1\", s1.x1, s2.x1)\n").fails(
        "W1 between S1:X1 and S2:X1: its jacks run 10GBASE-T, and a Cat.5e cord carries 2500 Mbit/s at most",
        "cabinet.layout.star:4",
    );
}

#[test]
fn a_cord_is_a_statement_of_the_layout_sheet() {
    let schematic = format!("load(\"types.star\", \"Patch\")\n{LINKED}Patch(\"W1\", a1.x1, k1.x1)\n");
    cabinet(&schematic, "").fails(
        "W1 is a cord: it is stated in the layout sheet, cabinet.layout.star, between the jacks it plugs into",
        "cabinet.star:9",
    );
}

#[test]
fn a_type_states_each_jacks_face() {
    let project = Project::new(&[(
        "plant.star",
        "\"\"\"A plant.\"\"\"\nload(\"@pf/components.star\", \"ComponentType\")\n\nBad = ComponentType(\"t.Bad\", jacks = [\"X1\"])\n",
    )]);
    project.fails(
        "t.Bad: jack X1 says what socket it is: Jack(\"X1\", face = RJ45)",
        "plant.star:4",
    );
}
