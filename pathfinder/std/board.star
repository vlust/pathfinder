"""Printed circuit boards: what a board sheet and a board parts library call.

A board is a module whose sheet says `Board(layers = ...)`. Every part on
it states how it is made on a board, its `footprint` aspect, one of two ways:

- a KiCad footprint file, `ComponentType(..., footprint = Footprint(...))`,
  whose pads are the markings of the type's pins: `pins = {"vcc": "8"}` puts
  parameter `vcc` on pad 8;
- a module of Diode's Zener standard library that makes the part,
  `Generic(...)`. The generic parts below are such, one for each generic of
  `@stdlib/generics`, with its parameters, so a board sheet reads almost as
  the `.zen` it becomes.

`pf zen <sheet>` writes the board as a Zener package beside the sheet, and
`pcb layout` makes the KiCad board from it.

A generic part's values are text, written as Zener takes them: a number
and its unit, `"10k"`, `"100nF"`, `"16MHz"`, `"40V"`, or a range,
`"5 to 6V"`. Pathfinder keeps the text as written, and `pcb build` reads
it. A package, a colour or a variant is one of the words the Zener module
offers, and a word it does not offer stops the build at the line.
"""
load("@pf/components.star", "Attribute", "ComponentType", "Pin")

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

def Generic(module, pins, configs = [], args = {}, nets = {}):
    """A part a Zener module makes, instead of a footprint file: the module
    chooses the footprint from what it is given.

    Each instance of the type becomes one call of the module, named after
    the instance, with its arguments and its io bound to the board's nets.
    The generic parts of this file are made so; a library uses it for any
    other module of Zener's standard library.

    Args:
      module: the module, as Zener loads it: `@stdlib/generics/Resistor.zen`.
      pins: the module's io on each pin of the type, by the pin's marking,
        which is the pad it is: `{"1": "P1", "2": "P2"}`. Every pin of the
        type is on one io; two pins on one io must be on one net.
      configs: the type's attributes passed to the module under their own
        names, each when the instance has a value for it.
      args: arguments every instance passes, `{"direction": "Bidirectional"}`.
      nets: the Zener net type an io takes where it is not `Net`,
        `{"A": "Ground"}`; the board's net is cast to it where it is passed.

    Examples:

    ```python
    Thermistor = ComponentType("hardware.Thermistor", pins = {"p1": "1", "p2": "2"},
        attributes = {"value": Attribute(str, required = True), "package": Attribute(str, default = "0603")},
        footprint = Generic("@stdlib/generics/Thermistor.zen", pins = {"1": "P1", "2": "P2"},
            configs = ["value", "package"]))
    ```
    """
    if type(module) != "string" or not module.endswith(".zen"):
        fail("Generic takes a Zener module, a .zen file such as \"@stdlib/generics/Resistor.zen\"; got %r" % (module,))
    if type(pins) != "dict" or not pins or not all([type(k) == "string" and type(v) == "string" and v for k, v in pins.items()]):
        fail("Generic pins maps each pin's marking to the name of the module's io on it")
    if type(configs) != "list" or not all([type(c) == "string" for c in configs]):
        fail("Generic configs lists the attributes passed to the module")
    if type(args) != "dict" or not all([type(v) in ["string", "int", "float", "bool"] for v in args.values()]):
        fail("Generic args maps a module argument to a string, a number or a bool")
    if type(nets) != "dict" or not all([io in pins.values() and type(t) == "string" for io, t in nets.items()]):
        fail("Generic nets maps an io the pins name to its Zener net type, such as \"Ground\"")
    return {"pf": "footprint", "configs": list(configs),
            "generic": {"module": module, "pins": dict(pins), "args": dict(args)} | ({"nets": dict(nets)} if nets else {})}

def _text(doc, required = False, default = None, allowed = None):
    return Attribute(str, required = required, default = default, allowed = allowed, doc = doc)

# What every generic that a manufacturer's part can be chosen for takes; Zener
# names the part from them when both are given.
_SOURCED = {
    "mpn": _text("the manufacturer's part number"),
    "manufacturer": _text("who makes it"),
}

