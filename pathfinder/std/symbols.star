"""Schematic symbols for the viewer, drawn in this file.

These are line drawings authored here, not tracings of a published standard.
They follow familiar process and electrical conventions closely enough to be
recognizable and are Pathfinder's own; before any drawing here claims ISO,
IEC, or ISA notation, it needs review against the real standard.

The parts of a board are not drawn here. They take their symbols from KiCad
symbol files through `KicadSymbol` in `@pf/board.star`, and the files the
generics use are carried by `@pf` under `symbols/`: KiCad's, unchanged,
under CC-BY-SA 4.0 with KiCad's exception for designs, as
`symbols/LICENSE` says.

A symbol is a presentation of an instance that already exists. Geometry never
implies continuity: an anchor only says where a connection reaches the
drawing, and it is bound to a real port or io field by the instance using it.
Anchors sit on the symbol's own border with a short stub drawn in to the body,
so the viewer can place a port and its label without covering the shape.
An instance whose ports do not all reach an anchor keeps its labelled box.
"""
load("@pf/drawing.star", "symbol")

"""One clamping point joining two connections on the same node;
anchors `a` and `b`.
"""
Terminal = symbol(
    "pf.terminal", size = (72, 32),
    draw = ["M 0 16 L 27 16", "M 45 16 L 72 16",
            {"d": "M 27 16 A 9 9 0 1 0 45 16 A 9 9 0 1 0 27 16", "fill": "surface"}],
    anchors = {"a": (0, 16), "b": (72, 16)},
    doc = "One clamping point joining two connections on the same node.",
)

"""A two-port valve, seen from the process side; anchors `a` and `b`."""
Valve = symbol(
    "pf.valve", size = (120, 56),
    draw = ["M 0 28 L 34 28", "M 86 28 L 120 28",
            "M 34 12 L 34 44 L 60 28 Z", "M 86 12 L 86 44 L 60 28 Z"],
    anchors = {"a": (0, 28), "b": (120, 28)},
    doc = """Two-port valve, seen from the process side alone.

    This symbol declares no continuity or valve state. A component can attach
    a separate coil drawing for its electrical sheet.
    """,
)

"""A two-port valve with a solenoid actuator; anchors `a` and `b`, and a
cable anchor `coil` on the actuator's plug.
"""
SolenoidValve = symbol(
    "pf.valve.solenoid", size = (120, 56),
    draw = ["M 0 38 L 34 38", "M 86 38 L 120 38",
            "M 34 24 L 34 52 L 60 38 Z", "M 86 24 L 86 52 L 60 38 Z",
            "M 60 38 L 60 14", {"d": "M 48 0 L 72 0 L 72 14 L 48 14 Z", "fill": "surface"}],
    anchors = {"a": (0, 38), "b": (120, 38)},
    cables = {"coil": (60, 0)},
    doc = """Two-port valve driven by a solenoid, seen from the process side.

    The box above the body is the solenoid, and its top is where the coil's
    cable plugs in. Like `pf.valve`, it declares no continuity or state.
    """,
)

"""The coil of an actuator, seen from the electrical side; anchors `A1`
and `A2`.
"""
Coil = symbol(
    "pf.coil", size = (96, 48),
    draw = ["M 0 24 L 30 24", "M 66 24 L 96 24",
            {"d": "M 30 14 L 66 14 L 66 34 L 30 34 Z", "fill": "surface"},
            "M 36 18 L 36 30 M 44 18 L 44 30 M 52 18 L 52 30 M 60 18 L 60 30"],
    anchors = {"A1": (0, 24), "A2": (96, 24)},
    doc = "The coil of an actuator, seen from the electrical side alone.",
)

def tank(wells):
    """A vertical vessel with one thermowell per probe.

    Its anchors are `N1` at the top, `N2` at the side, `N4` at the bottom, and
    `well1`, `well2`, … for the wells, named after the ports they land on, so an
    instance with those ports needs no explicit binding.

    Args:
      wells: how many thermowells, from 1.

    Examples:

    ```python
    Tank = ComponentType("demo.Tank", ports = ["N1", "well1"], symbol = tank(1))
    ```
    """
    height = max(170, 112 + (wells - 1) * 26)
    rows = [56 + i * 26 for i in range(wells)]
    return symbol(
        "pf.tank.w%d" % wells, size = (180, height),
        draw = ["M 100 0 L 100 16", "M 140 60 L 180 60", "M 100 %d L 100 %d" % (height - 16, height),
                {"d": "M 60 34 A 40 18 0 0 1 140 34 L 140 %d A 40 18 0 0 1 60 %d Z" %
                      (height - 34, height - 34), "fill": "surface"}] +
               ["M 0 %d L 80 %d M 80 %d L 80 %d" % (y, y, y - 5, y + 5) for y in rows],
        anchors = {"N1": (100, 0), "N2": (180, 60), "N4": (100, height)} |
                  {"well%d" % (i + 1): (0, y) for i, y in enumerate(rows)},
    )

