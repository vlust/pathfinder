use pf_eval::{evaluate, evaluate_source, evaluate_with_options, EvalError, EvaluateOptions};
use pf_graph::{AssemblyKind, Binding, Design, Domain, Gender};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

#[test]
fn view_metadata_is_scoped_to_instances_and_does_not_create_hardware() {
    let project = Project::new(&[
        ("plant.star", "M = Module(\"part.star\")\nM(name = \"X1\", label = \"First connector\")\nM(name = \"X2\", label = \"Second connector\")\nCabinet()\nPresentation(lens = \"overview\")"),
        ("part.star", "label = config(\"label\", str)\nPresentation(kind = \"connector\", purpose = label, lens = \"electrical\", draw = \"box\")"),
    ]);
    let graph = project.build().unwrap();
    assert_eq!(graph.instances.len(), 3);
    assert!(graph.ports.is_empty());
    assert!(graph.links.is_empty());
    let first = graph
        .instances
        .iter()
        .find(|i| i.path == "plant/X1")
        .unwrap();
    assert_eq!(
        first.presentation,
        Some(pf_graph::Presentation {
            kind: Some("connector".into()),
            purpose: Some("First connector".into()),
            lens: Some("electrical".into()),
            draw: Some("box".into()),
        })
    );
    assert!(first.part.is_none());
    assert!(first.assembly.is_none());
    let second = graph
        .instances
        .iter()
        .find(|i| i.path == "plant/X2")
        .unwrap();
    assert_eq!(
        second.presentation.as_ref().unwrap().purpose.as_deref(),
        Some("Second connector")
    );
    let roundtrip: Design = serde_json::from_str(&serde_json::to_string(&graph).unwrap()).unwrap();
    assert_eq!(graph, roundtrip);
}

#[test]
fn presentation_rejects_invalid_or_duplicate_metadata() {
    for (source, message) in [
        ("Presentation()", "Presentation needs"),
        ("Presentation(kind = \" \" )", "must not be empty"),
        (
            "Presentation(lens = \"schematic\")",
            "unknown Presentation lens",
        ),
        (
            "Presentation(kind = \"connector\")\nPresentation(lens = \"electrical\")",
            "already declares its Presentation",
        ),
    ] {
        let error = evaluate_source("plant.star", source)
            .unwrap_err()
            .to_string();
        assert!(error.contains(message), "{error}");
    }
    let project = Project::new(&[
        ("plant.star", "load(\"lib.star\", \"helper\")"),
        (
            "lib.star",
            "Presentation(kind = \"connector\")\ndef helper():\n    pass",
        ),
    ]);
    assert!(project
        .build()
        .unwrap_err()
        .to_string()
        .contains("load() time"));
}

#[test]
fn module_documentation_comes_from_the_leading_docstring_of_each_definition() {
    let project = Project::new(&[
        (
            "plant.star",
            "\"\"\"The stand itself.\n\n    Two identical probes, documented once.\n    \"\"\"\nload(\"lib.star\", \"helper\")\nP = Module(\"probe.star\")\nP(name = \"TT-101\")\nP(name = \"TT-102\")\nM = Module(\"plain.star\")\nM(name = \"X1\")\nhelper()\n\"trailing strings are not documentation\"",
        ),
        (
            "probe.star",
            "\"\"\"Pt100 probe.\n\n      Indented continuation lines keep their relative shape:\n        a nested line stays nested.\n\n    \"\"\"\nComponent(\"TT\", pins = [\"1\", \"2\"])",
        ),
        ("plain.star", "# A leading comment is not a docstring.\nComponent(\"C\", pins = [\"1\"])"),
        ("lib.star", "\"\"\"A loaded library documents itself, not any instance.\"\"\"\ndef helper():\n    pass"),
    ]);
    let graph = project.build().unwrap();
    let doc = |path: &str| {
        graph
            .instances
            .iter()
            .find(|i| i.path == path)
            .unwrap()
            .doc
            .clone()
    };
    assert_eq!(
        doc("plant").unwrap(),
        "The stand itself.\n\nTwo identical probes, documented once."
    );
    assert_eq!(
        doc("plant/TT-101"),
        Some(
            "Pt100 probe.\n\nIndented continuation lines keep their relative shape:\n  a nested line stays nested.".into()
        ),
        "documentation belongs to the definition, so every instance carries it"
    );
    assert_eq!(doc("plant/TT-101"), doc("plant/TT-102"));
    assert_eq!(
        doc("plant/X1"),
        None,
        "comments are not adopted as documentation"
    );
    assert_eq!(doc("plant/TT-101/TT"), None);
    assert!(
        graph.instances.iter().all(|i| i
            .doc
            .as_deref()
            .is_none_or(|doc| !doc.contains("loaded library"))),
        "a library docstring never becomes instance documentation"
    );
    let roundtrip: Design = serde_json::from_str(&serde_json::to_string(&graph).unwrap()).unwrap();
    assert_eq!(graph, roundtrip);
}

