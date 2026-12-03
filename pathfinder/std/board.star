"""Printed circuit boards: what a board sheet and a board parts library call.

A board is a module whose sheet says `Board(layers = ...)`. Every part on
it states how it is made on a board, its `footprint` aspect, one of two ways:

- a KiCad footprint file, `ComponentType(..., footprint = Footprint(...))`,
  whose pads are the markings of the type's pins: `pins = {"vcc": "8"}` puts
  parameter `vcc` on pad 8;
- a module of Diode's Zener standard library that makes the part,
  `Generic(...)`. The generic parts below are such, one for each generic of
  `@stdlib/generics`, with its parameters.

A generic part's values are values, as everywhere else on a sheet. A
quantity is written in the unit an engineer says it in, `kohm(14.7)`,
`nF(100)`, `V(16)`, `MHz(16)`, and a tolerance is a value of its own,
`percent(1)`; a quantity of the wrong kind stops the build at the line. A
choice is a name this file exports: a chip size, `CHIP_0603`, a
dielectric, `X7R`, a diode's package, `DO_214AA`, a colour of light,
`GREEN`; one it does not export is a name Starlark does not know. A test
point says what it is, `RoundPad(mm(1.5))`. A manufacturer's part is a
type of a library, made with `Bought`, and a sheet calls it by its part
number: `SMBJ36A("D1", a = gnd, k = bus)`.

A part states its schematic symbol as it states its footprint, as a file:
`KicadSymbol(...)`, a KiCad symbol whose pin numbers are its pins'
markings. Each generic part below takes the symbol Zener's generic takes
for the same values, from the files of KiCad's library under
`@pf/symbols/` (`LICENSE` there), so the schematic here and the one
`pcb` makes draw a part alike.

`pf zen <sheet>` writes the board as a Zener package beside the sheet and
turns each value into the text Zener takes (`"14.7kOhm 1%"`, `"0603"`,
`"Pad_D1.5mm"`); `pcb layout` makes the KiCad board from it.

```python
r1 = Resistor("R1", value = kohm(14.7), tolerance = percent(1), p1 = ilim, p2 = gnd)
c1 = Capacitor("C1", value = nF(100), package = CHIP_0805, voltage = V(100), dielectric = X7R, p1 = vs, p2 = gnd)
tp1 = TestPoint("TP1", shape = RoundPad(mm(1.5)), p1 = bus)
```
"""
load("@pf/components.star", "Attribute", "Choice", "ComponentType", "Pin")
load("@pf/drawing.star", "symbol", "symbol_by")

def Footprint(file):
    """A KiCad footprint file a part type is made with on a board.

    Named as `load()` names a file, from the file that states it, and
    checked to exist there. The footprint's pads are the markings of the
    type's pins, and a pin with no pad of its marking stops `pf zen` at
    that part. Diode's footprints carry their STEP model inside them; a
    footprint that does too gives a board build its 3D scene.

    Args:
      file: the `.kicad_mod` file: relative to the file that states it,
        `//...` from the root sheet's directory, or `@library/...`.

    Examples:

    ```python
    Thvd1450 = ComponentType("hardware.THVD1450",
        pins = {"r": "1", "re": "2", "de": "3", "d": "4", "gnd": "5", "a": "6", "b": "7", "vcc": "8"},
        part = Part(kind = "RS-485 transceiver", manufacturer = "Texas Instruments", mpn = "THVD1450DR"),
        footprint = Footprint("footprints/SOIC-8_3.9x4.9mm_P1.27mm.kicad_mod"))
    ```
    """
    if type(file) != "string" or not file.endswith(".kicad_mod"):
        fail("a footprint is a KiCad footprint file, .kicad_mod; got %r" % (file,))
    return {"pf": "footprint", "file": File(file)}

def KicadSymbol(file, name = None):
    """A KiCad symbol a part type is drawn with on a schematic.

    Named as `load()` names a file, from the file that states it, and read
    into a drawing when it is stated: its graphics, an anchor where each pin
    ends named by the pin's number, and each pin's name and number where
    KiCad writes them. The numbers are the markings of the type's pins, so
    a type has a pin for each pin of its symbol and the symbol one for each
    of the type's, or the type stops the build. A two-pin symbol drawn
    upright is laid along its wire, pin 1 at the left. What the symbol has
    that cannot be drawn (several units, a hidden pin, a power symbol) stops
    the build at this line, with where it is in the file. `pf zen` gives
    the part the same file, so `pcb` and KiCad draw it alike.

    Args:
      file: the `.kicad_sym` file: relative to the file that states it,
        `//...` from the root sheet's directory, or `@library/...`.
      name: the symbol in the file, where it holds more than one.

    Examples:

    ```python
    Thvd1450 = ComponentType("hardware.THVD1450",
        pins = {"r": "1", "re_n": "2", "de": "3", "d": "4", "gnd": "5", "a": "6", "b": "7", "vcc": "8"},
        footprint = Footprint("footprints/SOIC-8_3.9x4.9mm_P1.27mm.kicad_mod"),
        symbol = KicadSymbol("symbols/THVD1450DR.kicad_sym"))
    ```
    """
    if type(file) != "string" or not file.endswith(".kicad_sym"):
        fail("a KiCad symbol is a .kicad_sym file; got %r" % (file,))
    read = kicad_symbol(file, name = name)
    return symbol(read["id"], size = (read["width"], read["height"]), draw = read["draw"],
        anchors = read["anchors"], text = read["text"], labels = False, kicad = read["kicad"],
        doc = read.get("doc"))

# The symbols of KiCad's library that Zener's generics draw with, read once.
_DEVICE = "@pf/symbols/Device/"

def _is_choice(value):
    return type(value) == "dict" and value.get("pf") == "choice"

def _is_quantity(value):
    return hasattr(value, "unit") and hasattr(value, "value")