def connector(ports, gender):
    """A mating connector with `ports` rows: face on the left, back on the
    right.

    Anchors are numbered rather than named after an interface, so one drawing
    serves every interface of the same size: `face1`, `face2`, … and `back1`,
    `back2`, …. Bind them to the real ports.

    Args:
      ports: how many rows.
      gender: `male` or `female`, which decides how a port is drawn.

    Examples:

    ```python
    symbol = connector(2, "male")(face1 = "face.p", back1 = "back.p", face2 = "face.n", back2 = "back.n")
    ```
    """
    height = 28 * ports + 32
    rows = [32 + i * 28 for i in range(ports)]
    return symbol(
        "pf.connector.%s.%d" % (gender, ports), size = (328, height),
        draw = [{"d": "M 104 0 H 224 V %d H 104 Z" % height, "fill": "surface"}] +
               ["M 0 %d H 328" % y for y in rows] +
               [{"d": "M 160 %d H 168 V %d H 160 Z" % (y - 3, y + 3), "fill": "ink" if gender == "male" else "surface"} for y in rows],
        anchors = {"face%d" % (i + 1): (0, y) for i, y in enumerate(rows)} |
                  {"back%d" % (i + 1): (328, y) for i, y in enumerate(rows)},
    )

"""A crimped sleeve on one conductor; anchors `core` and `lead`."""
Ferrule = symbol(
    "pf.ferrule", size = (104, 40),
    draw = ["M 0 20 H 104",
            {"d": "M 38 12 H 66 V 28 H 38 Z", "fill": "surface"},
            "M 44 12 V 28 M 50 12 V 28"],
    anchors = {"core": (0, 20), "lead": (104, 20)},
    doc = "A crimped sleeve on one conductor, ready to land on a terminal.",
)

"""A manually operated two-port valve; anchors `a` and `b`."""
HandValve = symbol(
    "pf.hand-valve", size = (120, 72),
    draw = ["M 0 44 L 34 44", "M 86 44 L 120 44",
            "M 34 28 L 34 60 L 60 44 Z", "M 86 28 L 86 60 L 60 44 Z",
            "M 60 44 L 60 20", "M 44 20 L 76 20"],
    anchors = {"a": (0, 44), "b": (120, 44)},
    doc = """Manually operated two-port valve: the process body under a hand lever.

    The lever says an operator sets this valve, not what position it is in.
    Like every valve here the symbol declares no continuity.
    """,
)

"""A self-operated pressure regulator; anchors `inlet` and `outlet`."""
Regulator = symbol(
    "pf.regulator", size = (152, 88),
    draw = ["M 0 60 L 50 60", "M 102 60 L 152 60",
            "M 50 44 L 50 76 L 76 60 Z", "M 102 44 L 102 76 L 76 60 Z",
            "M 76 60 L 76 40",
            {"d": "M 48 40 A 28 28 0 0 1 104 40 Z", "fill": "surface"},
            "M 76 12 L 76 6", "M 64 6 L 88 6"],
    anchors = {"inlet": (0, 60), "outlet": (152, 60)},
    doc = """Self-operated pressure regulator: a valve body under a loaded spring.

    The spring says the valve position follows pressure rather than an
    operator or a coil. The setpoint is a property of the instance, not of
    this drawing, and the symbol asserts no continuity between the ports.
    """,
)

"""A supplied medium entering the drawing; anchor `port`."""
Supply = symbol(
    "pf.supply", size = (104, 100),
    draw = [{"d": "M 20 88 L 20 48 A 20 20 0 0 1 60 48 L 60 88 Z", "fill": "surface"},
            "M 40 28 L 40 20", "M 28 20 L 52 20",
            "M 60 64 L 104 64"],
    anchors = {"port": (104, 64)},
    doc = "A supplied medium entering the drawing: a cylinder with its outlet valve.",
)

"""A discharge leaving the drawing to atmosphere; anchor `port`."""
Vent = symbol(
    "pf.vent", size = (76, 60),
    draw = ["M 0 30 L 36 30", "M 36 30 L 72 8", "M 36 30 L 72 52"],
    anchors = {"port": (0, 30)},
    doc = "A discharge leaving the drawing: an open outlet to atmosphere.",
)

"""A field instrument seen from the process side; anchor `process`, and a
cable anchor `signal` on top of its head.
"""
Transmitter = symbol(
    "pf.transmitter", size = (104, 52),
    draw = ["M 0 26 L 32 26", "M 18 16 L 18 36", "M 52 0 L 52 6",
            {"d": "M 32 26 A 20 20 0 1 0 72 26 A 20 20 0 1 0 32 26", "fill": "surface"}],
    anchors = {"process": (0, 26)},
    cables = {"signal": (52, 0)},
    doc = """A field instrument sensing the process, seen from the process side.

    The balloon is the instrument itself; what it measures and reports is the
    instance's identity and its signal wiring, not this shape.
    """,
)

"""The two-wire signal side of a field instrument; anchors `1` and `2`."""
LoopSource = symbol(
    "pf.loop.2wire", size = (104, 52),
    draw = ["M 0 26 L 32 26", "M 72 26 L 104 26",
            {"d": "M 32 26 A 20 20 0 1 0 72 26 A 20 20 0 1 0 32 26", "fill": "surface"},
            "M 42 34 L 62 18", "M 62 18 L 54 20", "M 62 18 L 58 25"],
    anchors = {"1": (0, 26), "2": (104, 26)},
    doc = "The two-wire signal side of a field instrument: a loop current source.",
)

"""A resistance sensing element; anchors `1` and `2`."""
Rtd = symbol(
    "pf.rtd", size = (104, 56),
    draw = ["M 0 28 L 30 28", "M 74 28 L 104 28",
            {"d": "M 30 16 L 74 16 L 74 40 L 30 40 Z", "fill": "surface"},
            "M 32 50 L 72 6", "M 72 6 L 63 10", "M 72 6 L 68 15"],
    anchors = {"1": (0, 28), "2": (104, 28)},
    doc = """A resistance sensing element: a resistor crossed by a sensing arrow.

    The arrow says the resistance follows a measured quantity. Which quantity,
    and the element's curve, belong to the instance's part data.
    """,
)

