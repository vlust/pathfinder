use pf_assemblies::{aspect, conductors, mates, Assembly, AssemblyKind, Gender, Mating};
use pf_eval::{evaluate, evaluate_with_options, EvalError, EvaluateOptions, Evaluation};
use pf_ir::Design;
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Project(PathBuf);
impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!(
            "pf-modules-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let project = Self(root);
        for (path, source) in files {
            project.write(path, source);
        }
        project
    }
    fn write(&self, path: &str, source: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    fn build(&self) -> Result<Evaluation, EvalError> {
        evaluate(&self.0.join("plant.star"))
    }
    fn design(&self) -> Evaluation {
        self.build().unwrap_or_else(|error| panic!("{error}"))
    }
    fn fails(&self, expected: &str) -> EvalError {
        let error = self.build().unwrap_err();
        assert!(
            error.diagnostic.message.contains(expected),
            "expected {expected:?} in: {error}"
        );
        error
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn net_of<'a>(design: &'a Design, port: &str) -> &'a str {
    &design.ports.iter().find(|p| p.id == port).unwrap().net
}

#[test]
fn plant_connects_probe_to_card_through_fourteen_ports() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/modules/plant.star");
    let graph = evaluate(&path).unwrap();
    // Two cables of two cores each are modules now: 13 instances become 17.
    assert_eq!((graph.instances.len(), graph.ports.len()), (17, 28));
    let own = graph
        .nets
        .iter()
        .filter(|net| !net.ports.is_empty())
        .count();
    assert_eq!(own, 12);
    // Mated pairs are derived from the wiring: two faces on the same nets.
    let pairs = mates(&graph).unwrap();
    assert_eq!(pairs.len(), 2);
    for pair in &pairs {
        let genders: Vec<_> = pair
            .connectors
            .iter()
            .map(|path| {
                let mating: Mating = aspect(graph.instance(path).unwrap(), "mating")
                    .unwrap()
                    .unwrap();
                mating.faces[0].gender.unwrap()
            })
            .collect();
        assert!(genders.contains(&Gender::Male) && genders.contains(&Gender::Female));
    }
    let nodes = graph.nodes().unwrap();
    for pin in ["1", "2"] {
        let node = nodes
            .iter()
            .find(|n| n.ports.contains(&format!("plant/TT-101/TT:{pin}")))
            .unwrap();
        assert_eq!(node.domain, "electrical");
        assert_eq!(node.ports.len(), 14);
        assert!(node.ports.contains(&format!("plant/CAB-1/A_RTD:{pin}")));
        // Six components carry it: four contacts and two cores.
        assert_eq!(
            node.nets
                .iter()
                .filter(|id| !id.contains("/net:CAB") && own_net(&graph, id))
                .count(),
            6
        );
    }
    let assemblies: Vec<_> = graph
        .instances
        .iter()
        .filter_map(|i| {
            aspect::<Assembly>(i, "assembly")
                .unwrap()
                .map(|a| (i.path.as_str(), a))
        })
        .collect();
    assert_eq!(assemblies.len(), 4);
    assert_eq!(assemblies[0].0, "plant");
    assert_eq!(assemblies[0].1.kind, AssemblyKind::Skid);
    assert_eq!(assemblies[0].1.attrs["frame"], json!({"kind": "frame"}));
    let cable = graph.instance("plant/W-FIELD-1/W1").unwrap();
    assert_eq!(
        cable.attributes["length"],
        json!({"value": 18000, "unit": "mm"})
    );
    assert_eq!(cable.ty.as_deref(), Some("@pf/Cable.star"));
    let core = graph.instance("plant/W-FIELD-1/W1/p").unwrap();
    assert_eq!(core.ty.as_deref(), Some("pf.Core"));
    assert_eq!(
        core.attributes["length"],
        json!({"value": 18000, "unit": "mm"})
    );
    assert_eq!(
        graph.instance("plant/TT-101/TT").unwrap().attributes["tag"],
        "TT-101"
    );
    let json = serde_json::to_string(&graph.design).unwrap();
    assert!(!json.contains(env!("CARGO_MANIFEST_DIR")));
    assert_eq!(serde_json::from_str::<Design>(&json).unwrap(), graph.design);
    assert_eq!(evaluate(&path).unwrap(), graph);
}

fn own_net(design: &Design, id: &str) -> bool {
    design
        .nets
        .iter()
        .any(|net| net.id == id && !net.ports.is_empty())
}