def Generic(module, pins, configs = [], args = {}, nets = {}, tolerances = {}):
    """A part a Zener module makes, instead of a footprint file: the module
    chooses the footprint from what it is given.

    Each instance of the type becomes one call of the module, named after
    the instance, with its arguments and its io bound to the board's nets.
    The generic parts of this file are made so; a library uses it for any
    other module of Zener's standard library. Arguments are values: `pf zen`
    writes each as Zener takes it.

    Args:
      module: the module, as Zener loads it: `@stdlib/generics/Resistor.zen`.
      pins: the module's io on each pin of the type, by the pin's marking,
        which is the pad it is: `{"1": "P1", "2": "P2"}`. Every pin of the
        type is on one io; two pins on one io must be on one net.
      configs: the type's attributes passed to the module, each when the
        instance has a value for it: a list passes each under its own name,
        a dictionary from an attribute to the module's argument gives it the
        module's name, `{"thread": "diameter"}`.
      args: arguments every instance passes, `{"direction": "Bidirectional"}`:
        a string, a number, a bool, a quantity or a choice.
      nets: the Zener net type an io takes where it is not `Net`,
        `{"A": "Ground"}`; the board's net is cast to it where it is passed.
      tolerances: an argument Zener takes a tolerance in, by the attribute
        that is its tolerance: `{"value": "tolerance"}` writes
        `value="14.7kOhm 1%"` from `value = kohm(14.7), tolerance = percent(1)`.

    Examples:

    ```python
    Thermistor = ComponentType("hardware.Thermistor", pins = {"p1": "1", "p2": "2"},
        attributes = {"value": Attribute(ohm, required = True)},
        footprint = Generic("@stdlib/generics/Thermistor.zen", pins = {"1": "P1", "2": "P2"},
            configs = ["value"], args = {"package": CHIP_0603}))
    ```
    """
    if type(module) != "string" or not module.endswith(".zen"):
        fail("Generic takes a Zener module, a .zen file such as \"@stdlib/generics/Resistor.zen\"; got %r" % (module,))
    if type(pins) != "dict" or not pins or not all([type(k) == "string" and type(v) == "string" and v for k, v in pins.items()]):
        fail("Generic pins maps each pin's marking to the name of the module's io on it")
    if type(configs) == "list":
        configs = {name: name for name in configs}
    if type(configs) != "dict" or not all([type(k) == "string" and type(v) == "string" for k, v in configs.items()]):
        fail("Generic configs lists the attributes passed to the module, or maps each to the module's argument")
    if type(args) != "dict" or not all([type(v) in ["string", "int", "float", "bool"] or _is_quantity(v) or _is_choice(v)
                                        for v in args.values()]):
        fail("Generic args maps a module argument to a string, a number, a bool, a quantity or a choice")
    if type(nets) != "dict" or not all([io in pins.values() and type(t) == "string" for io, t in nets.items()]):
        fail("Generic nets maps an io the pins name to its Zener net type, such as \"Ground\"")
    if type(tolerances) != "dict" or not all([argument in configs.values() and type(t) == "string"
                                              for argument, t in tolerances.items()]):
        fail("Generic tolerances maps an argument the configs pass to the attribute that is its tolerance")
    args = {key: value["text"] if _is_choice(value) else value for key, value in args.items()}
    return {"pf": "footprint", "configs": dict(configs), "tolerances": dict(tolerances),
            "generic": {"module": module, "pins": dict(pins), "args": args} | ({"nets": dict(nets)} if nets else {})}

# --- Choices ---------------------------------------------------------------
# What a generic part takes where Zener offers a list. Each is a name, so a
# sheet passes `package = CHIP_0603`, and one this file does not export is a
# name Starlark does not know. A chip size is named by its imperial code, as
# the industry calls it; its metric size is in its doc.

"""The 01005 chip size, 0.4 x 0.2 mm."""
CHIP_01005 = Choice("chip size", "01005")
"""The 0201 chip size, 0.6 x 0.3 mm."""
CHIP_0201 = Choice("chip size", "0201")
"""The 0402 chip size, 1.0 x 0.5 mm."""
CHIP_0402 = Choice("chip size", "0402")
"""The 0603 chip size, 1.6 x 0.8 mm."""
CHIP_0603 = Choice("chip size", "0603")
"""The 0805 chip size, 2.0 x 1.25 mm."""
CHIP_0805 = Choice("chip size", "0805")
"""The 1206 chip size, 3.2 x 1.6 mm."""
CHIP_1206 = Choice("chip size", "1206")
"""The 1210 chip size, 3.2 x 2.5 mm."""
CHIP_1210 = Choice("chip size", "1210")
"""The 1812 chip size, 4.5 x 3.2 mm."""
CHIP_1812 = Choice("chip size", "1812")
"""The 1825 chip size, 4.5 x 6.4 mm."""
CHIP_1825 = Choice("chip size", "1825")
"""The 2010 chip size, 5.0 x 2.5 mm."""
CHIP_2010 = Choice("chip size", "2010")
"""The 2220 chip size, 5.7 x 5.0 mm."""
CHIP_2220 = Choice("chip size", "2220")
"""The 2225 chip size, 5.7 x 6.4 mm."""
CHIP_2225 = Choice("chip size", "2225")
"""The 2512 chip size, 6.4 x 3.2 mm."""
CHIP_2512 = Choice("chip size", "2512")
"""The 3640 chip size, 9.1 x 10.2 mm."""
CHIP_3640 = Choice("chip size", "3640")

"""A ceramic capacitor's dielectric. Class 1, stable over temperature: C0G."""
C0G = Choice("dielectric", "C0G")
"""A ceramic capacitor's dielectric. Class 1, stable over temperature: NP0, the same as C0G by another name."""
NP0 = Choice("dielectric", "NP0")
"""A ceramic capacitor's dielectric. Class 2: -55 to 85 °C, ±15 %."""
X5R = Choice("dielectric", "X5R")
"""A ceramic capacitor's dielectric. Class 2: -55 to 125 °C, ±15 %."""
X7R = Choice("dielectric", "X7R")
"""A ceramic capacitor's dielectric. Class 2: -55 to 125 °C, ±22 %."""
X7S = Choice("dielectric", "X7S")
"""A ceramic capacitor's dielectric. Class 2: -55 to 125 °C, +22 % to -33 %."""
X7T = Choice("dielectric", "X7T")
"""A ceramic capacitor's dielectric. Class 2: -30 to 85 °C, +22 % to -82 %."""
Y5V = Choice("dielectric", "Y5V")
"""A ceramic capacitor's dielectric. Class 2: 10 to 85 °C, +22 % to -56 %."""
Z5U = Choice("dielectric", "Z5U")

"""A diode package, DO-219AB, also called SMF."""
DO_219AB = Choice("diode package", "DO-219AB")
"""A diode package, DO-214AC, also called SMA."""
DO_214AC = Choice("diode package", "DO-214AC")
"""A diode package, DO-214AA, also called SMB."""
DO_214AA = Choice("diode package", "DO-214AA")
"""A diode package, DO-214AB, also called SMC."""
DO_214AB = Choice("diode package", "DO-214AB")
"""A diode package, SOD-123FL."""
SOD_123FL = Choice("diode package", "SOD-123FL")
"""A diode package, SOD-123."""
SOD_123 = Choice("diode package", "SOD-123")
"""A diode package, SOD-323."""
SOD_323 = Choice("diode package", "SOD-323")
"""A diode package, SOD-523."""
SOD_523 = Choice("diode package", "SOD-523")
"""A diode package, SOD-882."""
SOD_882 = Choice("diode package", "SOD-882")

"""A diode's junction: silicon PN."""
PN = Choice("junction", "PN")
"""A diode's junction: Schottky, a metal and semiconductor, with a low forward drop."""
SCHOTTKY = Choice("junction", "Schottky")

"""The colour of an LED's light: red."""
RED = Choice("colour of light", "red")
"""The colour of an LED's light: green."""
GREEN = Choice("colour of light", "green")
"""The colour of an LED's light: blue."""
BLUE = Choice("colour of light", "blue")
"""The colour of an LED's light: yellow."""
YELLOW = Choice("colour of light", "yellow")
"""The colour of an LED's light: yellow-green."""
YELLOW_GREEN = Choice("colour of light", "yellow-green")
"""The colour of an LED's light: white."""
WHITE = Choice("colour of light", "white")
"""The colour of an LED's light: amber."""
AMBER = Choice("colour of light", "amber")
"""The colour of an LED's light: orange."""
ORANGE = Choice("colour of light", "orange")
"""The colour of an LED's light: pink."""
PINK = Choice("colour of light", "pink")
"""The colour of an LED's light: ultraviolet."""
UV = Choice("colour of light", "uv")