# The fields a bill groups a generic part by, from its attributes.
_BILLED = {"value": "value", "package": "package", "mpn": "mpn", "manufacturer": "manufacturer"}

_CHIP = ["0201", "0402", "0603", "0805", "1206", "1210", "2010", "2512"]

"""A chip resistor, Zener's `@stdlib/generics/Resistor.zen`.

Args:
  name: its name on the board, `R1`.
  value: the resistance, `"10k"`, `"4.7ohm"`.
  package: the chip size, `"0201"` to `"2512"`; `"0603"` when not given.
  voltage: the maximum operating voltage, `"50V"`.
  power: the maximum power it dissipates, `"0.1W"`.
  mpn: the manufacturer's part number.
  manufacturer: who makes it.
  p1: pin 1.
  p2: pin 2.

Examples:

```python
r1 = Resistor("R1", value = "10k", package = "0603", p1 = vcc, p2 = sense)
```
"""
Resistor = ComponentType("pf.Resistor",
    pins = {"p1": "1", "p2": "2"},
    attributes = {
        "value": _text("the resistance", required = True),
        "package": _text("the chip size", default = "0603", allowed = _CHIP),
        "voltage": _text("the maximum operating voltage"),
        "power": _text("the maximum power it dissipates"),
    } | _SOURCED,
    part = Part(kind = "resistor"), part_attributes = _BILLED,
    footprint = Generic("@stdlib/generics/Resistor.zen", pins = {"1": "P1", "2": "P2"},
        configs = ["value", "package", "voltage", "power", "mpn", "manufacturer"]),
    doc = "A chip resistor, made by Zener's generic Resistor.")

"""A ceramic chip capacitor, Zener's `@stdlib/generics/Capacitor.zen`.

Args:
  name: its name on the board, `C1`.
  value: the capacitance, `"100nF"`.
  package: the chip size, `"01005"` to `"3640"`; `"0603"` when not given.
  voltage: the rated voltage, `"16V"`; Zener derives one from the nets when
    they state theirs.
  dielectric: `"C0G"`, `"NP0"`, `"X5R"`, `"X7R"`, `"X7S"`, `"X7T"`,
    `"Y5V"` or `"Z5U"`.
  esr: the equivalent series resistance, `"10mOhm"`.
  mpn: the manufacturer's part number.
  manufacturer: who makes it.
  p1: pin 1.
  p2: pin 2.

Examples:

```python
c1 = Capacitor("C1", value = "100nF", package = "0402", voltage = "16V", p1 = vcc, p2 = gnd)
```
"""
Capacitor = ComponentType("pf.Capacitor",
    pins = {"p1": "1", "p2": "2"},
    attributes = {
        "value": _text("the capacitance", required = True),
        "package": _text("the chip size", default = "0603", allowed = [
            "01005", "0201", "0402", "0603", "0805", "1206", "1210", "1812", "1825", "2220", "2225", "3640"]),
        "voltage": _text("the rated voltage"),
        "dielectric": _text("the dielectric", allowed = ["C0G", "NP0", "X5R", "X7R", "X7S", "X7T", "Y5V", "Z5U"]),
        "esr": _text("the equivalent series resistance"),
    } | _SOURCED,
    part = Part(kind = "capacitor"), part_attributes = _BILLED | {"voltage": "voltage", "dielectric": "dielectric"},
    footprint = Generic("@stdlib/generics/Capacitor.zen", pins = {"1": "P1", "2": "P2"},
        configs = ["value", "package", "voltage", "dielectric", "esr", "mpn", "manufacturer"]),
    doc = "A ceramic chip capacitor, made by Zener's generic Capacitor.")