"""A closed pocket in a vessel wall; anchor `well`."""
Well = symbol(
    "pf.well", size = (104, 56),
    draw = ["M 0 28 L 30 28", "M 30 10 L 30 46",
            {"d": "M 30 16 L 64 16 A 12 12 0 0 1 64 40 L 30 40 Z", "fill": "surface"}],
    anchors = {"well": (0, 28)},
    doc = "A closed pocket in a vessel wall that an element reaches into.",
)

# --- Cabinet devices -----------------------------------------------------------
# What a control cabinet's circuit diagram draws for each device, after the
# IEC 60617 shapes a panel builder reads: a terminal is a clamp on the wire,
# a fuse a cartridge with the wire through it, a supply a converter square.
# Each is drawn left to right, the wire entering at the left.

"""A terminal block on a wire: a clamp with a point on each side, `a` and
`b`, and the shaft a plug-in bridge enters beneath it, `bridge`.
"""
TerminalBlock = symbol(
    "pf.terminal-block", size = (64, 32),
    draw = ["M 0 14 L 25 14", "M 39 14 L 64 14", "M 32 21 L 32 32",
            {"d": "M 25 14 A 7 7 0 1 0 39 14 A 7 7 0 1 0 25 14", "fill": "surface"}],
    anchors = {"a": (0, 14), "b": (64, 14), "bridge": (32, 32)},
    doc = """A terminal block on a wire: one clamping point, a connection on each side.

    The tick beneath the clamp is the function shaft a plug-in bridge enters;
    a bridge is drawn from there, and nothing else lands on it.
    """,
)

"""A protective conductor terminal block: the clamp marked with the
protective earth sign, points `a` and `b`, its bridge shaft `bridge` and
its foot on the rail, `rail`.
"""
EarthTerminalBlock = symbol(
    "pf.terminal-block.pe", size = (64, 40),
    draw = ["M 0 16 L 23 16", "M 41 16 L 64 16", "M 26 22 L 26 40", "M 38 22 L 38 40",
            {"d": "M 23 16 A 9 9 0 1 0 41 16 A 9 9 0 1 0 23 16", "fill": "surface"},
            "M 32 10 L 32 15 M 27 15 L 37 15 M 29 18 L 35 18 M 31 21 L 33 21"],
    anchors = {"a": (0, 16), "b": (64, 16), "bridge": (26, 40), "rail": (38, 40)},
    doc = """A protective conductor terminal block: a clamp marked with the earth sign.

    Beneath it, the bridge shaft on the left and the foot that bonds it to
    the rail on the right: the rail is a connection made by mounting.
    """,
)

"""A disconnect terminal block: two clamps, `a` and `b`, joined by a knife
link that opens between them, with the jumper slot of each side beneath
it, `bridge_a` and `bridge_b`.
"""
DisconnectTerminalBlock = symbol(
    "pf.terminal-block.disconnect", size = (96, 36),
    draw = ["M 0 14 L 13 14", "M 27 14 L 38 14", "M 58 14 L 69 14", "M 83 14 L 96 14",
            {"d": "M 13 14 A 7 7 0 1 0 27 14 A 7 7 0 1 0 13 14", "fill": "surface"},
            {"d": "M 69 14 A 7 7 0 1 0 83 14 A 7 7 0 1 0 69 14", "fill": "surface"},
            {"d": "M 36 14 A 2 2 0 1 0 40 14 A 2 2 0 1 0 36 14", "fill": "ink"},
            "M 38 14 L 58 14", "M 58 9 L 58 19", "M 20 21 L 20 36", "M 76 21 L 76 36"],
    anchors = {"a": (0, 14), "b": (96, 14), "bridge_a": (20, 36), "bridge_b": (76, 36)},
    doc = """A disconnect terminal block: two clamps joined by a knife link.

    The link pivots on the left clamp's side and closes on the right's; it
    opens without a conductor being touched, so the two sides are two nodes.
    Where a circuit is bonded to earth, this is the bond drawn: the circuit
    on one side, PE on the other.
    """,
)

"""A fuse, or a fuse terminal block: a cartridge with the wire through it;
anchors `a` and `b`.
"""
Fuse = symbol(
    "pf.fuse", size = (88, 28),
    draw = ["M 0 14 L 26 14", "M 62 14 L 88 14",
            {"d": "M 26 6 L 62 6 L 62 22 L 26 22 Z", "fill": "surface"}, "M 26 14 L 62 14"],
    anchors = {"a": (0, 14), "b": (88, 14)},
    doc = "A fuse: the cartridge, with the conductor it protects running through it.",
)