"""A crystal's package, 2.0 x 1.2 mm, with 2 pads."""
XTAL_2012_2PIN = Choice("crystal package", "2012_2Pin")
"""A crystal's package, 3.2 x 1.5 mm, with 2 pads."""
XTAL_3215_2PIN = Choice("crystal package", "3215_2Pin")
"""A crystal's package, 5.0 x 3.2 mm, with 2 pads."""
XTAL_5032_2PIN = Choice("crystal package", "5032_2Pin")
"""A crystal's package, 6.0 x 3.5 mm, with 2 pads."""
XTAL_0603_2PIN = Choice("crystal package", "0603_2Pin")
"""A crystal's package, 3.2 x 2.5 mm, with 4 pads."""
XTAL_3225_4PIN = Choice("crystal package", "3225_4Pin")
"""A crystal's package, 2.5 x 2.0 mm, with 4 pads."""
XTAL_2520_4PIN = Choice("crystal package", "2520_4Pin")
"""A crystal's package, 2.0 x 1.6 mm, with 4 pads."""
XTAL_2016_4PIN = Choice("crystal package", "2016_4Pin")
"""A crystal's package, 1.2 x 1.0 mm, with 4 pads."""
XTAL_1210_4PIN = Choice("crystal package", "1210_4Pin")
"""A crystal's package, 6.0 x 3.5 mm, with 4 pads."""
XTAL_0603_4PIN = Choice("crystal package", "0603_4Pin")

"""Mounted on the surface."""
SMD = Choice("mount", "SMD")
"""Mounted through the board."""
THT = Choice("mount", "THT")
"""A pin header standing up from the board."""
VERTICAL = Choice("orientation", "Vertical")
"""A pin header lying along the board, its pins bent at a right angle."""
HORIZONTAL = Choice("orientation", "Horizontal")
"""A pin header with pins."""
MALE = Choice("gender", "Male")
"""A pin header that is a socket."""
FEMALE = Choice("gender", "Female")

"""An M2 screw, for a mounting hole."""
M2 = Choice("thread", "M2")
"""An M2.5 screw, for a mounting hole."""
M2_5 = Choice("thread", "M2.5")
"""An M3 screw, for a mounting hole."""
M3 = Choice("thread", "M3")
"""An M4 screw, for a mounting hole."""
M4 = Choice("thread", "M4")
"""An M5 screw, for a mounting hole."""
M5 = Choice("thread", "M5")
"""An M6 screw, for a mounting hole."""
M6 = Choice("thread", "M6")
"""An M8 screw, for a mounting hole."""
M8 = Choice("thread", "M8")
"""A countersunk screw head, DIN 965: a mounting hole's pad clears it."""
DIN965 = Choice("screw head", "DIN965")
"""A cheese-head screw, ISO 14580: a mounting hole's pad clears it."""
ISO14580 = Choice("screw head", "ISO14580")
"""A mounting hole plated through, with a pad on both sides."""
TOP_BOTTOM = Choice("plating", "TopBottom")
"""A mounting hole with a pad on the top side only."""
TOP_ONLY = Choice("plating", "TopOnly")
"""A mounting hole whose pads are joined by a ring of vias."""
VIA = Choice("plating", "Via")
"""A test loop with a bead on it."""
BEADED = Choice("loop finish", "beaded")
"""A test loop that stands low on the board."""
LOW_PROFILE = Choice("loop finish", "low profile")

# --- Test point shapes -----------------------------------------------------
# What Zener's TestPoint offers, as values: each size in millimetres, and
# the drill each pad through the board takes.
_PADS = [1.0, 1.5, 2.0, 2.5, 3.0, 4.0]
_PAD_DRILLS = {1.0: 0.5, 1.5: 0.7, 2.0: 1.0, 2.5: 1.2, 3.0: 1.5, 4.0: 2.0}
_LOOPS = [(1.8, 1.0, "beaded"), (2.5, 1.0, "low profile"), (2.5, 1.0, None), (2.5, 1.85, None), (2.54, 1.5, "beaded"),
          (2.6, 0.9, "beaded"), (2.6, 1.4, "beaded"), (2.6, 1.6, "beaded"), (3.5, 0.9, "beaded"),
          (3.5, 1.4, "beaded"), (3.8, 2.0, None), (3.8, 2.5, None), (3.8, 2.8, None)]
_BRIDGES = [(2.0, 0.7), (2.54, 0.7), (2.54, 1.0), (2.54, 1.3), (3.81, 1.3), (5.08, 0.7), (5.08, 1.3),
            (6.35, 1.3), (7.62, 1.3)]
_PLATED_HOLES = [2.0, 3.0, 4.0, 5.0]

def _mm(value, what, shape):
    if not _is_quantity(value) or value.unit != "mm":
        fail("%s: the %s is a length in mm, mm(1.5); got %r" % (shape, what, value))
    return value.value

def _sizes(sizes):
    return ", ".join([str(size) for size in sizes]) + " mm"

def RoundPad(diameter, drill = None):
    """A test point that is a round pad of copper: on the surface, or
    through the board where it has a drill.

    Zener offers pads of 1, 1.5, 2, 2.5, 3 and 4 mm; through the board,
    each with one drill, 0.5, 0.7, 1, 1.2, 1.5 and 2 mm.

    Args:
      diameter: the pad's diameter, `mm(1.5)`.
      drill: the hole's diameter, `mm(0.7)`, for a pad through the board.

    Examples:

    ```python
    tp1 = TestPoint("TP1", shape = RoundPad(mm(1.5)), p1 = bus)
    ```
    """
    return _pad("round pad", "diameter", diameter, drill)

def SquarePad(side, drill = None):
    """A test point that is a square pad of copper: on the surface, or
    through the board where it has a drill.

    Zener offers sides of 1, 1.5, 2, 2.5, 3 and 4 mm; through the board,
    each with one drill, 0.5, 0.7, 1, 1.2, 1.5 and 2 mm.

    Args:
      side: the pad's side, `mm(2)`.
      drill: the hole's diameter, `mm(1)`, for a pad through the board.

    Examples:

    ```python
    tp1 = TestPoint("TP1", shape = SquarePad(mm(2), drill = mm(1)), p1 = gnd)
    ```
    """
    return _pad("square pad", "side", side, drill)

def _pad(shape, what, size, drill):
    across = _mm(size, what, shape)
    if across not in _PADS:
        fail("%s: Zener offers a %s of %s; got %s" % (shape, what, _sizes(_PADS), size.value))
    record = {"shape": shape, what: size}
    if drill != None:
        hole = _mm(drill, "drill", shape)
        if hole != _PAD_DRILLS[across]:
            fail("%s: a %s mm pad through the board has a %s mm drill; got %s" % (shape, across, _PAD_DRILLS[across], hole))
        record["drill"] = drill
    return record