"""A chip inductor, Zener's `@stdlib/generics/Inductor.zen`.

Args:
  name: its name on the board, `L1`.
  value: the inductance, `"4.7uH"`.
  package: the chip size, `"0201"` to `"2512"`.
  current: the maximum rated current, `"1A"`.
  dcr: the DC resistance, `"50mOhm"`.
  mpn: the manufacturer's part number.
  manufacturer: who makes it.
  p1: pin 1.
  p2: pin 2.

Examples:

```python
l1 = Inductor("L1", value = "4.7uH", package = "1210", p1 = sw, p2 = vout)
```
"""
Inductor = ComponentType("pf.Inductor",
    pins = {"p1": "1", "p2": "2"},
    attributes = {
        "value": _text("the inductance", required = True),
        "package": _text("the chip size", required = True, allowed = _CHIP),
        "current": _text("the maximum rated current"),
        "dcr": _text("the DC resistance"),
    } | _SOURCED,
    part = Part(kind = "inductor"), part_attributes = _BILLED,
    footprint = Generic("@stdlib/generics/Inductor.zen", pins = {"1": "P1", "2": "P2"},
        configs = ["value", "package", "current", "dcr", "mpn", "manufacturer"]),
    doc = "A chip inductor, made by Zener's generic Inductor.")

"""A chip ferrite bead, Zener's `@stdlib/generics/FerriteBead.zen`.

Args:
  name: its name on the board, `FB1`.
  value: the impedance at the rated frequency, `"600ohm"`.
  frequency: the rated frequency of that impedance; Zener takes `"100MHz"`
    when not given.
  package: the chip size, `"0201"` to `"2512"`.
  current: the maximum rated current, `"500mA"`.
  dcr: the DC resistance.
  mpn: the manufacturer's part number.
  manufacturer: who makes it.
  p1: pin 1.
  p2: pin 2.

Examples:

```python
fb1 = FerriteBead("FB1", value = "600ohm", package = "0603", p1 = vin, p2 = vcc)
```
"""
FerriteBead = ComponentType("pf.FerriteBead",
    pins = {"p1": "1", "p2": "2"},
    attributes = {
        "value": _text("the impedance at the rated frequency", required = True),
        "frequency": _text("the rated frequency of that impedance"),
        "package": _text("the chip size", required = True, allowed = _CHIP),
        "current": _text("the maximum rated current"),
        "dcr": _text("the DC resistance"),
    } | _SOURCED,
    part = Part(kind = "ferrite bead"), part_attributes = _BILLED,
    footprint = Generic("@stdlib/generics/FerriteBead.zen", pins = {"1": "P1", "2": "P2"},
        configs = ["value", "frequency", "package", "current", "dcr", "mpn", "manufacturer"]),
    doc = "A chip ferrite bead, made by Zener's generic FerriteBead.")

"""A chip LED, Zener's `@stdlib/generics/Led.zen`. Pad 1 is its cathode.

Args:
  name: its name on the board, `D1`.
  color: `"red"`, `"green"`, `"blue"`, `"yellow"`, `"yellow-green"`,
    `"white"`, `"amber"`, `"orange"`, `"pink"`, `"uv"` or `"other"`.
  package: the chip size, `"0201"` to `"2512"`, or `"1812"`.
  forward_voltage: the forward voltage drop, `"2V"`.
  forward_current: the typical forward current, `"10mA"`.
  mpn: the manufacturer's part number.
  manufacturer: who makes it.
  a: the anode, pad 2.
  k: the cathode, pad 1.

Examples:

```python
d1 = Led("D1", color = "green", package = "0603", a = status, k = gnd)
```
"""
Led = ComponentType("pf.Led",
    pins = {"a": "2", "k": "1"},
    attributes = {
        "color": _text("its colour", required = True, allowed = [
            "red", "green", "blue", "yellow", "yellow-green", "white", "amber", "orange", "pink", "uv", "other"]),
        "package": _text("the chip size", required = True, allowed = _CHIP + ["1812"]),
        "forward_voltage": _text("the forward voltage drop"),
        "forward_current": _text("the typical forward current"),
    } | _SOURCED,
    part = Part(kind = "LED"), part_attributes = {"color": "color", "package": "package", "mpn": "mpn", "manufacturer": "manufacturer"},
    footprint = Generic("@stdlib/generics/Led.zen", pins = {"1": "K", "2": "A"},
        configs = ["color", "package", "forward_voltage", "forward_current", "mpn", "manufacturer"]),
    doc = "A chip LED, made by Zener's generic Led.")

_SMALL_DIODES = ["DO-219AB", "DO-214AC", "DO-214AA", "DO-214AB"]

