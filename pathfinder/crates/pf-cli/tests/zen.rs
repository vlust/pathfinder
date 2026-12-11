//! A board written as a Zener package: the text `pf zen` writes, what `pcb`
//! makes of it, and what stops it.
//!
//! The fixture board's package is committed beside its sheet,
//! `tests/fixtures/board/sensor.pcb/`, as a project's would be, and is the
//! golden: after an intended change, regenerate it with PF_UPDATE_GOLDEN=1
//! and review its diff.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

use pf_board::zen::Files;
use pf_eval::Evaluation;

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A directory of its own under the system's temporary one, removed after.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "pf-zen-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// Write a file. A sheet given here ends in its kind call, `Board()`,
    /// which is how it is built: that line is written to the layout sheet
    /// beside it, `pcb1.layout.star`, where a kind call is stated.
    fn write(&self, path: &str, text: &str) -> PathBuf {
        let file = self.0.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let kind = (path.ends_with(".star") && !path.ends_with(".layout.star"))
            .then(|| {
                text.trim_end()
                    .rsplit_once('\n')
                    .unwrap_or(("", text.trim_end()))
            })
            .filter(|(_, last)| last.starts_with("Board(") || last.starts_with("System("));
        match kind {
            Some((sheet, last)) => {
                fs::write(&file, format!("{sheet}\n")).unwrap();
                let layout = path.strip_suffix(".star").unwrap().to_owned() + ".layout.star";
                fs::write(self.0.join(layout), format!("{last}\n")).unwrap();
            }
            None => fs::write(&file, text).unwrap(),
        }
        file
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/board")
}

/// Evaluate a sheet and write its one board's package, reading footprints
/// as `pf zen` does.
fn package(sheet: &Path) -> (Evaluation, String, Result<Files, pf_board::zen::ZenError>) {
    let evaluation = pf_eval::evaluate(sheet).unwrap_or_else(|e| panic!("{e}"));
    let options = pf_eval::EvaluateOptions::default();
    let roots = pf_eval::ModuleRoots {
        project_root: sheet.parent().unwrap().to_owned(),
        std_root: pf_eval::standard_root().unwrap(),
        libraries: pf_eval::library_roots(sheet, &options).unwrap(),
    };
    let read = |label: &str| -> Result<String, String> {
        let file = roots.resolve(label, sheet).map_err(|e| e.to_string())?;
        fs::read_to_string(file).map_err(|e| e.to_string())
    };
    let boards = pf_board::zen::boards(&evaluation.design);
    assert_eq!(boards.len(), 1, "one board in {}", sheet.display());
    let board = boards[0].path.clone();
    let files = pf_board::zen::package(&evaluation.design, &board, &evaluation.order, &read);
    (evaluation, board, files)
}

fn zen(args: &[&str], sheet: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_pf"))
        .arg("zen")
        .args(args)
        .arg(sheet)
        .output()
        .unwrap()
}

/// The files of a package on disk, as the package names them, leaving out
/// what `pcb` writes.
fn on_disk(dir: &Path) -> Files {
    let mut files = Files::new();
    let mut pending = vec![dir.to_owned()];
    while let Some(at) = pending.pop() {
        for entry in fs::read_dir(&at).unwrap() {
            let path = entry.unwrap().path();
            let relative = path
                .strip_prefix(dir)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if relative == "layout" || relative == ".pcb" {
                continue;
            }
            if path.is_dir() {
                pending.push(path);
            } else {
                files.insert(relative, fs::read_to_string(&path).unwrap());
            }
        }
    }
    files
}