def converter(inputs, outputs, output = "dc"):
    """A power converter: the square split by its diagonal, alternating
    current marked in one half and what it gives in the other.

    Anchors are numbered, `in1`, `in2`, … down the left and `out1`, `out2`,
    … down the right, so one drawing serves every supply of the same size.
    Bind them to the real ports.

    Args:
      inputs: how many connections on the input side, from 1.
      outputs: how many on the output side, from 1.
      output: `dc`, a direct current supply, or `battery`, a charger.

    Examples:

    ```python
    symbol = converter(3, 2)(in1 = "L", in2 = "N", in3 = "PE", out1 = "+", out2 = "-")
    ```
    """
    if output not in ["dc", "battery"]:
        fail("converter output is dc or battery; got %r" % output)
    rows = max(inputs, outputs)
    height = 24 * rows + 40
    left, right, top, bottom = 28, 108, 8, height - 8
    mark = (["M 84 %d L 100 %d M 84 %d L 100 %d" % (bottom - 22, bottom - 22, bottom - 16, bottom - 16)]
            if output == "dc" else
            ["M 88 %d L 88 %d M 94 %d L 94 %d" % (bottom - 28, bottom - 10, bottom - 24, bottom - 14),
             "M 80 %d L 88 %d M 94 %d L 102 %d" % (bottom - 19, bottom - 19, bottom - 19, bottom - 19)])
    return symbol(
        "pf.converter.%s.%dx%d" % (output, inputs, outputs), size = (136, height),
        draw = [{"d": "M %d %d L %d %d L %d %d L %d %d Z" % (left, top, right, top, right, bottom, left, bottom),
                 "fill": "surface"},
                "M %d %d L %d %d" % (left, bottom, right, top),
                "M 36 26 Q 42 18 48 26 T 60 26"] + mark +
               ["M 0 %d L %d %d" % (32 + 24 * i, left, 32 + 24 * i) for i in range(inputs)] +
               ["M %d %d L 136 %d" % (right, 32 + 24 * i, 32 + 24 * i) for i in range(outputs)],
        anchors = {"in%d" % (i + 1): (0, 32 + 24 * i) for i in range(inputs)} |
                  {"out%d" % (i + 1): (136, 32 + 24 * i) for i in range(outputs)},
        doc = """A power converter: alternating current in on the left, %s out on the right.

        The square split by its diagonal is a converter; the marks say what
        it converts, never which pin is which, which the anchors' labels say.
        """ % ("direct current" if output == "dc" else "a battery's charge"),
    )

"""A push button with one normally open contact; anchors `a` and `b`.
"""
PushButton = symbol(
    "pf.push-button.no", size = (88, 52),
    draw = ["M 0 42 L 28 42", "M 60 42 L 88 42", "M 60 36 L 60 42", "M 28 42 L 58 30",
            "M 43 34 L 43 30 M 43 26 L 43 22 M 43 18 L 43 14", "M 35 4 L 35 10 L 51 10 L 51 4"],
    anchors = {"a": (0, 42), "b": (88, 42)},
    doc = """A push button, momentary, with one normally open contact.

    The contact is drawn open, as it rests: that it closes is a state, and
    the drawing asserts no continuity. The dashed stem joins it to the button.
    """,
)

"""A battery: one cell, its long plate the positive and its short, heavy
plate the negative; anchors `p` and `n`.
"""
Battery = symbol(
    "pf.battery", size = (88, 40),
    draw = ["M 0 20 L 38 20", "M 50 20 L 88 20", "M 38 4 L 38 36",
            {"d": "M 47 11 L 50 11 L 50 29 L 47 29 Z", "fill": "ink"}],
    anchors = {"p": (0, 20), "n": (88, 20)},
    doc = """A battery, drawn as one cell however many it holds: the long plate
    is the positive terminal and the short heavy one the negative, so the
    polarity reads without the labels.
    """,
)

"""A contactor with one normally open main contact and its coil; anchors
`a` and `b` on the main contact, `x1` and `x2` on the coil.
"""
Contactor = symbol(
    "pf.contactor.no", size = (88, 76),
    draw = ["M 0 20 L 28 20", "M 60 20 L 88 20", "M 60 14 L 60 20", "M 28 20 L 58 8",
            "M 44 18 L 44 24 M 44 29 L 44 35 M 44 40 L 44 46",
            {"d": "M 32 50 L 56 50 L 56 66 L 32 66 Z", "fill": "surface"},
            "M 0 58 L 32 58", "M 56 58 L 88 58"],
    anchors = {"a": (0, 20), "b": (88, 20), "x1": (0, 58), "x2": (88, 58)},
    doc = """A contactor: its main contact above, drawn open as it rests, and
    the coil that closes it below, joined to the contact by the dashed
    linkage. The drawing asserts no continuity: that the contact closes is
    a state.
    """,
)

"""A bus bar: one heavy bar every connection lands on, all one node;
anchor `a` on the left, `b` and `c` on the right.
"""
BusBar = symbol(
    "pf.busbar.1x2", size = (64, 56),
    draw = [{"d": "M 28 6 L 36 6 L 36 50 L 28 50 Z", "fill": "ink"},
            "M 0 28 L 28 28", "M 36 16 L 64 16", "M 36 40 L 64 40"],
    anchors = {"a": (0, 28), "b": (64, 16), "c": (64, 40)},
    doc = """A bus bar, or a stud that lugs are stacked on: the one heavy bar
    is the node, so where the conductors meet it says they are joined.
    """,
)

"""An indicator light; anchors `a` and `b`."""
Lamp = symbol(
    "pf.lamp", size = (88, 36),
    draw = ["M 0 18 L 30 18", "M 58 18 L 88 18",
            {"d": "M 30 18 A 14 14 0 1 0 58 18 A 14 14 0 1 0 30 18", "fill": "surface"},
            "M 34 8 L 54 28 M 54 8 L 34 28"],
    anchors = {"a": (0, 18), "b": (88, 18)},
    doc = "An indicator light: the circle crossed, which is a lamp whatever its colour.",
)

