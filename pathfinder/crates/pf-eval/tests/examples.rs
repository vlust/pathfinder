//! Every example in the repository evaluates into a design that keeps the
//! kernel's invariants and whose shared aspects read.
use std::path::Path;

use pf_aspects::mates;
use pf_ir::InstanceKind;

const EXAMPLES: [&str; 13] = [
    "methalox/plant.star",
    "pump-station/plant.star",
    "stand-1/plant.star",
    "stand-1-configurable/plant.star",
    "cabinet-io/plant.star",
    "harnessing/plant.star",
    "branched-harness/plant.star",
    "bom-review/plant.star",
    "validation-review/plant.star",
    "layout-placements/plant.star",
    "relay-cabinet/plant.star",
    "explicit-panel/plant.star",
    "rack-19/plant.star",
];

#[test]
fn every_example_evaluates_to_a_valid_design() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    for example in EXAMPLES {
        let design = pf_eval::evaluate(&root.join(example))
            .unwrap_or_else(|error| panic!("{example}: {error}"));
        design.validate().unwrap();
        pf_aspects::check(&design).unwrap();
        assert!(design.diagnostics.is_empty(), "{example}");
        // Every type an instance names by a record is in the table once.
        assert!(design.types.len() > 1, "{example}");
    }
}

#[test]
fn stand_1_has_the_record_counts_its_sheets_state() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/stand-1/plant.star");
    let design = pf_eval::evaluate(&path).unwrap();
    // W1 and W101 to W104 are one part each, and their 8 and 2
    // conductors are connections: no instance, no pin. A ferrule is how an
    // end is finished, a termination, so the lead ends add none either.
    assert_eq!(design.instances.len(), 44);
    assert_eq!(design.ports.len(), 96);
    assert_eq!(design.connections.len(), 22);
    let module = |owner: &str| design.instance(owner).unwrap().kind == InstanceKind::Module;
    let owned = design.nets.iter().filter(|net| module(&net.owner)).count();
    // One net of its own per terminal and connector port pair, and one for
    // the tank's volume. A valve seat and a regulator join nothing, and a
    // conductor or a tube has no net of its own.
    assert_eq!((owned, design.nets.len() - owned), (48, 33));
    // The node of ten ports from the valve coil to the output card,
    // through four parts' own nets; the conductor lands on the junction
    // box's terminal.
    let nodes = design.nodes().unwrap();
    let fill = nodes
        .iter()
        .find(|n| n.ports.contains(&"plant/FV-201:A1".to_owned()))
        .unwrap();
    assert_eq!(fill.ports.len(), 10);
    assert!(fill.ports.contains(&"plant/CAB-1/A_DO:1".to_owned()));
    assert!(fill.ports.contains(&"plant/W-FIELD-1/X1:back.3".to_owned()));
    assert_eq!(
        fill.nets
            .iter()
            .filter(|id| !module(&design.nets.iter().find(|n| n.id == **id).unwrap().owner))
            .count(),
        4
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
    // The harness's lead is a conductor of its net, from the plug's back
    // pin: that pin is the port outside the junction box.
    assert_eq!(field.outside, ["plant/W-FIELD-1/X1:back.3"]);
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

#[test]
fn a_fuse_joins_nothing_so_the_supply_and_the_fused_rail_are_two_nodes() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/explicit-panel/plant.star");
    let design = pf_eval::evaluate(&path).unwrap();
    let nodes = design.nodes().unwrap();
    let node_of = |net: &str| {
        nodes
            .iter()
            .find(|n| n.nets.iter().any(|id| id == net))
            .unwrap_or_else(|| panic!("no node holds {net}"))
            .id
            .clone()
    };
    assert_ne!(
        node_of("plant/CAB-EX/net:+24V"),
        node_of("plant/CAB-EX/net:+24V-F")
    );
    // The fuse states no net of its own: nothing inside it joins its sides.
    assert!(!design.nets.iter().any(|n| n.owner == "plant/CAB-EX/F1"));
}

/// The projects whose sheets name nothing in a string: every string a call
/// is given there is a name being given, a purpose, a doc or a tag.
const NO_NAMES_IN_STRINGS: [&str; 4] = ["explicit-panel", "methalox", "pump-station", "rack-19"];

/// Where a string literal stands in a call: as the keyword argument it
/// is, as the first positional argument, or elsewhere.
#[derive(Debug, PartialEq)]
enum Stands {
    Keyword(String),
    First,
    Elsewhere,
}