#[test]
fn component_documentation_is_attached_at_its_declaration() {
    let graph = evaluate_source(
        "plant.star",
        "Component(\"FV-201\", pins = [\"A1\", \"A2\"], doc = \"\"\"Energize to open.\n\n    The coil is not part of the process path.\n    \"\"\")\nComponent(\"HV-001\", pins = [\"a\"])",
    )
    .unwrap();
    let valve = graph
        .instances
        .iter()
        .find(|i| i.path == "plant/FV-201")
        .unwrap();
    assert_eq!(
        valve.doc.as_deref(),
        Some("Energize to open.\n\nThe coil is not part of the process path.")
    );
    assert_eq!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "plant/HV-001")
            .unwrap()
            .doc,
        None
    );
    for (source, message) in [
        ("Component(\"C\", doc = \"  \")", "must not be empty"),
        ("Component(\"C\", doc = 4)", "doc"),
    ] {
        let error = evaluate_source("plant.star", source)
            .unwrap_err()
            .to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[test]
fn net_ids_keep_composed_separators_and_escape_only_authored_dots() {
    let project = Project::new(&[
        (
            "plant.star",
            "M = Module(\"probe.star\")\nM(name = \"TT\")",
        ),
        (
            "probe.star",
            "Rtd = interface(p = Net, n = Net)\nrtd = io(\"rtd\", array(Rtd, 2), optional = True)\nodd = io(\"a.b\", Net, optional = True)\nnamed = Rtd(\"x.y\")\nComponent(\"C\", pins = {\"1\": rtd[0].p, \"2\": named.n, \"3\": odd})",
        ),
    ]);
    let graph = project.build().unwrap();
    let ids: Vec<&str> = graph.nets.iter().map(|n| n.id.as_str()).collect();
    for expected in [
        "plant/TT/net:io.rtd[0].p",
        "plant/TT/net:io.a%2Eb",
        "plant/TT/net:x%2Ey.n",
    ] {
        assert!(ids.contains(&expected), "{expected} missing from {ids:?}");
    }
    assert!(
        ids.iter().all(|id| !id.contains("%2Ertd")),
        "Pathfinder's own separators stay readable: {ids:?}"
    );
}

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
    fn build(&self) -> Result<Design, EvalError> {
        evaluate(&self.0.join("plant.star"))
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn plant_connects_probe_to_card_through_fourteen_ports() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/modules/plant.star");
    let graph = evaluate(&path).unwrap();
    assert_eq!(
        (graph.instances.len(), graph.ports.len(), graph.links.len()),
        (13, 28, 12)
    );
    // Mated pairs are derived: one male and one female face on the same nets.
    let mates = graph.mates();
    assert_eq!(mates.len(), 2);
    for mate in &mates {
        assert_eq!(mate.connectors.len(), 2);
        let genders: Vec<_> = mate
            .connectors
            .iter()
            .map(|path| {
                let instance = graph.instances.iter().find(|i| &i.path == path).unwrap();
                assert!(!instance.edge);
                instance.mating.as_ref().unwrap().gender.unwrap()
            })
            .collect();
        assert!(genders.contains(&Gender::Male) && genders.contains(&Gender::Female));
    }
    for pin in ["1", "2"] {
        let node = graph
            .nodes
            .iter()
            .find(|n| n.ports.contains(&format!("plant/TT-101/TT:{pin}")))
            .unwrap();
        assert_eq!(node.domain, Domain::Electrical);
        assert_eq!(node.ports.len(), 14);
        assert!(node.ports.contains(&format!("plant/CAB-1/A_RTD:{pin}")));
        assert_eq!(
            graph
                .links
                .iter()
                .filter(|l| node.ports.contains(&l.a))
                .count(),
            6
        );
    }
    assert_eq!(
        graph
            .instances
            .iter()
            .filter(|i| i.assembly.is_some())
            .count(),
        4
    );
    assert_eq!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "plant")
            .unwrap()
            .assembly
            .as_ref()
            .unwrap()
            .kind,
        AssemblyKind::Skid
    );
    assert_eq!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "plant/W-FIELD-1/W1")
            .unwrap()
            .attributes["length"],
        json!({"value": 18000, "unit": "mm"})
    );
    assert!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "plant/W101")
            .unwrap()
            .edge
    );
    assert!(graph.bundles.iter().any(|b| b.interface == "Rtd2Wire"));
    assert!(graph
        .nets
        .iter()
        .all(|n| !n.owner.ends_with("/X") && !n.owner.ends_with("/W")));
    let json = serde_json::to_string(&graph).unwrap();
    assert!(!json.contains(env!("CARGO_MANIFEST_DIR")));
    assert_eq!(serde_json::from_str::<Design>(&json).unwrap(), graph);
    assert_eq!(evaluate(&path).unwrap(), graph);
}