#[test]
fn a_typed_io_field_gives_its_class_to_the_net_the_parent_passes() {
    let project = Project::new(&[
        (
            "plant.star",
            "load('types.star', 'Supply')\nCab = Module('cab.star')\nfeed = Net()\n\
             Cab('CAB-1', supply = Supply(p = feed, n = Net('ret')))\nCab('CAB-2')",
        ),
        (
            "types.star",
            "Supply = interface(p = net('electrical', netclass = 'dc24v'), n = net('electrical', netclass = 'dc0v'))",
        ),
        (
            "cab.star",
            "load('types.star', 'Supply')\nsupply = io(Supply)\nComponent('F1', pins = {'in': supply.p})",
        ),
    ]);
    let graph = project.design();
    let class = |id: &str| {
        graph
            .design
            .nets
            .iter()
            .find(|n| n.id == id)
            .unwrap()
            .class
            .clone()
    };
    // Passed in or made for the field, the junction carries the field's class
    // into the module that owns it.
    assert_eq!(class("plant/net:feed").as_deref(), Some("dc24v"));
    assert_eq!(class("plant/net:ret").as_deref(), Some("dc0v"));
    assert_eq!(class("plant/net:CAB-2.supply.p").as_deref(), Some("dc24v"));
}

#[test]
fn an_io_net_nobody_passed_belongs_to_the_parent_and_the_boundary_is_derived() {
    let project = Project::new(&[
        (
            "plant.star",
            "Cab = Module('cab.star')\nfeed = io(Net, optional = True)\ncab = Cab('CAB-1')\n\
             Component('TT', pins = {'p': cab.field.p, 'q': feed})",
        ),
        (
            "cab.star",
            "Loop = interface(p = Net, n = Net)\nfield = io(Loop)\ncard = Net()\n\
             Component('X1', pins = {'a': field.p, 'b': card}, nets = [['a', 'b']])\n\
             Component('J1', pins = {'1': field.p})\nComponent('K1', pins = {'in': card})",
        ),
    ]);
    let graph = project.design();
    // The junction between the cabinet and what is outside it is the plant's.
    let cab = graph.instance("plant/CAB-1").unwrap();
    assert_eq!(cab.io["field.p"], "plant/net:CAB-1.field.p");
    assert_eq!(cab.io["field.n"], "plant/net:CAB-1.field.n");
    assert_eq!(cab.aspects["pf.io"], json!({"field": {"type": "Loop"}}));
    assert_eq!(net_of(&graph, "plant/TT:p"), "plant/net:CAB-1.field.p");
    assert_eq!(net_of(&graph, "plant/CAB-1/K1:in"), "plant/CAB-1/net:card");
    // The root has no parent, so its io net is its own.
    let root = graph.instance("plant").unwrap();
    assert_eq!(root.io["feed"], "plant/net:feed");
    assert_eq!(
        root.aspects["pf.io"],
        json!({"feed": {"type": "Net", "optional": true}})
    );

    let boundaries = graph.boundaries().unwrap();
    let field = boundaries
        .iter()
        .find(|b| b.module == "plant/CAB-1" && b.field == "field.p")
        .unwrap();
    // No declaration says where the io is reached: the ports on its net do,
    // and inside the module that is a set.
    assert_eq!(field.inside, ["plant/CAB-1/J1:1", "plant/CAB-1/X1:a"]);
    assert_eq!(field.outside, ["plant/TT:p"]);
    let unused = boundaries.iter().find(|b| b.field == "field.n").unwrap();
    assert!(unused.inside.is_empty() && unused.outside.is_empty());
}

#[test]
fn an_io_the_parent_passes_is_the_parents_net() {
    let project = Project::new(&[
        (
            "plant.star",
            "Leaf = Module('leaf.star')\nshared = Net()\na = Leaf('A', x = shared)\nb = Leaf(name = 'B', x = a.x)\n\
             c = Leaf('C')\nLeaf('D', x = c.x)",
        ),
        ("leaf.star", "x = io(Net)\nComponent('C', pins = {'p': x})"),
    ]);
    let graph = project.design();
    for leaf in ["A", "B"] {
        assert_eq!(
            graph.instance(&format!("plant/{leaf}")).unwrap().io["x"],
            "plant/net:shared"
        );
    }
    // A handle to a child's io is a net like any other, and can be passed on.
    assert_eq!(graph.instance("plant/D").unwrap().io["x"], "plant/net:C.x");
    assert_eq!(graph.nets.len(), 2);
    assert_eq!(graph.nodes().unwrap()[0].ports.len(), 2);

    // An io nobody connected is not an error: the design still builds, and
    // saying so is the interface check's job.
    project.write("plant.star", "Module('leaf.star')(name = 'A')");
    let graph = project.design();
    assert_eq!(graph.boundaries().unwrap()[0].outside, Vec::<String>::new());
}