"""A rectifier or signal diode, Zener's `@stdlib/generics/Rectifier.zen`.
Pad 1 is its cathode. Zener chooses the part, so it takes no part number.

Args:
  name: its name on the board, `D2`.
  package: `"DO-219AB"` (SMF), `"DO-214AC"` (SMA), `"DO-214AA"` (SMB),
    `"DO-214AB"` (SMC), `"SOD-123FL"`, `"SOD-123"`, `"SOD-323"` or
    `"SOD-523"`.
  technology: `"PN"`, when not given, or `"Schottky"`.
  reverse_voltage: the maximum repetitive reverse voltage, `"40V"`.
  forward_current: the continuous average forward current, `"1A"`.
  forward_voltage: the maximum forward voltage drop, `"0.5V"`.
  a: the anode, pad 2.
  k: the cathode, pad 1.

Examples:

```python
d2 = Rectifier("D2", package = "SOD-123", technology = "Schottky", reverse_voltage = "40V", a = vin, k = vcc)
```
"""
Rectifier = ComponentType("pf.Rectifier",
    pins = {"a": "2", "k": "1"},
    attributes = {
        "package": _text("the package", required = True,
            allowed = _SMALL_DIODES + ["SOD-123FL", "SOD-123", "SOD-323", "SOD-523"]),
        "technology": _text("the junction", default = "PN", allowed = ["PN", "Schottky"]),
        "reverse_voltage": _text("the maximum repetitive reverse voltage", required = True),
        "forward_current": _text("the continuous average forward current"),
        "forward_voltage": _text("the maximum forward voltage drop"),
    },
    part = Part(kind = "rectifier"),
    part_attributes = {"package": "package", "technology": "technology", "reverse_voltage": "reverse_voltage"},
    footprint = Generic("@stdlib/generics/Rectifier.zen", pins = {"1": "K", "2": "A"},
        configs = ["package", "technology", "reverse_voltage", "forward_current", "forward_voltage"]),
    doc = "A rectifier or signal diode, made by Zener's generic Rectifier.")

"""A zener diode, Zener's `@stdlib/generics/Zener.zen`. Pad 1 is its
cathode. Zener chooses the part, so it takes no part number.

Args:
  name: its name on the board, `D3`.
  package: `"DO-219AB"`, `"DO-214AC"`, `"DO-214AA"`, `"DO-214AB"`,
    `"SOD-123"`, `"SOD-323"` or `"SOD-523"`.
  zener_voltage: the nominal reverse breakdown voltage, `"5.1V"`.
  power: the minimum power it dissipates, `"500mW"`.
  a: the anode, pad 2.
  k: the cathode, pad 1.

Examples:

```python
d3 = Zener("D3", package = "SOD-123", zener_voltage = "5.1V", a = gnd, k = sense)
```
"""
Zener = ComponentType("pf.Zener",
    pins = {"a": "2", "k": "1"},
    attributes = {
        "package": _text("the package", required = True,
            allowed = _SMALL_DIODES + ["SOD-123", "SOD-323", "SOD-523"]),
        "zener_voltage": _text("the nominal reverse breakdown voltage", required = True),
        "power": _text("the minimum power it dissipates"),
    },
    part = Part(kind = "zener diode"),
    part_attributes = {"package": "package", "zener_voltage": "zener_voltage", "power": "power"},
    footprint = Generic("@stdlib/generics/Zener.zen", pins = {"1": "K", "2": "A"},
        configs = ["package", "zener_voltage", "power"]),
    doc = "A zener diode, made by Zener's generic Zener.")

_TVS = {
    "package": _text("the package; DO-219AB when not given", allowed = _SMALL_DIODES + ["SOD-882"]),
    "reverse_standoff_voltage": _text("the maximum steady-state reverse voltage"),
    "reverse_clamping_voltage": _text("the clamping voltage it may have, at most"),
    "peak_pulse_power": _text("the minimum peak pulse power"),
    "capacitance": _text("the diode capacitance at 0 V and 1 MHz"),
} | _SOURCED

_TVS_CONFIGS = ["package", "reverse_standoff_voltage", "reverse_clamping_voltage", "peak_pulse_power",
                "capacitance", "mpn", "manufacturer"]