#[test]
fn every_instance_gets_fresh_evaluation_and_mutable_config_values() {
    let project = Project::new(&[
        ("plant.star", "Leaf = Module('leaf.star')\nitems = [1]\nLeaf(name='A', count=1, items=items)\nLeaf(name='B', count=2, items=items)\nComponent('Check', attributes={'items': items})"),
        ("leaf.star", "count = config('count', int, default=1)\nitems = config('items', list, default=[])\nitems.append(count)\nx = io('x', array(Net, count), optional=True)\nComponent('C', pins={str(i): x[i] for i in range(count)}, attributes={'items': items})"),
    ]);
    let graph = project.build().unwrap();
    assert_eq!(graph.ports.len(), 3);
    assert_eq!(
        graph.nets.iter().filter(|n| n.owner == "plant/A").count(),
        1
    );
    assert_eq!(
        graph.nets.iter().filter(|n| n.owner == "plant/B").count(),
        2
    );
    assert_eq!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "plant/A/C")
            .unwrap()
            .attributes["items"],
        json!([1, 1])
    );
    assert_eq!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "plant/B/C")
            .unwrap()
            .attributes["items"],
        json!([1, 2])
    );
    assert_eq!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "plant/Check")
            .unwrap()
            .attributes["items"],
        json!([1])
    );
}

#[test]
fn loaded_config_defaults_are_copied_into_each_instance() {
    let project = Project::new(&[
        ("plant.star", "Leaf=Module('leaf.star')\nLeaf(name='A')\nLeaf(name='B')"),
        ("defaults.star", "DEFAULT=[1]"),
        ("leaf.star", "load('defaults.star', 'DEFAULT')\nitems=config('items', list, default=DEFAULT)\nitems.append(2)\nComponent('C', attributes={'items':items})"),
    ]);
    let graph = project.build().unwrap();
    for path in ["plant/A/C", "plant/B/C"] {
        assert_eq!(
            graph
                .instances
                .iter()
                .find(|i| i.path == path)
                .unwrap()
                .attributes["items"],
            json!([1, 2])
        );
    }
}

#[test]
fn loaded_functions_values_and_module_factories_keep_lexical_paths() {
    let project = Project::new(&[
        ("plant.star", "load('lib/factory.star', 'make', 'RATING')\nmake('A')\nComponent('C', attributes={'rating': RATING})"),
        ("lib/factory.star", "Leaf = Module('leaf.star')\nRATING = 42\ndef make(name):\n    return Leaf(name=name)"),
        ("lib/leaf.star", "Component('C', pins=['p'])"),
    ]);
    let graph = project.build().unwrap();
    assert_eq!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "plant/A")
            .unwrap()
            .module,
        "lib/leaf.star"
    );
    assert_eq!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "plant/C")
            .unwrap()
            .attributes["rating"],
        42
    );
    project.write(
        "lib/factory.star",
        "RATING = 43\ndef make(name):\n    return Component(name, pins=['p'])",
    );
    let changed = project.build().unwrap();
    assert_eq!(
        changed
            .instances
            .iter()
            .find(|i| i.path == "plant/C")
            .unwrap()
            .attributes["rating"],
        43
    );
    assert!(changed.ports.iter().any(|p| p.id == "plant/A:p"));
}

#[test]
fn module_constructed_inside_loaded_helper_uses_the_helper_directory() {
    let project = Project::new(&[
        ("plant.star", "load('lib/factory.star', 'make')\nmake('A')"),
        (
            "lib/factory.star",
            "def make(name):\n    return Module('leaf.star')(name=name)",
        ),
        ("lib/leaf.star", "Component('C', pins=['p'])"),
    ]);
    assert!(project
        .build()
        .unwrap()
        .ports
        .iter()
        .any(|p| p.id == "plant/A/C:p"));
}

#[test]
fn interface_keyword_views_arrays_and_slices_keep_original_nets() {
    let project = Project::new(&[
        ("plant.star", "load('types.star', 'Pair', 'Bus')\nLeaf = Module('leaf.star')\na = Net('a')\nb = Net('b')\nview = Pair(p=a, n=b)\nbus = Bus('bus', pair=view, channels=[a,b])\nLeaf(name='L', signal=bus, spare=[a,b][1:])\nComponent('C', attributes={'fields': Pair.fields})"),
        ("types.star", "Pair = interface(p=Net, n=Net)\nBus = interface(pair=Pair, channels=array(Net, 2))"),
        ("leaf.star", "load('types.star', 'Bus')\nsignal = io('signal', Bus)\nspare = io('spare', array(Net, 1))\nComponent('C', pins={'p': signal.pair.p, 'n': signal['channels'][1], 'spare': spare[0]})"),
    ]);
    let graph = project.build().unwrap();
    assert_eq!(graph.nets.len(), 2);
    assert_eq!(
        graph.ports.iter().find(|p| p.name == "p").unwrap().net,
        "plant/net:a"
    );
    assert_eq!(
        graph.ports.iter().find(|p| p.name == "spare").unwrap().net,
        "plant/net:b"
    );
    assert_eq!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "plant/C")
            .unwrap()
            .attributes["fields"],
        json!(["p", "n"])
    );
    let leaf = graph
        .instances
        .iter()
        .find(|i| i.path == "plant/L")
        .unwrap();
    assert_eq!(
        leaf.io["spare"],
        Binding::Array(vec![Binding::Ref("plant/net:b".into())])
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
    let error = project.build().unwrap_err();
    assert!(error.diagnostic.at.contains("plant.star:3:"), "{error}");
    assert!(error.diagnostic.message.contains("interface mismatch"));
    assert!(error.diagnostic.message.contains("Pair"));
}