#[test]
fn the_fixture_board_is_the_package_committed_beside_it() {
    let (_, _, files) = package(&fixture().join("sensor.star"));
    let files = files.unwrap_or_else(|e| panic!("{e}"));
    let dir = fixture().join("sensor.pcb");
    if std::env::var_os("PF_UPDATE_GOLDEN").is_some() {
        if dir.exists() {
            for (path, _) in on_disk(&dir) {
                fs::remove_file(dir.join(path)).unwrap();
            }
        }
        for (path, text) in &files {
            let file = dir.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
    }
    let committed = on_disk(&dir);
    assert_eq!(
        committed.keys().collect::<Vec<_>>(),
        files.keys().collect::<Vec<_>>(),
        "the files of the package"
    );
    for (path, text) in &files {
        assert_eq!(&committed[path], text, "{path}");
    }
    // The sheet's two indicators differ by their colour, so the one sheet
    // is two files; the root names both.
    let root = &files["sensor.zen"];
    assert!(
        root.contains("Channel = Module(\"./channel.zen\")"),
        "{root}"
    );
    assert!(
        root.contains("Channel2 = Module(\"./channel_2.zen\")"),
        "{root}"
    );
    assert!(files["channel.zen"].contains("color=\"green\""));
    assert!(files["channel_2.zen"].contains("color=\"red\""));
    // The interface's nets keep their names, the dot written as Zener takes it.
    assert!(root.contains("spi_cs = Net(\"spi_cs\")"), "{root}");
    assert!(root.contains("\"hold\": NotConnected()"), "{root}");
    assert!(root.contains("A=Ground(gnd)"), "{root}");
    assert!(
        root.ends_with("\nBoard(name=\"sensor\", layers=4, path=\"layout\")\n"),
        "{root}"
    );
}

#[test]
fn pf_zen_check_finds_the_committed_package_up_to_date() {
    // The fixture's, and the methalox flight computer's: the package its
    // layout was made from is the one its sheet writes today.
    let example = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/methalox");
    for sheet in [fixture().join("sensor.star"), example.join("plant.star")] {
        let output = zen(&["--check"], &sheet);
        assert!(
            output.status.success(),
            "{}: {}{}",
            sheet.display(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("up to date: 1 package"));
    }
}

/// The executable `name` on `PATH`, if there is one.
fn on_path(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|file| file.is_file())
}

fn run(pcb: &Path, args: &[&str], dir: &Path) -> String {
    let output = Command::new(pcb)
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "pcb {}: {said}", args.join(" "));
    said
}

/// Each footprint of a KiCad board: its `Path` property and its pads, each
/// with the net it is on.
/// A pad of a footprint by its number, and the net it is on, if any.
type Pad = (String, Option<String>);

fn footprints(board: &str) -> Vec<(String, Vec<Pad>)> {
    let quoted = |text: &str, after: &str| -> Option<String> {
        let at = text.find(after)? + after.len();
        let rest = text[at..].trim_start();
        let rest = rest.split_once('"')?.1;
        Some(rest.split_once('"')?.0.to_owned())
    };
    let mut found = vec![];
    for footprint in board.split("\n\t(footprint ").skip(1) {
        let path = quoted(footprint, "(property \"Path\"").expect("every footprint has a Path");
        let mut pads = vec![];
        for pad in footprint.split("\n\t\t(pad ").skip(1) {
            let number = pad
                .split_whitespace()
                .next()
                .unwrap()
                .trim_matches('"')
                .to_owned();
            let net = pad.find("(net ").map(|at| {
                let rest = &pad[at + 5..];
                rest.split_once('"')
                    .unwrap()
                    .1
                    .split_once('"')
                    .unwrap()
                    .0
                    .to_owned()
            });
            pads.push((number, net));
        }
        found.push((path, pads));
    }
    found
}

/// The fixture board's sources in a scratch project, its package not yet
/// written.
fn fixture_project() -> (Scratch, PathBuf) {
    let scratch = Scratch::new();
    for file in [
        "sensor.star",
        "sensor.layout.star",
        "parts.star",
        "channel.star",
        "footprints/SOIC-8_7.5x5.85mm_P1.27mm.kicad_mod",
    ] {
        scratch.write(file, &fs::read_to_string(fixture().join(file)).unwrap());
    }
    let sheet = scratch.0.join("sensor.star");
    (scratch, sheet)
}

