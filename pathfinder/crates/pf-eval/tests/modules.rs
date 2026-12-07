use pf_aspects::{aspect, conductors, mates, Assembly, AssemblyKind, Gender, Mating};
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
fn plant_connects_probe_to_card_through_ten_ports() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/modules/plant.star");
    let graph = evaluate(&path).unwrap();
    // Two cables of two conductors each are one part each, and their
    // conductors are connections, with no pins and no nets of their own.
    assert_eq!((graph.instances.len(), graph.ports.len()), (13, 20));
    assert_eq!(graph.connections.len(), 4);
    let own = graph
        .nets
        .iter()
        .filter(|net| !net.ports.is_empty())
        .count();
    assert_eq!(own, 8);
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
        assert_eq!(node.ports.len(), 10);
        assert!(node.ports.contains(&format!("plant/CAB-1/A_RTD:{pin}")));
        // Four pins carry it; the two conductors are spans of its nets.
        assert_eq!(
            node.nets
                .iter()
                .filter(|id| !id.contains("/net:CAB") && own_net(&graph, id))
                .count(),
            4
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
    assert_eq!(assemblies[0].1.kind, AssemblyKind::System);
    assert_eq!(assemblies[0].1.attrs["frame"], json!({"kind": "frame"}));
    let cable = graph.instance("plant/W-FIELD-1/W1").unwrap();
    assert_eq!(
        cable.attributes["length"],
        json!({"value": 18000, "unit": "mm"})
    );
    assert_eq!(cable.ty.as_deref(), Some("hardware.DinCable2x05"));
    let p = (graph.connections.iter())
        .find(|c| c.id == "plant/W-FIELD-1/connection:W1.1")
        .unwrap();
    assert_eq!(p.cable.as_deref(), Some("plant/W-FIELD-1/W1"));
    assert_eq!(
        p.attributes["length"],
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
             Cab('CAB-1', supply = Supply(p = feed, n = Net('ret')))\nCab('CAB-2', supply = Supply('other'))",
        ),
        (
            "types.star",
            "Supply = interface(p = net('electrical', netclass = 'dc24v'), n = net('electrical', netclass = 'dc0v'))",
        ),
        (
            "cab.star",
            "load('types.star', 'Supply')\nsupply = io(Supply)\nComponent('F1', ports = {'in': supply.p})",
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
    // The field's class reaches whatever net the parent passes for it.
    assert_eq!(class("plant/net:feed").as_deref(), Some("dc24v"));
    assert_eq!(class("plant/net:ret").as_deref(), Some("dc0v"));
    assert_eq!(class("plant/net:other.p").as_deref(), Some("dc24v"));
}

#[test]
fn the_parent_makes_the_net_of_an_io_and_the_boundary_is_derived() {
    let project = Project::new(&[
        (
            "plant.star",
            "load('types.star', 'Loop')\nCab = Module('cab.star')\nfeed = io(Net, optional = True)\n\
             field = Loop('field')\nCab('CAB-1', field = field)\n\
             Component('TT', ports = {'p': field.p, 'q': feed})",
        ),
        ("types.star", "Loop = interface(p = Net, n = Net)"),
        (
            "cab.star",
            "load('types.star', 'Loop')\nfield = io(Loop)\ncard = Net()\n\
             Component('X1', ports = {'a': field.p, 'b': card}, nets = [['a', 'b']])\n\
             Component('J1', ports = {'1': field.p})\nComponent('K1', ports = {'in': card})",
        ),
    ]);
    let graph = project.design();
    // The net the plant made is the one the cabinet's field is.
    let cab = graph.instance("plant/CAB-1").unwrap();
    assert_eq!(cab.io["field.p"], "plant/net:field.p");
    assert_eq!(cab.io["field.n"], "plant/net:field.n");
    // Each io records where the sheet declares it and its fields in the
    // interface's order, which `io`, a map, does not keep.
    assert_eq!(
        cab.aspects["pf.io"],
        json!({"field": {"type": "Loop", "at": 0, "fields": ["field.p", "field.n"]}})
    );
    assert_eq!(net_of(&graph, "plant/TT:p"), "plant/net:field.p");
    assert_eq!(net_of(&graph, "plant/CAB-1/K1:in"), "plant/CAB-1/net:card");
    // The root, built on its own, has a net made for every io.
    let root = graph.instance("plant").unwrap();
    assert_eq!(root.io["feed"], "plant/net:feed");
    assert_eq!(
        root.aspects["pf.io"],
        json!({"feed": {"type": "Net", "at": 0, "fields": ["feed"], "optional": true}})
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
fn an_io_the_parent_passes_is_the_parents_net_and_one_it_does_not_pass_stops() {
    let project = Project::new(&[
        (
            "plant.star",
            "Leaf = Module('leaf.star')\nshared = Net()\na = Leaf('A', x = shared)\nb = Leaf(name = 'B', x = shared)\n",
        ),
        ("leaf.star", "x = io(Net)\nComponent('C', ports = {'p': x})"),
    ]);
    let graph = project.design();
    for leaf in ["A", "B"] {
        assert_eq!(
            graph.instance(&format!("plant/{leaf}")).unwrap().io["x"],
            "plant/net:shared"
        );
    }
    assert_eq!(graph.nets.len(), 1);
    assert_eq!(graph.nodes().unwrap()[0].ports.len(), 2);

    // As in Zener, nothing is read off a child: the parent makes the net.
    project.write(
        "plant.star",
        "Leaf = Module('leaf.star')\nshared = Net()\na = Leaf('A', x = shared)\nLeaf('B', x = a.x)\n",
    );
    project.fails("has no attribute `x`");
    // An io the parent does not pass stops the build at the line that made
    // the module, and names the io.
    project.write(
        "plant.star",
        "Leaf = Module('leaf.star')\nLeaf(name = 'A')\n",
    );
    let error = project.fails("plant/A needs io x, and it is not passed");
    assert!(error.diagnostic.at.contains("plant.star:2:"), "{error}");
    // Unless it may be left so: then it gets a net of its own, which
    // nothing outside reads, and saying so is the interface check's job.
    project.write(
        "leaf.star",
        "x = io(Net, optional = True)\nComponent('C', ports = {'p': x})",
    );
    let graph = project.design();
    assert_eq!(graph.instance("plant/A").unwrap().io["x"], "plant/net:A.x");
    assert_eq!(graph.boundaries().unwrap()[0].outside, Vec::<String>::new());
    // A sheet built on its own, as the root, gets a net for every io.
    project.write(
        "plant.star",
        "x = io(Net)\nComponent('C', ports = {'p': x})",
    );
    assert_eq!(
        project.design().instance("plant").unwrap().io["x"],
        "plant/net:x"
    );
}

#[test]
fn io_and_config_are_named_by_assignment_or_explicitly() {
    let project = Project::new(&[
        (
            "plant.star",
            "Leaf = Module('leaf.star')\npower = Net('power')\nspare = Line('spare')\n\
             Leaf('L', count = 2, limit = mm(5), power = power, spare = spare)\n\
             Component('C', ports = {'a': power, 'b': spare})",
        ),
        (
            "leaf.star",
            "power = io(Net)\nspare = io('spare', Line)\ncount = config(int)\n\
             limit = config('limit', mm, default = mm(1))\nmode = config(str, default = 'auto', allowed = ['auto', 'manual'])\n\
             Component('K', ports = {'p': power, 'f': spare}, attributes = {'count': count})",
        ),
    ]);
    let graph = project.design();
    let leaf = graph.instance("plant/L").unwrap();
    assert_eq!(leaf.io.keys().collect::<Vec<_>>(), ["power", "spare"]);
    assert_eq!(leaf.attributes["count"], 2);
    assert_eq!(leaf.attributes["limit"], json!({"value": 5, "unit": "mm"}));
    assert_eq!(leaf.attributes["mode"], "auto");
    assert_eq!(net_of(&graph, "plant/C:b"), "plant/net:spare");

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
            "x = io(Net, optional = True)\ny = io('x', Net)",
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
             ports = {'s': screen} if screened else {}\nComponent('C', ports = ports)",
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
    let error = project.fails("are both given net pe; each side needs its own landing place");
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
         Component('C', ports = {'1': view.p, '2': view.n, '3': bus.pair.p, '4': bus['channels'][1]},\n\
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
        ("leaf.star", "load('types.star', 'Bus')\nsignal = io('signal', Bus)\nspare = io('spare', array(Net, 1))\nComponent('C', ports={'p': signal.pair.p, 'n': signal['channels'][1], 'spare': spare[0]})"),
    ]);
    // The bus names the same two nets four ways, which is two names for one
    // junction on one io: a module exposes a junction once.
    project.fails("of plant/L are both given net a; each side needs its own landing place");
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
        json!({"type": "array(Net, 1)", "at": 1, "fields": ["spare[0]"]})
    );
    assert_eq!(
        leaf.aspects["pf.io"]["signal"]["fields"],
        json!([
            "signal.pair.p",
            "signal.pair.n",
            "signal.channels[0]",
            "signal.channels[1]"
        ])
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
        ("leaf.star", "count = config('count', int, default=1)\nitems = config('items', list, default=[])\nitems.append(count)\nx = io('x', array(Net, count), optional=True)\nComponent('C', ports={str(i): x[i] for i in range(count)}, attributes={'items': items})"),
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
        ("lib/leaf.star", "\"\"\"A leaf.\n\n    Indented prose.\n    \"\"\"\nComponent('C', ports={'p': None})"),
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
        "RATING = 43\ndef make(name):\n    return Component(name, ports={'p': None})",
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
             Leaf('L')\nComponent('C', ports = {'a': Net('a'), 'b': Line('b')}, attributes = {'l': mm(3), 'g': awg(20)},\n\
                 aspects = {'part': Part(kind = 'thing')})\nCabinet(name = 'CAB', rows = 2)",
        ),
        (
            "leaf.star",
            "load('lib.star', 'declare')\ndeclare()\nPresentation(kind = 'terminal strip', lens = ELECTRICAL, draw = BOX)",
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
        (
            "Board()\nSystem()",
            "already states its \"assembly\" aspect",
        ),
        (
            "Presentation()",
            "Presentation needs kind, purpose, lens, draw, or symbol",
        ),
        (
            "Presentation(kind = ' ')",
            "Presentation kind must not be empty",
        ),
        (
            "Presentation(lens = 'electrical')",
            "Presentation lens is OVERVIEW, ELECTRICAL or FLUIDIC; got string",
        ),
        (
            "Presentation(draw = 'frame')",
            "Presentation draw is BOX, FRAME or CONNECTION; got string",
        ),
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
        ("plant.star", "load('@pf/values.star', 'VALUE')\nComponent('C', ports = {'a': Wire('w')}, attributes = {'value': VALUE})"),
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
load("@pf/harness.star", "CableType", "Conductor")
load("@pf/specs.star", "Landing")
Wire = ConductorType("test.Wire", attributes = {
    "colour": Attribute(str, default = "BU"), "length": Attribute(mm, required = True)})
Pipe = ConductorType("test.Pipe", domain = Line, attributes = {"length": Attribute(mm, required = True)})
Ferrule = ComponentType("test.Ferrule", pins = ["tip", "crimp"], nets = [["tip", "crimp"]],
    landing = {"crimp": Landing()})
# A port for each of the two ends crimped into it, joined by the barrel.
Splice = ComponentType("test.Splice", pins = {"a": "1", "b": "2"}, nets = [["1", "2"]],
    landing = {"1": Landing(), "2": Landing()})
def Open(name, ports, **given):
    """A part a conductor lands on at each of its ports, saying nothing of
    how it ends there: a type for the ports it has."""
    return Component(name, type = {"name": "test.Open(%s)" % ", ".join(sorted(ports)),
        "landing": {port: Landing() for port in ports}}, ports = ports, **given)
load("@pf/terminations.star", "TwinFerrule")
TWIN = TwinFerrule(size = mm2(0.5), length = mm(8))
Pair = CableType("test.Pair",
    conductors = {"1": Conductor("WH", mm2(0.5)), "2": Conductor("BN", mm2(0.5))})
"#;

const LEAD: &str = r#"
load("types.star", "Wire", "Ferrule")
length = config(mm)
A = io(Net)
B = io(Net)
w = Wire("W", length = length)
fa = Ferrule("FA", tip = A, crimp = w)
fb = Ferrule("FB", tip = B, crimp = w)
"#;

#[test]
fn a_conductor_is_a_connection_and_no_component() {
    let plant = "load('types.star', 'Open', 'Wire')\nload('@pf/colours.star', 'RD')\n\
        Lead = Module('lead.star')\n\
        n1 = Net()\nn2 = Net()\n\
        w2 = Wire('W2', n2, length = mm(50), colour = RD)\n\
        x2 = Open('X2', ports = {'1': w2})\n\
        x1 = Open('X1', ports = {'1': n1, '2': w2}, nets = [['1', '2']])\n\
        Lead('W1', A = n1, B = n2, length = mm(300))\n";
    let project = Project::new(&[
        ("types.star", LEAD_TYPES),
        ("lead.star", LEAD),
        ("plant.star", plant),
    ]);
    let design = project.design();
    // No instance, no pin and no net of its own: one connection, and its
    // type written once.
    assert!(design.instance("plant/W2").is_none());
    assert!(!design.ports.iter().any(|p| p.instance.ends_with("/W2")));
    assert!(design.types["test.Wire"].get("nets").is_none());
    let w2 = (design.connections.iter())
        .find(|c| c.id == "plant/connection:W2")
        .unwrap();
    assert_eq!(w2.by, "conductor");
    assert_eq!(w2.attributes["colour"], "RD");
    let found = conductors(&design).unwrap();
    let row = |id: &str| found.iter().find(|c| c.id == id).unwrap();
    // A terminal and a ferrule join two points too, and are not conductors.
    assert_eq!(found.len(), 2);
    assert_eq!(row("plant/W1/connection:W").a.lands, ["plant/W1/FA:crimp"]);
    // W2 is a span of n2, so X1's pin 2 is on n2 too.
    assert_eq!(row("plant/connection:W2").b.lands, ["plant/X1:2"]);
    assert_eq!(w2.net, "plant/net:n2");

    project.write(
        "lead.star",
        &format!("{LEAD}load(\"@pf/components.star\", \"ConductorType\")\nConductorType(\"t.W\", ports = {{\"x\": Net}})"),
    );
    project.fails("Found `ports` extra named parameter");
}

/// A sheet of two stated nets and whatever `body` states, from line 5.
fn sheet(body: &str) -> Project {
    let plant = format!(
        "load('types.star', 'Open', 'Wire', 'Pipe', 'Splice')\n\
         load('@pf/terminations.star', 'Bare')\n\
         supply = Net('supply')\n\
         load_ = Net('load')\n\
         {body}"
    );
    Project::new(&[("types.star", LEAD_TYPES), ("plant.star", &plant)])
}

#[test]
fn a_conductor_given_no_net_makes_its_own_with_one_end_on_each_port() {
    let design = sheet(
        "w1 = Wire('W1', length = mm(100))\n\
         x1 = Open('X1', ports = {'1': w1})\n\
         x2 = Open('X2', ports = {'1': w1})\n",
    )
    .design();
    assert_eq!(design.connections.len(), 1);
    let w1 = &design.connections[0];
    assert_eq!(w1.net, "plant/net:W1");
    assert_eq!(
        (w1.a.port(), w1.b.port()),
        (Some("plant/X1:1"), Some("plant/X2:1"))
    );
    let net = design.nets.iter().find(|n| n.id == w1.net).unwrap();
    assert_eq!(net.owner, "plant");
    assert_eq!(net_of(&design, "plant/X1:1"), w1.net);
    assert_eq!(net_of(&design, "plant/X2:1"), w1.net);
}

#[test]
fn conductors_given_a_net_are_spans_of_it_and_the_net_keeps_its_id_and_ports() {
    let design = sheet(
        "fused = Net('+24V-F')\n\
         w2 = Wire('W2', fused, length = mm(100))\n\
         w3 = Wire('W3', fused, length = mm(100))\n\
         f = Open('F', ports = {'2': w2})\n\
         x = Open('X', ports = {'1': w2, '2': w3})\n\
         k = Open('K', ports = {'1': w3})\n",
    )
    .design();
    let net = "plant/net:+24V-F";
    assert_eq!(design.ports.iter().filter(|p| p.net == net).count(), 4);
    let on: Vec<&str> = (design.connections.iter())
        .filter(|c| c.net == net)
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(on, ["plant/connection:W2", "plant/connection:W3"]);
    assert!(!design.nets.iter().any(|n| n.name == "W2" || n.name == "W3"));
}

#[test]
fn a_conductor_passed_a_third_time_stops_at_that_line_naming_the_two_places() {
    let error = sheet(
        "w = Wire('W', length = mm(100))\n\
         x1 = Open('X1', ports = {'1': w})\n\
         x2 = Open('X2', ports = {'1': w})\n\
         x3 = Open('X3', ports = {'1': w})\n",
    )
    .fails("W is passed a third time; it already ends at plant/X1:1 and at plant/X2:1");
    assert!(error.diagnostic.at.contains("plant.star:8:"), "{error}");
}

#[test]
fn a_conductor_passed_once_has_a_free_end_and_one_passed_nowhere_stops() {
    let design =
        sheet("w = Wire('W', length = mm(100))\nx1 = Open('X1', ports = {'1': w})\n").design();
    assert_eq!(design.connections[0].a.port(), Some("plant/X1:1"));
    assert_eq!(design.connections[0].b, pf_ir::End::Free);
    let error = sheet("w = Wire('W', length = mm(100))\n").fails("W is passed nowhere");
    assert!(error.diagnostic.at.contains("plant.star:5:"), "{error}");
}

#[test]
fn passing_the_two_ends_the_other_way_round_builds_the_same_design_but_for_their_names() {
    let one = sheet(
        "w = Wire('W', length = mm(100))\n\
         x1 = Open('X1', ports = {'1': w})\n\
         x2 = Open('X2', ports = {'1': w})\n",
    )
    .design();
    let mut other = sheet(
        "w = Wire('W', length = mm(100))\n\
         x2 = Open('X2', ports = {'1': w})\n\
         x1 = Open('X1', ports = {'1': w})\n",
    )
    .design()
    .design;
    let w = &mut other.connections[0];
    std::mem::swap(&mut w.a, &mut w.b);
    assert_eq!(other, one.design);
}

#[test]
fn a_port_takes_one_value_and_a_list_stops_at_its_line() {
    let error = sheet(
        "w1 = Wire('W1', length = mm(100))\n\
         w2 = Wire('W2', length = mm(100))\n\
         sp = Splice('SP', a = [w1, w2])\n",
    )
    .fails("test.Splice: parameter a is given a list; it takes one value");
    assert!(error.diagnostic.at.contains("plant.star:7:"), "{error}");
    sheet("x = Open('X', ports = {'1': [supply, supply]})\n")
        .fails("X port 1 is given a list; a port takes one value");
    // A splice is a port for each end, joined by its own net: each
    // conductor keeps its own net.
    let design = sheet(
        "w1 = Wire('W1', length = mm(100))\n\
         w2 = Wire('W2', length = mm(100))\n\
         sp = Splice('SP', a = w1, b = w2)\n\
         x = Open('X', ports = {'1': w1, '2': w2})\n",
    )
    .design();
    assert_eq!(net_of(&design, "plant/SP:1"), "plant/net:W1");
    assert_eq!(net_of(&design, "plant/SP:2"), "plant/net:W2");
}

#[test]
fn an_end_marked_not_connected_is_free_on_purpose() {
    let design = sheet(
        "w = Wire('W', length = mm(100))\n\
         x1 = Open('X1', ports = {'1': w})\n\
         NotConnected(w)\n",
    )
    .design();
    let w = &design.connections[0];
    assert_eq!(w.b, pf_ir::End::Free);
    assert_eq!(w.aspects["pf.not_connected"], json!(["b"]));
    // It is one of the conductor's two places.
    sheet(
        "w = Wire('W', length = mm(100))\n\
         x1 = Open('X1', ports = {'1': w})\n\
         NotConnected(w)\n\
         x2 = Open('X2', ports = {'1': w})\n",
    )
    .fails("W is passed a third time; it already ends at plant/X1:1 and at NotConnected()");
    // Marked open and passed nowhere else, it is on no net.
    sheet("w = Wire('W', length = mm(100))\nNotConnected(w)\n").fails("W is passed nowhere");
}

#[test]
fn a_pipe_is_passed_as_a_conductor_is() {
    let design = sheet(
        "l1 = Pipe('L-001', length = mm(100))\n\
         a = Open('A', ports = {'out': l1})\n\
         b = Open('B', ports = {'in': l1})\n",
    )
    .design();
    let l1 = &design.connections[0];
    assert_eq!(l1.by, "pipe");
    assert_eq!(l1.net, "plant/net:L-001");
    let net = design.nets.iter().find(|n| n.id == l1.net).unwrap();
    assert_eq!(net.domain, "fluidic");
    assert_eq!(
        (l1.a.port(), l1.b.port()),
        (Some("plant/A:out"), Some("plant/B:in"))
    );
}

#[test]
fn no_conductor_type_takes_a_or_b() {
    sheet("Wire('W', a = supply, length = mm(1))\n")
        .fails("unknown parameter a; expected colour, length, net, tag");
}

/// A harness between two boxes: `harness` is the harness sheet's body,
/// from line 3, which declares the io fields l1, l2, r1 and r2; `passed` is
/// what the plant gives them.
fn sides(harness: &str, passed: &str) -> Project {
    let plant = format!(
        "Box = Module('box.star')\n\
         H = Module('h.star')\n\
         lx = Net('lx')\nly = Net('ly')\nrx = Net('rx')\nry = Net('ry')\n\
         Box('L', x = lx, y = ly)\n\
         Box('R', x = rx, y = ry)\n\
         H('H', {passed})\n"
    );
    let harness = format!(
        "load('types.star', 'Open', 'Pair', 'Wire', 'Splice', 'TWIN')\n\
         load('@pf/terminations.star', 'Bare')\n{harness}"
    );
    Project::new(&[
        ("types.star", LEAD_TYPES),
        (
            "box.star",
            "x = io(Net)\ny = io(Net)\nComponent('T', ports = {'1': x, '2': y})\n",
        ),
        ("h.star", &harness),
        ("plant.star", &plant),
    ])
}

const BOXES: &str = "l1 = lx, l2 = ly, r1 = rx, r2 = ry";

/// A pair cable whose four ends are the harness's four flying leads.
const LEADS: &str = "w = Pair('W', length = mm(1000))\n\
     l1 = io(w.a1)\n\
     r1 = io(w.b1)\n\
     l2 = io(w.a2)\n\
     r2 = io(w.b2)\n";

#[test]
fn a_cable_with_flying_leads_at_both_ends_lands_each_conductor_in_both_boxes() {
    let design = sides(LEADS, BOXES).design();
    let found = conductors(&design).unwrap();
    let row = |id: &str| {
        (found.iter())
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("no {id}"))
    };
    let one = row("plant/H/connection:W.1");
    assert_eq!(
        (one.a.at.clone(), one.b.at.clone()),
        (pf_ir::End::Io("l1".into()), pf_ir::End::Io("r1".into()))
    );
    assert_eq!(one.a.lands, ["plant/L/T:1"]);
    assert_eq!(one.b.lands, ["plant/R/T:1"]);
    let two = row("plant/H/connection:W.2");
    assert_eq!(two.a.lands, ["plant/L/T:2"]);
    assert_eq!(two.b.lands, ["plant/R/T:2"]);
    // The harness owns the net the conductor makes, and it names the two
    // fields; each field keeps its own net outside.
    let net = (design.nets.iter())
        .find(|n| n.id == "plant/H/net:W.1")
        .unwrap();
    assert_eq!(net.io, ["l1", "r1"]);
    let h = design.instance("plant/H").unwrap();
    assert_ne!(h.io["l1"], h.io["r1"]);
    // One node runs from box to box through the harness.
    let node = (design.nodes().unwrap().into_iter())
        .find(|node| node.nets.contains(&net.id))
        .unwrap();
    assert_eq!(node.nets.len(), 3);
}

#[test]
fn a_stated_net_of_the_harness_reaches_two_io_fields() {
    let design = sides(
        "screen = Net('screen')\n\
         wa = Wire('WA', screen, length = mm(100))\n\
         wb = Wire('WB', screen, length = mm(100))\n\
         sp = Splice('SP', a = wa, b = wb)\n\
         l1 = io(wa)\n\
         r1 = io(Bare(wb))\n\
         l2 = io(Net)\n\
         r2 = io(Net)\n",
        BOXES,
    )
    .design();
    let net = (design.nets.iter())
        .find(|n| n.id == "plant/H/net:screen")
        .unwrap();
    assert_eq!(net.io, ["l1", "r1"]);
    let found = conductors(&design).unwrap();
    let row = |id: &str| found.iter().find(|c| c.id == id).unwrap();
    assert_eq!(row("plant/H/connection:WA").b.lands, ["plant/L/T:1"]);
    assert_eq!(row("plant/H/connection:WB").b.lands, ["plant/R/T:1"]);
    // The termination a lead leaves with is on its end.
    let wb = (design.connections.iter())
        .find(|c| c.id == "plant/H/connection:WB")
        .unwrap();
    assert_eq!(wb.aspects["terminations"]["b"]["form"], "bare");
    assert!(wb.aspects["terminations"]["b"].get("at").is_none());
}

#[test]
fn two_nets_of_different_classes_on_a_cables_two_sides_are_a_short_naming_both() {
    // Every net is the parent's now, so two nets on a cable's two sides is
    // what a harness between two boxes is; two of different classes are a
    // short.
    let error = sides(
        LEADS,
        "l1 = net('electrical', 'supply', netclass = 'dc24v'), \
         r1 = net('electrical', 'signal', netclass = 'dc0v'), l2 = ly, r2 = ry",
    )
    .fails("joins net supply (dc24v) and net signal (dc0v) through");
    assert!(error.diagnostic.message.contains("a short"), "{error}");
    assert!(error.diagnostic.at.contains("h.star:5:"), "{error}");
}

#[test]
fn the_same_net_on_both_sides_is_refused_each_side_needs_its_own_landing_place() {
    let error = sides(LEADS, "l1 = lx, r1 = lx, l2 = ly, r2 = ry")
        .fails("each side needs its own landing place");
    assert!(error
        .diagnostic
        .message
        .contains("io r1 and io l1 of plant/H"));
    assert!(error.diagnostic.at.contains("plant.star:9:"), "{error}");
}

/// Two ends reach one port only as one termination over both, which makes
/// them one net nobody stated.
#[test]
fn a_port_on_no_stated_net_reaching_a_second_io_field_is_told_to_state_one() {
    let error = sides(
        "wa = Wire('WA', length = mm(100))\n\
         wb = Wire('WB', length = mm(100))\n\
         sp = Open('SP', ports = {'p': TWIN(wa, wb)})\n\
         l1 = io(wa)\n\
         r1 = io(wb)\n\
         l2 = io(Net)\n\
         r2 = io(Net)\n",
        BOXES,
    )
    .fails("WB: this reaches io l1 and io r1 of plant/H");
    assert!(
        error.diagnostic.message.contains("state a net here"),
        "{error}"
    );
    assert!(error.diagnostic.at.contains("h.star:7:"), "{error}");
}

#[test]
fn a_single_conductor_with_both_ends_at_io_fields_belongs_in_the_sheet_above() {
    let error = sides(
        "w = Wire('W', length = mm(100))\nl1 = io(w)\nr1 = io(w)\nl2 = io(Net)\nr2 = io(Net)\n",
        BOXES,
    )
    .fails("W: both ends leave plant/H, at io l1 and io r1");
    assert!(error
        .diagnostic
        .message
        .contains("belongs in the sheet above"));
    assert!(error.diagnostic.at.contains("h.star:5:"), "{error}");
}

/// A sheet with a lead: a conductor from a port to its io `x`.
const ONE_LEAD: &str = "load('types.star', 'Open', 'Wire')\n\
     w = Wire('W', length = mm(100))\n\
     y = Open('Y', ports = {'1': w})\n\
     x = io(w)\n";

#[test]
fn a_net_the_parent_gives_a_lead_and_a_terminal_lands_the_lead_on_the_terminal() {
    let project = Project::new(&[
        ("types.star", LEAD_TYPES),
        ("lead.star", ONE_LEAD),
        (
            "box.star",
            "x = io(Net)\nComponent('T', ports = {'1': x})\n",
        ),
        (
            "plant.star",
            "Lead = Module('lead.star')\nBox = Module('box.star')\nn = Net('n')\n\
             Lead('L', x = n)\nBox('B', x = n)\n",
        ),
    ]);
    let design = project.design();
    let w = &design.connections[0];
    assert_eq!(w.b, pf_ir::End::Io("x".into()));
    assert_eq!(w.net, "plant/net:n");
    let found = conductors(&design).unwrap();
    assert_eq!(found[0].b.lands, ["plant/B/T:1"]);
}

#[test]
fn two_modules_each_with_a_lead_on_a_net_of_the_other_build() {
    let project = Project::new(&[
        ("types.star", LEAD_TYPES),
        (
            "m.star",
            "load('types.star', 'Open', 'Wire')\n\
             mine = io(Net)\n\
             w = Wire('W', length = mm(100))\n\
             Open('C', ports = {'1': w})\n\
             theirs = io(w)\n\
             Component('T', ports = {'1': mine})\n",
        ),
        (
            "plant.star",
            "M = Module('m.star')\nn1 = Net('n1')\nn2 = Net('n2')\n\
             M('A', mine = n1, theirs = n2)\nM('B', mine = n2, theirs = n1)\n",
        ),
    ]);
    let design = project.design();
    let found = conductors(&design).unwrap();
    let row = |id: &str| found.iter().find(|c| c.id == id).unwrap();
    assert_eq!(row("plant/A/connection:W").b.lands, ["plant/B/T:1"]);
    assert_eq!(row("plant/B/connection:W").b.lands, ["plant/A/T:1"]);
}

#[test]
fn a_modules_parameter_takes_an_end_and_it_lands_on_the_port_inside() {
    let project = Project::new(&[
        ("types.star", LEAD_TYPES),
        (
            "jb.star",
            "fill = io(Net)\nComponent('X', ports = {'1': fill})\n",
        ),
        (
            "plant.star",
            "load('types.star', 'Open', 'Wire')\nload('@pf/terminations.star', 'Bare')\n\
             J = Module('jb.star')\n\
             w = Wire('W', length = mm(100))\n\
             d = Open('D', ports = {'1': w})\n\
             J('JB', fill = Bare(w))\n",
        ),
    ]);
    let design = project.design();
    let w = &design.connections[0];
    assert_eq!(
        (w.a.port(), w.b.port()),
        (Some("plant/D:1"), Some("plant/JB/X:1"))
    );
    // Made where it was passed on, at no port of this sheet.
    let on = &w.aspects["terminations"]["b"];
    assert_eq!(
        (on["form"].as_str(), on["module"].as_str()),
        (Some("bare"), Some("plant"))
    );
    assert!(on.get("at").is_none());
}

#[test]
fn two_conductor_ends_that_meet_on_a_net_with_no_port_need_a_part_between_them() {
    let project = Project::new(&[
        ("types.star", LEAD_TYPES),
        ("lead.star", ONE_LEAD),
        (
            "plant.star",
            "Lead = Module('lead.star')\nn = Net('n')\nLead('L1', x = n)\nLead('L2', x = n)\n",
        ),
    ]);
    let error = project.fails("meet on net n with no port");
    assert!(
        error
            .diagnostic
            .message
            .contains("need a part between them"),
        "{error}"
    );
    assert!(error.diagnostic.at.contains("plant.star:4:"), "{error}");
}

#[test]
fn an_io_takes_an_interface_whose_fields_are_ends_each_a_lead_on_its_fields_net() {
    let types = format!("{LEAD_TYPES}\nTwo = interface(x = Net, y = Net)\n");
    let project = Project::new(&[
        ("types.star", &types),
        (
            "box.star",
            "load('types.star', 'Two')\nt = io(Two)\nComponent('T', ports = {'1': t.x, '2': t.y})\n",
        ),
        (
            "h.star",
            "load('types.star', 'Open', 'Pair', 'Two')\nload('@pf/terminations.star', 'Bare')\n\
             w = Pair('W', length = mm(1000))\n\
             c = Open('C', ports = {'1': w.a1, '2': w.a2})\n\
             l = io(Two(x = w.b1, y = Bare(w.b2)))\n",
        ),
        (
            "plant.star",
            "load('types.star', 'Two')\nBox = Module('box.star')\nH = Module('h.star')\n\
             t = Two('t')\nBox('L', t = t)\nH('H', l = t)\n",
        ),
    ]);
    let design = project.design();
    let h = design.instance("plant/H").unwrap();
    let left = design.instance("plant/L").unwrap();
    // One io of the interface: its fields are the nets the parent passed.
    assert_eq!(h.io["l.x"], left.io["t.x"]);
    assert_eq!(h.aspects["pf.io"]["l"]["type"], "Two");
    let found = conductors(&design).unwrap();
    let row = |id: &str| found.iter().find(|c| c.id == id).unwrap();
    let one = row("plant/H/connection:W.1");
    assert_eq!(one.b.at, pf_ir::End::Io("l.x".into()));
    assert_eq!(one.b.lands, ["plant/L/T:1"]);
    assert_eq!(row("plant/H/connection:W.2").b.lands, ["plant/L/T:2"]);
    // The termination a lead leaves with is on its end, at no port.
    let w2 = (design.connections.iter())
        .find(|c| c.id == "plant/H/connection:W.2")
        .unwrap();
    assert_eq!(w2.aspects["terminations"]["b"]["form"], "bare");
    assert!(w2.aspects["terminations"]["b"].get("at").is_none());
}

#[test]
fn a_function_frames_parts_by_value_and_a_second_frame_for_one_stops_at_its_line() {
    let design = sheet(
        "x1 = Open('X1', ports = {'1': supply})\n\
         x2 = Open('X2', ports = {'1': supply})\n\
         Function('Supply', x1, x2, doc = '''X1 and X2\n    land the supply.''')\n",
    )
    .design();
    let functions = &design.instance("plant").unwrap().aspects["functions"];
    assert_eq!(
        functions,
        &serde_json::json!([{"name": "Supply", "parts": ["plant/X1", "plant/X2"],
                             "doc": "X1 and X2\nland the supply."}])
    );

    let error = sheet(
        "x1 = Open('X1', ports = {'1': supply})\n\
         Function('Supply', x1)\n\
         Function('Door', x1)\n",
    )
    .fails("plant/X1 is in function \"Supply\" already");
    assert!(error.diagnostic.at.contains("plant.star:7:"), "{error}");
    sheet("Function('Supply', supply)\n")
        .fails("Function Supply takes this module's components and modules");
}

#[test]
fn a_file_is_named_from_where_it_is_stated_and_checked_to_exist_there() {
    // A footprint is a file the way a load() names one: relative to the
    // library that states it, though std's Footprint() makes the call, and
    // recorded under the name it has from anywhere.
    let project = Project::new(&[
        ("pathfinder.json", r#"{"libraries": {"hw": "hw"}}"#),
        ("hw/fp/SOIC-8.kicad_mod", "(footprint \"SOIC-8\")"),
        ("boards/fp/LED.kicad_mod", "(footprint \"LED\")"),
        (
            "hw/parts.star",
            "load(\"@pf/components.star\", \"ComponentType\")\n\
             load(\"@pf/board.star\", \"Footprint\")\n\
             Chip = ComponentType(\"hw.Chip\", pins = [\"1\"], footprint = Footprint(\"fp/SOIC-8.kicad_mod\"))\n",
        ),
        (
            "plant.star",
            "load(\"@pf/components.star\", \"ComponentType\")\n\
             load(\"@pf/board.star\", \"Footprint\")\n\
             load(\"@hw/parts.star\", \"Chip\")\n\
             Lamp = ComponentType(\"plant.Lamp\", pins = [\"1\"], footprint = Footprint(\"boards/fp/LED.kicad_mod\"))\n\
             Chip(\"U1\")\n\
             Lamp(\"D1\")\n\
             Board(layers = 2)\n",
        ),
    ]);
    let design = project.design();
    let footprint = |path: &str| design.instance(path).unwrap().aspects["footprint"].clone();
    assert_eq!(
        footprint("plant/U1"),
        json!({"file": "@hw/fp/SOIC-8.kicad_mod"})
    );
    assert_eq!(
        footprint("plant/D1"),
        json!({"file": "//boards/fp/LED.kicad_mod"})
    );
    assert_eq!(
        design.instance("plant").unwrap().aspects["assembly"],
        json!({"kind": "board", "layers": 2})
    );

    // A file that is not there stops the build at the line that names it.
    project.write(
        "plant.star",
        "load(\"@pf/board.star\", \"Footprint\")\n\nmissing = Footprint(\"fp/none.kicad_mod\")\n",
    );
    let error = project.fails("cannot resolve fp/none.kicad_mod");
    assert!(error.diagnostic.at.contains("plant.star:3"), "{error}");
    project.write("plant.star", "Board(layers = 3)\n");
    project.fails("a board has 2, 4, 6, 8 or 10 copper layers");
}

#[test]
fn the_evaluation_keeps_the_order_the_sheets_made_things_in() {
    let project = Project::new(&[(
        "plant.star",
        "zeta = Net()\nalpha = Net()\nComponent(\"Z1\", ports = {\"1\": zeta})\nComponent(\"A1\", ports = {\"1\": alpha})\n",
    )]);
    let order = project.design().order;
    let at = |name: &str| order.iter().position(|o| o == name).unwrap();
    assert!(at("plant/Z1") < at("plant/A1"), "{order:?}");
    assert!(at("plant/net:zeta") < at("plant/net:alpha"), "{order:?}");
}

#[test]
fn a_board_part_takes_values_and_a_wrong_one_stops_at_the_sheet_line() {
    let head = "load(\"@pf/board.star\", \"Resistor\", \"TestPoint\", \"RoundPad\", \"CHIP_0603\", \"X7R\")\n";
    let project = Project::new(&[(
        "plant.star",
        &format!(
            "{head}r1 = Resistor(\"R1\", value = kohm(14.7), tolerance = percent(1), package = CHIP_0603)\n\
             tp1 = TestPoint(\"TP1\", shape = RoundPad(mm(1.5)))\n"
        ),
    )]);
    let design = project.design();
    let r1 = design.instance("plant/R1").unwrap();
    // The design records the values as written, a choice as its text.
    assert_eq!(r1.attributes["value"], json!({"value": 14.7, "unit": "kΩ"}));
    assert_eq!(r1.attributes["tolerance"], json!({"value": 1, "unit": "%"}));
    assert_eq!(r1.attributes["package"], "0603");
    assert_eq!(
        r1.aspects["part"],
        json!({"kind": "resistor", "value": {"value": 14.7, "unit": "kΩ"},
               "tolerance": {"value": 1, "unit": "%"}, "package": "0603"})
    );
    // Zener takes the tolerance in the value's own argument.
    assert_eq!(
        r1.aspects["footprint"]["generic"]["args"],
        json!({"value": {"value": 14.7, "unit": "kΩ", "tolerance": {"value": 1, "unit": "%"}},
               "package": "0603"})
    );
    assert_eq!(
        design.instance("plant/TP1").unwrap().aspects["footprint"]["generic"]["args"],
        json!({"variant": {"shape": "round pad", "diameter": {"value": 1.5, "unit": "mm"}}})
    );

    // A wrong value stops the build at the line that gives it.
    for (line, said) in [
        (
            "Resistor(\"R1\", value = kohm(1), package = X7R)",
            "attribute package is not allowed; it takes 0201, 0402, 0603, 0805, 1206, 1210, 2010, 2512, got X7R",
        ),
        (
            "Resistor(\"R1\", value = kohm(1), package = \"0603\")",
            "attribute package expects one of 0201, 0402",
        ),
        ("Resistor(\"R1\", value = nF(1))", "attribute value expects a quantity in mΩ or Ω or kΩ or MΩ; got 1 nF"),
        ("Resistor(\"R1\", value = kohm(1), tolerance = V(1))", "attribute tolerance expects a quantity in %"),
        ("Resistor(\"R1\", value = kohm(1), package = CHIP_0604)", "CHIP_0604"),
        ("TestPoint(\"TP1\", shape = RoundPad(mm(1.2)))", "round pad: Zener offers a diameter of 1.0, 1.5, 2.0, 2.5, 3.0, 4.0 mm; got 1.2"),
        ("TestPoint(\"TP1\", shape = RoundPad(mm(1.5), drill = mm(1)))", "a 1.5 mm pad through the board has a 0.7 mm drill"),
    ] {
        project.write("plant.star", &format!("{head}\n{line}\n"));
        let error = project.fails(said);
        assert!(error.diagnostic.at.contains("plant.star:3"), "{line}: {error}");
    }
}

#[test]
fn a_bought_part_is_a_generic_with_its_values_and_its_part_number_stated_once() {
    let project = Project::new(&[(
        "plant.star",
        "load(\"@pf/board.star\", \"Bought\", \"Tvs\", \"Rectifier\", \"DO_214AA\", \"CHIP_0603\")\n\
         SMBJ36A = Bought(Tvs, \"x.SMBJ36A\", part = Part(manufacturer = \"Bourns\", mpn = \"SMBJ36A\"),\n    \
         package = DO_214AA, reverse_standoff_voltage = V(36), peak_pulse_power = W(600))\n\
         gnd = Net()\nbus = Net()\nSMBJ36A(\"D1\", a = gnd, k = bus)\n",
    )]);
    let design = project.design();
    let d1 = design.instance("plant/D1").unwrap();
    assert_eq!(
        d1.aspects["footprint"]["generic"]["args"],
        json!({"direction": "Unidirectional", "manufacturer": "Bourns", "mpn": "SMBJ36A", "package": "DO-214AA",
               "peak_pulse_power": {"value": 600, "unit": "W"},
               "reverse_standoff_voltage": {"value": 36, "unit": "V"}})
    );
    assert_eq!(
        d1.aspects["part"],
        json!({"kind": "TVS diode", "direction": "unidirectional", "manufacturer": "Bourns", "mpn": "SMBJ36A",
               "package": "DO-214AA", "reverse_standoff_voltage": {"value": 36, "unit": "V"}})
    );
    // The library's values are checked as a sheet's are.
    for (bought, said) in [
        ("Bought(Tvs, \"x.T\", part = Part(manufacturer = \"M\", mpn = \"T\"), package = CHIP_0603)", "package is not allowed for pf.Tvs"),
        ("Bought(Tvs, \"x.T\", part = Part(manufacturer = \"M\", mpn = \"T\"), peak_pulse_power = V(600))", "attribute default does not match power"),
        ("Bought(Rectifier, \"x.D\", part = Part(manufacturer = \"M\", mpn = \"D\"), package = DO_214AA)", "a pf.Rectifier states its reverse_voltage"),
        ("Bought(Tvs, \"x.T\", part = Part(kind = \"tvs\"))", "names its manufacturer and part number"),
        ("Bought(Tvs, \"x.T\", part = Part(manufacturer = \"M\", mpn = \"T\"), mpn = \"U\")", "pf.Tvs takes no mpn"),
    ] {
        project.write(
            "plant.star",
            &format!("load(\"@pf/board.star\", \"Bought\", \"Tvs\", \"Rectifier\", \"DO_214AA\", \"CHIP_0603\")\n{bought}\n"),
        );
        let error = project.fails(said);
        assert!(error.diagnostic.at.contains("plant.star:2"), "{bought}: {error}");
    }
}