#[test]
fn required_io_can_be_connected_after_instantiation() {
    let project = Project::new(&[
        (
            "plant.star",
            "Leaf = Module('leaf.star')\na = Leaf(name='A')\nb = Leaf(name='B', x=a.x)",
        ),
        (
            "leaf.star",
            "x = io('x', Net)\nComponent('C', pins={'p': x})",
        ),
    ]);
    let graph = project.build().unwrap();
    assert_eq!(graph.nets.len(), 1);
    assert_eq!(graph.nodes[0].ports.len(), 2);
    project.write("plant.star", "Module('leaf.star')(name='A')");
    let error = project.build().unwrap_err();
    assert!(error.to_string().contains("dangling required io"));
    assert!(error.diagnostic.at.contains("leaf.star:1:"));
}

#[test]
fn each_required_interface_field_must_be_connected() {
    let project = Project::new(&[
        ("plant.star", "leaf = Module('leaf.star')(name='L')\nComponent('C', pins={'p': leaf.x.p})"),
        ("leaf.star", "Pair = interface(p=Net, n=Net)\nx = io('x', Pair)\nComponent('C', pins={'p': x.p, 'n': x.n})"),
    ]);
    assert!(project
        .build()
        .unwrap_err()
        .to_string()
        .contains("dangling required io"));
}

#[test]
fn links_belong_to_the_component_that_declares_them_in_any_module() {
    let jumper = "Component('J', pins={'a': Net(), 'b': Net()}, links=[link('a', 'b', role='contact', kind='jumper')])";
    let project = Project::new(&[
        (
            "plant.star",
            &format!("{jumper}\nModule('leaf.star')(name='L')"),
        ),
        ("leaf.star", jumper),
    ]);
    let graph = project.build().unwrap();
    assert_eq!(
        graph
            .links
            .iter()
            .map(|l| l.component.as_str())
            .collect::<Vec<_>>(),
        ["plant/J", "plant/L/J"]
    );
    assert_eq!(graph.nodes.len(), 2);
}

#[test]
fn assemblies_and_standard_quantity_exports_evaluate() {
    let project = Project::new(&[
        ("plant.star", "load('@pf/assembly.star', 'Skid')\nload('@pf/quantities.star', 'mm')\nModule('board.star')(name='B', size=mm(12))\nSkid(frame=Part(mpn='frame'))"),
        ("board.star", "load('@pf/assembly.star', 'Board')\nload('@pf/quantities.star', 'mm')\nsize = config('size', mm)\nBoard(size=size)"),
    ]);
    let graph = project.build().unwrap();
    assert_eq!(
        graph.instances[0].assembly.as_ref().unwrap().kind,
        AssemblyKind::Skid
    );
    assert_eq!(
        graph.instances[1].assembly.as_ref().unwrap().kind,
        AssemblyKind::Board
    );
    assert_eq!(
        graph.instances[1].attributes["size"],
        json!({"value":12,"unit":"mm"})
    );
}

#[test]
fn type_config_and_interface_metadata_survive_repeated_loads() {
    let project = Project::new(&[
        ("plant.star", "load('types.star', 'Pair')\nModule('leaf.star')(name='L', ITF=Pair)"),
        ("types.star", "Pair = interface(p=Net, n=Net, cable={'gauge': mm2(0.5)})"),
        ("leaf.star", "ITF = config('ITF', Interface)\ngauge = config('gauge', mm2, default=ITF.cable.gauge)\nx = io('x', ITF, optional=True)"),
    ]);
    let graph = project.build().unwrap();
    assert_eq!(graph.instances[1].attributes["ITF"], json!({"type":"Pair"}));
    assert_eq!(
        graph.instances[1].attributes["gauge"],
        json!({"value":0.5,"unit":"mm2"})
    );
    assert_eq!(graph.bundles[0].interface, "Pair");
}

#[test]
fn invalid_config_and_io_declarations_produce_source_errors() {
    for (leaf, args, expected) in [
        (
            "n = config('n', int, default=1)",
            ", typo=2",
            "unknown io/config argument",
        ),
        ("n = config('n', int)", "", "missing required config"),
        ("n = config('n', int)", ", n=True", "expects int"),
        ("n = config('n', list)", ", n=(1,2)", "expects list"),
        ("n = config('n', int, default='bad')", "", "expects int"),
        (
            "n = config('n', str, allowed=['a','b'])",
            ", n='c'",
            "allowed values",
        ),
        ("n = config('n', mm)", ", n=bar(2)", "expects mm"),
        (
            "x = io('x', array(Net,2))",
            ", x=[Net()]",
            "interface mismatch",
        ),
        ("x = io('x', Net)", ", x=Line()", "interface mismatch"),
        ("x = io('x', str)", "", "io requires"),
        (
            "x = io('x', Net, optional=True)\ny = config('x', int, default=0)",
            "",
            "duplicate io/config",
        ),
        (
            "xs = [io('x'+str(i), Net, optional=True) for i in range(2)]",
            "",
            "direct top-level assignment",
        ),
        (
            "def make():\n    return io('x', Net, optional=True)\nx = make()",
            "",
            "direct top-level assignment",
        ),
        ("array(Net,-1)", "", "nonnegative"),
        ("Board()\nCabinet()", "", "already declares an assembly"),
    ] {
        let project = Project::new(&[("leaf.star", leaf)]);
        project.write(
            "plant.star",
            &format!("Module('leaf.star')(name='L'{args})"),
        );
        let error = project.build().expect_err(leaf);
        assert!(
            error.to_string().contains(expected),
            "{leaf}: expected {expected}, got {error}"
        );
        assert!(error.diagnostic.at.contains(".star:"), "{error}");
    }
}

