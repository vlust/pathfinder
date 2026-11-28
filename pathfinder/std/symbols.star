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
under its head, a 4/3 valve's envelopes shift under its ports as ISO 1219
draws a spool in another position, a cylinder's piston runs along its
barrel, a pump or a motor is painted while it turns. The drawing itself
still states no state.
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

# --- Hydraulics, after ISO 1219-1 ----------------------------------------------
#
# The drawings below follow the conventions of ISO 1219-1 (fluid power
# graphical symbols) closely enough to be read by someone who knows them: an
# energy converter is a circle with a solid triangle for hydraulic flow, a
# valve is one square envelope per position, a spring is a zigzag, a pilot
# line is dashed. They are drawn here, not traced from the standard, and the
# caveat at the head of this file holds for them as for the others.

def _dashed(x1, y1, x2, y2, dash = 4, gap = 3):
    """A dashed straight line, a pilot or drain line: one path of short
    segments from (x1, y1) to (x2, y2), axis-parallel."""
    if x1 != x2 and y1 != y2:
        fail("a dashed line here runs along one axis")
    length = abs(x2 - x1) + abs(y2 - y1)
    sx = (1 if x2 > x1 else -1) if x1 != x2 else 0
    sy = (1 if y2 > y1 else -1) if y1 != y2 else 0
    out = []
    at = 0
    for _ in range(int(length / (dash + gap)) + 1):
        if at >= length:
            break
        end = min(at + dash, length)
        out.append("M %s %s L %s %s" % (x1 + sx * at, y1 + sy * at, x1 + sx * end, y1 + sy * end))
        at = end + gap
    return " ".join(out)

"""A fixed-displacement hydraulic pump, one direction of flow; anchors
`inlet`, `outlet` and `shaft`."""
Pump = symbol(
    "pf.pump.fixed", size = (112, 112),
    draw = ["M 48 0 L 48 28", "M 48 84 L 48 112",
            {"d": "M 20 56 A 28 28 0 1 0 76 56 A 28 28 0 1 0 20 56", "fill": "surface", "part": "body"},
            {"d": "M 48 29 L 39 44 L 57 44 Z", "fill": "ink"},
            "M 76 53 L 112 53 M 76 59 L 112 59",
            "M 88 40 A 16 16 0 0 1 88 72", "M 88 72 L 82 67 M 88 72 L 90 64"],
    anchors = {"inlet": (48, 112), "outlet": (48, 0), "shaft": (112, 56)},
    # Painted while it turns; its speed below the shaft, its flow above.
    shows = {"speed": {"part": "body", "at": (110, 100), "anchor": "end"},
             "flow": {"at": (110, 22), "anchor": "end"}},
    doc = """Hydraulic pump, fixed displacement, one direction of flow and of rotation.

    The solid triangle on the circle points the way the oil leaves, at the
    top; the inlet is below. The double line is the drive shaft, the arc
    beside it its direction of rotation. Displacement and speed are the
    instance's part data, not this drawing's.
    """,
)

"""An electric motor as a fluid power diagram draws it beside a pump:
anchor `shaft`."""
Motor = symbol(
    "pf.motor", size = (104, 112),
    draw = [{"d": "M 48 56 A 28 28 0 1 0 104 56 A 28 28 0 1 0 48 56", "fill": "surface", "part": "body"},
            "M 64 68 L 64 44 L 76 58 L 88 44 L 88 68",
            "M 0 53 L 48 53 M 0 59 L 48 59"],
    anchors = {"shaft": (0, 56)},
    shows = {"speed": {"part": "body", "at": (76, 100)}},
    doc = """An electric motor in a fluid power diagram: the circle marked M, its shaft to the left.

    It is the prime mover of a pump drawn beside it. How it is fed is its
    electrical drawing, `pf.motor.3ph`.
    """,
)