#[test]
fn io_and_config_are_named_by_assignment_or_explicitly() {
    let project = Project::new(&[
        (
            "plant.star",
            "Leaf = Module('leaf.star')\nleaf = Leaf('L', count = 2, limit = mm(5))\n\
             Component('C', pins = {'a': leaf.power, 'b': leaf.spare})",
        ),
        (
            "leaf.star",
            "power = io(Net)\nspare = io('spare', Line)\ncount = config(int)\n\
             limit = config('limit', mm, default = mm(1))\nmode = config(str, default = 'auto', allowed = ['auto', 'manual'])\n\
             Component('K', pins = {'p': power, 'f': spare}, attributes = {'count': count})",
        ),
    ]);
    let graph = project.design();
    let leaf = graph.instance("plant/L").unwrap();
    assert_eq!(leaf.io.keys().collect::<Vec<_>>(), ["power", "spare"]);
    assert_eq!(leaf.attributes["count"], 2);
    assert_eq!(leaf.attributes["limit"], json!({"value": 5, "unit": "mm"}));
    assert_eq!(leaf.attributes["mode"], "auto");
    assert_eq!(net_of(&graph, "plant/C:b"), "plant/net:L.spare");

    for (leaf, expected) in [
        (
            "def declare():\n    return io(Net)\nx = declare()",
            "direct top-level assignment",
        ),
        ("xs = [io(Net)]", "direct top-level assignment"),
        ("io(Net)", "direct top-level assignment"),
        ("x = io('x')", "io needs a type"),
        ("x = io(3, Net)", "the io name must be a string"),
        ("x = io(int)", "io requires Net, Line, interface, or array"),
        (
            "x = io(Net)\ny = io('x', Net)",
            "duplicate io/config declaration x",
        ),
        ("name = io(Net)", "name is reserved"),
        (
            "count = config(int)\ncount = config(int)",
            "duplicate io/config declaration count",
        ),
        ("x = config('x')", "config needs a type"),
        (
            "missing = config(int)",
            "missing required config \"missing\"",
        ),
        ("count = config(str)", "config \"count\" expects str"),
        (
            "count = config(int, allowed = [1])",
            "is not one of its allowed values",
        ),
        ("limit = config(mm2)", "config \"limit\" expects mm2"),
    ] {
        project.write("leaf.star", leaf);
        project.fails(expected);
    }
    project.write("leaf.star", "count = config(int)");
    project.fails("unknown io/config argument \"limit\"");
}

#[test]
fn a_module_declares_an_io_it_only_sometimes_has() {
    let project = Project::new(&[
        ("plant.star", "Leaf = Module('leaf.star')\nLeaf('A', screened = True)\nLeaf('B')"),
        (
            "leaf.star",
            "screened = config(bool, default = False)\nscreen = io(Net, optional = True) if screened else None\n\
             pins = {'s': screen} if screened else {}\nComponent('C', pins = pins)",
        ),
    ]);
    let graph = project.design();
    assert_eq!(
        graph.instance("plant/A").unwrap().io["screen"],
        "plant/net:A.screen"
    );
    assert!(graph.instance("plant/B").unwrap().io.is_empty());
    assert_eq!(graph.nets.len(), 1);
    project.write("plant.star", "Module('leaf.star')('B', screen = Net('s'))");
    project.fails("unknown io/config argument \"screen\"");
}

#[test]
fn one_junction_is_exposed_under_one_io_name() {
    let project = Project::new(&[
        (
            "plant.star",
            "Leaf = Module('leaf.star')\npe = Net()\nLeaf('L', screen = pe, drain = pe)",
        ),
        ("leaf.star", "screen = io(Net)\ndrain = io(Net)"),
    ]);
    let error =
        project.fails("are the same net plant/net:pe; a junction is exposed under one name");
    assert!(error
        .diagnostic
        .message
        .contains("io drain and io screen of plant/L"));
}

