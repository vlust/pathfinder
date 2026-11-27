"""Schematic symbols for the viewer, drawn in this file.

These are line drawings authored here, not tracings of a published standard.
They follow familiar process and electrical conventions closely enough to be
recognizable and carry no third-party asset licence; before any drawing here
claims ISO, IEC, or ISA notation, it needs review against the real standard.

A symbol is a presentation of an instance that already exists. Geometry never
implies continuity: an anchor only says where a connection reaches the
drawing, and it is bound to a real port or io field by the instance using it.
Anchors sit on the symbol's own border with a short stub drawn in to the body,
so the viewer can place a port and its label without covering the shape.
An instance whose ports do not all reach an anchor keeps its labelled box.

The parts a running plant's state is drawn on are named, and each symbol's
`shows` says which role is drawn where: a valve's body is painted open or
shut, a vessel fills inside its outline, an instrument's reading is written
under its head. The drawing itself still states no state.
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
            {"d": "M 34 12 L 34 44 L 60 28 Z M 86 12 L 86 44 L 60 28 Z", "part": "body"}],
    anchors = {"a": (0, 28), "b": (120, 28)},
    shows = {"position": {"part": "body", "at": (60, 56)}},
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
            {"d": "M 34 24 L 34 52 L 60 38 Z M 86 24 L 86 52 L 60 38 Z", "part": "body"},
            "M 60 38 L 60 14", {"d": "M 48 0 L 72 0 L 72 14 L 48 14 Z", "fill": "surface", "part": "actuator"}],
    anchors = {"a": (0, 38), "b": (120, 38)},
    cables = {"coil": (60, 0)},
    shows = {"position": {"part": "body", "at": (60, 56)}, "command": {"part": "actuator"}},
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
            {"d": "M 30 14 L 66 14 L 66 34 L 30 34 Z", "fill": "surface", "part": "winding"},
            "M 36 18 L 36 30 M 44 18 L 44 30 M 52 18 L 52 30 M 60 18 L 60 30"],
    anchors = {"A1": (0, 24), "A2": (96, 24)},
    shows = {"command": {"part": "winding"}},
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
                      (height - 34, height - 34), "fill": "surface", "part": "vessel"}] +
               ["M 0 %d L 80 %d M 80 %d L 80 %d" % (y, y, y - 5, y + 5) for y in rows],
        anchors = {"N1": (100, 0), "N2": (180, 60), "N4": (100, height)} |
                  {"well%d" % (i + 1): (0, y) for i, y in enumerate(rows)},
        # The level fills the vessel from its lower head to its upper one;
        # pressure and temperature are written in the ullage.
        shows = {"level": {"part": "vessel", "fill": (60, 16, 80, height - 32)},
                 "pressure": {"at": (100, 46)}, "temperature": {"at": (100, 60)}},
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
            {"d": "M 34 28 L 34 60 L 60 44 Z M 86 28 L 86 60 L 60 44 Z", "part": "body"},
            "M 60 44 L 60 20", "M 44 20 L 76 20"],
    anchors = {"a": (0, 44), "b": (120, 44)},
    shows = {"position": {"part": "body", "at": (60, 72)}},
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
    shows = {"pressure": {"at": (40, 100)}},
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
    shows = {"reading": {"at": (52, 52)}},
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
    shows = {"reading": {"at": (52, 52)}},
    doc = "The two-wire signal side of a field instrument: a loop current source.",
)

"""A resistance sensing element; anchors `1` and `2`."""
Rtd = symbol(
    "pf.rtd", size = (104, 56),
    draw = ["M 0 28 L 30 28", "M 74 28 L 104 28",
            {"d": "M 30 16 L 74 16 L 74 40 L 30 40 Z", "fill": "surface"},
            "M 32 50 L 72 6", "M 72 6 L 63 10", "M 72 6 L 68 15"],
    anchors = {"1": (0, 28), "2": (104, 28)},
    shows = {"reading": {"at": (52, 56)}},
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
    shows = {"reading": {"at": (52, 56)}},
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