"""A vented reservoir; anchors `suction` and `return` at the top, the
lines reaching below the oil, and `drain` at its foot."""
Reservoir = symbol(
    "pf.reservoir", size = (160, 128),
    draw = [{"d": "M 20 28 L 20 112 L 140 112 L 140 28", "fill": "surface", "part": "vessel"},
            "M 50 0 L 50 100", "M 110 0 L 110 100", "M 80 112 L 80 128"],
    anchors = {"suction": (50, 0), "return": (110, 0), "drain": (80, 128)},
    shows = {"level": {"part": "vessel", "fill": (20, 28, 120, 84)}},
    doc = """A reservoir open to atmosphere: the open-topped vessel of ISO 1219.

    Both lines enter from above and end below the oil, the suction on the
    left and the return on the right, so the return does not foam the oil
    and the pump never draws air. Its volume and the oil in it are the
    instance's.
    """,
)

"""A double-acting cylinder with a single rod; anchors `A` (cap side) and
`B` (rod side) for the oil, `cap` and `rod` for the eyes it is mounted by."""
Cylinder = symbol(
    "pf.cylinder.double", size = (200, 64),
    # Drawn retracted, the piston against the cap; a running plant moves it
    # along the barrel by its stroke, the rod kept from it to the eye.
    draw = [{"d": "M 14 8 L 134 8 L 134 48 L 14 48 Z", "fill": "surface", "part": "barrel"},
            {"d": "M 24 24 L 186 24 L 186 32 L 24 32 Z", "fill": "surface", "part": "rod"},
            {"d": "M 18 8 L 24 8 L 24 48 L 18 48 Z", "fill": "ink", "part": "piston"},
            "M 2 28 A 6 6 0 1 0 14 28 A 6 6 0 1 0 2 28", "M 0 28 L 2 28",
            "M 186 28 A 6 6 0 1 0 198 28 A 6 6 0 1 0 186 28", "M 198 28 L 200 28",
            "M 26 48 L 26 64", "M 122 48 L 122 64"],
    anchors = {"A": (26, 64), "B": (122, 64), "cap": (0, 28), "rod": (200, 28)},
    shows = {"stroke": {"part": "piston", "travel": 104, "stretch": "rod", "at": (164, 14)},
             "force": {"at": (74, 60)}},
    doc = """Double-acting cylinder, single rod: the barrel, the piston across it, the rod out to the right.

    Oil at A, on the cap side, pushes the rod out; oil at B, on the rod
    side, pulls it in. The circles at either end are the eyes it is fitted
    by: `cap` on the base, `rod` on the rod's end. Bore, rod and stroke are
    the instance's part data.
    """,
)