#[test]
fn an_interface_instance_names_the_nets_it_makes() {
    let project = Project::new(&[(
        "plant.star",
        "Loop = interface(p = Net, n = Net)\nBus = interface(pair = Loop, channels = array(Net, 2))\n\
         field = Loop()\ncard = Loop('to.card')\na = Net()\nview = Loop(p = a, n = field.n)\n\
         part = Loop('half', p = a)\nbus = Bus()\ncomposed = Loop(['W1', 'A'])\n\
         Component('C', pins = {'1': view.p, '2': view.n, '3': bus.pair.p, '4': bus['channels'][1]},\n\
             attributes = {'fields': Loop.fields, 'same': view == Loop(p = a, n = field.n)})",
    )]);
    let graph = project.design();
    let ids: Vec<_> = graph.nets.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "plant/net:W1.A.n",
            "plant/net:W1.A.p",
            "plant/net:a",
            "plant/net:bus.channels[0]",
            "plant/net:bus.channels[1]",
            "plant/net:bus.pair.n",
            "plant/net:bus.pair.p",
            "plant/net:field.n",
            "plant/net:field.p",
            "plant/net:half.n",
            "plant/net:to%2Ecard.n",
            "plant/net:to%2Ecard.p",
        ]
    );
    // An instance made wholly of existing nets makes none and needs no name.
    assert_eq!(net_of(&graph, "plant/C:1"), "plant/net:a");
    assert_eq!(net_of(&graph, "plant/C:2"), "plant/net:field.n");
    assert_eq!(net_of(&graph, "plant/C:4"), "plant/net:bus.channels[1]");
    let c = graph.instance("plant/C").unwrap();
    assert_eq!(c.attributes["fields"], json!(["p", "n"]));
    assert_eq!(c.attributes["same"], true);
    assert_eq!(
        graph
            .nets
            .iter()
            .find(|n| n.id.ends_with("card.p"))
            .unwrap()
            .name,
        "to.card.p"
    );

    for (source, expected) in [
        (
            "L = interface(p = Net)\nxs = [L()]",
            "an interface instance needs a name for the nets it makes",
        ),
        (
            "L = interface(p = Net)\nx = L(q = Net('q'))",
            "unknown interface field q",
        ),
        (
            "L = interface(p = Net)\nx = L(p = Line('l'))",
            "interface field p expects Net",
        ),
        (
            "L = interface(p = Net)\nx = L('a', 'b')",
            "at most one positional argument",
        ),
        (
            "L = interface(p = Net)\nx = L(3)",
            "must be a string or a list of name parts",
        ),
        ("L = interface(fields = Net)", "fields is reserved"),
        (
            "L = interface(p = Net)\na = L()\nb = L('a')",
            "duplicate net name \"a.p\"",
        ),
    ] {
        project.write("plant.star", source);
        project.fails(expected);
    }
}

#[test]
fn interfaces_pass_through_modules_as_views_arrays_and_slices() {
    let project = Project::new(&[
        ("plant.star", "load('types.star', 'Pair', 'Bus')\nLeaf = Module('leaf.star')\na = Net('a')\nb = Net('b')\nview = Pair(p=a, n=b)\nbus = Bus('bus', pair=view, channels=[a,b])\nLeaf(name='L', signal=bus, spare=[a,b][1:])"),
        ("types.star", "Pair = interface(p=Net, n=Net)\nBus = interface(pair=Pair, channels=array(Net, 2))"),
        ("leaf.star", "load('types.star', 'Bus')\nsignal = io('signal', Bus)\nspare = io('spare', array(Net, 1))\nComponent('C', pins={'p': signal.pair.p, 'n': signal['channels'][1], 'spare': spare[0]})"),
    ]);
    // The bus names the same two nets four ways, which is two names for one
    // junction on one io: a module exposes a junction once.
    project.fails("of plant/L are the same net plant/net:");
    project.write("plant.star", "load('types.star', 'Pair', 'Bus')\nLeaf = Module('leaf.star')\na = Net('a')\nb = Net('b')\nbus = Bus('bus', pair=Pair(p=a, n=b))\nLeaf(name='L', signal=bus, spare=[Net('s')][0:])");
    let graph = project.design();
    assert_eq!(net_of(&graph, "plant/L/C:p"), "plant/net:a");
    assert_eq!(net_of(&graph, "plant/L/C:n"), "plant/net:bus.channels[1]");
    let leaf = graph.instance("plant/L").unwrap();
    assert_eq!(
        leaf.io,
        serde_json::from_value(json!({
            "signal.channels[0]": "plant/net:bus.channels[0]",
            "signal.channels[1]": "plant/net:bus.channels[1]",
            "signal.pair.n": "plant/net:b",
            "signal.pair.p": "plant/net:a",
            "spare[0]": "plant/net:s",
        }))
        .unwrap()
    );
    assert_eq!(
        leaf.aspects["pf.io"]["spare"],
        json!({"type": "array(Net, 1)"})
    );
}