#[test]
fn pcb_builds_formats_and_lays_out_the_package_and_its_footprints_map_back() {
    let Some(pcb) = on_path("pcb") else {
        eprintln!(
            "skipped: pcb is not on PATH, so the fixture package was not given to pcb build, pcb fmt and pcb layout"
        );
        return;
    };
    let (scratch, sheet) = fixture_project();
    assert!(zen(&[], &sheet).status.success());
    let dir = scratch.0.join("sensor.pcb");
    let built = run(&pcb, &["build", "sensor.zen"], &dir);
    assert!(!built.to_lowercase().contains("warning"), "{built}");
    run(&pcb, &["fmt", "--check", "."], &dir);
    run(&pcb, &["layout", "--no-open", "sensor.zen"], &dir);
    let laid = fs::read_to_string(dir.join("layout/sensor.kicad_pcb")).unwrap();

    // Every footprint is a part of the board, and every pad a port of it.
    let evaluation = pf_eval::evaluate(&sheet).unwrap();
    let design = &evaluation.design;
    let board = "sensor";
    let mut by_net: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut placed = BTreeSet::new();
    for (path, pads) in footprints(&laid) {
        let instance = pf_board::instance_at(design, board, &path)
            .unwrap_or_else(|| panic!("footprint {path} is no instance of {board}"));
        placed.insert(instance.path.clone());
        for (number, net) in pads {
            let port = format!("{}:{number}", instance.path);
            assert!(
                design.ports.iter().any(|p| p.id == port),
                "pad {number} of {path} is no port {port}"
            );
            by_net
                .entry(net.unwrap_or_else(|| port.clone()))
                .or_default()
                .insert(port);
        }
    }
    let parts: BTreeSet<String> = design.ports.iter().map(|p| p.instance.clone()).collect();
    assert_eq!(placed, parts, "every part on the board has its footprint");

    // KiCad's nets are the board's nodes: the copper joins what the sheet
    // joins, and nothing else.
    let copper: BTreeSet<BTreeSet<String>> = by_net.into_values().collect();
    let nodes: BTreeSet<BTreeSet<String>> = (design.nodes().unwrap().into_iter())
        .map(|node| node.ports.into_iter().collect())
        .collect();
    assert_eq!(copper, nodes);

    // Writing the package again leaves the layout as it is, and pcb finds
    // nothing to change in it.
    assert!(zen(&[], &sheet).status.success());
    assert!(zen(&["--check"], &sheet).status.success());
    assert_eq!(
        fs::read_to_string(dir.join("layout/sensor.kicad_pcb")).unwrap(),
        laid
    );
    run(&pcb, &["layout", "--no-open", "sensor.zen"], &dir);
    assert_eq!(
        fs::read_to_string(dir.join("layout/sensor.kicad_pcb")).unwrap(),
        laid
    );
}

/// A sheet in a scratch project, with the fixture's footprint beside it.
fn board(source: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new();
    let footprint = "footprints/SOIC-8_7.5x5.85mm_P1.27mm.kicad_mod";
    scratch.write(
        footprint,
        &fs::read_to_string(fixture().join(footprint)).unwrap(),
    );
    let sheet = scratch.write("pcb1.star", source);
    (scratch, sheet)
}

fn refused(source: &str, at: &str, said: &str) {
    let (_scratch, sheet) = board(source);
    let error = package(&sheet).2.expect_err("the board cannot be written");
    assert!(
        error.at == at && error.message.contains(said),
        "expected {at}: {said:?}, got {error}"
    );
}

const GENERICS: &str =
    "load(\"@pf/board.star\", \"Resistor\", \"CrystalGnd\", \"Footprint\", \"XTAL_3225_4PIN\")\n\
                        load(\"@pf/components.star\", \"ComponentType\")\n";

