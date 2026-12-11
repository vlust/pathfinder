//! KiCad symbols read into Pathfinder drawings: the library's and the
//! standard library's own files, where KiCad puts their pins, each kind of
//! graphic, and what the importer refuses, with the line it is on.
use std::path::{Path, PathBuf};

use pf_eval::kicad::{read, Symbol};
use pf_eval::{evaluate_source, standard_root};

fn hardware(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/hardware/symbols")
        .join(file)
}

fn std_symbol(file: &str) -> PathBuf {
    standard_root().unwrap().join("symbols").join(file)
}

fn symbol(path: &Path, name: Option<&str>) -> Symbol {
    read(path, name).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn anchor(symbol: &Symbol, number: &str) -> [f64; 2] {
    *symbol
        .anchors
        .get(number)
        .unwrap_or_else(|| panic!("no pin {number} in {:?}", symbol.anchors))
}

/// A directory of its own for files one test writes.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("pf-kicad-{}-{test}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn write(&self, file: &str, text: &str) -> PathBuf {
        let path = self.0.join(file);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A one-symbol library `X` whose unit 1 holds `body`.
fn library(body: &str) -> String {
    format!(
        "(kicad_symbol_lib\n\t(version 20241209)\n\t(generator \"test\")\n\t(symbol \"X\"\n\t\t(symbol \"X_1_1\"\n{body}\n\t\t)\n\t)\n)\n"
    )
}

fn pin(number: &str, name: &str, at: &str) -> String {
    format!(
        "\t\t\t(pin passive line (at {at}) (length 2.54) (name \"{name}\") (number \"{number}\"))"
    )
}

/// The line `needle` is first on in `text`, from 1.
fn line_of(text: &str, needle: &str) -> usize {
    let at = text
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} is not in the file"));
    text[..at].matches('\n').count() + 1
}

#[track_caller]
fn refuses(test: &str, text: &str, name: Option<&str>, expected: &str, on: Option<&str>) {
    let scratch = Scratch::new(test);
    let path = scratch.write("X.kicad_sym", text);
    let error = read(&path, name).unwrap_err();
    assert!(
        error.message.contains(expected),
        "expected {expected:?} in: {error}"
    );
    match on {
        Some(needle) => assert_eq!(error.line, line_of(text, needle), "{error}"),
        None => assert_eq!(error.line, 0, "{error}"),
    }
}

#[test]
fn a_parts_pins_end_where_kicad_puts_them_on_its_grid() {
    // THVD1450D extends MAX481E, which extends LTC2850xS8: each in the file
    // of its name beside it, as KiCad's split libraries keep them. The pins
    // are LTC2850xS8's; the description is THVD1450D's own.
    let thvd = symbol(&hardware("THVD1450D.kicad_sym"), None);
    assert_eq!(thvd.name, "THVD1450D");
    assert!(
        thvd.doc.as_deref().unwrap().contains("RS-485"),
        "{:?}",
        thvd.doc
    );
    // 24 units to KiCad's 2.54 mm: pin 1 at (-10.16, 5.08) and pin 8 on top
    // at (0, 15.24), so pin 1 is 4 grid steps right of the left end and
    // 4 below the top.
    let expected = [
        ("1", [0.0, 96.0]),
        ("2", [0.0, 120.0]),
        ("3", [0.0, 144.0]),
        ("4", [0.0, 192.0]),
        ("5", [96.0, 288.0]),
        ("6", [192.0, 72.0]),
        ("7", [192.0, 120.0]),
        ("8", [96.0, 0.0]),
    ];
    for (number, at) in expected {
        assert_eq!(anchor(&thvd, number), at, "pin {number}");
    }
    assert_eq!((thvd.width, thvd.height), (192.0, 288.0));
    // Pin names inside the body, ~{RE} with a bar over it, and numbers.
    let re = thvd
        .text
        .iter()
        .find(|t| t.text == "RE")
        .expect("the name of pin 2");
    assert_eq!(
        (re.kind, re.bars.clone(), re.align),
        ("name", vec![[0, 2]], "start")
    );
    assert!(thvd
        .text
        .iter()
        .any(|t| t.kind == "number" && t.text == "8" && t.angle == 90));
    // Every pin of a large part lands on the grid too.
    let mcu = symbol(&hardware("STM32G031K8Tx.kicad_sym"), None);
    assert_eq!(mcu.anchors.len(), 32);
    let [x0, y0] = anchor(&mcu, "1");
    for (number, [x, y]) in &mcu.anchors {
        let on_grid = |v: f64| (v / 24.0 - (v / 24.0).round()).abs() < 1e-6;
        assert!(
            on_grid(x - x0) && on_grid(y - y0),
            "pin {number} at ({x}, {y})"
        );
    }
}