#[test]
fn invalid_bundle_fields_and_module_exports_are_rejected() {
    for source in [
        "T=interface(p=Net)\nT(q=Net())",
        "T=interface(p=Net)\nT(p=Line())",
        "T=interface(p=Net)\nT()['q']",
        "T=interface(p=Net)\nT().q",
        "T=interface(p=Net)\nT()[1]",
        "interface(fields=Net)",
        "interface(p=str)",
    ] {
        assert!(evaluate_source("plant.star", source).is_err(), "{source}");
    }
    let project = Project::new(&[
        ("plant.star", "Module('leaf.star')(name='L').missing"),
        ("leaf.star", "pass"),
    ]);
    assert!(project.build().unwrap_err().to_string().contains("missing"));
}

#[test]
fn libraries_cannot_instantiate_hardware_at_load_time() {
    for source in [
        "x=Net()",
        "x=Component('X')",
        "x=io('x',Net)",
        "Board()",
        "T=interface(p=Net)\nx=T()",
    ] {
        let project = Project::new(&[
            ("plant.star", "load('lib.star', 'x')"),
            ("lib.star", source),
        ]);
        assert!(
            project
                .build()
                .unwrap_err()
                .to_string()
                .contains("load() time"),
            "{source}"
        );
    }
}

#[test]
fn dependency_cycles_report_errors_without_recursing_forever() {
    let project = Project::new(&[
        ("plant.star", "load('a.star', 'x')"),
        ("a.star", "load('b.star', 'x')"),
        ("b.star", "load('a.star', 'x')"),
    ]);
    assert!(project
        .build()
        .unwrap_err()
        .to_string()
        .contains("cyclic module dependency"));
    project.write("plant.star", "Module('a.star')(name='A')");
    project.write("a.star", "Module('a.star')(name='A')");
    assert!(project
        .build()
        .unwrap_err()
        .to_string()
        .contains("cyclic module dependency"));
}

#[test]
fn missing_load_symbols_and_paths_are_source_errors() {
    let project = Project::new(&[
        ("plant.star", "load('lib.star', 'missing')"),
        ("lib.star", "value=1"),
    ]);
    assert!(project.build().unwrap_err().to_string().contains("missing"));
    project.write("plant.star", "Module('missing.star')(name='L')");
    assert!(project
        .build()
        .unwrap_err()
        .to_string()
        .contains("cannot resolve"));
}

#[test]
fn custom_standard_library_root_is_supported() {
    let project = Project::new(&[
        (
            "plant.star",
            "load('@pf/value.star', 'VALUE')\nComponent('C', attributes={'value':VALUE})",
        ),
        ("custom/value.star", "VALUE=7"),
    ]);
    let options = EvaluateOptions {
        std_root: Some(project.0.join("custom")),
        ..Default::default()
    };
    let graph = evaluate_with_options(&project.0.join("plant.star"), &options).unwrap();
    assert_eq!(graph.instances[1].attributes["value"], 7);
}

#[test]
fn connector_faces_require_one_male_and_one_female() {
    let project = Project::new(&[]);
    let header = "T=interface(p=Net)\nface=T('face')\nload('@pf/generics.star', C='Connector')\n";
    for genders in [
        vec!["male"],
        vec!["male", "male"],
        vec!["female", "female"],
        vec!["male", "female", "male"],
    ] {
        let mut source = header.to_owned();
        for (i, gender) in genders.iter().enumerate() {
            source.push_str(&format!(
                "C(name='X{i}', ITF=T, face=face, back=T(), gender='{gender}')\n"
            ));
        }
        project.write("plant.star", &source);
        assert!(project
            .build()
            .unwrap_err()
            .to_string()
            .contains("exactly one male and one female"));
    }
    project.write("plant.star", &format!("{header}C(name='M',ITF=T,face=face,back=T(),gender='male')\nC(name='F',ITF=T,face=face,back=T(),gender='female')"));
    assert_eq!(project.build().unwrap().mates().len(), 1);
}