"""A unidirectional TVS diode, Zener's `@stdlib/generics/Tvs.zen`. Pad 1 is
its cathode. Zener takes its anode as ground: the net it is on becomes a
`Ground` in the package.

Args:
  name: its name on the board, `D4`.
  package: `"DO-219AB"`, when not given, `"DO-214AC"`, `"DO-214AA"`,
    `"DO-214AB"` or `"SOD-882"`.
  reverse_standoff_voltage: the maximum steady-state reverse voltage,
    `"24V"`; Zener takes `"5 to 6V"` when not given.
  reverse_clamping_voltage: the clamping voltage it may have, at most.
  peak_pulse_power: the minimum peak pulse power, `"400W"`.
  capacitance: the diode capacitance at 0 V and 1 MHz.
  mpn: the manufacturer's part number.
  manufacturer: who makes it.
  a: the anode, pad 2, on ground.
  k: the cathode, pad 1.

Examples:

```python
d4 = Tvs("D4", reverse_standoff_voltage = "24V", a = gnd, k = vin)
```
"""
Tvs = ComponentType("pf.Tvs",
    pins = {"a": "2", "k": "1"},
    attributes = _TVS,
    part = Part(kind = "TVS diode", direction = "unidirectional"),
    part_attributes = {"package": "package", "reverse_standoff_voltage": "reverse_standoff_voltage",
                       "mpn": "mpn", "manufacturer": "manufacturer"},
    footprint = Generic("@stdlib/generics/Tvs.zen", pins = {"1": "K", "2": "A"},
        configs = _TVS_CONFIGS, args = {"direction": "Unidirectional"}, nets = {"A": "Ground"}),
    doc = "A unidirectional TVS diode, made by Zener's generic Tvs.")

"""A bidirectional TVS diode, Zener's `@stdlib/generics/Tvs.zen` with
`direction = "Bidirectional"`. Its two pins are alike.

Args:
  name: its name on the board, `D5`.
  package: `"DO-219AB"`, when not given, `"DO-214AC"`, `"DO-214AA"`,
    `"DO-214AB"` or `"SOD-882"`.
  reverse_standoff_voltage: the maximum steady-state reverse voltage,
    `"24V"`; Zener takes `"5 to 6V"` when not given.
  reverse_clamping_voltage: the clamping voltage it may have, at most.
  peak_pulse_power: the minimum peak pulse power, `"400W"`.
  capacitance: the diode capacitance at 0 V and 1 MHz.
  mpn: the manufacturer's part number.
  manufacturer: who makes it.
  a1: pad 1.
  a2: pad 2.

Examples:

```python
d5 = BidirectionalTvs("D5", reverse_standoff_voltage = "12V", a1 = rs485_a, a2 = gnd)
```
"""
BidirectionalTvs = ComponentType("pf.BidirectionalTvs",
    pins = {"a1": "1", "a2": "2"},
    attributes = _TVS,
    part = Part(kind = "TVS diode", direction = "bidirectional"),
    part_attributes = {"package": "package", "reverse_standoff_voltage": "reverse_standoff_voltage",
                       "mpn": "mpn", "manufacturer": "manufacturer"},
    footprint = Generic("@stdlib/generics/Tvs.zen", pins = {"1": "A", "2": "K"},
        configs = _TVS_CONFIGS, args = {"direction": "Bidirectional"}),
    doc = "A bidirectional TVS diode, made by Zener's generic Tvs.")

_CRYSTAL = {
    "frequency": _text("the frequency", required = True),
    "load_capacitance": _text("the load capacitance of its oscillator circuit"),
    "esr": _text("the equivalent series resistance"),
} | _SOURCED

_CRYSTAL_CONFIGS = ["frequency", "package", "load_capacitance", "esr", "mpn", "manufacturer"]