# --- Switchgear ------------------------------------------------------------------
# A switching device is drawn as its poles, one row each and 28 apart, the
# wire entering at the left as everywhere in this section. Each pole's moving
# contact hinges at x 28 and rests open, rising to x 58; its fixed contact at
# x 60 says what the pole is: a stop for a plain contact, a bar across the
# wire for a disconnector, a cross for a circuit breaker, an arc for a
# contactor. The dashed line at x 44 is the mechanical linkage: it joins the
# poles a device moves together to what moves them, a trip unit or a handle
# above, a coil below. A contact drawn open or closed is how it rests, never
# a state, and no drawing here joins its two sides.

def _link(top, bottom):
    """The mechanical linkage at x 44, dashes of 6 with gaps of 5."""
    return " ".join(["M 44 %d L 44 %d" % (y, min(y + 6, bottom)) for y in range(top, bottom, 11)])

def _pole(y, mark, width = 100):
    """One pole on row y: in to the hinge, the moving contact, the fixed
    contact with its mark, and out to the right edge, `width`. The wire out
    is longer than the wire in, so a marking such as 2T1 stands clear of
    the fixed contact's mark."""
    if mark == "break":
        # A break contact rests closed: the blade leans down onto a stop
        # below the wire.
        return "M 0 %d L 28 %d M 28 %d L 64 %d M 60 %d L 60 %d M 60 %d L %d %d" % (
            y, y, y, y + 6, y, y + 8, y, width, y)
    fixed = {
        "make": "M 60 %d L 60 %d" % (y - 6, y),
        "disconnector": "M 60 %d L 60 %d" % (y - 7, y + 7),
        "breaker": "M 56 %d L 64 %d M 64 %d L 56 %d" % (y - 4, y + 4, y - 4, y + 4),
        "contactor": "M 60 %d A 4 4 0 0 1 60 %d" % (y - 8, y),
    }[mark]
    return "M 0 %d L 28 %d M 28 %d L 58 %d M 60 %d L %d %d %s" % (y, y, y, y - 12, y, width, y, fixed)

def _poles(rows, mark, neutral, width = 100):
    """The rows of a device's poles and their anchors: `a1`, `b1`, … on the
    line and load side of each, `aN` and `bN` on a neutral pole, drawn last
    as a plain contact, which a breaker's neutral is: switched, not tripped."""
    draw, anchors = [], {}
    for i, y in enumerate(rows):
        last = neutral and i == len(rows) - 1
        draw.append(_pole(y, "make" if last and mark == "breaker" else mark, width))
        name = "N" if last else str(i + 1)
        anchors["a" + name] = (0, y)
        anchors["b" + name] = (width, y)
    return draw, anchors

def _trip(top, residual = False):
    """A trip unit above the poles: the box the linkage hangs from, with the
    overload's bimetal step on the left and the short-circuit release's
    coil on the right, or empty where a residual current release drives it."""
    marks = [] if residual else ["M 31 %d L 36 %d L 36 %d L 41 %d" % (top + 12, top + 12, top + 6, top + 6),
                                 "M 48 %d L 56 %d M 48 %d L 56 %d M 48 %d L 48 %d M 56 %d L 56 %d" % (
                                     top + 5, top + 5, top + 13, top + 13, top + 5, top + 13, top + 5, top + 13)]
    return [{"d": "M 28 %d L 60 %d L 60 %d L 28 %d Z" % (top, top, top + 18, top + 18), "fill": "surface"}] + marks

def _handle(top):
    """A rotary handle above the linkage: the crank a turning operator draws."""
    return "M 34 %d L 34 %d L 54 %d L 54 %d" % (top, top + 6, top + 6, top + 12)

def _check_poles(poles, allowed, what):
    if poles not in allowed:
        fail("%s takes %s poles; got %r" % (what, " or ".join([str(p) for p in allowed]), poles))

def breaker(poles, neutral = False):
    """A miniature circuit breaker: its poles, each a contact that trips,
    hung from one trip unit with a thermal and a magnetic release.

    Anchors are `a1` and `b1` for the first pole's line and load side, `a2`
    and `b2` for the second, …, and `aN` and `bN` for a switched neutral,
    drawn last. Bind them to the real markings.

    Args:
      poles: how many tripped poles, 1 to 4.
      neutral: whether a switched neutral pole follows them, 1P+N or 3P+N.

    Examples:

    ```python
    symbol = breaker(1)(a1 = "1", b1 = "2")
    ```
    """
    _check_poles(poles, [1, 2, 3, 4], "a breaker")
    rows = [44 + 28 * i for i in range(poles + (1 if neutral else 0))]
    draw, anchors = _poles(rows, "breaker", neutral)
    return symbol(
        "pf.breaker.%d%s" % (poles, "n" if neutral else ""), size = (100, rows[-1] + 16),
        draw = _trip(4) + draw + [_link(22, rows[-1] - 6)],
        anchors = anchors,
        doc = """A circuit breaker, %d pole%s%s: each tripped pole's fixed contact is a
        cross, and the dashed linkage joins them to the trip unit above, its
        overload's bimetal step and its short-circuit release's coil.
        """ % (poles, "s" if poles > 1 else "", " and a switched neutral" if neutral else ""),
    )