def Loop(diameter, drill, finish = None):
    """A test point that is a wire loop through the board, to hook a probe
    on.

    Zener offers 1.8 mm on a 1 mm drill, beaded; 2.5 mm on 1 mm, plain or
    low profile, and on 1.85 mm; 2.54 mm on 1.5 mm, beaded; 2.6 mm on 0.9,
    1.4 and 1.6 mm, beaded; 3.5 mm on 0.9 and 1.4 mm, beaded; and 3.8 mm on
    2, 2.5 and 2.8 mm.

    Args:
      diameter: the loop's diameter, `mm(2.5)`.
      drill: the holes' diameter, `mm(1)`.
      finish: `BEADED` or `LOW_PROFILE`; a plain loop when not given.

    Examples:

    ```python
    tp1 = TestPoint("TP1", shape = Loop(mm(2.5), drill = mm(1)), p1 = gnd)
    ```
    """
    across, hole = _mm(diameter, "diameter", "loop"), _mm(drill, "drill", "loop")
    if finish != None and finish not in [BEADED, LOW_PROFILE]:
        fail("loop: the finish is BEADED or LOW_PROFILE; got %r" % (finish,))
    style = finish["text"] if finish != None else None
    if (across, hole, style) not in _LOOPS:
        fail("loop: Zener offers no %s mm loop on a %s mm drill%s" % (across, hole, ", " + style if style else ""))
    return {"shape": "loop", "diameter": diameter, "drill": drill} | ({"finish": style} if style else {})

def Bridge(pitch, drill):
    """A test point that is a wire bridge over the board between two holes,
    to hook a probe on.

    Zener offers a pitch of 2 mm on a 0.7 mm drill; 2.54 mm on 0.7, 1 and
    1.3 mm; 3.81 mm on 1.3 mm; 5.08 mm on 0.7 and 1.3 mm; and 6.35 and
    7.62 mm on 1.3 mm.

    Args:
      pitch: the distance between its holes, `mm(2.54)`.
      drill: the holes' diameter, `mm(1)`.

    Examples:

    ```python
    tp1 = TestPoint("TP1", shape = Bridge(mm(2.54), drill = mm(1)), p1 = gnd)
    ```
    """
    apart, hole = _mm(pitch, "pitch", "bridge"), _mm(drill, "drill", "bridge")
    if (apart, hole) not in _BRIDGES:
        fail("bridge: Zener offers no %s mm bridge on a %s mm drill" % (apart, hole))
    return {"shape": "bridge", "pitch": pitch, "drill": drill}

def PlatedHole(diameter):
    """A test point that is a plated hole, for a probe's tip or a wire.

    Zener offers 2, 3, 4 and 5 mm.

    Args:
      diameter: the hole's diameter, `mm(3)`.

    Examples:

    ```python
    tp1 = TestPoint("TP1", shape = PlatedHole(mm(3)), p1 = gnd)
    ```
    """
    if _mm(diameter, "diameter", "plated hole") not in _PLATED_HOLES:
        fail("plated hole: Zener offers %s; got %s" % (_sizes(_PLATED_HOLES), diameter.value))
    return {"shape": "plated hole", "diameter": diameter}

# --- Generic parts -----------------------------------------------------------

def _choice(doc, allowed, default = None, required = False):
    return Attribute(Choice, required = required, default = default, allowed = allowed, doc = doc)

def _quantity(unit, doc, required = False):
    return Attribute(unit, required = required, doc = doc)

# What every generic that a manufacturer's part can be chosen for takes; Zener
# names the part from them when both are given. A sheet does not give them:
# `Bought` does, for a library's type of one part.
_SOURCED = {
    "mpn": Attribute(str, doc = "the manufacturer's part number"),
    "manufacturer": Attribute(str, doc = "who makes it"),
}

# The fields a bill groups a generic part by, from its attributes.
_BILLED = {"value": "value", "tolerance": "tolerance", "package": "package", "mpn": "mpn", "manufacturer": "manufacturer"}

_TOLERANCE = _quantity(percent, "the tolerance of its value")

_CHIP = [CHIP_0201, CHIP_0402, CHIP_0603, CHIP_0805, CHIP_1206, CHIP_1210, CHIP_2010, CHIP_2512]

# Each generic part's definition, kept beside its type so that `Bought`
# makes a manufacturer's part of it.
_GENERICS = []

def _generic(type_name, pins, attributes, module, io, configs, symbol, shown, part = None, billed = {}, args = {},
             nets = {}, tolerances = {}, doc = None):
    billed = {field: name for field, name in billed.items() if name in attributes}
    spec = {"name": type_name, "pins": pins, "attributes": attributes, "part": part, "billed": billed,
            "module": module, "io": io, "configs": configs, "args": args, "nets": nets, "tolerances": tolerances,
            "symbol": symbol, "shown": shown}
    made = ComponentType(type_name, pins = pins, attributes = attributes, part = part, part_attributes = billed,
        footprint = Generic(module, pins = io, configs = configs, args = args, nets = nets, tolerances = tolerances),
        symbol = symbol, shown = shown, doc = doc)
    _GENERICS.append((made, spec))
    return made

"""A chip resistor, Zener's `@stdlib/generics/Resistor.zen`.

Args:
  name: its name on the board, `R1`.
  value: the resistance, `kohm(14.7)`, `ohm(120)`.
  tolerance: the tolerance of its value, `percent(1)`.
  package: the chip size, `CHIP_0201` to `CHIP_2512`; `CHIP_0603` when
    not given.
  voltage: the maximum operating voltage, `V(50)`.
  power: the maximum power it dissipates, `mW(125)`.
  p1: pin 1.
  p2: pin 2.

Examples:

```python
r1 = Resistor("R1", value = kohm(10), tolerance = percent(1), package = CHIP_0603, p1 = vcc, p2 = sense)
```
"""
Resistor = _generic("pf.Resistor",
    pins = {"p1": "1", "p2": "2"},
    attributes = {
        "value": _quantity(ohm, "the resistance", required = True),
        "tolerance": _TOLERANCE,
        "package": _choice("the chip size", _CHIP, default = CHIP_0603),
        "voltage": _quantity(V, "the maximum operating voltage"),
        "power": _quantity(W, "the maximum power it dissipates"),
    } | _SOURCED,
    part = Part(kind = "resistor"), billed = _BILLED,
    symbol = KicadSymbol(_DEVICE + "R_Small.kicad_sym"), shown = ["value", "tolerance"],
    module = "@stdlib/generics/Resistor.zen", io = {"1": "P1", "2": "P2"},
    configs = ["value", "package", "voltage", "power", "mpn", "manufacturer"], tolerances = {"value": "tolerance"},
    doc = "A chip resistor, made by Zener's generic Resistor.")

"""A ceramic chip capacitor, Zener's `@stdlib/generics/Capacitor.zen`.

Args:
  name: its name on the board, `C1`.
  value: the capacitance, `nF(100)`, `uF(2.2)`.
  tolerance: the tolerance of its value, `percent(10)`.
  package: the chip size, `CHIP_01005` to `CHIP_3640`; `CHIP_0603` when
    not given.
  voltage: the rated voltage, `V(16)`; Zener derives one from the nets
    when they state theirs.
  dielectric: `C0G`, `NP0`, `X5R`, `X7R`, `X7S`, `X7T`, `Y5V` or `Z5U`.
  esr: the equivalent series resistance, `mohm(10)`.
  p1: pin 1.
  p2: pin 2.

Examples:

```python
c1 = Capacitor("C1", value = nF(100), package = CHIP_0402, voltage = V(16), dielectric = X7R, p1 = vcc, p2 = gnd)
```
"""
Capacitor = _generic("pf.Capacitor",
    pins = {"p1": "1", "p2": "2"},
    attributes = {
        "value": _quantity(nF, "the capacitance", required = True),
        "tolerance": _TOLERANCE,
        "package": _choice("the chip size", [CHIP_01005, CHIP_0201, CHIP_0402, CHIP_0603, CHIP_0805, CHIP_1206,
            CHIP_1210, CHIP_1812, CHIP_1825, CHIP_2220, CHIP_2225, CHIP_3640], default = CHIP_0603),
        "voltage": _quantity(V, "the rated voltage"),
        "dielectric": _choice("the dielectric", [C0G, NP0, X5R, X7R, X7S, X7T, Y5V, Z5U]),
        "esr": _quantity(ohm, "the equivalent series resistance"),
    } | _SOURCED,
    part = Part(kind = "capacitor"), billed = _BILLED | {"voltage": "voltage", "dielectric": "dielectric"},
    symbol = KicadSymbol(_DEVICE + "C_Small.kicad_sym"), shown = ["value", "voltage", "dielectric"],
    module = "@stdlib/generics/Capacitor.zen", io = {"1": "P1", "2": "P2"},
    configs = ["value", "package", "voltage", "dielectric", "esr", "mpn", "manufacturer"],
    tolerances = {"value": "tolerance"},
    doc = "A ceramic chip capacitor, made by Zener's generic Capacitor.")