"""A two-pin quartz crystal, Zener's `@stdlib/generics/Crystal.zen` in a
`_2Pin` package.

Args:
  name: its name on the board, `Y1`.
  frequency: the frequency, `"16MHz"`.
  package: `"2012_2Pin"`, `"3215_2Pin"`, `"5032_2Pin"` or `"0603_2Pin"`.
  load_capacitance: the load capacitance of its oscillator circuit, `"8pF"`.
  esr: the equivalent series resistance.
  mpn: the manufacturer's part number.
  manufacturer: who makes it.
  xin: pin 1.
  xout: pin 2.

Examples:

```python
y1 = Crystal("Y1", frequency = "32.768kHz", package = "3215_2Pin", xin = osc_in, xout = osc_out)
```
"""
Crystal = ComponentType("pf.Crystal",
    pins = {"xin": "1", "xout": "2"},
    attributes = _CRYSTAL | {
        "package": _text("the package", required = True,
            allowed = ["2012_2Pin", "3215_2Pin", "5032_2Pin", "0603_2Pin"]),
    },
    part = Part(kind = "crystal"),
    part_attributes = {"frequency": "frequency", "package": "package", "mpn": "mpn", "manufacturer": "manufacturer"},
    footprint = Generic("@stdlib/generics/Crystal.zen", pins = {"1": "XIN", "2": "XOUT"},
        configs = _CRYSTAL_CONFIGS),
    doc = "A two-pin quartz crystal, made by Zener's generic Crystal.")

"""A four-pin quartz crystal with its case on ground, Zener's
`@stdlib/generics/Crystal.zen` in a `_4Pin` package: KiCad's
`Crystal_GND24`, its pads 2 and 4 on ground.

Args:
  name: its name on the board, `Y2`.
  frequency: the frequency, `"16MHz"`.
  package: `"3225_4Pin"`, `"2520_4Pin"`, `"2016_4Pin"`, `"1210_4Pin"` or
    `"0603_4Pin"`.
  load_capacitance: the load capacitance of its oscillator circuit, `"8pF"`.
  esr: the equivalent series resistance.
  mpn: the manufacturer's part number.
  manufacturer: who makes it.
  xin: pad 1.
  xout: pad 3.
  gnd: pads 2 and 4.

Examples:

```python
y2 = CrystalGnd("Y2", frequency = "16MHz", package = "3225_4Pin", xin = osc_in, xout = osc_out, gnd = gnd)
```
"""
CrystalGnd = ComponentType("pf.CrystalGnd",
    pins = {"xin": "1", "xout": "3", "gnd": ["2", "4"]},
    attributes = _CRYSTAL | {
        "package": _text("the package", required = True,
            allowed = ["3225_4Pin", "2520_4Pin", "2016_4Pin", "1210_4Pin", "0603_4Pin"]),
    },
    part = Part(kind = "crystal"),
    part_attributes = {"frequency": "frequency", "package": "package", "mpn": "mpn", "manufacturer": "manufacturer"},
    footprint = Generic("@stdlib/generics/Crystal.zen", pins = {"1": "XIN", "2": "GND", "3": "XOUT", "4": "GND"},
        configs = _CRYSTAL_CONFIGS),
    doc = "A four-pin quartz crystal with its case on ground, made by Zener's generic Crystal.")