"""A 4/3 proportional directional valve with on-board electronics; anchors
`P`, `T`, `A` and `B`, and a cable anchor `command` on the electronics."""
ProportionalValve43 = symbol(
    "pf.valve.4-3.proportional", size = (304, 96),
    # The envelopes, the solenoids and the electronics are the spool: a
    # running plant shifts them under the ports, which stay, one envelope
    # (48) either way at full command, as ISO 1219 draws a valve in another
    # of its positions. The width leaves room for that shift.
    draw = [
        # The three positions, each a square envelope: crossed, closed, parallel.
        {"d": "M 88 24 L 232 24 L 232 72 L 88 72 Z M 136 24 L 136 72 M 184 24 L 184 72",
         "fill": "surface", "part": "spool"},
        # Left position: P to A, B to T, the lines parallel.
        {"d": "M 100 72 L 100 24 M 100 24 L 96 32 M 100 24 L 104 32", "part": "spool"},
        {"d": "M 124 24 L 124 72 M 124 72 L 120 64 M 124 72 L 128 64", "part": "spool"},
        # Centre: every port closed.
        {"d": "M 148 72 L 148 62 M 143 62 L 153 62 M 172 72 L 172 62 M 167 62 L 177 62", "part": "spool"},
        {"d": "M 148 24 L 148 34 M 143 34 L 153 34 M 172 24 L 172 34 M 167 34 L 177 34", "part": "spool"},
        # Right position: P to B, A to T, the lines crossed.
        {"d": "M 196 72 L 220 24 M 220 24 L 212 29 M 220 24 L 220 33", "part": "spool"},
        {"d": "M 196 24 L 220 72 M 220 72 L 212 67 M 220 72 L 220 63", "part": "spool"},
        # The ports, on the centre position, where the valve rests.
        "M 148 0 L 148 24 M 172 0 L 172 24 M 148 72 L 148 96 M 172 72 L 172 96",
        # Continuously variable: the two lines along the envelope.
        {"d": "M 88 18 L 232 18 M 88 78 L 232 78", "part": "spool"},
        # A proportional solenoid at each end, its arrow inclined across it.
        {"d": "M 64 36 L 88 36 L 88 60 L 64 60 Z M 232 36 L 256 36 L 256 60 L 232 60 Z", "fill": "surface",
         "part": "spool"},
        {"d": "M 66 58 L 86 38 M 86 38 L 79 40 M 86 38 L 84 45", "part": "spool"},
        {"d": "M 234 58 L 254 38 M 254 38 L 247 40 M 254 38 L 252 45", "part": "spool"},
        # The on-board electronics, against the left solenoid, where the cable plugs in.
        {"d": "M 48 30 L 64 30 L 64 66 L 48 66 Z", "fill": "ink", "part": "spool"},
        # The command's lead from the border to the electronics.
        "M 0 48 L 48 48",
    ],
    anchors = {"P": (148, 96), "T": (172, 96), "A": (148, 0), "B": (172, 0)},
    cables = {"command": (0, 48)},
    shows = {"spool": {"part": "spool", "travel": 48, "at": (100, 92)}},
    doc = """4/3 proportional directional valve, closed centre, with on-board electronics.

    Three positions in three envelopes, the ports drawn on the centre one,
    where the spring-centred spool rests with every port closed. The lines
    along the envelope say the spool takes every position between them, in
    proportion to the command. A proportional solenoid sits at each end; the
    dark box is the electronics on the valve that drive both, and the cable
    for its command and supply plugs in there. No line joins it to the far
    solenoid, since one would cross the ports.
    """,
)

"""A direct-operated pressure relief valve; anchors `P` (inlet, below) and
`T` (to tank, above)."""
ReliefValve = symbol(
    "pf.valve.relief", size = (88, 112),
    draw = ["M 40 0 L 40 32", "M 40 80 L 40 112",
            {"d": "M 16 32 L 64 32 L 64 80 L 16 80 Z", "fill": "surface", "part": "body"},
            "M 50 74 L 50 38 M 50 38 L 46 46 M 50 38 L 54 46",
            "M 64 56 L 67 48 L 71 64 L 75 48 L 79 64 L 82 56",
            "M 62 70 L 86 42 M 86 42 L 79 44 M 86 42 L 84 49",
            _dashed(40, 96, 6, 96), _dashed(6, 96, 6, 56), _dashed(6, 56, 16, 56)],
    anchors = {"P": (40, 112), "T": (40, 0)},
    # Painted while it passes: the pump's flow going over to tank.
    shows = {"flow": {"part": "body", "at": (46, 22), "anchor": "start"}},
    doc = """Pressure relief valve, direct operated, adjustable, normally closed.

    The arrow stands off the line through the envelope: closed until the
    pressure at P, fed by the dashed pilot line, overcomes the spring on the
    right. The arrow across the spring says it is adjustable; the setting is
    the instance's.
    """,
)

"""A check valve; anchors `inlet` and `outlet`, free flow from inlet to
outlet."""
CheckValve = symbol(
    "pf.valve.check", size = (96, 40),
    draw = ["M 0 20 L 40 20", "M 62 20 L 96 20",
            "M 56 6 L 40 20 L 56 34",
            {"d": "M 46 20 A 8 8 0 1 0 62 20 A 8 8 0 1 0 46 20", "fill": "surface", "part": "ball"}],
    anchors = {"inlet": (0, 20), "outlet": (96, 20)},
    shows = {"flow": {"part": "ball", "at": (48, 40)}},
    doc = """Check valve: a ball against a seat, without a spring drawn.

    Oil from the inlet lifts the ball off the seat and flows; oil from the
    outlet presses it in and is stopped. A cracking pressure is the
    instance's part data.
    """,
)