#[test]
fn interfaces_are_nominal_and_mismatch_is_reported_at_the_call() {
    let project = Project::new(&[
        (
            "plant.star",
            "load('types.star', 'Other')\nLeaf = Module('leaf.star')\nLeaf(name='L', x=Other('x'))",
        ),
        (
            "types.star",
            "Pair = interface(p=Net, n=Net)\nOther = interface(p=Net, n=Net)",
        ),
        ("leaf.star", "load('types.star', 'Pair')\nx = io('x', Pair)"),
    ]);
    let error = project.fails("interface mismatch");
    assert!(error.diagnostic.at.contains("plant.star:3:"), "{error}");
    assert!(error.diagnostic.message.contains("Pair"));
    project.write("leaf.star", "x = io(Line)");
    project.write("plant.star", "Module('leaf.star')('L', x = Net('n'))");
    project.fails("interface mismatch for io \"x\": expected Line");
}

#[test]
fn every_instance_gets_fresh_evaluation_and_mutable_config_values() {
    let project = Project::new(&[
        ("plant.star", "Leaf = Module('leaf.star')\nitems = [1]\nLeaf(name='A', count=1, items=items)\nLeaf(name='B', count=2, items=items)\nComponent('Check', attributes={'items': items})"),
        ("leaf.star", "count = config('count', int, default=1)\nitems = config('items', list, default=[])\nitems.append(count)\nx = io('x', array(Net, count), optional=True)\nComponent('C', pins={str(i): x[i] for i in range(count)}, attributes={'items': items})"),
    ]);
    let graph = project.design();
    assert_eq!(graph.ports.len(), 3);
    let named = |prefix: &str| {
        graph
            .nets
            .iter()
            .filter(|n| n.name.starts_with(prefix))
            .count()
    };
    assert_eq!((named("A.x"), named("B.x")), (1, 2));
    for (path, items) in [
        ("plant/A/C", json!([1, 1])),
        ("plant/B/C", json!([1, 2])),
        ("plant/Check", json!([1])),
    ] {
        assert_eq!(graph.instance(path).unwrap().attributes["items"], items);
    }
}

#[test]
fn loaded_config_defaults_are_copied_into_each_instance() {
    let project = Project::new(&[
        ("plant.star", "Leaf=Module('leaf.star')\nLeaf(name='A')\nLeaf(name='B')"),
        ("defaults.star", "DEFAULT=[1]"),
        ("leaf.star", "load('defaults.star', 'DEFAULT')\nitems=config('items', list, default=DEFAULT)\nitems.append(2)\nComponent('C', attributes={'items':items})"),
    ]);
    let graph = project.design();
    for path in ["plant/A/C", "plant/B/C"] {
        assert_eq!(
            graph.instance(path).unwrap().attributes["items"],
            json!([1, 2])
        );
    }
}

#[test]
fn loaded_functions_values_and_module_factories_keep_lexical_paths() {
    let project = Project::new(&[
        ("plant.star", "load('lib/factory.star', 'make', 'RATING')\nmake('A')\nComponent('C', attributes={'rating': RATING})"),
        ("lib/factory.star", "Leaf = Module('leaf.star')\nRATING = 42\ndef make(name):\n    return Leaf(name=name)"),
        ("lib/leaf.star", "\"\"\"A leaf.\n\n    Indented prose.\n    \"\"\"\nComponent('C', pins={'p': None})"),
    ]);
    let graph = project.design();
    // A module instance's type is the file it was made from, and the record
    // of that type is what the file says about itself.
    assert_eq!(
        graph.instance("plant/A").unwrap().ty.as_deref(),
        Some("lib/leaf.star")
    );
    assert_eq!(
        graph.types["lib/leaf.star"],
        json!({"doc": "A leaf.\n\nIndented prose."})
    );
    assert_eq!(graph.instance("plant/C").unwrap().attributes["rating"], 42);
    project.write(
        "lib/factory.star",
        "RATING = 43\ndef make(name):\n    return Component(name, pins={'p': None})",
    );
    let changed = project.design();
    assert_eq!(
        changed.instance("plant/C").unwrap().attributes["rating"],
        43
    );
    assert!(changed.ports.iter().any(|p| p.id == "plant/A:p"));
    project.write("plant.star", "load('lib/factory.star', 'make')\nmake('A')");
    project.write(
        "lib/factory.star",
        "def make(name):\n    return Module('leaf.star')(name=name)",
    );
    assert!(project.design().ports.iter().any(|p| p.id == "plant/A/C:p"));
}