def residual_current_device(poles):
    """A residual current device: its poles pass through the core balance
    transformer, drawn as the ring round their load side, which trips them
    all through the release above.

    Anchors are `a1`, `b1`, … for the phases and `aN`, `bN` for the
    neutral, drawn last.

    Args:
      poles: 2 for 1P+N, 4 for 3P+N.

    Examples:

    ```python
    symbol = residual_current_device(2)(a1 = "1", b1 = "2", aN = "N", bN = "N'")
    ```
    """
    _check_poles(poles, [2, 4], "a residual current device")
    rows = [44 + 28 * i for i in range(poles)]
    # The ring takes room on the wire out: the markings stand beyond it.
    draw, anchors = _poles(rows, "make", True, 120)
    middle, reach = (rows[0] + rows[-1]) // 2, (rows[-1] - rows[0]) // 2 + 9
    ring = "M 80 %d A 5 %d 0 1 0 80 %d A 5 %d 0 1 0 80 %d" % (middle - reach, reach, middle + reach, reach, middle - reach)
    return symbol(
        "pf.rcd.%d" % poles, size = (120, rows[-1] + 16),
        draw = _trip(4, residual = True) + draw +
               [{"d": ring, "fill": "none"}, "M 80 %d L 80 13 L 60 13" % (middle - reach), _link(22, rows[-1] - 6)],
        anchors = anchors,
        doc = """A residual current device, %s: the ring round the poles' load side
        is the core balance transformer, and it trips every pole through the
        release above. It has no overcurrent release of its own.
        """ % ("1P+N" if poles == 2 else "3P+N"),
    )

def switch_disconnector(poles):
    """A switch disconnector, a main switch: its poles, each with the
    disconnector's bar and the load switch's ring at its fixed contact,
    turned together by the rotary handle above.

    Anchors are `a1`, `b1`, … for the poles, and `aN`, `bN` for a fourth,
    neutral pole.

    Args:
      poles: 3, or 4 for three phases and the neutral.

    Examples:

    ```python
    symbol = switch_disconnector(3)(a1 = "1", b1 = "2", a2 = "3", b2 = "4", a3 = "5", b3 = "6")
    ```
    """
    _check_poles(poles, [3, 4], "a switch disconnector")
    rows = [36 + 28 * i for i in range(poles)]
    draw, anchors = _poles(rows, "disconnector", False)
    # The ring on each fixed contact says the pole breaks a load.
    draw += [{"d": "M 66 %d A 3 3 0 1 0 60 %d A 3 3 0 1 0 66 %d" % (y, y, y), "fill": "surface"}
             for y in rows]
    if poles == 4:
        anchors.pop("a4")
        anchors.pop("b4")
        anchors["aN"], anchors["bN"] = (0, rows[3]), (100, rows[3])
    return symbol(
        "pf.switch-disconnector.%d" % poles, size = (100, rows[-1] + 16),
        draw = [_handle(4)] + draw + [_link(10, rows[-1] - 6)],
        anchors = anchors,
        doc = """A switch disconnector, %d poles: the bar across each fixed contact is
        the disconnector's, the ring on it the load switch's, and the crank
        above is the rotary handle that turns every pole together.
        """ % poles,
    )

"""A motor protection switch, three poles: breaker poles under a trip unit
with the overload's bimetal and the short-circuit release, turned by a
rotary handle; anchors `a1`, `b1`, `a2`, `b2`, `a3` and `b3`.
"""
MotorProtectionSwitch = symbol(
    "pf.motor-protection-switch", size = (100, 132),
    draw = [_handle(2)] + _trip(16) + _poles([60, 88, 116], "breaker", False)[0] +
           [_link(34, 110), "M 44 8 L 44 16"],
    anchors = _poles([60, 88, 116], "breaker", False)[1],
    doc = """A motor protection switch: three breaker poles hung from one trip
    unit, the overload's bimetal and the short-circuit release, under the
    rotary handle that switches it by hand.
    """,
)

def contactor(poles = 3, aux = []):
    """A contactor drawn whole: its main contacts, its auxiliary contacts
    below them, and the coil that moves them all at the bottom, on one
    dashed linkage.

    A circuit diagram often draws a contactor's coil in the control circuit
    and its contacts in the power circuit. A part is drawn once here, so
    this is the attached form, every contact beside its coil.

    Anchors are `a1`, `b1`, … for the main poles, `aux1a`, `aux1b`, … for
    the auxiliary contacts, and `A1` and `A2` for the coil.

    Args:
      poles: how many main poles, 1 to 4.
      aux: each auxiliary contact in order, `"no"` normally open or `"nc"`
        normally closed.

    Examples:

    ```python
    symbol = contactor(3, ["no"])(a1 = "1L1", b1 = "2T1", aux1a = "13", aux1b = "14")
    ```
    """
    _check_poles(poles, [1, 2, 3, 4], "a contactor")
    if type(aux) != "list" or not all([kind in ["no", "nc"] for kind in aux]):
        fail("a contactor's aux lists its auxiliary contacts as \"no\" or \"nc\"; got %r" % (aux,))
    rows = [20 + 28 * i for i in range(poles)]
    draw, anchors = _poles(rows, "contactor", False)
    for i, kind in enumerate(aux):
        y = rows[-1] + 36 + 28 * i
        draw.append(_pole(y, "make" if kind == "no" else "break"))
        anchors["aux%da" % (i + 1)] = (0, y)
        anchors["aux%db" % (i + 1)] = (100, y)
    coil = rows[-1] + 28 * len(aux) + 44
    draw = draw + [{"d": "M 32 %d L 56 %d L 56 %d L 32 %d Z" % (coil - 8, coil - 8, coil + 8, coil + 8), "fill": "surface"},
                   "M 0 %d L 32 %d M 56 %d L 100 %d" % (coil, coil, coil, coil), _link(rows[0] - 4, coil - 8)]
    anchors["A1"], anchors["A2"] = (0, coil), (100, coil)
    return symbol(
        "pf.contactor.%d%s" % (poles, "".join(["." + kind for kind in aux])), size = (100, coil + 16),
        draw = draw,
        anchors = anchors,
        doc = """A contactor, %d main pole%s with the contactor's arc on each fixed
        contact%s, and the coil that closes them at the bottom, on one
        dashed linkage.
        """ % (poles, "s" if poles > 1 else "",
               ", its auxiliary contacts below them" if aux else ""),
    )