"""A gas-loaded accumulator; anchor `port`, its oil port below."""
Accumulator = symbol(
    "pf.accumulator", size = (96, 120),
    draw = [{"d": "M 28 28 A 20 20 0 0 1 68 28 L 68 76 A 20 20 0 0 1 28 76 Z", "fill": "surface", "part": "vessel"},
            "M 28 48 L 68 48",
            "M 48 18 L 40 34 L 56 34 Z",
            "M 48 96 L 48 120"],
    anchors = {"port": (48, 120)},
    # The oil below the diaphragm rises with the gas compressed; its
    # pressure beside the port.
    shows = {"level": {"part": "vessel", "fill": (32, 50, 32, 34)},
             "pressure": {"at": (56, 112), "anchor": "start"}},
    doc = """A gas-loaded accumulator, ISO 1219: the capsule, the diaphragm across it, the gas above with its triangle.

    The oil is below the diaphragm, entering at the port; the precharged
    gas above it is compressed as oil comes in, so the oil it holds rises
    with the pressure. Volume and precharge are the instance's.
    """,
)

"""An accumulator's safety and shut-off block; anchors `P` (the system,
below), `A` (the accumulator, above) and `T` (the relief's return)."""
AccumulatorSafetyBlock = symbol(
    "pf.accumulator.safety-block", size = (128, 112),
    draw = [_dashed(8, 8, 104, 8), _dashed(104, 8, 104, 104), _dashed(104, 104, 8, 104), _dashed(8, 104, 8, 8),
            # The shut-off on the line from the system to the accumulator,
            # worked by hand.
            "M 40 112 L 40 72",
            {"d": "M 32 56 L 48 56 L 40 64 Z M 32 72 L 48 72 L 40 64 Z", "fill": "surface", "part": "body"},
            "M 40 64 L 22 64 M 22 58 L 22 70",
            "M 40 56 L 40 0",
            # The relief from the accumulator's side to the return.
            "M 40 32 L 60 32",
            {"d": "M 60 20 L 84 20 L 84 44 L 60 44 Z", "fill": "surface"},
            "M 64 38 L 80 38 M 80 38 L 74 35 M 80 38 L 74 41",
            "M 66 20 L 69 14 L 75 26 L 78 20",
            "M 84 32 L 128 32"],
    anchors = {"P": (40, 112), "A": (40, 0), "T": (128, 32)},
    doc = """An accumulator's safety block: a shut-off worked by hand and a relief, in one body drawn dashed round.

    The line from the system (P, below) to the accumulator (A, above) passes
    the shut-off, open in operation; the relief on the accumulator's side
    returns to tank at T when the pressure reaches its setting. The setting
    is the instance's.
    """,
)

"""A filter; anchors `inlet` and `outlet`."""
Filter = symbol(
    "pf.filter", size = (96, 64),
    draw = ["M 0 32 L 24 32", "M 72 32 L 96 32",
            {"d": "M 24 32 L 48 8 L 72 32 L 48 56 Z", "fill": "surface", "part": "element"},
            _dashed(48, 12, 48, 52)],
    anchors = {"inlet": (0, 32), "outlet": (96, 32)},
    doc = "A filter: the diamond of ISO 1219, its element the dashed line across the flow.",
)