"""A chip inductor, Zener's `@stdlib/generics/Inductor.zen`.

Args:
  name: its name on the board, `L1`.
  value: the inductance, `uH(4.7)`.
  tolerance: the tolerance of its value, `percent(20)`.
  package: the chip size, `CHIP_0201` to `CHIP_2512`.
  current: the maximum rated current, `A(1)`.
  dcr: the DC resistance, `mohm(50)`.
  p1: pin 1.
  p2: pin 2.

Examples:

```python
l1 = Inductor("L1", value = uH(4.7), package = CHIP_1210, p1 = sw, p2 = vout)
```
"""
Inductor = _generic("pf.Inductor",
    pins = {"p1": "1", "p2": "2"},
    attributes = {
        "value": _quantity(uH, "the inductance", required = True),
        "tolerance": _TOLERANCE,
        "package": _choice("the chip size", _CHIP, required = True),
        "current": _quantity(A, "the maximum rated current"),
        "dcr": _quantity(ohm, "the DC resistance"),
    } | _SOURCED,
    part = Part(kind = "inductor"), billed = _BILLED,
    symbol = KicadSymbol(_DEVICE + "L_Small.kicad_sym"), shown = ["value", "current"],
    module = "@stdlib/generics/Inductor.zen", io = {"1": "P1", "2": "P2"},
    configs = ["value", "package", "current", "dcr", "mpn", "manufacturer"], tolerances = {"value": "tolerance"},
    doc = "A chip inductor, made by Zener's generic Inductor.")

"""A chip ferrite bead, Zener's `@stdlib/generics/FerriteBead.zen`.

Args:
  name: its name on the board, `FB1`.
  value: the impedance at the rated frequency, `ohm(600)`.
  frequency: the rated frequency of that impedance; Zener takes
    `MHz(100)` when not given.
  package: the chip size, `CHIP_0201` to `CHIP_2512`.
  current: the maximum rated current, `mA(500)`.
  dcr: the DC resistance, `mohm(150)`.
  p1: pin 1.
  p2: pin 2.

Examples:

```python
fb1 = FerriteBead("FB1", value = ohm(600), package = CHIP_0603, p1 = vin, p2 = vcc)
```
"""
FerriteBead = _generic("pf.FerriteBead",
    pins = {"p1": "1", "p2": "2"},
    attributes = {
        "value": _quantity(ohm, "the impedance at the rated frequency", required = True),
        "frequency": _quantity(MHz, "the rated frequency of that impedance"),
        "package": _choice("the chip size", _CHIP, required = True),
        "current": _quantity(A, "the maximum rated current"),
        "dcr": _quantity(ohm, "the DC resistance"),
    } | _SOURCED,
    part = Part(kind = "ferrite bead"), billed = _BILLED,
    symbol = KicadSymbol(_DEVICE + "FerriteBead_Small.kicad_sym"), shown = ["value", "frequency"],
    module = "@stdlib/generics/FerriteBead.zen", io = {"1": "P1", "2": "P2"},
    configs = ["value", "frequency", "package", "current", "dcr", "mpn", "manufacturer"],
    doc = "A chip ferrite bead, made by Zener's generic FerriteBead.")

"""A chip LED, Zener's `@stdlib/generics/Led.zen`. Pad 1 is its cathode.

Args:
  name: its name on the board, `D1`.
  color: the colour of its light: `RED`, `GREEN`, `BLUE`, `YELLOW`,
    `YELLOW_GREEN`, `WHITE`, `AMBER`, `ORANGE`, `PINK` or `UV`.
  package: the chip size, `CHIP_0201` to `CHIP_2512`, or `CHIP_1812`.
  forward_voltage: the forward voltage drop, `V(2)`.
  forward_current: the typical forward current, `mA(10)`.
  a: the anode, pad 2.
  k: the cathode, pad 1.

Examples:

```python
d1 = Led("D1", color = GREEN, package = CHIP_0603, a = status, k = gnd)
```
"""
Led = _generic("pf.Led",
    pins = {"a": "2", "k": "1"},
    attributes = {
        "color": _choice("the colour of its light", [RED, GREEN, BLUE, YELLOW, YELLOW_GREEN, WHITE, AMBER, ORANGE,
            PINK, UV], required = True),
        "package": _choice("the chip size", _CHIP + [CHIP_1812], required = True),
        "forward_voltage": _quantity(V, "the forward voltage drop"),
        "forward_current": _quantity(A, "the typical forward current"),
    } | _SOURCED,
    part = Part(kind = "LED"), billed = {"color": "color", "package": "package", "mpn": "mpn", "manufacturer": "manufacturer"},
    # Zener's generic draws an LED in the colour of its light; yellow-green
    # is drawn green.
    symbol = symbol_by("color", [(colour, KicadSymbol(_DEVICE + "LED_Small_Filled.kicad_sym", name = "LED_Small_Filled_" + drawn))
        for colour, drawn in [(RED, "Red"), (GREEN, "Green"), (BLUE, "Blue"), (YELLOW, "Yellow"), (YELLOW_GREEN, "Green"),
                              (WHITE, "White"), (AMBER, "Amber"), (ORANGE, "Orange"), (PINK, "Pink"), (UV, "UV")]]),
    shown = ["color"],
    module = "@stdlib/generics/Led.zen", io = {"1": "K", "2": "A"},
    configs = ["color", "package", "forward_voltage", "forward_current", "mpn", "manufacturer"],
    doc = "A chip LED, made by Zener's generic Led.")

_SMALL_DIODES = [DO_219AB, DO_214AC, DO_214AA, DO_214AB]

