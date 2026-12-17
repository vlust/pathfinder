//! A library checked whole: its files read, and the sheets in its `tests/`
//! build and pass their checks.
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Library(PathBuf);
impl Library {
    fn new(files: &[(&str, &str)]) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "pf-library-check-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        for (path, source) in files {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, source).unwrap();
        }
        Self(root)
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_librarys_test_sheets_are_built_and_a_broken_one_fails_its_check() {
    let library = Library::new(&[
        ("pathfinder.json", r#"{"libraries": {"lib": "."}}"#),
        (
            "parts.star",
            "load('@pf/components.star', 'ComponentType')\n\
             BLOCK = ComponentType('lib.BLOCK', pins = {'p1': '1', 'p2': '2'}, doc = 'A block.')\n",
        ),
        (
            "tests/block.star",
            "\"\"\"One block.\"\"\"\nload('@lib/parts.star', 'BLOCK')\nx1 = BLOCK('X1', p1 = Net('A'), p2 = Net('B'))\n",
        ),
    ]);
    let root = library.0.to_string_lossy().into_owned();
    let (report, passed) = pf_build::check_library(&library.0, &root).unwrap();
    assert!(passed, "{report}");
    assert!(report.contains("@lib/tests/block.star: "), "{report}");
    assert!(report.contains("1 files, 1 types"), "{report}");
    assert!(report.contains(", 1 test sheets pass"), "{report}");
    fs::write(
        library.0.join("tests/broken.star"),
        "\"\"\"Broken.\"\"\"\nload('@lib/parts.star', 'BLOCK')\nBLOCK('X1', p3 = Net('A'))\n",
    )
    .unwrap();
    let (report, passed) = pf_build::check_library(&library.0, &root).unwrap();
    assert!(!passed, "{report}");
    assert!(
        report.contains("@lib/tests/broken.star: does not build: "),
        "{report}"
    );
    assert!(report.contains("broken.star:3"), "{report}");
    assert!(report.contains(", 1 of 2 test sheets fail"), "{report}");
}

#[test]
fn a_librarys_module_is_shown_with_how_it_is_made_and_what_it_takes() {
    let library = Library::new(&[
        ("pathfinder.json", r#"{"libraries": {"lib": "."}}"#),
        (
            "modules/feeder.star",
            "\"\"\"A feeder.\"\"\"\n\"\"\"The motor's current.\"\"\"\ncurrent = config(A)\n\
             signal = config(bool, default = False)\n\"\"\"The line.\"\"\"\nline = io(Net)\n\
             \"\"\"Its trip signal.\"\"\"\ntripped = io(Net) if signal else None\n",
        ),
        (
            "modules.star",
            "\"\"\"A feeder.\"\"\"\nFeeder = Module('modules/feeder.star')\n",
        ),
    ]);
    let catalogue = pf_build::catalogue(&library.0).unwrap();
    let sheet = pf_build::finding::show(&catalogue, "feeder");
    assert!(
        sheet.starts_with("feeder  Module(\"@lib/modules/feeder.star\")\n"),
        "{sheet}"
    );
    // Each parameter on its line, its columns padded to the longest.
    let squeezed = |text: &str| -> String {
        (text.lines())
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let parameters = "parameters\n\
                      current config(A) The motor's current.\n\
                      signal config(bool, default = False)\n\
                      line io(Net) The line.\n\
                      tripped io(Net) if signal Its trip signal.";
    assert!(squeezed(&sheet).contains(parameters), "{sheet}");
    // Where a file exports it, it is loaded by that name, and names its
    // sheet; a name is found whatever its case, so both are shown.
    let exported = pf_build::finding::show(&catalogue, "Feeder");
    assert!(
        exported.contains("\nFeeder  load(\"@lib/modules.star\", \"Feeder\")\n"),
        "{exported}"
    );
    assert!(
        exported.contains("sheet  @lib/modules/feeder.star\n"),
        "{exported}"
    );
    assert!(squeezed(&exported).contains(parameters), "{exported}");
}

#[test]
fn a_modules_layout_sheet_is_read_with_its_sheet_and_not_as_a_file_of_its_own() {
    // The layout sheet names the sheet's x1, as every layout sheet does: on
    // its own it is no file that reads.
    let library = Library::new(&[
        ("pathfinder.json", r#"{"libraries": {"lib": "."}}"#),
        (
            "parts.star",
            "load('@pf/components.star', 'ComponentType')\n\
             BLOCK = ComponentType('lib.BLOCK', pins = {'p1': '1', 'p2': '2'}, doc = 'A block.')\n",
        ),
        (
            "modules/strip.star",
            "\"\"\"A strip of one block.\"\"\"\nload('@lib/parts.star', 'BLOCK')\n\
             a = io(Net)\nx1 = BLOCK('X1', p1 = a, p2 = a)\n",
        ),
        (
            "modules/strip.layout.star",
            "\"\"\"How the strip is built.\"\"\"\nStrip(x1)\nbind(a, x1.p1)\n",
        ),
    ]);
    let root = library.0.to_string_lossy().into_owned();
    let (report, passed) = pf_build::check_library(&library.0, &root).unwrap();
    assert!(passed, "{report}");
    assert!(!report.contains("cannot be read"), "{report}");
    assert!(report.contains("2 files, 1 types"), "{report}");
    // A layout sheet with no sheet beside it is still read, and says so.
    fs::write(
        library.0.join("modules/orphan.layout.star"),
        "\"\"\"Nothing beside it.\"\"\"\nStrip(x1)\nbind(a, x1.p1)\n",
    )
    .unwrap();
    let (report, passed) = pf_build::check_library(&library.0, &root).unwrap();
    assert!(!passed, "{report}");
    assert!(report.contains("orphan.layout.star"), "{report}");
}

#[test]
fn documented_helpers_show_their_call_syntax_and_parameters() {
    let library = Library::new(&[("pathfinder.json", "{}")]);
    let catalogue = pf_build::catalogue(&library.0).unwrap();
    let face = pf_build::finding::show(&catalogue, "Face");
    assert!(face.contains("Face(*items)"), "{face}");
    let gland = pf_build::finding::show_json(&catalogue, "Gland");
    let ty = &gland["types"][0];
    assert!(
        ty["usage"]
            .as_str()
            .unwrap()
            .ends_with("Gland(part, cable)"),
        "{ty}"
    );
    assert_eq!(ty["parameters"][1]["name"], "cable");
}

#[test]
fn discovery_uses_sqlite_until_a_source_or_export_changes() {
    use pf_build::database::path;
    let library = Library::new(&[
        ("pathfinder.json", r#"{"libraries":{"parts":"."}}"#),
        (
            "parts.star",
            "def Pick(item):\n    \"\"\"Pick one.\"\"\"\n    return item\n",
        ),
    ]);
    let root = &library.0;
    let lookup = |name| pf_build::database::show_json(root, name).unwrap()["types"].clone();
    assert_eq!(lookup("Pick")[0]["doc"], "Pick one.");
    let db = rusqlite::Connection::open(path(root)).unwrap();
    db.execute("UPDATE types SET summary='Compiled.' WHERE name='Pick'", [])
        .unwrap();
    drop(db);
    if std::env::var("PF_CACHE").as_deref() != Ok("off") {
        assert_eq!(lookup("Pick")[0]["doc"], "Compiled.");
        let compiled = pf_build::database::explorer(root).unwrap();
        assert_eq!(
            compiled.library.files[0].defines[0].doc.as_deref(),
            Some("Compiled.")
        );
    }
    fs::write(
        root.join("parts.star"),
        "def Pick(item):\n    \"\"\"Changed.\"\"\"\n    return item\n",
    )
    .unwrap();
    let changed = pf_build::database::explorer(root).unwrap();
    assert_eq!(
        changed.library.files[0].defines[0].doc.as_deref(),
        Some("Changed.")
    );
    assert_eq!(lookup("Pick")[0]["doc"], "Changed.");
    fs::write(
        root.join("extra.star"),
        "def Another(item):\n    \"\"\"Added.\"\"\"\n    return item\n",
    )
    .unwrap();
    assert_eq!(lookup("Another")[0]["doc"], "Added.");
    fs::remove_file(root.join("extra.star")).unwrap();
    assert!(lookup("Another").as_array().unwrap().is_empty());
}

#[test]
fn an_indexed_variant_loads_the_factory_and_shares_its_profile() {
    let library = Library::new(&[
        ("pathfinder.json", r#"{"libraries":{"parts":"."}}"#),
        (
            "parts.star",
            r#"
def Socket(name, mpn):
    """Build a socket from the part number."""
    return Component(name)

def catalogue_variants():
    return dict(factory="Socket", family="Socket", profiles={"2-way": {"type": {"ports":{"1":{"domain":"electrical","parameter":"p1"}}}}},
        variants=[dict(id="acme.S" + n, profile="2-way", part=dict(kind="socket",mpn="S/" + n)) for n in ["1", "2"]])
"#,
        ),
    ]);
    let catalogue = pf_build::database::catalogue(&library.0).unwrap();
    use pf_build::{database, finding};
    assert_eq!(
        database::overview(&library.0).unwrap(),
        finding::overview(&catalogue)
    );
    for name in ["s/2", "Socket", "acme.S1", "pf.Part", "S/", "missing"] {
        assert_eq!(
            database::show(&library.0, name).unwrap(),
            finding::show(&catalogue, name),
            "{name}"
        );
        assert_eq!(
            database::show_json(&library.0, name).unwrap(),
            finding::show_json(&catalogue, name),
            "{name}"
        );
    }
    for words in ["socket", "S/1", "socket missing", "missing"] {
        let q = finding::Query {
            words: words.split_whitespace().map(str::to_owned).collect(),
            ..Default::default()
        };
        assert_eq!(
            database::find(&library.0, &q).unwrap(),
            finding::find(&catalogue, &q)
        );
        assert_eq!(
            database::find_json(&library.0, &q).unwrap(),
            finding::find_json(&catalogue, &q)
        );
    }
    let hit = &pf_build::finding::show_json(&catalogue, "S/2")["types"][0];
    assert_eq!(hit["load"], r#"load("@parts/parts.star", "Socket")"#);
    assert_eq!(hit["ports"].as_array().unwrap().len(), 1);
    let star = library.0.join("out/instance.star");
    fs::write(&star, format!("{}\n", hit["usage"].as_str().unwrap())).unwrap();
    pf_build::load(&star, Default::default(), &[]).unwrap();
    let path = library.0.join("parts.star");
    fs::write(
        &path,
        fs::read_to_string(&path)
            .unwrap()
            .replace(r#"["1", "2"]"#, r#"["1", "1"]"#),
    )
    .unwrap();
    let catalogue = pf_build::database::catalogue(&library.0).unwrap();
    let file = &catalogue.iter().find(|l| l.name == "@parts").unwrap().files[0];
    assert!(file.error.as_deref().unwrap().contains("duplicate variant"));
}

#[test]
fn packaging_a_family_keeps_flat_imports_and_only_lists_it_once() {
    let library = Library::new(&[
        ("pathfinder.json", r#"{"libraries":{"parts":"."}}"#),
        (
            "relays/relays.star",
            "def Coil(name):\n    \"\"\"One relay coil.\"\"\"\n    return Component(name)\n",
        ),
        ("relays/Coil/pictures/front.png", "image"),
        (
            "tests/before.star",
            "load('@parts/relays.star', 'Coil')\nCoil('K1')\n",
        ),
        (
            "tests/after.star",
            "load('@parts/relays/relays.star', 'Coil')\nCoil('K1')\n",
        ),
    ]);
    for sheet in ["tests/before.star", "tests/after.star"] {
        pf_build::load(&library.0.join(sheet), Default::default(), &[]).unwrap();
    }
    pf_build::database::compile(&library.0).unwrap();
    let compiled =
        pf_build::database::read_library(&pf_build::database::path(&library.0), &library.0)
            .unwrap();
    assert_eq!(compiled.library.files.len(), 1);
    assert_eq!(
        compiled.pictures["relays/relays.star:Coil"],
        ["pictures/relays/relays.star/Coil/front.png"]
    );
}

#[test]
fn the_same_sheet_can_be_compared_with_different_library_checkouts() {
    let project = Library::new(&[
        ("pathfinder.json", r#"{"libraries":{"parts":"first"}}"#),
        (
            "plant.star",
            "load('@parts/name.star', 'NAME')\nComponent(NAME, ports = {})\n",
        ),
        ("first/name.star", "NAME = 'K1'\n"),
        ("second/name.star", "NAME = 'K2'\n"),
    ]);
    for (folder, expected) in [("first", "plant/K1"), ("second", "plant/K2")] {
        let built = pf_build::load_with_libraries(
            &project.0.join("plant.star"),
            Default::default(),
            &[],
            pf_build::Wanted::Findings,
            [("parts".to_owned(), project.0.join(folder))].into(),
        )
        .unwrap();
        assert!(
            built.design.instances.iter().any(|i| i.path == expected),
            "{expected}"
        );
    }
}