#[test]
fn a_two_pin_upright_symbol_lies_along_its_wire_pin_one_on_the_left() {
    // R_Small: pin 1 on top at (0, 2.54), pin 2 below; KiCad stands it up.
    let r = symbol(&std_symbol("Device/R_Small.kicad_sym"), None);
    let [one, two] = [anchor(&r, "1"), anchor(&r, "2")];
    assert_eq!(one, [0.0, r.height / 2.0]);
    assert_eq!(two, [48.0, r.height / 2.0]);
    assert_eq!(r.width, 48.0);
    assert!(r.width > r.height);
    // Its pin numbers are hidden and its names are not drawn either.
    assert!(r.text.is_empty(), "{:?}", r.text);
}

#[test]
fn a_hidden_pin_is_a_second_pad_where_it_stands_on_a_drawn_one() {
    // Crystal_GND24_Small hides pin 4 on pin 2: both case pins, one place.
    let crystal = symbol(&std_symbol("Device/Crystal_GND24_Small.kicad_sym"), None);
    assert_eq!(crystal.anchors.len(), 4);
    assert_eq!(anchor(&crystal, "4"), anchor(&crystal, "2"));
    // The STM32's pins 19 and 21 are hidden and no_connect in KiCad, and a
    // sheet joins them all the same: they are drawn as any pin is.
    let mcu = symbol(&hardware("STM32G031K8Tx.kicad_sym"), None);
    assert!(mcu.text.iter().any(|t| t.text == "NC/PA9"));
    assert_ne!(anchor(&mcu, "19"), anchor(&mcu, "21"));
}