#[test]
fn what_cannot_be_written_as_zener_is_an_error_at_the_instance() {
    refused(
        &format!(
            "{GENERICS}a = Net()\nComponent(\"U1\", ports = {{\"1\": a}})\nBoard(layers = 2)\n"
        ),
        "pcb1/U1",
        "has no footprint",
    );
    refused(
        &format!(
            "{GENERICS}a = Net()\nResistor(\"R1.A\", value = kohm(1), p1 = a)\nBoard(layers = 2)\n"
        ),
        "pcb1/R1.A",
        "Zener cannot name",
    );
    refused(
        &format!("{GENERICS}a = Net()\nResistor(\"R1\", value = kohm(1), p1 = a)\nBoard()\n"),
        "pcb1",
        "states no layers",
    );
    refused(
        &format!(
            "{GENERICS}Chip = ComponentType(\"x.Chip\", pins = [\"1\", \"9\"],\n    \
             footprint = Footprint(\"footprints/SOIC-8_7.5x5.85mm_P1.27mm.kicad_mod\"))\n\
             Chip(\"U1\")\nBoard(layers = 2)\n"
        ),
        "pcb1/U1",
        "pin 9 has no pad 9 on its footprint SOIC-8_7.5x5.85mm_P1.27mm.kicad_mod; its pads are 1, 2, 3, 4, 5, 6, 7, 8",
    );
    refused(
        &format!(
            "{GENERICS}a = Net()\nb = Net()\nCrystalGnd(\"Y1\", frequency = MHz(16), package = XTAL_3225_4PIN,\n    \
             pins = {{\"2\": a, \"4\": b}})\nBoard(layers = 2)\n"
        ),
        "pcb1/Y1",
        "pins 2 and 4 are one io of @stdlib/generics/Crystal.zen, GND, and are not on one net",
    );
}