#[test]
fn root_config_overrides_are_typed_copied_and_do_not_leak_to_children_or_io() {
    let project = Project::new(&[
        ("plant.star", "Child=Module('child.star')\nChild(name='C')\nn=config('n', int, default=1)\nxs=config('xs', list, default=[])\nxs.append(99)\nComponent('R', attributes={'n':n, 'xs':xs})"),
        ("child.star", "n=config('n', int, default=7)\nComponent('C', attributes={'n':n})"),
    ]);
    let options = EvaluateOptions {
        config: [("n".into(), json!(2)), ("xs".into(), json!([1, 2]))].into(),
        ..Default::default()
    };
    let graph = evaluate_with_options(&project.0.join("plant.star"), &options).unwrap();
    let root = graph.instances.iter().find(|i| i.path == "plant").unwrap();
    assert_eq!(root.attributes["n"], 2);
    assert_eq!(root.attributes["xs"], json!([1, 2]));
    assert_eq!(
        graph
            .instances
            .iter()
            .find(|i| i.path == "plant/C")
            .unwrap()
            .attributes["n"],
        7
    );
    assert_eq!(options.config["xs"], json!([1, 2]));
    let bad = EvaluateOptions {
        config: [("n".into(), json!("two"))].into(),
        ..Default::default()
    };
    let error = evaluate_with_options(&project.0.join("plant.star"), &bad).unwrap_err();
    assert!(error.diagnostic.at.contains("plant.star:3:"));
    assert!(error.diagnostic.message.contains("expects int"));
    project.write("plant.star", "n=io('n', Net, optional=True)");
    assert!(evaluate_with_options(&project.0.join("plant.star"), &bad)
        .unwrap_err()
        .diagnostic
        .message
        .contains("unknown root config"));
}

#[test]
fn v0_rejection_fixtures_keep_diagnostics_and_source_locations() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/reject");
    for (file, message, site) in [
        (
            "interface-mismatch.star",
            "interface mismatch",
            "interface-mismatch.star:3:",
        ),
        (
            "unresolved-conductor.star",
            "dangling required io",
            "rtd.star:2:",
        ),
        (
            "cross-domain.star",
            "different domains",
            "cross-domain.star:3:",
        ),
        (
            "connector-gender.star",
            "exactly one male and one female",
            "generics.star:",
        ),
        (
            "connector-interface.star",
            "interface mismatch",
            "connector-interface.star:3:",
        ),
        (
            "unknown-argument.star",
            "unknown io/config argument",
            "unknown-argument.star:3:",
        ),
        (
            "missing-config.star",
            "missing required config",
            "missing-config.star:1:",
        ),
        (
            "representation-contact.star",
            "not one of this component's pins",
            "representation-contact.star:6:",
        ),
        (
            "representation-geometry.star",
            "inside the view's own",
            "representation-geometry.star:3:",
        ),
        (
            "representation-units.star",
            "unsupported view units",
            "representation-units.star:3:",
        ),
        (
            "layout-point.star",
            "neither places nor declares as a branch point",
            "layout-point.star:6:",
        ),
        (
            "layout-scope.star",
            "belongs to an assembly",
            "layout-scope.star:5:",
        ),
    ] {
        let error = evaluate(&root.join(file)).unwrap_err();
        assert!(
            error.diagnostic.message.contains(message),
            "{file}: {error}"
        );
        assert!(error.diagnostic.at.contains(site), "{file}: {error}");
        assert_eq!(error.diagnostic.level, pf_graph::Level::Error);
    }
}