/// Every string literal of a sheet outside docstrings, comments and load
/// statements, with its line and where it stands.
fn strings(source: &str) -> Vec<(usize, String, Stands)> {
    let bytes: Vec<char> = source.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    let mut line = 1;
    // The tokens before the current one that are not whitespace: enough to
    // tell `kw = "x"` and `f("x"` from the rest.
    let mut before: Vec<String> = vec![];
    while i < bytes.len() {
        let c = bytes[i];
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '#' {
            while i < bytes.len() && bytes[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '"' || c == '\'' {
            let triple = bytes.get(i + 1) == Some(&c) && bytes.get(i + 2) == Some(&c);
            let start_line = line;
            let mut text = String::new();
            if triple {
                i += 3;
                while i + 2 < bytes.len()
                    && !(bytes[i] == c && bytes[i + 1] == c && bytes[i + 2] == c)
                {
                    if bytes[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
                i += 3;
                // A docstring is documentation, never an argument.
                before.push("doc".into());
                continue;
            }
            i += 1;
            while i < bytes.len() && bytes[i] != c {
                if bytes[i] == '\\' {
                    text.push(bytes[i]);
                    i += 1;
                }
                text.push(bytes[i]);
                i += 1;
            }
            i += 1;
            let n = before.len();
            let stands = match (
                n.checked_sub(2).map(|k| before[k].as_str()),
                before.last().map(String::as_str),
            ) {
                (Some(keyword), Some("=")) => Stands::Keyword(keyword.to_owned()),
                (_, Some("(")) => Stands::First,
                _ => Stands::Elsewhere,
            };
            let in_load = before
                .iter()
                .rev()
                .take_while(|t| *t != ")" && *t != "\n")
                .any(|t| t == "load");
            if !in_load {
                out.push((start_line, text, stands));
            }
            before.push("string".into());
            continue;
        }
        if c.is_alphanumeric() || c == '_' {
            let mut word = String::new();
            while i < bytes.len() && (bytes[i].is_alphanumeric() || bytes[i] == '_') {
                word.push(bytes[i]);
                i += 1;
            }
            before.push(word);
            continue;
        }
        // `==` is no keyword's `=`.
        if c == '=' && bytes.get(i + 1) == Some(&'=') {
            before.push("==".into());
            i += 2;
            continue;
        }
        before.push(c.to_string());
        i += 1;
    }
    out
}

#[test]
fn a_sheet_names_nothing_in_a_string() {
    // A string in a sheet is a name being given (the first argument of a
    // part, a net, a module, an assembly's name, a net class where it is
    // declared, the kind of thing a module is), a purpose, a doc, a tag, or
    // the role a fitted part has, which is words like a purpose. Everything
    // else is a value, so a wrong one fails at the sheet line.
    const ALLOWED: [&str; 7] = ["name", "purpose", "doc", "tag", "kind", "netclass", "role"];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    let mut found = vec![];
    for project in NO_NAMES_IN_STRINGS {
        let mut sheets: Vec<_> = walk(&root.join(project));
        sheets.sort();
        for sheet in sheets {
            let source = std::fs::read_to_string(&sheet).unwrap();
            // A file that defines types is a library: a pin's marking is a
            // name its type gives.
            if source.contains("ComponentType(") {
                continue;
            }
            for (line, text, stands) in strings(&source) {
                let allowed = match &stands {
                    Stands::First => true,
                    Stands::Keyword(keyword) => ALLOWED.contains(&keyword.as_str()),
                    Stands::Elsewhere => false,
                };
                if !allowed {
                    let shown = sheet.strip_prefix(&root).unwrap().display().to_string();
                    found.push(format!("{shown}:{line}: {text:?} {stands:?}"));
                }
            }
        }
    }
    assert!(found.is_empty(), "names in strings:\n{}", found.join("\n"));
}

#[test]
fn the_string_reader_tells_a_name_from_a_name_in_a_string() {
    let read = strings(
        "\"\"\"Doc.\"\"\"\nload(\"@pf/x.star\", \"A\")\n# \"comment\"\nx = A(\"X1\", purpose = \"p\", ends = \"right\")\nB(c = {\"dc24v\": \"RD\"})\n",
    );
    assert_eq!(
        read,
        [
            (4, "X1".to_owned(), Stands::First),
            (4, "p".to_owned(), Stands::Keyword("purpose".into())),
            (4, "right".to_owned(), Stands::Keyword("ends".into())),
            (5, "dc24v".to_owned(), Stands::Elsewhere),
            (5, "RD".to_owned(), Stands::Elsewhere),
        ]
    );
}

/// Every `.star` file under `dir`.
fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else if path.extension().is_some_and(|e| e == "star") {
            out.push(path);
        }
    }
    out
}

#[test]
fn methalox_products_bind_their_public_io_even_without_a_parent() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/methalox");
    let options = pf_eval::EvaluateOptions {
        project_root: Some(root.clone()),
        ..Default::default()
    };
    for file in [
        "station/station.star",
        "station/cabinet.star",
        "vehicle/vehicle.star",
        "vehicle/avionics/avionics.star",
    ] {
        let design = pf_eval::evaluate_with_options(&root.join(file), &options)
            .unwrap_or_else(|e| panic!("{file}: {e}"));
        design.validate().unwrap();
        pf_aspects::check(&design).unwrap();
    }
}