#[test]
fn a_part_drawn_with_a_kicad_symbol_passes_zener_the_same_file() {
    // THVD1450D extends MAX481E, which extends LTC2850xS8, each in a file of
    // its own: the package carries all three in a .kicad_symdir, where
    // Zener finds a parent as KiCad does, and names the directory and the
    // symbol. An LED's file holds ten symbols, so it is named with the file.
    let (scratch, sheet) = board(&format!(
        "{GENERICS}load(\"@pf/board.star\", \"KicadSymbol\")\n\
         Rs485 = ComponentType(\"x.Rs485\", pins = {{\"r\": \"1\", \"re_n\": \"2\", \"de\": \"3\", \"d\": \"4\",\n    \
         \"gnd\": \"5\", \"a\": \"6\", \"b\": \"7\", \"vcc\": \"8\"}},\n    \
         footprint = Footprint(\"footprints/SOIC-8_7.5x5.85mm_P1.27mm.kicad_mod\"),\n    \
         symbol = KicadSymbol(\"symbols/THVD1450D.kicad_sym\"))\n\
         Light = ComponentType(\"x.Light\", pins = {{\"k\": \"1\", \"a\": \"2\"}},\n    \
         footprint = Footprint(\"footprints/SOIC-8_7.5x5.85mm_P1.27mm.kicad_mod\"),\n    \
         symbol = KicadSymbol(\"@pf/symbols/Device/LED_Small_Filled.kicad_sym\", name = \"LED_Small_Filled_Red\"))\n\
         Rs485(\"U1\")\nRs485(\"U2\")\nLight(\"D1\")\nBoard(layers = 2)\n"
    ));
    let library =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/hardware/symbols");
    for file in ["THVD1450D", "MAX481E", "LTC2850xS8"].map(|name| format!("{name}.kicad_sym")) {
        scratch.write(
            &format!("symbols/{file}"),
            &fs::read_to_string(library.join(&file)).unwrap(),
        );
    }
    let files = package(&sheet).2.unwrap();
    let symbols: Vec<&str> = (files.keys())
        .filter_map(|f| f.strip_prefix("symbols.kicad_symdir/"))
        .collect();
    assert_eq!(
        symbols,
        [
            "LED_Small_Filled.kicad_sym",
            "LTC2850xS8.kicad_sym",
            "MAX481E.kicad_sym",
            "THVD1450D.kicad_sym"
        ]
    );
    let root = &files["pcb1.zen"];
    assert_eq!(
        root.matches("symbol=Symbol(library=\"symbols.kicad_symdir\", name=\"THVD1450D\"),")
            .count(),
        2,
        "{root}"
    );
    assert!(
        root.contains("symbol=Symbol(library=\"./symbols.kicad_symdir/LED_Small_Filled.kicad_sym\", name=\"LED_Small_Filled_Red\"),"),
        "{root}"
    );
    // pin_defs still put each pin on its pad.
    assert!(root.contains("\"re_n\": \"2\""), "{root}");
    // Two files of one name are two symbols the directory cannot hold.
    let resistor = fs::read_to_string(
        pf_eval::standard_root()
            .unwrap()
            .join("symbols/Device/R_Small.kicad_sym"),
    )
    .unwrap();
    scratch.write("symbols/R_Small.kicad_sym", &resistor);
    let two = format!(
        "{GENERICS}load(\"@pf/board.star\", \"KicadSymbol\")\n\
         Ours = ComponentType(\"x.Ours\", pins = [\"1\", \"2\"],\n    \
         footprint = Footprint(\"footprints/SOIC-8_7.5x5.85mm_P1.27mm.kicad_mod\"),\n    \
         symbol = KicadSymbol(\"symbols/R_Small.kicad_sym\"))\n\
         Theirs = ComponentType(\"x.Theirs\", pins = [\"1\", \"2\"],\n    \
         footprint = Footprint(\"footprints/SOIC-8_7.5x5.85mm_P1.27mm.kicad_mod\"),\n    \
         symbol = KicadSymbol(\"@pf/symbols/Device/R_Small.kicad_sym\"))\n\
         Ours(\"R1\")\nTheirs(\"R2\")\nBoard(layers = 2)\n"
    );
    let other = scratch.write("two.star", &two);
    let error = package(&other)
        .2
        .expect_err("one directory, two files of one name");
    assert_eq!(error.at, "two/R2");
    assert!(
        error.message.contains("its symbol @pf/symbols/Device/R_Small.kicad_sym and //symbols/R_Small.kicad_sym are both named R_Small.kicad_sym"),
        "{error}"
    );
    let Some(pcb) = on_path("pcb") else {
        eprintln!("skipped: pcb is not on PATH, so the package was not given to pcb build");
        return;
    };
    let dir = sheet.parent().unwrap().join("pcb1.pcb");
    assert!(zen(&[], &sheet).status.success());
    let built = run(&pcb, &["build", "pcb1.zen"], &dir);
    assert!(built.contains("pcb1.zen (3 components)"), "{built}");
}

#[test]
fn two_nets_never_become_one_and_a_port_given_nothing_keeps_a_net_of_its_own() {
    let (_scratch, sheet) = board(&format!(
        "{GENERICS}a = Net(\"a.b\")\nb = Net(\"a_b\")\nResistor(\"R1\", value = kohm(1), p1 = a, p2 = b)\n\
         Resistor(\"R2\", value = kohm(1), p1 = b)\nBoard(layers = 2)\n"
    ));
    let root = package(&sheet).2.unwrap()["pcb1.zen"].clone();
    assert!(
        root.contains("a_b = Net(\"a_b\")\na_b_2 = Net(\"a_b_2\")\nR2_2 = Net(\"R2_2\")\n"),
        "{root}"
    );
    assert!(
        root.contains("Resistor(name=\"R1\", package=\"0603\", value=\"1kOhm\", P1=a_b, P2=a_b_2)"),
        "{root}"
    );
    assert!(
        root.contains(
            "Resistor(name=\"R2\", package=\"0603\", value=\"1kOhm\", P1=a_b_2, P2=R2_2)"
        ),
        "{root}"
    );
}