#[test]
fn explicit_connector_pinouts_bind_physical_contacts_and_reject_mismatches() {
    let source = r#"
T = interface(fill = Net, return_ = Net)
load("@pf/generics.star", C = "Connector")
face = T("face")
C(name = "J", ITF = T, face = face, back = T("back_j"), gender = "female", pinout = {"fill": "7", "return_": "2"})
C(name = "P", ITF = T, face = face, back = T("back_p"), gender = "male", pinout = {"return_": "2", "fill": "7"})
"#;
    let project = Project::new(&[("plant.star", source)]);
    let graph = project.build().unwrap();
    let pin = graph
        .ports
        .iter()
        .find(|p| p.id == "plant/J:face.7")
        .unwrap();
    assert_eq!(pin.net, "plant/net:face.fill");
    fn pinout<'a>(
        design: &'a mut Design,
        path: &str,
    ) -> &'a mut std::collections::BTreeMap<String, String> {
        &mut design
            .instances
            .iter_mut()
            .find(|i| i.path == path)
            .unwrap()
            .mating
            .as_mut()
            .unwrap()
            .pinout
    }
    let mut graph = graph;
    assert_eq!(pinout(&mut graph, "plant/J")["fill"], "7");
    let mut restored: Design =
        serde_json::from_str(&serde_json::to_string(&graph).unwrap()).unwrap();
    restored.derive_nodes().unwrap();
    assert_eq!(graph, restored);
    // The two halves of a pair record one allocation.
    let swapped = pinout(&mut restored, "plant/J");
    swapped.insert("fill".into(), "2".into());
    swapped.insert("return_".into(), "7".into());
    assert!(restored
        .derive_nodes()
        .unwrap_err()
        .to_string()
        .contains("allocations disagree"));
    // An allocation names contacts the component really has.
    let mut corrupt = graph.clone();
    pinout(&mut corrupt, "plant/J").insert("fill".into(), "9".into());
    assert!(corrupt
        .derive_nodes()
        .unwrap_err()
        .to_string()
        .contains("allocated contact"));
    for (mapping, message) in [
        (
            "{\"fill\": \"2\", \"return_\": \"7\"}",
            "allocations disagree",
        ),
        ("{\"fill\": \"7\"}", "cover every interface field"),
        (
            "{\"fill\": \"7\", \"return_\": \"7\"}",
            "duplicate physical designation",
        ),
        (
            "{\"fill\": \"7\", \"return_\": \"2\", \"extra\": \"3\"}",
            "cover every interface field",
        ),
        ("{\"fill\": 7, \"return_\": \"2\"}", "nonempty strings"),
        ("{\"fill\": \" \", \"return_\": \"2\"}", "nonempty strings"),
    ] {
        let changed = source.replace("{\"return_\": \"2\", \"fill\": \"7\"}", mapping);
        let invalid = Project::new(&[("plant.star", &changed)]);
        let error = invalid.build().unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[test]
fn cable_core_assignment_is_independent_of_interface_field_order() {
    for fields in ["fill = Net, return_ = Net", "return_ = Net, fill = Net"] {
        let source = format!(
            r#"
T = interface({fields})
load("@pf/generics.star", C = "Cable")
C(name = "W1", ITF = T, A = T("A"), B = T("B"), core_map = {{"fill": "7", "return_": "2"}}, core_colours = {{"7": "GN", "2": "BN"}})
"#
        );
        let project = Project::new(&[("plant.star", &source)]);
        let graph = project.build().unwrap();
        assert_eq!(
            graph
                .ports
                .iter()
                .find(|p| p.id == "plant/W1:A.7")
                .unwrap()
                .net,
            "plant/net:A.fill"
        );
        let core = graph
            .links
            .iter()
            .find(|l| l.attrs.get("core") == Some(&json!("7")))
            .unwrap();
        assert_eq!(core.attrs["circuit"], "fill");
        assert_eq!(core.attrs["colour"], "GN");
        assert_eq!(core.a, "plant/W1:A.7");
        assert_eq!(core.b, "plant/W1:B.7");
    }
}

#[test]
fn allocated_cables_require_complete_physical_colour_assignments() {
    for colours in [
        "None",
        "{}",
        "{\"1\": \"WH\"}",
        "{\"1\": \"WH\", \"2\": \"BN\", \"3\": \"GN\"}",
        "{\"1\": \"\", \"2\": \"BN\"}",
    ] {
        let source = format!(
            r#"
T = interface(p = Net, n = Net)
load("@pf/generics.star", C = "Cable")
C(name = "W", ITF = T, A = T("A"), B = T("B"), core_map = {{"p": "1", "n": "2"}}, core_colours = {colours})
"#
        );
        let project = Project::new(&[("plant.star", &source)]);
        let error = project.build().unwrap_err().to_string();
        assert!(
            error.contains("core_colours") || error.contains("core colours"),
            "{error}"
        );
    }
}

#[test]
fn conductor_colours_must_be_codes_the_drawing_can_paint() {
    // A code nobody can draw is an authoring mistake, not a grey line on screen.
    for (colours, message) in [
        (r#"{"1": "ZZ", "2": "BN"}"#, "unknown colour code"),
        (
            r#"{"1": "WHBUGNYE", "2": "BN"}"#,
            "one base code and up to two stripe codes",
        ),
        (r#"{"1": "WHWH", "2": "BN"}"#, "cannot repeat a code"),
        (r#"{"1": "WHB", "2": "BN"}"#, "unknown colour code"),
    ] {
        let source = format!(
            r#"
T = interface(p = Net, n = Net)
load("@pf/generics.star", C = "Cable")
C(name = "W", ITF = T, A = T("A"), B = T("B"), core_map = {{"p": "1", "n": "2"}}, core_colours = {colours})
"#
        );
        let error = Project::new(&[("plant.star", &source)])
            .build()
            .unwrap_err()
            .to_string();
        assert!(error.contains(message), "{colours}: {error}");
    }
}

#[test]
fn a_cable_without_stated_colours_names_the_scheme_it_borrowed() {
    let source = r#"
T = interface(a = Net, b = Net, c = Net, d = Net, e = Net)
load("@pf/generics.star", C = "Cable")
C(name = "W", ITF = T, A = T("A"), B = T("B"))
"#;
    let graph = Project::new(&[("plant.star", source)]).build().unwrap();
    let colours: Vec<_> = graph
        .links
        .iter()
        .filter(|l| l.kind.as_deref() == Some("core"))
        .map(|l| l.attrs["colour"].as_str().unwrap())
        .collect();
    assert_eq!(colours, ["WH", "BN", "GN", "YE", "GY"]);
    let cable = graph
        .instances
        .iter()
        .find(|i| i.path == "plant/W")
        .unwrap();
    assert_eq!(
        cable.part.as_ref().unwrap().attrs["spec"]["colour_scheme"],
        json!("DIN 47100")
    );
}

#[test]
fn stated_core_colours_leave_no_scheme_to_credit() {
    let source = r#"
T = interface(p = Net, n = Net)
load("@pf/generics.star", C = "Cable")
C(name = "W", ITF = T, A = T("A"), B = T("B"), core_map = {"p": "1", "n": "2"}, core_colours = {"1": "WH/BU", "2": "BN"})
"#;
    let graph = Project::new(&[("plant.star", source)]).build().unwrap();
    let core = graph
        .links
        .iter()
        .find(|l| l.attrs.get("core") == Some(&json!("1")))
        .unwrap();
    // A separator is a spelling, not a different product: one stored form.
    assert_eq!(core.attrs["colour"], "WHBU");
    let cable = graph
        .instances
        .iter()
        .find(|i| i.path == "plant/W")
        .unwrap();
    assert!(cable.part.as_ref().unwrap().attrs["spec"]
        .get("colour_scheme")
        .is_none());
}

const LOOM: &str = r#"
core = Net("core")
x1 = Component("X1", pins = {"1": core})
x2 = Component("X2", pins = {"1": core})
Component("W1", pins = {"A.1": core, "B.1": core},
    links = [link("A.1", "B.1", kind = "wire")], attributes = {"length": mm(700)})
Harness(name = "LOOM")
Layout(
    placements = {"X1": {"at": (0, 100)}, "X2": {"at": (600, 100), "rotation": 180}},
    branches = {"B1": {"at": (300, 100), "label": "Breakout"}},
    sections = {
        "S1": {"a": "X1", "b": "B1", "length": mm(300), "carries": ["W1"]},
        "S2": {"a": "B1", "b": "X2", "length": mm(300), "carries": ["W1"]},
    },
    source = "authored flattened layout; not to scale")
"#;

#[test]
fn a_layout_places_the_hardware_its_own_assembly_contains() {
    let graph = evaluate_source("plant.star", LOOM).unwrap();
    let layout = graph
        .instances
        .iter()
        .find(|i| i.path == "plant")
        .unwrap()
        .layout
        .as_ref()
        .expect("the assembly carries its layout");
    // Names are written the way the assembly's own sheet writes them, and are
    // resolved against it, so a layout and a schematic name one set of parts.
    assert_eq!(layout.placements[0].instance, "plant/X1");
    assert_eq!(layout.placements[1].rotation, 180.0);
    assert_eq!(layout.branches[0].label.as_deref(), Some("Breakout"));
    assert_eq!(layout.sections[0].a, "plant/X1");
    assert_eq!(layout.sections[0].b, "B1", "a branch is named as itself");
    assert_eq!(layout.sections[1].carries, ["plant/W1"]);
    assert_eq!(layout.units, "mm");
    let roundtrip: Design = serde_json::from_str(&serde_json::to_string(&graph).unwrap()).unwrap();
    assert_eq!(graph, roundtrip);

    // Evaluation preserves both authored quantities. Engineering analysis is
    // an opt-in application pass, independent of source evaluation.
    assert_eq!(layout.sections[0].length.as_ref().unwrap().value, 300.0);
    assert_eq!(layout.sections[1].length.as_ref().unwrap().value, 300.0);
    let wire = graph
        .instances
        .iter()
        .find(|instance| instance.path == "plant/W1")
        .unwrap();
    assert_eq!(
        wire.attributes["length"],
        json!({"value": 700, "unit": "mm"})
    );
    assert!(graph
        .findings
        .iter()
        .all(|f| !f.check.starts_with("route-")));

    let base = "placements = {\"X1\": {\"at\": (0, 0)}}, branches = {\"B1\": (10, 0)}";
    for (arguments, message) in [
        (
            format!("{base}, sections = {{\"S1\": {{\"a\": \"X1\", \"b\": \"X1\"}}}}"),
            "starts and ends at",
        ),
        (
            format!("{base}, sections = {{\"S1\": {{\"a\": \"X1\", \"b\": \"B1\", \"carries\": [\"W9\"]}}}}"),
            "not hardware inside",
        ),
        (
            "placements = {\"X1\": {\"at\": (0, 0), \"side\": \"left\"}}".to_owned(),
            "undeclared field",
        ),
        (
            format!("{base}, sections = {{\"S1\": {{\"a\": \"X1\", \"b\": \"B1\", \"length\": mm2(3)}}}}"),
            "in a layout declared in mm",
        ),
        (
            format!("{base}, sections = {{\"S1\": {{\"a\": \"X1\", \"b\": \"B9\"}}}}"),
            "neither places nor declares as a branch point",
        ),
    ] {
        let source = format!(
            "Component(\"X1\", pins = {{\"1\": Net()}})\nHarness(name = \"L\")\nLayout({arguments})"
        );
        let error = evaluate_source("plant.star", &source)
            .unwrap_err()
            .to_string();
        assert!(error.contains(message), "{error}");
    }
}