"""A rectifier or signal diode, Zener's `@stdlib/generics/Rectifier.zen`.
Pad 1 is its cathode. Zener chooses the part, so it takes no part number.

Args:
  name: its name on the board, `D2`.
  package: `DO_219AB` (SMF), `DO_214AC` (SMA), `DO_214AA` (SMB),
    `DO_214AB` (SMC), `SOD_123FL`, `SOD_123`, `SOD_323` or `SOD_523`.
  technology: the junction, `PN`, when not given, or `SCHOTTKY`.
  reverse_voltage: the maximum repetitive reverse voltage, `V(40)`.
  forward_current: the continuous average forward current, `A(1)`.
  forward_voltage: the maximum forward voltage drop, `mV(500)`.
  a: the anode, pad 2.
  k: the cathode, pad 1.

Examples:

```python
d2 = Rectifier("D2", package = SOD_123, technology = SCHOTTKY, reverse_voltage = V(40), a = vin, k = vcc)
```
"""
Rectifier = _generic("pf.Rectifier",
    pins = {"a": "2", "k": "1"},
    attributes = {
        "package": _choice("the package", _SMALL_DIODES + [SOD_123FL, SOD_123, SOD_323, SOD_523], required = True),
        "technology": _choice("the junction", [PN, SCHOTTKY], default = PN),
        "reverse_voltage": _quantity(V, "the maximum repetitive reverse voltage", required = True),
        "forward_current": _quantity(A, "the continuous average forward current"),
        "forward_voltage": _quantity(V, "the maximum forward voltage drop"),
    },
    part = Part(kind = "rectifier"),
    billed = {"package": "package", "technology": "technology", "reverse_voltage": "reverse_voltage"},
    symbol = symbol_by("technology", [(PN, KicadSymbol(_DEVICE + "D_Small.kicad_sym")),
                                      (SCHOTTKY, KicadSymbol(_DEVICE + "D_Schottky_Small.kicad_sym"))]),
    shown = ["reverse_voltage", "forward_current"],
    module = "@stdlib/generics/Rectifier.zen", io = {"1": "K", "2": "A"},
    configs = ["package", "technology", "reverse_voltage", "forward_current", "forward_voltage"],
    doc = "A rectifier or signal diode, made by Zener's generic Rectifier.")

"""A zener diode, Zener's `@stdlib/generics/Zener.zen`. Pad 1 is its
cathode. Zener chooses the part, so it takes no part number.

Args:
  name: its name on the board, `D3`.
  package: `DO_219AB`, `DO_214AC`, `DO_214AA`, `DO_214AB`, `SOD_123`,
    `SOD_323` or `SOD_523`.
  zener_voltage: the nominal reverse breakdown voltage, `V(5.1)`.
  power: the minimum power it dissipates, `mW(500)`.
  a: the anode, pad 2.
  k: the cathode, pad 1.

Examples:

```python
d3 = Zener("D3", package = SOD_123, zener_voltage = V(5.1), a = gnd, k = sense)
```
"""
Zener = _generic("pf.Zener",
    pins = {"a": "2", "k": "1"},
    attributes = {
        "package": _choice("the package", _SMALL_DIODES + [SOD_123, SOD_323, SOD_523], required = True),
        "zener_voltage": _quantity(V, "the nominal reverse breakdown voltage", required = True),
        "power": _quantity(W, "the minimum power it dissipates"),
    },
    part = Part(kind = "zener diode"),
    billed = {"package": "package", "zener_voltage": "zener_voltage", "power": "power"},
    symbol = KicadSymbol(_DEVICE + "D_Zener_Small.kicad_sym"), shown = ["zener_voltage"],
    module = "@stdlib/generics/Zener.zen", io = {"1": "K", "2": "A"},
    configs = ["package", "zener_voltage", "power"],
    doc = "A zener diode, made by Zener's generic Zener.")

_TVS = {
    "package": _choice("the package; DO-219AB when not given", _SMALL_DIODES + [SOD_882]),
    "reverse_standoff_voltage": _quantity(V, "the maximum steady-state reverse voltage"),
    "reverse_clamping_voltage": _quantity(V, "the clamping voltage it may have, at most"),
    "peak_pulse_power": _quantity(W, "the minimum peak pulse power"),
    "capacitance": _quantity(pF, "the diode capacitance at 0 V and 1 MHz"),
} | _SOURCED

_TVS_CONFIGS = ["package", "reverse_standoff_voltage", "reverse_clamping_voltage", "peak_pulse_power",
                "capacitance", "mpn", "manufacturer"]

_TVS_BILLED = {"package": "package", "reverse_standoff_voltage": "reverse_standoff_voltage",
               "mpn": "mpn", "manufacturer": "manufacturer"}

"""A unidirectional TVS diode, Zener's `@stdlib/generics/Tvs.zen`. Pad 1 is
its cathode. Zener takes its anode as ground: the net it is on becomes a
`Ground` in the package.

Args:
  name: its name on the board, `D4`.
  package: `DO_219AB`, when not given, `DO_214AC`, `DO_214AA`,
    `DO_214AB` or `SOD_882`.
  reverse_standoff_voltage: the maximum steady-state reverse voltage,
    `V(24)`; Zener takes 5 to 6 V when not given.
  reverse_clamping_voltage: the clamping voltage it may have, at most.
  peak_pulse_power: the minimum peak pulse power, `W(400)`.
  capacitance: the diode capacitance at 0 V and 1 MHz, `pF(50)`.
  a: the anode, pad 2, on ground.
  k: the cathode, pad 1.

Examples:

```python
d4 = Tvs("D4", reverse_standoff_voltage = V(24), a = gnd, k = vin)
```
"""
Tvs = _generic("pf.Tvs",
    pins = {"a": "2", "k": "1"},
    attributes = _TVS,
    part = Part(kind = "TVS diode", direction = "unidirectional"), billed = _TVS_BILLED,
    # Zener's generic draws a TVS one way as a zener diode.
    symbol = KicadSymbol(_DEVICE + "D_Zener_Small.kicad_sym"), shown = ["reverse_standoff_voltage", "peak_pulse_power"],
    module = "@stdlib/generics/Tvs.zen", io = {"1": "K", "2": "A"},
    configs = _TVS_CONFIGS, args = {"direction": "Unidirectional"}, nets = {"A": "Ground"},
    doc = "A unidirectional TVS diode, made by Zener's generic Tvs.")

"""A bidirectional TVS diode, Zener's `@stdlib/generics/Tvs.zen` with
`direction = "Bidirectional"`. Its two pins are alike.

Args:
  name: its name on the board, `D5`.
  package: `DO_219AB`, when not given, `DO_214AC`, `DO_214AA`,
    `DO_214AB` or `SOD_882`.
  reverse_standoff_voltage: the maximum steady-state reverse voltage,
    `V(24)`; Zener takes 5 to 6 V when not given.
  reverse_clamping_voltage: the clamping voltage it may have, at most.
  peak_pulse_power: the minimum peak pulse power, `W(400)`.
  capacitance: the diode capacitance at 0 V and 1 MHz, `pF(50)`.
  a1: pad 1.
  a2: pad 2.

Examples:

```python
d5 = BidirectionalTvs("D5", reverse_standoff_voltage = V(12), a1 = rs485_a, a2 = gnd)
```
"""
BidirectionalTvs = _generic("pf.BidirectionalTvs",
    pins = {"a1": "1", "a2": "2"},
    attributes = _TVS,
    part = Part(kind = "TVS diode", direction = "bidirectional"), billed = _TVS_BILLED,
    symbol = KicadSymbol(_DEVICE + "D_TVS_Small.kicad_sym"), shown = ["reverse_standoff_voltage", "peak_pulse_power"],
    module = "@stdlib/generics/Tvs.zen", io = {"1": "A", "2": "K"},
    configs = _TVS_CONFIGS, args = {"direction": "Bidirectional"},
    doc = "A bidirectional TVS diode, made by Zener's generic Tvs.")