"""A relay with one changeover contact and its coil: the common `com`,
the normally open `no` and the normally closed `nc`, and the coil's `A1`
and `A2`.
"""
Relay = symbol(
    "pf.relay.co", size = (100, 100),
    draw = ["M 0 34 L 28 34 M 28 34 L 64 48",
            "M 60 14 L 100 14 M 60 14 L 60 22",
            "M 60 54 L 100 54 M 60 44 L 60 54",
            {"d": "M 32 76 L 56 76 L 56 92 L 32 92 Z", "fill": "surface"},
            "M 0 84 L 32 84 M 56 84 L 100 84", _link(43, 76)],
    anchors = {"com": (0, 34), "no": (100, 14), "nc": (100, 54), "A1": (0, 84), "A2": (100, 84)},
    doc = """A relay: one changeover contact above, resting on its normally
    closed side, and the coil below that moves it, on the dashed linkage.
    """,
)

def electronic_breaker(channels, signals = 0):
    """An electronic circuit breaker: one supply in, and a channel out for
    each protected branch, each a breaker contact fed from the common bus,
    inside the device's outline.

    Anchors are `supply` and `ref`, the input and the reference, and
    `s1`, `s2`, … for the signal connections, down the left; `out1`,
    `out2`, … for the channels down the right.

    Args:
      channels: how many channels, from 1.
      signals: how many signal connections, from 0.

    Examples:

    ```python
    symbol = electronic_breaker(4, 3)(supply = "+", ref = "-", out1 = "1", s1 = "S1")
    ```
    """
    if type(channels) != "int" or channels < 1 or type(signals) != "int" or signals < 0:
        fail("an electronic breaker has 1 or more channels and 0 or more signals")
    rows = max(channels, signals + 2)
    ys = [32 + 28 * i for i in range(rows)]
    height = ys[-1] + 24
    draw = [{"d": "M 28 8 L 108 8 L 108 %d L 28 %d Z" % (height - 8, height - 8), "fill": "surface"},
            "M 0 32 L 40 32 M 40 32 L 40 %d" % ys[channels - 1]]
    for y in ys[:channels]:
        draw.append("M 40 %d L 56 %d M 56 %d L 82 %d M 80 %d L 88 %d M 88 %d L 80 %d M 84 %d L 136 %d" % (
            y, y, y, y - 10, y - 4, y + 4, y - 4, y + 4, y, y))
    left = ys[1:signals + 1] + [ys[-1]]
    draw.append(" ".join(["M 0 %d L 28 %d" % (y, y) for y in left]))
    return symbol(
        "pf.electronic-breaker.%dx%d" % (channels, signals), size = (136, height),
        draw = draw,
        anchors = {"supply": (0, 32), "ref": (0, ys[-1])} |
                  {"s%d" % (i + 1): (0, ys[i + 1]) for i in range(signals)} |
                  {"out%d" % (i + 1): (136, ys[i]) for i in range(channels)},
        doc = """An electronic circuit breaker: the supply enters on a bus inside the
        outline, and each channel leaves it through a breaker contact of its
        own; the reference and the signal connections are on the left.
        """,
    )

"""A terminal block with two clamping points on each side, all one node:
`a1` and `a2` on the left, `b1` and `b2` on the right, and the shaft a
bridge enters, `bridge`.
"""
DistributionTerminalBlock = symbol(
    "pf.terminal-block.4", size = (64, 44),
    draw = ["M 0 10 L 16 10 L 26 14 M 0 26 L 16 26 L 26 22",
            "M 64 10 L 48 10 L 38 14 M 64 26 L 48 26 L 38 22",
            "M 32 25 L 32 44",
            {"d": "M 25 18 A 7 7 0 1 0 39 18 A 7 7 0 1 0 25 18", "fill": "surface"}],
    anchors = {"a1": (0, 10), "a2": (0, 26), "b1": (64, 10), "b2": (64, 26), "bridge": (32, 44)},
    doc = """A terminal block with four clamping points on one node, two a side,
    as a distribution block: the clamp of `pf.terminal-block`, with two
    wires reaching it from each side.
    """,
)

# --- Circular connectors ---------------------------------------------------------
# An M12, an M8 or a 7/8" connector is read by its face: the rim, the key,
# and the contacts where they stand, a pin filled and a socket open. The
# symbol draws that face small, beside the rows its contacts are wired on.

def _n(value):
    rounded = float(int(value * 100 + (0.5 if value >= 0 else -0.5))) / 100.0
    return str(int(rounded)) if rounded == float(int(rounded)) else str(rounded)