"""A filter with a differential-pressure clogging indicator that switches;
anchors `inlet` and `outlet`, and a cable anchor `switch` on the indicator."""
FilterWithIndicator = symbol(
    "pf.filter.indicator", size = (96, 104),
    draw = ["M 0 72 L 24 72", "M 72 72 L 96 72",
            {"d": "M 24 72 L 48 48 L 72 72 L 48 96 Z", "fill": "surface", "part": "element"},
            _dashed(48, 52, 48, 92),
            _dashed(12, 72, 12, 26), _dashed(12, 26, 34, 26), _dashed(84, 72, 84, 26), _dashed(84, 26, 62, 26),
            {"d": "M 34 14 L 62 14 L 62 38 L 34 38 Z", "fill": "surface", "part": "indicator"},
            "M 38 32 L 48 22 L 58 32", "M 48 0 L 48 14"],
    anchors = {"inlet": (0, 72), "outlet": (96, 72)},
    cables = {"switch": (48, 0)},
    # The indicator in alarm while its switch reports the element clogged.
    shows = {"alarm": {"part": "indicator"}, "flow": {"at": (48, 104)}},
    doc = """A filter with a clogging indicator: the box above reads the pressure across the element.

    The two dashed lines take the pressure before and after the element to
    the indicator, which switches a contact when the difference reaches its
    setting; its cable leaves at the top.
    """,
)

# --- Mechanics -----------------------------------------------------------------
#
# The mechanical Schematic says which part is fixed to which: a fixing is
# rigid, and these are the parts that are not, a joint and what is on it.

"""A pin joint between two bodies; anchors `a` and `b`, the two sides it
turns between."""
Pivot = symbol(
    "pf.pivot", size = (96, 48),
    draw = ["M 0 24 L 40 24", "M 56 24 L 96 24",
            {"d": "M 40 24 A 8 8 0 1 0 56 24 A 8 8 0 1 0 40 24", "fill": "surface", "part": "pin"},
            "M 34 12 A 16 16 0 0 1 62 12", "M 62 12 L 55 11 M 62 12 L 60 5"],
    anchors = {"a": (0, 24), "b": (96, 24)},
    shows = {"angle": {"at": (48, 48)}},
    doc = """A pin joint: two sides meeting at a pin, free to turn, the arc its rotation.

    Each side is fixed to a body by a fixing; the pin is the only place the
    two bodies are joined, and the angle between them is the joint's.
    """,
)

"""A rotary sensor between a housing and a shaft; anchors `housing` and
`shaft`."""
AngleSensor = symbol(
    "pf.sensor.angle", size = (104, 56),
    draw = ["M 0 28 L 32 28", "M 72 28 L 104 28",
            {"d": "M 32 28 A 20 20 0 1 0 72 28 A 20 20 0 1 0 32 28", "fill": "surface"},
            "M 52 28 L 63 15", "M 40 36 A 14 14 0 0 1 40 20"],
    anchors = {"housing": (0, 28), "shaft": (104, 28)},
    shows = {"reading": {"at": (52, 56)}},
    doc = """An angle sensor: its housing fixed to one body, its shaft to the other, the needle the angle between.""",
)

"""A mass hung on one mount; anchor `eye`."""
Payload = symbol(
    "pf.payload", size = (64, 72),
    draw = ["M 32 0 L 32 20", {"d": "M 14 20 L 50 20 L 58 64 L 6 64 Z", "fill": "surface", "part": "mass"}],
    anchors = {"eye": (32, 0)},
    doc = "A payload: a mass on the eye it hangs from.",
)

# --- Electrical ----------------------------------------------------------------

"""A three-phase motor, IEC 60617: anchors `U1`, `V1`, `W1` and `PE`."""
Motor3 = symbol(
    "pf.motor.3ph", size = (128, 112),
    draw = ["M 44 0 L 44 39", "M 64 0 L 64 32", "M 84 0 L 84 39",
            {"d": "M 32 64 A 32 32 0 1 0 96 64 A 32 32 0 1 0 32 64", "fill": "surface", "part": "body"},
            "M 52 70 L 52 50 L 64 62 L 76 50 L 76 70",
            "M 52 76 L 60 76 L 56 81 A 4 4 0 1 1 52 87",
            "M 64 82 C 67 76 70 76 72 82 C 74 88 77 88 80 82",
            "M 96 64 L 128 64", "M 110 58 L 110 70 M 114 60 L 114 68 M 118 62 L 118 66"],
    anchors = {"U1": (44, 0), "V1": (64, 0), "W1": (84, 0), "PE": (128, 64)},
    shows = {"speed": {"part": "body", "at": (64, 108)}},
    doc = """A three-phase AC motor: the circle marked M and 3~, a lead for each phase above, earth to the right.

    The leads land on the terminal board's U1, V1 and W1; whether the
    winding is in star or delta is how the board is linked, which is the
    instance's.
    """,
)