_CRYSTAL = {
    "frequency": _quantity(MHz, "the frequency", required = True),
    "load_capacitance": _quantity(pF, "the load capacitance of its oscillator circuit"),
    "esr": _quantity(ohm, "the equivalent series resistance"),
} | _SOURCED

_CRYSTAL_CONFIGS = ["frequency", "package", "load_capacitance", "esr", "mpn", "manufacturer"]

_CRYSTAL_BILLED = {"frequency": "frequency", "package": "package", "mpn": "mpn", "manufacturer": "manufacturer"}

"""A two-pin quartz crystal, Zener's `@stdlib/generics/Crystal.zen` in a
two-pad package.

Args:
  name: its name on the board, `Y1`.
  frequency: the frequency, `kHz(32.768)`.
  package: `XTAL_2012_2PIN`, `XTAL_3215_2PIN`, `XTAL_5032_2PIN` or
    `XTAL_0603_2PIN`.
  load_capacitance: the load capacitance of its oscillator circuit, `pF(8)`.
  esr: the equivalent series resistance, `kohm(70)`.
  xin: pin 1.
  xout: pin 2.

Examples:

```python
y1 = Crystal("Y1", frequency = kHz(32.768), package = XTAL_3215_2PIN, xin = osc_in, xout = osc_out)
```
"""
Crystal = _generic("pf.Crystal",
    pins = {"xin": "1", "xout": "2"},
    attributes = _CRYSTAL | {
        "package": _choice("the package", [XTAL_2012_2PIN, XTAL_3215_2PIN, XTAL_5032_2PIN, XTAL_0603_2PIN],
            required = True),
    },
    part = Part(kind = "crystal"), billed = _CRYSTAL_BILLED,
    symbol = KicadSymbol(_DEVICE + "Crystal_Small.kicad_sym"), shown = ["frequency", "load_capacitance"],
    module = "@stdlib/generics/Crystal.zen", io = {"1": "XIN", "2": "XOUT"},
    configs = _CRYSTAL_CONFIGS,
    doc = "A two-pin quartz crystal, made by Zener's generic Crystal.")

"""A four-pin quartz crystal with its case on ground, Zener's
`@stdlib/generics/Crystal.zen` in a four-pad package: KiCad's
`Crystal_GND24`, its pads 2 and 4 on ground.

Args:
  name: its name on the board, `Y2`.
  frequency: the frequency, `MHz(16)`.
  package: `XTAL_3225_4PIN`, `XTAL_2520_4PIN`, `XTAL_2016_4PIN`,
    `XTAL_1210_4PIN` or `XTAL_0603_4PIN`.
  load_capacitance: the load capacitance of its oscillator circuit, `pF(8)`.
  esr: the equivalent series resistance, `ohm(80)`.
  xin: pad 1.
  xout: pad 3.
  gnd: pads 2 and 4.

Examples:

```python
y2 = CrystalGnd("Y2", frequency = MHz(16), package = XTAL_3225_4PIN, xin = osc_in, xout = osc_out, gnd = gnd)
```
"""
CrystalGnd = _generic("pf.CrystalGnd",
    pins = {"xin": "1", "xout": "3", "gnd": ["2", "4"]},
    attributes = _CRYSTAL | {
        "package": _choice("the package", [XTAL_3225_4PIN, XTAL_2520_4PIN, XTAL_2016_4PIN, XTAL_1210_4PIN,
            XTAL_0603_4PIN], required = True),
    },
    part = Part(kind = "crystal"), billed = _CRYSTAL_BILLED,
    symbol = KicadSymbol(_DEVICE + "Crystal_GND24_Small.kicad_sym"), shown = ["frequency", "load_capacitance"],
    module = "@stdlib/generics/Crystal.zen", io = {"1": "XIN", "2": "GND", "3": "XOUT", "4": "GND"},
    configs = _CRYSTAL_CONFIGS,
    doc = "A four-pin quartz crystal with its case on ground, made by Zener's generic Crystal.")

"""A test point, Zener's `@stdlib/generics/TestPoint.zen`: a pad, a loop, a
bridge or a plated hole of the board, not a part that is bought, so it is
on no bill. Its shape says what it is, in values, and `pf zen` writes the
KiCad footprint Zener names for it. Zener's Keystone test point, which is
bought, and its in-circuit-test pad, which needs a fixture's role, are not
offered here yet.

Args:
  name: its name on the board, `TP1`.
  shape: what it is: `RoundPad(mm(1.5))`, `SquarePad(mm(2), drill =
    mm(1))`, `Loop(mm(2.5), drill = mm(1))`, `Bridge(mm(2.54), drill =
    mm(1))` or `PlatedHole(mm(3))`.
  p1: its pin.

Examples:

```python
tp1 = TestPoint("TP1", shape = RoundPad(mm(1)), p1 = sense)
```
"""
TestPoint = _generic("pf.TestPoint",
    pins = {"p1": "1"},
    attributes = {
        "shape": Attribute(dict, required = True, doc = "what it is: a pad, a loop, a bridge or a plated hole"),
    },
    module = "@stdlib/generics/TestPoint.zen", io = {"1": "P1"}, configs = {"shape": "variant"},
    symbol = KicadSymbol("@pf/symbols/Connector/TestPoint_Small.kicad_sym"), shown = [],
    doc = "A test point, made by Zener's generic TestPoint.")

"""A plated mounting hole, Zener's `@stdlib/generics/MountingHole.zen`: a
hole in the board, on no bill. Its pad may be left on no net. An unplated
hole has no pad, so no pin, and is not offered here yet.

Args:
  name: its name on the board, `H1`.
  thread: the screw it takes, `M2`, `M2_5`, `M3`, `M4`, `M5`, `M6` or
    `M8`.
  standard: the screw head's standard, `DIN965`, when not given, or
    `ISO14580`.
  plating: `TOP_BOTTOM`, when not given, `TOP_ONLY` or `VIA`.
  p1: its pad.

Examples:

```python
h1 = MountingHole("H1", thread = M3, p1 = gnd)
```
"""
MountingHole = _generic("pf.MountingHole",
    pins = {"p1": Pin("1", optional = True, doc = "the plated pad, often on ground")},
    attributes = {
        "thread": _choice("the screw it takes", [M2, M2_5, M3, M4, M5, M6, M8], required = True),
        "standard": _choice("the screw head's standard", [DIN965, ISO14580], default = DIN965),
        "plating": _choice("where the hole is plated", [TOP_BOTTOM, TOP_ONLY, VIA], default = TOP_BOTTOM),
    },
    module = "@stdlib/generics/MountingHole.zen", io = {"1": "P1"},
    # Zener draws a hole with no plating without its pad; every hole
    # offered here is plated.
    symbol = KicadSymbol("@pf/symbols/Mechanical/MountingHole_Pad.kicad_sym"), shown = ["thread"],
    configs = {"thread": "diameter", "standard": "standard", "plating": "plating"},
    doc = "A plated mounting hole, made by Zener's generic MountingHole.")

_HEADER = {
    "mount": _choice("how it is mounted", [SMD, THT], default = SMD),
    "pitch": Attribute(mm, default = mm(2.54), allowed = [mm(1.27), mm(2.54)], doc = "the pin pitch"),
    "orientation": _choice("which way it points", [VERTICAL, HORIZONTAL], default = VERTICAL),
    "gender": _choice("pins or a socket", [MALE, FEMALE], default = MALE),
}