"""A test point, Zener's `@stdlib/generics/TestPoint.zen`: a pad, a loop
or a plated hole of the board, not a part that is bought, so it is on no
bill. Keystone's bought test points, and the in-circuit-test pads that need
a fixture role, are not offered here yet.

Args:
  name: its name on the board, `TP1`.
  variant: the style and size, a KiCad `TestPoint_` footprint's name
    without the prefix: `"Pad_D1.0mm"`, `"THTPad_D1.5mm_Drill0.7mm"`,
    `"Loop_D2.50mm_Drill1.0mm"`.
  p1: its pin.

Examples:

```python
tp1 = TestPoint("TP1", variant = "Pad_D1.0mm", p1 = sense)
```
"""
TestPoint = ComponentType("pf.TestPoint",
    pins = {"p1": "1"},
    attributes = {
        "variant": _text("the style and size", required = True, allowed = [
            "Bridge_Pitch2.0mm_Drill0.7mm", "Bridge_Pitch2.54mm_Drill0.7mm", "Bridge_Pitch2.54mm_Drill1.0mm",
            "Bridge_Pitch2.54mm_Drill1.3mm", "Bridge_Pitch3.81mm_Drill1.3mm", "Bridge_Pitch5.08mm_Drill0.7mm",
            "Bridge_Pitch5.08mm_Drill1.3mm", "Bridge_Pitch6.35mm_Drill1.3mm", "Bridge_Pitch7.62mm_Drill1.3mm",
            "Loop_D1.80mm_Drill1.0mm_Beaded", "Loop_D2.50mm_Drill1.0mm_LowProfile", "Loop_D2.50mm_Drill1.0mm",
            "Loop_D2.50mm_Drill1.85mm", "Loop_D2.54mm_Drill1.5mm_Beaded", "Loop_D2.60mm_Drill0.9mm_Beaded",
            "Loop_D2.60mm_Drill1.4mm_Beaded", "Loop_D2.60mm_Drill1.6mm_Beaded", "Loop_D3.50mm_Drill0.9mm_Beaded",
            "Loop_D3.50mm_Drill1.4mm_Beaded", "Loop_D3.80mm_Drill2.0mm", "Loop_D3.80mm_Drill2.5mm",
            "Loop_D3.80mm_Drill2.8mm", "Pad_1.0x1.0mm", "Pad_1.5x1.5mm", "Pad_2.0x2.0mm", "Pad_2.5x2.5mm",
            "Pad_3.0x3.0mm", "Pad_4.0x4.0mm", "Pad_D1.0mm", "Pad_D1.5mm", "Pad_D2.0mm", "Pad_D2.5mm",
            "Pad_D3.0mm", "Pad_D4.0mm", "Plated_Hole_D2.0mm", "Plated_Hole_D3.0mm", "Plated_Hole_D4.0mm",
            "Plated_Hole_D5.0mm", "THTPad_1.0x1.0mm_Drill0.5mm", "THTPad_1.5x1.5mm_Drill0.7mm",
            "THTPad_2.0x2.0mm_Drill1.0mm", "THTPad_2.5x2.5mm_Drill1.2mm", "THTPad_3.0x3.0mm_Drill1.5mm",
            "THTPad_4.0x4.0mm_Drill2.0mm", "THTPad_D1.0mm_Drill0.5mm", "THTPad_D1.5mm_Drill0.7mm",
            "THTPad_D2.0mm_Drill1.0mm", "THTPad_D2.5mm_Drill1.2mm", "THTPad_D3.0mm_Drill1.5mm",
            "THTPad_D4.0mm_Drill2.0mm"]),
    },
    footprint = Generic("@stdlib/generics/TestPoint.zen", pins = {"1": "P1"}, configs = ["variant"]),
    doc = "A test point, made by Zener's generic TestPoint.")

"""A plated mounting hole, Zener's `@stdlib/generics/MountingHole.zen`: a
hole in the board, on no bill. Its pad may be left on no net. An unplated
hole has no pad, so no pin, and is not offered here yet.

Args:
  name: its name on the board, `H1`.
  diameter: the screw's thread, `"M2"`, `"M2.5"`, `"M3"`, `"M4"`, `"M5"`,
    `"M6"` or `"M8"`.
  standard: the screw head's standard, `"DIN965"`, when not given, or
    `"ISO14580"`.
  plating: `"TopBottom"`, when not given, `"TopOnly"` or `"Via"`.
  p1: its pad.

Examples:

```python
h1 = MountingHole("H1", diameter = "M3", p1 = gnd)
```
"""
MountingHole = ComponentType("pf.MountingHole",
    pins = {"p1": Pin("1", optional = True, doc = "the plated pad, often on ground")},
    attributes = {
        "diameter": _text("the screw's thread", required = True,
            allowed = ["M2", "M2.5", "M3", "M4", "M5", "M6", "M8"]),
        "standard": _text("the screw head's standard", default = "DIN965", allowed = ["DIN965", "ISO14580"]),
        "plating": _text("where the hole is plated", default = "TopBottom", allowed = ["TopBottom", "TopOnly", "Via"]),
    },
    footprint = Generic("@stdlib/generics/MountingHole.zen", pins = {"1": "P1"},
        configs = ["diameter", "standard", "plating"]),
    doc = "A plated mounting hole, made by Zener's generic MountingHole.")