#[test]
fn a_net_is_declared_where_it_is_shared_and_passed_down_through_io() {
    let scratch = Scratch::new();
    scratch.write(
        "inner.star",
        "\"\"\"A divider half.\"\"\"\nload(\"@pf/board.star\", \"Resistor\")\n\
         top = io(Net)\nbottom = io(Net)\nResistor(\"R1\", value = kohm(10), p1 = top, p2 = bottom)\n",
    );
    scratch.write(
        "outer.star",
        "\"\"\"A divider.\"\"\"\ntop = io(Net)\nbottom = io(Net)\nInner = Module(\"inner.star\")\nmid = Net()\n\
         Inner(\"UP\", top = top, bottom = mid)\nInner(\"DOWN\", top = mid, bottom = bottom)\n",
    );
    let sheet = scratch.write(
        "pcb1.star",
        "Outer = Module(\"outer.star\")\nvin = Net()\ngnd = Net()\nOuter(\"DIV\", top = vin, bottom = gnd)\n\
         Board(layers = 2)\n",
    );
    let files = package(&sheet).2.unwrap();
    assert_eq!(
        files.keys().collect::<Vec<_>>(),
        [
            ".gitignore",
            "inner.zen",
            "outer.zen",
            "pcb.toml",
            "pcb1.zen"
        ]
    );
    let outer = &files["outer.zen"];
    assert!(outer.contains("Inner = Module(\"./inner.zen\")"), "{outer}");
    assert!(
        outer.contains("bottom = io(Net)\ntop = io(Net)\n\nmid = Net(\"mid\")\n"),
        "{outer}"
    );
    assert!(
        outer.contains("Inner(name=\"UP\", bottom=mid, top=top)"),
        "{outer}"
    );
    assert!(
        outer.contains("Inner(name=\"DOWN\", bottom=bottom, top=mid)"),
        "{outer}"
    );
    let root = &files["pcb1.zen"];
    assert!(
        !root.contains("mid"),
        "the root declares only what it shares: {root}"
    );
    assert!(
        root.contains("Outer(name=\"DIV\", bottom=gnd, top=vin)"),
        "{root}"
    );
}

#[test]
fn pf_zen_writes_only_what_it_generates_and_check_lists_what_differs() {
    let (scratch, sheet) = fixture_project();
    let dir = scratch.0.join("sensor.pcb");
    let check = |expected: &[&str]| {
        let output = zen(&["--check"], &sheet);
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        assert_eq!(output.status.success(), expected.is_empty(), "{said}");
        for line in expected {
            assert!(said.contains(line), "expected {line:?} in {said}");
        }
    };
    check(&[
        "missing: ",
        "sensor.pcb/pcb.toml",
        "sensor.pcb/channel_2.zen",
    ]);
    assert!(!dir.exists(), "--check writes nothing");

    let laid = scratch.write("sensor.pcb/layout/sensor.kicad_pcb", "(kicad_pcb)\n");
    let old = scratch.write("sensor.pcb/old.zen", "# from an earlier sheet\n");
    let output = zen(&[], &sheet);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(on_disk(&dir), on_disk(&fixture().join("sensor.pcb")));
    assert!(!old.exists(), "a file an earlier run wrote is removed");
    assert_eq!(
        fs::read_to_string(&laid).unwrap(),
        "(kicad_pcb)\n",
        "the layout is never touched"
    );
    check(&[]);

    fs::write(dir.join("sensor.zen"), "# edited\n").unwrap();
    fs::remove_file(dir.join("pcb.toml")).unwrap();
    scratch.write(
        "sensor.pcb/footprints/old.kicad_mod",
        "(footprint \"old\")\n",
    );
    check(&[
        "differs: ",
        "sensor.pcb/sensor.zen",
        "missing: ",
        "sensor.pcb/pcb.toml",
        "left over: ",
        "old.kicad_mod",
    ]);
}

#[test]
fn pf_zen_on_a_design_with_no_board_writes_nothing() {
    let scratch = Scratch::new();
    let sheet = scratch.write("plant.star", "System()\n");
    let output = zen(&[], &sheet);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("nothing to write"));
    // The sheet and its layout sheet, and nothing written beside them.
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 2);
}
