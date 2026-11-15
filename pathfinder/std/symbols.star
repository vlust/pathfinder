"""Schematic symbols for the viewer, drawn in this file.

These are line drawings authored here, not tracings of a published standard.
They follow familiar process and electrical conventions closely enough to be
recognizable and carry no third-party asset licence; before any drawing here
claims ISO, IEC, or ISA notation, it needs review against the real standard.

A symbol is a presentation of an instance that already exists. Geometry never
implies continuity: an anchor only says where a connection reaches the
drawing, and it is bound to a real pin or io field by the instance using it.
Anchors sit on the symbol's own border with a short stub drawn in to the body,
so the viewer can place a contact and its label without covering the shape.
An instance whose contacts do not all reach an anchor keeps its labelled box.
"""
load("@pf/drawing.star", "symbol")

"""One clamping point joining two connections at the same potential;
anchors `a` and `b`.
"""
Terminal = symbol(
    "pf.terminal", size = (72, 32),
    draw = ["M 0 16 L 27 16", "M 45 16 L 72 16",
            {"d": "M 27 16 A 9 9 0 1 0 45 16 A 9 9 0 1 0 27 16", "fill": "surface"}],
    anchors = {"a": (0, 16), "b": (72, 16)},
    doc = "One clamping point joining two connections at the same potential.",
)

"""A two-port valve, seen from the process side; anchors `a` and `b`."""
Valve = symbol(
    "pf.valve", size = (120, 56),
    draw = ["M 0 28 L 34 28", "M 86 28 L 120 28",
            "M 34 12 L 34 44 L 60 28 Z", "M 86 12 L 86 44 L 60 28 Z"],
    anchors = {"a": (0, 28), "b": (120, 28)},
    doc = """Two-port valve, seen from the process side alone.

    This symbol declares no continuity or valve state. A component can attach
    a separate electrical coil drawing; the overview groups both by identity.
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
    `well1`, `well2`, … for the wells, named after the pins they land on, so an
    instance with those pins needs no explicit binding.

    Args:
      wells: how many thermowells, from 1.

    Examples:

    ```python
    Tank = ComponentType("demo.Tank", pins = {"N1": Line, "well1": Line}, symbol = tank(1))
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

def connector(contacts, gender):
    """A mating connector with `contacts` rows: face on the left, back on the
    right.

    Anchors are numbered rather than named after an interface, so one drawing
    serves every interface of the same size: `face1`, `face2`, … and `back1`,
    `back2`, …. Bind them to the real contacts.

    Args:
      contacts: how many rows.
      gender: `male` or `female`, which decides how a contact is drawn.

    Examples:

    ```python
    symbol = connector(2, "male")(face1 = "face.p", back1 = "back.p", face2 = "face.n", back2 = "back.n")
    ```
    """
    height = 28 * contacts + 32
    rows = [32 + i * 28 for i in range(contacts)]
    return symbol(
        "pf.connector.%s.%d" % (gender, contacts), size = (328, height),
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

"""A field instrument seen from the process side; anchor `process`."""
Transmitter = symbol(
    "pf.transmitter", size = (104, 52),
    draw = ["M 0 26 L 32 26", "M 18 16 L 18 36",
            {"d": "M 32 26 A 20 20 0 1 0 72 26 A 20 20 0 1 0 32 26", "fill": "surface"}],
    anchors = {"process": (0, 26)},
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