#[test]
fn each_kind_of_graphic_and_fill_is_drawn() {
    let draws = |s: &Symbol| {
        s.draw
            .iter()
            .map(|(d, _)| d.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let fills = |s: &Symbol| s.draw.iter().map(|(_, f)| f.clone()).collect::<Vec<_>>();
    // Arcs: the inductor's four humps.
    let l = symbol(&std_symbol("Device/L_Small.kicad_sym"), None);
    assert_eq!(draws(&l).matches(" A ").count(), 4, "{}", draws(&l));
    // A circle: the test point's, as two half arcs.
    let tp = symbol(&std_symbol("Connector/TestPoint_Small.kicad_sym"), None);
    assert_eq!(draws(&tp).matches(" A ").count(), 2, "{}", draws(&tp));
    // Rectangles filled with the drawing's surface (KiCad's background),
    // polylines filled in ink (outline), and an LED's light in its colour,
    // filled shapes first so the lines are drawn over them.
    let regulator = symbol(&hardware("LM317_SOT-223.kicad_sym"), None);
    assert_eq!(fills(&regulator)[0], "surface");
    let diodes = symbol(&hardware("BAT54S.kicad_sym"), None);
    assert!(fills(&diodes).contains(&"ink".to_owned()));
    let led = symbol(
        &std_symbol("Device/LED_Small_Filled.kicad_sym"),
        Some("LED_Small_Filled_Green"),
    );
    let colour = fills(&led)
        .into_iter()
        .find(|f| f.starts_with('#'))
        .expect("a colour fill");
    assert_eq!(colour.len(), 7);
    assert_eq!(fills(&led).last().unwrap(), "none");
    // A Bézier curve, body text at its justification, and the pin shapes:
    // a bubble for inverted, a wedge for clock.
    let scratch = Scratch::new("graphics");
    let text = library(
        "\t\t\t(bezier (pts (xy -2.54 0) (xy -1.27 2.54) (xy 1.27 2.54) (xy 2.54 0)) (stroke (width 0) (type default)) (fill (type none)))\n\
         \t\t\t(text \"~{RST}_{1}\" (at 0 1.27 0) (effects (font (size 1.27 1.27)) (justify left bottom)))\n\
         \t\t\t(text \"hidden\" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))\n\
         \t\t\t(pin input inverted (at -5.08 0 0) (length 2.54) (name \"A\") (number \"1\"))\n\
         \t\t\t(pin input clock (at 5.08 0 180) (length 2.54) (name \"CK\") (number \"2\"))"
    );
    let drawn = symbol(&scratch.write("X.kicad_sym", &text), None);
    let d = draws(&drawn);
    assert_eq!(d.matches(" C ").count(), 1, "{d}");
    // The bubble is a circle of two half arcs; the curve, the wedge and the
    // two pin lines are the rest.
    assert_eq!(d.matches(" A ").count(), 2, "{d}");
    let body = drawn
        .text
        .iter()
        .find(|t| t.kind == "text")
        .expect("the body's text");
    assert_eq!(
        (body.text.as_str(), body.bars.clone()),
        ("RST1", vec![[0, 3]])
    );
    assert_eq!(
        (body.align, body.valign, body.angle),
        ("start", "bottom", 0)
    );
    assert!(!drawn.text.iter().any(|t| t.text == "hidden"));
    let json = drawn.json("@x/X.kicad_sym");
    assert_eq!(json["id"], "kicad.X");
    assert_eq!(
        json["kicad"],
        serde_json::json!({"file": "@x/X.kicad_sym", "name": "X"})
    );
}

#[test]
fn a_file_of_several_symbols_needs_the_one_named() {
    let path = std_symbol("Device/LED_Small_Filled.kicad_sym");
    let error = read(&path, None).unwrap_err();
    assert!(error.message.starts_with("holds 10 symbols"), "{error}");
    assert!(
        error
            .message
            .contains("KicadSymbol(file, name = \"LED_Small_Filled\")"),
        "{error}"
    );
    let error = read(&path, Some("LED_Small_Filled_Mauve")).unwrap_err();
    assert!(
        error
            .message
            .contains("has no symbol \"LED_Small_Filled_Mauve\"; it has"),
        "{error}"
    );
}

#[test]
fn what_the_importer_cannot_draw_is_refused_on_its_line() {
    let units = "(kicad_symbol_lib (version 1) (generator \"test\")\n\t(symbol \"X\"\n\t\t(symbol \"X_1_1\" (pin passive line (at 0 0 0) (length 2.54) (name \"A\") (number \"1\")))\n\t\t(symbol \"X_2_1\" (pin passive line (at 0 2.54 0) (length 2.54) (name \"B\") (number \"2\")))\n\t)\n)\n";
    refuses(
        "units",
        units,
        None,
        "X has 2 units (1, 2); a Pathfinder symbol draws a part as one drawing",
        Some("(symbol \"X\""),
    );
    let power = "(kicad_symbol_lib (version 1) (generator \"test\")\n\t(symbol \"X\"\n\t\t(power)\n\t\t(symbol \"X_0_1\" (pin power_in line (at 0 0 90) (length 0) (name \"GND\") (number \"1\")))\n\t)\n)\n";
    refuses("power", power, None, "X is a power symbol", Some("(power)"));
    let hidden = library(&format!(
        "{}\n\t\t\t(pin power_in line (at 0 -5.08 90) (length 2.54) (hide yes) (name \"GND\") (number \"2\"))",
        pin("1", "A", "-5.08 0 0")
    ));
    refuses(
        "hidden",
        &hidden,
        None,
        "pin 2 (GND) is hidden and stands on no pin that is drawn",
        Some("(pin power_in"),
    );
    let twice = library(&format!(
        "{}\n{}",
        pin("1", "A", "-5.08 0 0"),
        pin("1", "B", "5.08 0 180")
    ));
    refuses(
        "twice",
        &twice,
        None,
        "two pins are numbered 1",
        Some("\"B\""),
    );
    refuses(
        "stacked",
        &library(&pin("[1-3]", "A", "-5.08 0 0")),
        None,
        "pin [1-3] stacks several pads on one pin",
        Some("(pin "),
    );
    refuses(
        "askew",
        &library(&pin("1", "A", "-5.08 0 45")),
        None,
        "pin 1 points at 45 degrees",
        Some("(at -5.08 0 45)"),
    );
    let shape = library(
        "\t\t\t(pin passive non_logic (at -5.08 0 0) (length 2.54) (name \"A\") (number \"1\"))",
    );
    refuses(
        "shape",
        &shape,
        None,
        "pin 1 is drawn non_logic",
        Some("(pin "),
    );
    let dashed = library(&format!(
        "\t\t\t(polyline (pts (xy 0 0) (xy 1 1)) (stroke (width 0) (type dash)) (fill (type none)))\n{}",
        pin("1", "A", "-5.08 0 0")
    ));
    refuses(
        "dashed",
        &dashed,
        None,
        "a dash stroke; a symbol's lines are solid",
        Some("(polyline"),
    );
    let text_box = library("\t\t\t(text_box \"note\" (at 0 0 0) (size 5 2))");
    refuses("text-box", &text_box, None, "a text box", Some("(text_box"));
    let tilted = library("\t\t\t(text \"T\" (at 0 0 45) (effects (font (size 1.27 1.27))))");
    refuses(
        "tilted",
        &tilted,
        None,
        "text at 45 degrees",
        Some("(at 0 0 45)"),
    );
    let image = library("\t\t\t(image (at 0 0) (data \"\"))");
    refuses(
        "image",
        &image,
        None,
        "a graphic (image ...) the importer does not know",
        Some("(image"),
    );
    let fill =
        library("\t\t\t(rectangle (start 0 0) (end 1 1) (stroke (width 0)) (fill (type hatch)))");
    refuses(
        "fill",
        &fill,
        None,
        "a fill of type hatch",
        Some("(rectangle"),
    );
    let orphan =
        "(kicad_symbol_lib (version 1) (generator \"test\")\n\t(symbol \"X\" (extends \"Y\"))\n)\n";
    refuses(
        "orphan",
        orphan,
        None,
        "extends \"Y\", which is neither in this file nor in Y.kicad_sym beside it",
        Some("(extends"),
    );
    let looped = "(kicad_symbol_lib (version 1) (generator \"test\")\n\t(symbol \"X\" (extends \"Y\"))\n\t(symbol \"Y\" (extends \"X\"))\n)\n";
    refuses(
        "loop",
        looped,
        Some("X"),
        "8 symbols deep; is it a loop?",
        None,
    );
    refuses(
        "none",
        &library(""),
        None,
        "X has no pins",
        Some("(symbol \"X\""),
    );
    refuses(
        "other",
        "(kicad_pcb (version 1))\n",
        None,
        "is not a KiCad symbol library",
        None,
    );
}

#[test]
fn an_error_in_a_file_a_symbol_extends_names_that_file() {
    let scratch = Scratch::new("extends");
    scratch.write(
        "Y.kicad_sym",
        &library(&pin("[1-2]", "A", "-5.08 0 0")).replace("\"X", "\"Y"),
    );
    let path = scratch.write(
        "X.kicad_sym",
        "(kicad_symbol_lib (version 1) (generator \"test\")\n\t(symbol \"X\" (extends \"Y\"))\n)\n",
    );
    let error = read(&path, None).unwrap_err();
    assert_eq!(error.line, 0);
    assert!(
        error
            .message
            .starts_with("Y.kicad_sym, which it extends: line 6: pin [1-2] stacks"),
        "{error}"
    );
}

const TYPE: &str = r#"
load("@pf/components.star", "ComponentType")
load("@pf/board.star", "KicadSymbol")
"#;

#[test]
fn a_type_and_its_kicad_symbol_agree_on_every_pin() {
    // A type with a pin the symbol has no pin for.
    let error = evaluate_source(
        "plant.star",
        &format!(
            "{TYPE}T = ComponentType(\"t.T\", pins = {{\"a\": \"1\", \"b\": \"2\", \"c\": \"3\"}},\n    symbol = KicadSymbol(\"@pf/symbols/Device/R_Small.kicad_sym\"))\n"
        ),
    )
    .unwrap_err();
    let message = &error.diagnostic.message;
    assert!(message.contains("t.T: symbol R_Small in @pf/symbols/Device/R_Small.kicad_sym has no pin for its pin 3 (c)"), "{message}");
    // A symbol with a pin the type has no pin for.
    let error = evaluate_source(
        "plant.star",
        &format!(
            "{TYPE}T = ComponentType(\"t.T\", pins = {{\"a\": \"1\"}},\n    symbol = KicadSymbol(\"@pf/symbols/Device/R_Small.kicad_sym\"))\n"
        ),
    )
    .unwrap_err();
    let message = &error.diagnostic.message;
    assert!(message.contains("symbol R_Small in @pf/symbols/Device/R_Small.kicad_sym has pin 2, which the type has no pin for"), "{message}");
    // A file the importer refuses stops the build at the line naming it,
    // with the file and its own line.
    let error = evaluate_source(
        "plant.star",
        &format!("{TYPE}\n\nS = KicadSymbol(\"@pf/symbols/Device/LED_Small_Filled.kicad_sym\")\n"),
    )
    .unwrap_err();
    assert!(
        error
            .diagnostic
            .message
            .contains("@pf/symbols/Device/LED_Small_Filled.kicad_sym: holds 10 symbols"),
        "{error}"
    );
    assert!(
        error.diagnostic.at.contains(":6:"),
        "{}",
        error.diagnostic.at
    );
    // A file that is not a symbol file is not read.
    let error = evaluate_source(
        "plant.star",
        &format!("{TYPE}S = KicadSymbol(\"@pf/board.star\")\n"),
    )
    .unwrap_err();
    assert!(
        error
            .diagnostic
            .message
            .contains("a KiCad symbol is a .kicad_sym file"),
        "{error}"
    );
}

#[test]
fn every_generic_of_a_board_binds_each_of_its_pins_to_a_kicad_symbol() {
    // One of each generic of @pf/board.star, every variant that takes a
    // symbol of its own; a type whose symbol misses a pin would fail here.
    let source = r#"
load("@pf/board.star", "Resistor", "Capacitor", "Inductor", "FerriteBead", "Led", "Rectifier",
     "Zener", "Tvs", "BidirectionalTvs", "Crystal", "CrystalGnd", "TestPoint", "MountingHole",
     "PinHeader", "RoundPad", "SCHOTTKY", "RED", "SOD_123", "CHIP_0603", "CHIP_1210", "XTAL_3215_2PIN",
     "XTAL_3225_4PIN", "M3")
Resistor("R1", value = kohm(1), package = CHIP_0603)
Capacitor("C1", value = nF(100), voltage = V(16), package = CHIP_0603)
Inductor("L1", value = uH(10), package = CHIP_1210)
FerriteBead("FB1", value = ohm(600), package = CHIP_0603)
Led("D1", color = RED, package = CHIP_0603)
Rectifier("D2", package = SOD_123, reverse_voltage = V(40))
Rectifier("D3", package = SOD_123, technology = SCHOTTKY, reverse_voltage = V(40))
Zener("D4", package = SOD_123, zener_voltage = V(5.1))
Tvs("D5", reverse_standoff_voltage = V(24))
BidirectionalTvs("D6", reverse_standoff_voltage = V(12))
Crystal("Y1", frequency = kHz(32.768), package = XTAL_3215_2PIN)
CrystalGnd("Y2", frequency = MHz(16), package = XTAL_3225_4PIN)
TestPoint("TP1", shape = RoundPad(mm(1)))
MountingHole("H1", thread = M3)
PinHeader("J1", pins = 4)
PinHeader("J2", pins = 10, rows = 2)
"#;
    let built = match evaluate_source("plant.star", source) {
        Ok(built) => built,
        Err(error) => panic!("{error}"),
    };
    for instance in built.instances.iter().filter(|i| i.path != built.root) {
        let ty = &built.types[instance.ty.as_deref().unwrap()];
        let shown = instance.aspects["presentation"]["symbol"]["default"]["name"]
            .as_str()
            .unwrap();
        let drawing = &ty["symbols"][shown];
        assert!(
            drawing["kicad"]["file"]
                .as_str()
                .unwrap()
                .starts_with("@pf/symbols/"),
            "{}: {drawing}",
            instance.path
        );
        let anchors = drawing["anchors"].as_object().unwrap();
        for port in built.ports.iter().filter(|p| p.instance == instance.path) {
            assert!(
                anchors.contains_key(&port.name),
                "{}: no anchor for pin {}",
                instance.path,
                port.name
            );
        }
    }
    let shown = |path: &str| {
        let instance = built
            .instances
            .iter()
            .find(|i| i.path.ends_with(path))
            .unwrap();
        instance.aspects["presentation"]["symbol"]["default"]["name"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(shown("/D1"), "kicad.LED_Small_Filled_Red");
    assert_eq!(shown("/D2"), "kicad.D_Small");
    assert_eq!(shown("/D3"), "kicad.D_Schottky_Small");
    assert_eq!(shown("/D6"), "kicad.D_TVS_Small");
    assert_eq!(shown("/Y2"), "kicad.Crystal_GND24_Small");
    assert_eq!(shown("/J2"), "kicad.Conn_02x10_Odd_Even");
}