#[test]
fn a_module_instance_takes_an_explicit_name() {
    let project = Project::new(&[
        (
            "plant.star",
            "Leaf = Module('leaf.star')\nLeaf('A')\nLeaf(name = 'B')",
        ),
        ("leaf.star", "Component('C')"),
    ]);
    assert_eq!(project.design().instances.len(), 5);
    for (source, expected) in [
        (
            "Leaf = Module('leaf.star')\nx = Leaf()",
            "a module instance needs a name",
        ),
        (
            "Leaf = Module('leaf.star')\nLeaf('A', name = 'B')",
            "named twice",
        ),
        (
            "Leaf = Module('leaf.star')\nLeaf('A', 'B')",
            "at most one positional argument",
        ),
        (
            "Leaf = Module('leaf.star')\nLeaf('A')\nLeaf('A')",
            "plant already has an instance named A",
        ),
        (
            "Leaf = Module('leaf.star')\nLeaf('a/b')",
            "must be nonempty and contain no",
        ),
        (
            "Leaf = Module('leaf.star')\nLeaf(3)",
            "module name must be a string",
        ),
    ] {
        project.write("plant.star", source);
        project.fails(expected);
    }
}

#[test]
fn the_prelude_gives_every_sheet_the_std_names_it_would_load_first() {
    let project = Project::new(&[
        (
            "plant.star",
            "load('@pf/assembly.star', 'Cabinet')\nload('@pf/quantities.star', 'mm', 'awg')\nLeaf = Module('leaf.star')\n\
             Leaf('L')\nComponent('C', pins = {'a': Net('a'), 'b': Line('b')}, attributes = {'l': mm(3), 'g': awg(20)},\n\
                 aspects = {'part': Part(kind = 'thing')})\nCabinet(name = 'CAB', rows = 2)",
        ),
        (
            "leaf.star",
            "load('lib.star', 'declare')\ndeclare()\nPresentation(kind = 'terminal strip', lens = 'electrical', draw = 'box')",
        ),
        ("lib.star", "def declare():\n    Harness(name = 'H')\nKIND = Net.domain"),
    ]);
    let graph = project.design();
    let root = graph.instance("plant").unwrap();
    assert_eq!(
        root.aspects["assembly"],
        json!({"kind": "cabinet", "name": "CAB", "rows": 2})
    );
    let leaf = graph.instance("plant/L").unwrap();
    assert_eq!(
        leaf.aspects["assembly"],
        json!({"kind": "harness", "name": "H"})
    );
    assert_eq!(
        leaf.aspects["presentation"],
        json!({"kind": "terminal strip", "lens": "electrical", "draw": "box"})
    );
    for (source, expected) in [
        ("Board()\nSkid()", "already states its \"assembly\" aspect"),
        (
            "Presentation()",
            "Presentation needs kind, purpose, lens, draw, or symbol",
        ),
        (
            "Presentation(kind = ' ')",
            "Presentation kind must not be empty",
        ),
        (
            "Presentation(lens = 'thermal')",
            "unknown Presentation lens",
        ),
        ("Presentation(draw = 'line')", "unknown Presentation draw"),
        (
            "Presentation(kind = 'a')\nPresentation(kind = 'b')",
            "already states its \"presentation\" aspect",
        ),
    ] {
        project.write("plant.star", source);
        project.fails(expected);
    }
}