def drive(name, inputs, outputs, control, earth = "PE"):
    """A frequency converter, IEC 60617: the square crossed by its
    diagonal, mains ~ in, motor ~ out.

    Its anchors are the terminals it is given, named as the type marks
    them: the mains `inputs` along the top left, the motor `outputs` along
    the top right, the `control` terminals along the bottom in order, and
    `earth` on the left.

    Args:
      name: the drawing's name after `pf.drive.`, the drive's series.
      inputs: the mains terminals, `["L1", "L2", "L3"]`.
      outputs: the motor terminals, `["U2", "V2", "W2"]`.
      control: the control terminals, in the order they are drawn.
      earth: the protective earth terminal.

    Examples:

    ```python
    VFD = ComponentType("x.Vfd", pins = [...], symbol = drive("x", ["L1", "L2", "L3"], ["U", "V", "W"], ["DI0", "AI0+"]))
    ```
    """
    pitch = 20
    width = max(160, pitch * (len(control) + 1), pitch * (len(inputs) + len(outputs) + 3))
    height = 136
    top = [(name, pitch * (i + 1)) for i, name in enumerate(inputs)]
    right = [(name, width - pitch * (len(outputs) - i)) for i, name in enumerate(outputs)]
    bottom = [(name, pitch * (i + 1)) for i, name in enumerate(control)]
    left, right_edge = 12, width - 12
    return symbol(
        "pf.drive." + name, size = (width, height),
        draw = [{"d": "M %d 24 L %d 24 L %d 112 L %d 112 Z" % (left, right_edge, right_edge, left),
                 "fill": "surface", "part": "body"},
                "M %d 112 L %d 24" % (left, right_edge),
                # Mains ~ in the upper left, motor ~ in the lower right.
                "M %d 56 C %d 48 %d 48 %d 56 C %d 64 %d 64 %d 64" % (
                    left + 20, left + 26, left + 32, left + 38, left + 44, left + 50, left + 56),
                "M %d 88 C %d 80 %d 80 %d 88 C %d 96 %d 96 %d 96" % (
                    right_edge - 56, right_edge - 50, right_edge - 44, right_edge - 38,
                    right_edge - 32, right_edge - 26, right_edge - 20),
                "M 0 68 L %d 68" % left] +
               ["M %d 0 L %d 24" % (x, x) for _, x in top + right] +
               ["M %d 112 L %d %d" % (x, x, height) for _, x in bottom],
        anchors = {name: (x, 0) for name, x in top + right} |
                  {name: (x, height) for name, x in bottom} | {earth: (0, 68)},
        # Its output frequency, under the motor ~.
        shows = {"frequency": {"at": (width - 48, 108)}},
        doc = """A frequency converter: mains in at the top left, the motor out at the top right, its control terminals below.

        The diagonal divides what it takes from what it gives: the mains ~
        above it, the variable ~ to the motor below. The terminals are the
        type's own markings.
        """,
    )

"""The three-wire signal side of a sensor that sources its own 4-20 mA:
anchors `supply`, `zero` and `signal`."""
LoopSource3 = symbol(
    "pf.loop.3wire", size = (104, 72),
    draw = ["M 0 16 L 36 16", "M 0 56 L 36 56", "M 72 36 L 104 36",
            {"d": "M 32 36 A 20 20 0 1 0 72 36 A 20 20 0 1 0 32 36", "fill": "surface"},
            "M 42 44 L 62 28", "M 62 28 L 54 30", "M 62 28 L 58 35"],
    anchors = {"supply": (0, 16), "zero": (0, 56), "signal": (104, 36)},
    shows = {"reading": {"at": (52, 72)}},
    doc = """A sensor's three-wire signal side: supply and 0 V in, a 4-20 mA current out.

    Unlike a two-wire loop, the sensor is powered on its own pair and sources
    its signal current into the input, which returns it to the 0 V.
    """,
)

