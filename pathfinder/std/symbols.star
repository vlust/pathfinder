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

Terminal = symbol(
    "pf.terminal", size = (72, 32),
    draw = ["M 0 16 L 27 16", "M 45 16 L 72 16",
            {"d": "M 27 16 A 9 9 0 1 0 45 16 A 9 9 0 1 0 27 16", "fill": "surface"}],
    anchors = {"a": (0, 16), "b": (72, 16)},
    doc = "One clamping point joining two connections at the same potential.",
)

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

    Well anchors are named after the pins they land on, so an instance with
    `well1`, `well2`, ... needs no explicit binding.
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
    """A mating connector with `contacts` rows: face on the left, back on the right.

    Anchors are numbered rather than named after an interface, so one drawing
    serves every interface of the same size. Bind them to the real contacts:
    `connector(2, "male")(face1 = "face.p", back1 = "back.p", ...)`.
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

Ferrule = symbol(
    "pf.ferrule", size = (104, 40),
    draw = ["M 0 20 H 104",
            {"d": "M 38 12 H 66 V 28 H 38 Z", "fill": "surface"},
            "M 44 12 V 28 M 50 12 V 28"],
    anchors = {"core": (0, 20), "lead": (104, 20)},
    doc = "A crimped sleeve on one conductor, ready to land on a terminal.",
)