#[test]
fn a_custom_standard_library_root_is_supported_and_brings_its_own_prelude() {
    let project = Project::new(&[
        ("plant.star", "load('@pf/values.star', 'VALUE')\nComponent('C', pins = {'a': Wire('w')}, attributes = {'value': VALUE})"),
        ("std/values.star", "VALUE = 7"),
        ("std/prelude.star", "Wire = net('electrical')"),
    ]);
    let options = EvaluateOptions {
        std_root: Some(project.0.join("std")),
        ..Default::default()
    };
    let graph = evaluate_with_options(&project.0.join("plant.star"), &options).unwrap();
    assert_eq!(graph.instance("plant/C").unwrap().attributes["value"], 7);
    // With no prelude the builtins are all there is.
    fs::remove_file(project.0.join("std/prelude.star")).unwrap();
    let error = evaluate_with_options(&project.0.join("plant.star"), &options).unwrap_err();
    assert!(error.to_string().contains("Wire"), "{error}");
}

#[test]
fn libraries_cannot_instantiate_hardware_at_load_time() {
    for hardware in [
        "Component('C')",
        "x = Net('x')",
        "aspect('acme.x', 1)",
        "Module('leaf.star')('L')",
    ] {
        let project = Project::new(&[
            ("plant.star", "load('lib.star', 'VALUE')"),
            ("lib.star", &format!("{hardware}\nVALUE = 1")),
            ("leaf.star", ""),
        ]);
        let error = project.fails("hardware declarations are not allowed at load() time");
        assert!(error.diagnostic.at.contains("lib.star:1:"), "{error}");
    }
    // A loaded file is evaluated once per build, however often it is loaded.
    let project = Project::new(&[
        ("plant.star", "load('a.star', 'A')\nload('b.star', 'B')\nComponent('C', attributes = {'same': A == B})"),
        ("a.star", "load('shared.star', 'T')\nA = T"),
        ("b.star", "load('shared.star', 'T')\nB = T"),
        ("shared.star", "T = interface(p = Net)"),
    ]);
    assert_eq!(
        project.design().instance("plant/C").unwrap().attributes["same"],
        true
    );
}

#[test]
fn dependency_cycles_report_errors_without_recursing_forever() {
    let project = Project::new(&[
        ("plant.star", "load('a.star', 'A')"),
        ("a.star", "load('b.star', 'B')\nA = 1"),
        ("b.star", "load('a.star', 'A')\nB = 1"),
    ]);
    project.fails("cyclic module dependency");
    let project = Project::new(&[
        ("plant.star", "Module('leaf.star')('L')"),
        ("leaf.star", "Module('leaf.star')('L')"),
    ]);
    project.fails("cyclic module dependency");
}

#[test]
fn missing_load_symbols_and_paths_are_source_errors() {
    let project = Project::new(&[("plant.star", "load('missing.star', 'X')")]);
    let error = project.fails("cannot resolve missing.star");
    assert!(error.diagnostic.at.contains("plant.star:1:"), "{error}");
    let project = Project::new(&[
        ("plant.star", "load('lib.star', 'X')"),
        ("lib.star", "Y = 1"),
    ]);
    assert!(project.build().unwrap_err().to_string().contains("X"));
    let project = Project::new(&[("plant.star", "load('@missing/lib.star', 'X')")]);
    project.fails("unknown shared library \"missing\"");
    let project = Project::new(&[("plant.star", "load('../outside.star', 'X')")]);
    assert!(project.build().is_err());
}

#[test]
fn root_config_overrides_are_typed_copied_and_do_not_leak_to_children_or_io() {
    let project = Project::new(&[
        ("plant.star", "n = config(int, default = 1)\nLeaf = Module('leaf.star')\nLeaf('L')\nComponent('C', attributes = {'n': n})"),
        ("leaf.star", "n = config(int, default = 5)\nComponent('C', attributes = {'n': n})"),
    ]);
    let build = |config: serde_json::Value| {
        evaluate_with_options(
            &project.0.join("plant.star"),
            &EvaluateOptions {
                config: serde_json::from_value(config).unwrap(),
                ..Default::default()
            },
        )
    };
    let graph = build(json!({"n": 3})).unwrap();
    assert_eq!(graph.instance("plant/C").unwrap().attributes["n"], 3);
    assert_eq!(graph.instance("plant/L/C").unwrap().attributes["n"], 5);
    let graph = build(json!({"L.n": 9})).unwrap();
    assert_eq!(graph.instance("plant/C").unwrap().attributes["n"], 1);
    assert_eq!(graph.instance("plant/L").unwrap().attributes["n"], 9);
    assert!(build(json!({"n": "three"}))
        .unwrap_err()
        .to_string()
        .contains("expects int"));
    assert!(build(json!({"typo": 1}))
        .unwrap_err()
        .to_string()
        .contains("unknown root config or instance config \"typo\""));
}