def _header(pins, rows):
    """The pin header type with `pins` in each of `rows` rows: one type per
    count, as `connector(n, gender)` makes one, since a type lists its
    pins."""
    count = pins * rows
    return ComponentType("pf.PinHeader%dx%s" % (rows, ("0" if pins < 10 else "") + str(pins)),
        pins = {"p%d" % i: str(i) for i in range(1, count + 1)},
        attributes = _HEADER,
        part = Part(kind = "pin header", contacts = "%d x %d" % (rows, pins)),
        part_attributes = {"mount": "mount", "pitch": "pitch", "orientation": "orientation", "gender": "gender"},
        footprint = Generic("@stdlib/generics/PinHeader.zen",
            pins = {str(i): "P%d" % i for i in range(1, count + 1)},
            configs = ["mount", "pitch", "orientation", "gender"],
            args = {"pins": pins, "rows": rows}),
        # The connector Zener's generic draws: one row, or two numbered odd
        # and even.
        symbol = KicadSymbol("@pf/symbols/Connector_Generic/Conn_0%dx%s%d%s.kicad_sym" % (
            rows, "0" if pins < 10 else "", pins, "_Odd_Even" if rows == 2 and pins > 1 else "")),
        doc = "A %d x %d pin header or socket, made by Zener's generic PinHeader." % (rows, pins))

def PinHeader(name, pins, rows = 1, mount = SMD, pitch = mm(2.54), orientation = VERTICAL, gender = MALE,
              tag = None, purpose = None, **contacts):
    """A pin header or socket, Zener's `@stdlib/generics/PinHeader.zen`.

    Pin `n` is pad `n`, and parameter `pn` puts a net on it, as Zener's `Pn`
    does; in two rows they count across the rows, odd pins in the first.
    Its type is one per size, `pf.PinHeader1x04`.

    Args:
      name: its name on the board, `J1`.
      pins: how many pins in each row, 1 to 40.
      rows: 1 or 2.
      mount: `SMD`, when not given, or `THT`.
      pitch: `mm(2.54)`, when not given, or `mm(1.27)`.
      orientation: `VERTICAL`, when not given, or `HORIZONTAL`, which only
        a through-hole header is.
      gender: `MALE`, pins, when not given, or `FEMALE`, a socket.
      tag: its tag on drawings.
      purpose: what this one is for.
      **contacts: the net on each pin, `p1` to `pN`.

    Examples:

    ```python
    j1 = PinHeader("J1", pins = 4, mount = THT, p1 = vcc, p2 = gnd, p3 = sda, p4 = scl)
    ```
    """
    if type(pins) != "int" or pins < 1 or pins > 40:
        fail("%s: a pin header has 1 to 40 pins in a row; got %r" % (name, pins))
    if rows not in [1, 2]:
        fail("%s: a pin header has 1 or 2 rows; got %r" % (name, rows))
    if mount == SMD and orientation == HORIZONTAL:
        fail("%s: only a through-hole pin header is horizontal" % name)
    if mount == SMD and rows == 1 and pins < 2:
        fail("%s: a surface-mount pin header in one row has 2 pins or more" % name)
    if mount == SMD and rows == 2 and pins < 2 and gender == FEMALE:
        fail("%s: a surface-mount socket in two rows has 2 pins or more in each" % name)
    if mount == THT and pitch == mm(1.27) and gender == FEMALE and orientation == HORIZONTAL:
        fail("%s: there is no horizontal 1.27 mm socket" % name)
    values = {"mount": mount, "pitch": pitch, "orientation": orientation, "gender": gender}
    return _header(pins, rows)(name, tag = tag, purpose = purpose, **(contacts | values))

# --- Bought parts -------------------------------------------------------------

def Bought(generic, type_name, part, datasheet = None, doc = None, **values):
    """A manufacturer's part that a generic part makes: a library's type for
    one part number, with its values the datasheet's.

    A sheet calls it by its name and its pins, `SMBJ36A("D1", a = gnd, k =
    bus)`, and states none of its values, so a sheet never names a part
    number. The values are checked as the generic checks a sheet's; the
    part names the manufacturer and the part number, which Zener is given
    where the generic takes them, and takes the generic's kind where it
    states none.

    Args:
      generic: the generic part of this file it is: `Tvs`.
      type_name: the type's name, `library.Name`.
      part: `Part(manufacturer = ..., mpn = ...)`, and whatever else the
        bill should say.
      datasheet: an http(s) link to the manufacturer's page.
      doc: what it is, from its datasheet.
      **values: the generic's values for this part, `package = DO_214AA,
        reverse_standoff_voltage = V(36)`.

    Examples:

    ```python
    SMBJ36A = Bought(Tvs, "bourns.SMBJ36A", part = Part(manufacturer = "Bourns", mpn = "SMBJ36A"),
        package = DO_214AA, reverse_standoff_voltage = V(36), peak_pulse_power = W(600))
    ```
    """
    specs = [spec for made, spec in _GENERICS if made == generic]
    if not specs:
        fail("%s: Bought makes a part of a generic of @pf/board.star, such as Tvs" % type_name)
    spec = specs[0]
    if spec["part"] == None:
        fail("%s: %s is not bought" % (type_name, spec["name"]))
    if type(part) != "dict" or type(part.get("manufacturer")) != "string" or type(part.get("mpn")) != "string":
        fail("%s: a bought part names its manufacturer and part number, Part(manufacturer = ..., mpn = ...)" % type_name)
    attributes = {}
    for key, value in values.items():
        declared = spec["attributes"].get(key)
        if declared == None or key in _SOURCED:
            fail("%s: %s takes no %s" % (type_name, spec["name"], key))
        if declared["allowed"] != None and value not in declared["allowed"]:
            fail("%s: %s is not allowed for %s" % (type_name, key, spec["name"]))
        attributes[key] = Attribute(declared["type"], default = value, allowed = [value], doc = declared["doc"])
    for key, declared in spec["attributes"].items():
        if declared["required"] and key not in values:
            fail("%s: a %s states its %s" % (type_name, spec["name"], key))
    for key in _SOURCED:
        if key in spec["attributes"]:
            attributes[key] = Attribute(str, default = part[key], allowed = [part[key]], doc = _SOURCED[key]["doc"])
    configs = spec["configs"]
    if type(configs) == "list":
        configs = {name: name for name in configs}
    # Drawn as the generic draws it; a choice of drawing the part does not
    # make takes the generic's first.
    drawn = spec["symbol"]
    if type(drawn) == "dict" and drawn.get("pf") == "symbol-by" and drawn["attribute"] not in attributes:
        drawn = drawn["choices"][0][1]
    return ComponentType(type_name, pins = spec["pins"], attributes = attributes, part = spec["part"] | part,
        symbol = drawn, shown = ["mpn"] if "mpn" in attributes else [name for name in spec["shown"] if name in attributes],
        part_attributes = {field: key for field, key in spec["billed"].items() if key in attributes and field not in part},
        footprint = Generic(spec["module"], pins = spec["io"], args = spec["args"], nets = spec["nets"],
            configs = {key: name for key, name in configs.items() if key in attributes},
            tolerances = {name: key for name, key in spec["tolerances"].items() if key in attributes}),
        datasheet = datasheet, doc = doc)