def _ring(cx, cy, r):
    return "M %s %s A %s %s 0 1 0 %s %s A %s %s 0 1 0 %s %s" % (
        _n(cx - r), _n(cy), _n(r), _n(r), _n(cx + r), _n(cy), _n(r), _n(r), _n(cx - r), _n(cy))

def face_glyph(centre, radius, contacts, gender, key = (0, 1)):
    """A circular connector's face drawn small inside a symbol: its rim,
    the notch of its key, and each contact where the face has it.

    Returns draw entries for `symbol(draw = ...)`: the rim, the key, and the
    contacts in one entry, filled for pins and open for sockets.

    Args:
      centre: the face's centre in the symbol, `(x, y)`.
      radius: the rim's radius in the symbol's units.
      contacts: each contact as `(x, y)`, a share of the rim's radius from
        the centre, x across and y up, looking at the mating face.
      gender: `male`, pins drawn filled, or `female`, sockets drawn open.
      key: the key's direction from the centre, `(x, y)` with y up, or
        `None` for a face its source draws with no key.

    Examples:

    ```python
    draw = face_glyph((40, 30), 18, [(0.42, 0.42), (-0.42, 0.42), (0, 0)], "female")
    ```
    """
    if gender not in ["male", "female"]:
        fail("a face is male or female; got %r" % (gender,))
    cx, cy = centre[0], centre[1]
    dot = max(1.6, radius * 0.13)
    draw = [{"d": _ring(cx, cy, radius), "fill": "surface"}]
    if key != None:
        kx, ky = cx + key[0] * (radius - dot), cy - key[1] * (radius - dot)
        draw.append({"d": "M %s %s h %s v %s h %s Z" % (_n(kx - dot), _n(ky - dot), _n(2 * dot), _n(2 * dot), _n(-2 * dot)),
                     "fill": "ink"})
    pins = " ".join([_ring(cx + x * radius, cy - y * radius, dot) for x, y in contacts])
    draw.append({"d": pins, "fill": "ink" if gender == "male" else "surface"})
    return draw

def circular_connector(name, rows, faces, face = "face.", back = "back.", side = "left", doc = None):
    """A circular connector on a circuit diagram: its face drawn small above
    the rows its contacts are wired on, the mating side at the left and the
    wire side, where it has one, at the right.

    Anchors are the ports themselves, `face.1` on the left and `back.1` on
    the right, so a type whose ports carry those names needs no binding. A
    cordset draws both its ends: face `a.` on the left, `b.` on the right,
    each end's face above its own side.

    Args:
      name: the symbol's id, `library.name`.
      rows: the contacts' designations, top to bottom.
      faces: one or two faces, each `(contacts, gender, key)` as `face_glyph`
        takes them; the first is drawn at the left.
      face: the prefix of the left anchors.
      back: the prefix of the right anchors, or `None` for a part with only
        its face, a device's receptacle.
      side: where a part with only its face is wired, `left` or `right`: a
        source, a transmitter, is read from the right and a load from the
        left.
      doc: what it depicts.

    Examples:

    ```python
    Plug = circular_connector("m12.a.male.3", ["1", "3", "4"],
        [([(0.71, 0.71), (-0.71, -0.71), (0.71, -0.71)], "male", (0, 1))])
    ```
    """
    if type(rows) != "list" or not rows:
        fail("a circular connector needs the designations of its rows")
    if type(faces) != "list" or len(faces) not in [1, 2]:
        fail("a circular connector draws one face, or two for a cordset's ends")
    if side not in ["left", "right"] or (side == "right" and back != None):
        fail("only a part with its face alone is wired on the right")
    pitch, stub, radius = 20, 48, 18
    body = 64 if len(faces) == 1 else 112
    # A face wired on the right is the same drawing with the stub moved.
    shift = 0 if side == "left" else -stub
    top = 2 * radius + 16
    height = top + pitch * len(rows) + 4
    ys = [top + pitch * i + pitch / 2 for i in range(len(rows))]
    left, right = stub + shift, stub + body + shift
    draw = [{"d": "M %d 0 H %d V %d H %d Z" % (left, right, height, left), "fill": "surface"}]
    for i, one in enumerate(faces):
        x = left + body / 2 if len(faces) == 1 else left + body / 4 + i * body / 2
        draw = draw + face_glyph((x, radius + 6), radius, one[0], one[1], one[2] if len(one) > 2 else (0, 1))
    end = right + stub if back != None or side == "right" else right
    draw.append(" ".join(["M %d %s H %s" % (0 if side == "left" else left, _n(y), _n(end)) for y in ys]))
    # Where the contact is, on each row: a pin is a filled bar, a socket an
    # open one, as the face above it.
    marks = [one[1] for one in faces]
    for i, gender in enumerate(marks):
        x = left + 10 if i == 0 and side == "left" else right - 22
        draw.append({"d": " ".join(["M %s %s h 12 v 6 h -12 Z" % (_n(x), _n(y - 3)) for y in ys]),
                     "fill": "ink" if gender == "male" else "surface"})
    anchors = {face + r: (0 if side == "left" else end, ys[i]) for i, r in enumerate(rows)}
    if back != None:
        anchors = anchors | {back + r: (end, ys[i]) for i, r in enumerate(rows)}
    return symbol(name, size = (end, height), draw = draw, anchors = anchors,
        doc = doc or "A circular connector: its face, with each contact's row beneath it.")