const LEAD_TYPES: &str = r#"
load("@pf/components.star", "ComponentType", "ConductorType", "Attribute")
Wire = ConductorType("test.Wire", attributes = {
    "colour": Attribute(str, default = "BU"), "length": Attribute(mm, required = True)})
Ferrule = ComponentType("test.Ferrule", pins = {"tip": Net, "crimp": Net}, nets = [["tip", "crimp"]])
"#;

const LEAD: &str = r#"
load("types.star", "Wire", "Ferrule", "ConductorType")
length = config(mm)
A = io(Net)
B = io(Net)
crimp_a = Net()
crimp_b = Net()
Ferrule("FA", tip = A, crimp = crimp_a)
Ferrule("FB", tip = B, crimp = crimp_b)
"#;

#[test]
fn a_wire_is_a_conductor_and_so_is_a_module_that_carries_one_circuit() {
    let lead = format!(
        "{LEAD}Wire(\"W\", a = crimp_a, b = crimp_b, length = length)\nConductor(a = A, b = B)"
    );
    let plant = "load('types.star', 'Wire')\nLead = Module('lead.star')\n\
        n1 = Net()\nn2 = Net()\nn3 = Net()\n\
        Component('X1', pins = {'1': n1, '2': n3}, nets = [['1', '2']])\n\
        Component('X2', pins = {'1': n2})\n\
        Lead('W1', A = n1, B = n2, length = mm(300))\n\
        Wire('W2', a = n2, b = n3, length = mm(50), colour = 'RD')";
    let project = Project::new(&[
        ("types.star", LEAD_TYPES),
        ("lead.star", &lead),
        ("plant.star", plant),
    ]);
    let design = project.design();
    // The type states its two pins, the net between them and the aspect.
    let wire = design.instance("plant/W2").unwrap();
    assert_eq!(wire.aspects["conductor"], json!({"a": "a", "b": "b"}));
    assert!(!wire.aspects.contains_key("presentation"));
    assert_eq!(design.types["test.Wire"]["nets"], json!([["a", "b"]]));
    assert_eq!(
        design.instance("plant/W1").unwrap().aspects["conductor"],
        json!({"a": "plant/net:n1", "b": "plant/net:n2"}),
        "a module's ends are the nets of the io it passed"
    );
    let found = conductors(&design).unwrap();
    let row = |path: &str| found.iter().find(|c| c.instance == path).unwrap();
    assert_eq!(
        found.len(),
        3,
        "a terminal and a ferrule are not conductors"
    );
    // The lead lands on the terminals; the wire inside it lands on ferrules
    // and gives the lead its colour.
    let lead = row("plant/W1");
    assert_eq!(lead.a.lands, ["plant/X1:1"]);
    assert_eq!(lead.b.lands, ["plant/W2:a", "plant/X2:1"]);
    assert_eq!(lead.attributes["colour"], "BU");
    assert_eq!(row("plant/W1/W").inside.as_deref(), Some("plant/W1"));
    assert_eq!(row("plant/W2").b.lands, ["plant/X1:2"]);

    // A lead with no wire in it conducts nothing and does not evaluate. That
    // is only known once the design exists, and is still reported on the
    // line that said it was a conductor.
    project.write("lead.star", &format!("{LEAD}Conductor(a = A, b = B)"));
    let error =
        project.fails("plant/W1: conductor: nothing inside joins A to B, so nothing is conducted");
    assert!(error.diagnostic.at.contains("lead.star:10:1-24"), "{error}");
    // A net inside the module is not one of its ends.
    project.write("lead.star", &format!("{LEAD}Conductor(a = A, b = crimp_b)"));
    let error = project.fails("which is not one of this module's io nets");
    assert!(error.diagnostic.at.contains("lead.star:10:"), "{error}");
    for (call, expected) in [
        ("Conductor(a = \"A\", b = \"B\")", "Conductor takes the module's two io, each one net: Conductor(a = A, b = B); got a string"),
        ("Conductor(a = A, b = Ferrule)", "got a function"),
        ("ConductorType(\"t.W\", pins = {\"x\": Net})", "a conductor's pins are its two ends, a and b"),
    ] {
        project.write("lead.star", &format!("{LEAD}{call}"));
        let error = project.fails(expected);
        assert!(error.diagnostic.at.contains("lead.star:10:"), "{error}");
    }
}