_HEADER = {
    "mount": _text("how it is mounted", default = "SMD", allowed = ["SMD", "THT"]),
    "pitch": _text("the pin pitch", default = "2.54mm", allowed = ["1.27mm", "2.54mm"]),
    "orientation": _text("which way it points", default = "Vertical", allowed = ["Vertical", "Horizontal"]),
    "gender": _text("pins or a socket", default = "Male", allowed = ["Male", "Female"]),
} | _SOURCED

def _header(pins, rows):
    """The pin header type with `pins` in each of `rows` rows: one type per
    count, as `connector(n, gender)` makes one, since a type lists its
    pins."""
    count = pins * rows
    return ComponentType("pf.PinHeader%dx%s" % (rows, ("0" if pins < 10 else "") + str(pins)),
        pins = {"p%d" % i: str(i) for i in range(1, count + 1)},
        attributes = _HEADER,
        part = Part(kind = "pin header", contacts = "%d x %d" % (rows, pins)),
        part_attributes = {"mount": "mount", "pitch": "pitch", "orientation": "orientation", "gender": "gender",
                           "mpn": "mpn", "manufacturer": "manufacturer"},
        footprint = Generic("@stdlib/generics/PinHeader.zen",
            pins = {str(i): "P%d" % i for i in range(1, count + 1)},
            configs = ["mount", "pitch", "orientation", "gender", "mpn", "manufacturer"],
            args = {"pins": pins, "rows": rows}),
        doc = "A %d x %d pin header or socket, made by Zener's generic PinHeader." % (rows, pins))

def PinHeader(name, pins, rows = 1, mount = "SMD", pitch = "2.54mm", orientation = "Vertical", gender = "Male",
              mpn = None, manufacturer = None, tag = None, purpose = None, **contacts):
    """A pin header or socket, Zener's `@stdlib/generics/PinHeader.zen`.

    Pin `n` is pad `n`, and parameter `pn` puts a net on it, as Zener's `Pn`
    does; in two rows they count across the rows, odd pins in the first.
    Its type is one per size, `pf.PinHeader1x04`.

    Args:
      name: its name on the board, `J1`.
      pins: how many pins in each row, 1 to 40.
      rows: 1 or 2.
      mount: `"SMD"`, when not given, or `"THT"`.
      pitch: `"2.54mm"`, when not given, or `"1.27mm"`.
      orientation: `"Vertical"`, when not given, or `"Horizontal"`, which
        only a through-hole header is.
      gender: `"Male"`, pins, when not given, or `"Female"`, a socket.
      mpn: the manufacturer's part number.
      manufacturer: who makes it.
      tag: its tag on drawings.
      purpose: what this one is for.
      **contacts: the net on each pin, `p1` to `pN`.

    Examples:

    ```python
    j1 = PinHeader("J1", pins = 4, mount = "THT", p1 = vcc, p2 = gnd, p3 = sda, p4 = scl)
    ```
    """
    if type(pins) != "int" or pins < 1 or pins > 40:
        fail("%s: a pin header has 1 to 40 pins in a row; got %r" % (name, pins))
    if rows not in [1, 2]:
        fail("%s: a pin header has 1 or 2 rows; got %r" % (name, rows))
    if mount == "SMD" and orientation == "Horizontal":
        fail("%s: only a through-hole pin header is horizontal" % name)
    if mount == "SMD" and rows == 1 and pins < 2:
        fail("%s: a surface-mount pin header in one row has 2 pins or more" % name)
    if mount == "SMD" and rows == 2 and pins < 2 and gender == "Female":
        fail("%s: a surface-mount socket in two rows has 2 pins or more in each" % name)
    if mount == "THT" and pitch == "1.27mm" and gender == "Female" and orientation == "Horizontal":
        fail("%s: there is no horizontal 1.27mm socket" % name)
    values = {"mount": mount, "pitch": pitch, "orientation": orientation, "gender": gender}
    values = values | {key: value for key, value in [("mpn", mpn), ("manufacturer", manufacturer)] if value != None}
    return _header(pins, rows)(name, tag = tag, purpose = purpose, **(contacts | values))