"""The four-wire signal side of a sensor that sources its own 4-20 mA and
returns it on a signal ground of its own: anchors `supply`, `zero`,
`signal` and `ground`."""
LoopSource4 = symbol(
    "pf.loop.4wire", size = (104, 72),
    draw = ["M 0 16 L 36 16", "M 0 56 L 36 56", "M 68 24 L 104 24", "M 68 48 L 104 48",
            {"d": "M 32 36 A 20 20 0 1 0 72 36 A 20 20 0 1 0 32 36", "fill": "surface"},
            "M 42 44 L 62 28", "M 62 28 L 54 30", "M 62 28 L 58 35"],
    anchors = {"supply": (0, 16), "zero": (0, 56), "signal": (104, 24), "ground": (104, 48)},
    shows = {"reading": {"at": (52, 72)}},
    doc = """A sensor's four-wire signal side: supply and 0 V in, a 4-20 mA current out and its own return.

    As a three-wire sensor it is powered on its own pair; its signal current
    comes back on a signal ground of its own, so the supply's current does
    not flow in the measuring loop.
    """,
)

"""The electronics on a proportional valve: anchors `supply`, `zero` and
`pe` on the left, the command pair `command` and `reference` and the actual
value pair `actual` and `actual_ref` on the right."""
ValveElectronics = symbol(
    "pf.valve.electronics", size = (168, 128),
    draw = [{"d": "M 28 12 L 140 12 L 140 108 L 28 108 Z", "fill": "surface", "part": "body"},
            "M 0 28 L 28 28", "M 0 52 L 28 52", "M 0 92 L 28 92",
            "M 140 28 L 168 28", "M 140 52 L 168 52", "M 140 76 L 168 76", "M 140 100 L 168 100",
            # A differential amplifier driving the solenoids, and the spool
            # it positions under it.
            "M 60 28 L 60 76 L 96 52 Z", "M 96 52 L 112 52", "M 112 40 L 124 40 L 124 64 L 112 64 Z",
            "M 68 92 L 116 92",
            {"d": "M 89 86 L 95 86 L 95 98 L 89 98 Z", "fill": "ink", "part": "spool"}],
    anchors = {"supply": (0, 28), "zero": (0, 52), "pe": (0, 92),
               "command": (168, 28), "reference": (168, 52), "actual": (168, 76), "actual_ref": (168, 100)},
    shows = {"spool": {"part": "spool", "travel": 20, "at": (92, 124)}},
    doc = """A proportional valve's on-board electronics: supplied on the left, commanded on the right.

    The amplifier takes the difference of the command and its reference and
    drives the solenoids, which position the spool drawn below it; the
    actual value pair reports where the spool is. The supply and its 0 V,
    and the housing's earth, enter on the left.
    """,
)

"""A normally open contact; anchors `a` and `b`."""
ContactNO = symbol(
    "pf.contact.no", size = (96, 40),
    draw = ["M 0 28 L 34 28", "M 62 28 L 96 28", {"d": "M 34 28 L 60 12", "part": "contact"}],
    anchors = {"a": (0, 28), "b": (96, 28)},
    doc = "A normally open contact, IEC 60617: open at rest, closed while actuated.",
)

"""A normally closed contact; anchors `a` and `b`."""
ContactNC = symbol(
    "pf.contact.nc", size = (96, 40),
    draw = ["M 0 28 L 34 28", "M 62 28 L 96 28", "M 62 28 L 62 16",
            {"d": "M 34 28 L 66 14", "part": "contact"}],
    anchors = {"a": (0, 28), "b": (96, 28)},
    doc = "A normally closed contact, IEC 60617: closed at rest, opened while actuated.",
)
