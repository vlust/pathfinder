"""Bosch Rexroth hydraulic components, as their data sheets and product pages
state them, each linked from its type.

Why these: Rexroth is the mainstream European catalogue for industrial
hydraulics, and each of its data sheets states what a simulation and a
wiring check need in one public PDF. Read 28 Nov 2026.

- 4WREE 6, data sheet RE 29061 (series 2X): a 4/3 proportional
  directional valve, size 6 (ISO 4401-03), with its amplifier on board, a
  ±10 V differential command and a 6+PE connector to DIN EN 175201-804. The
  product page marks series 2X "in phase out" and names no replacement; the
  current series 3X has data sheet RE 29105, which asks for a login and was
  not read. 2X is typed because its sheet is the one that could be read; a
  build that orders the valve today checks 3X against it.
- DBDS 6 G, RE 25402: a direct-operated relief valve in a threaded body.
- S 6 A / S 8 A, RE 20378: inline check valves. The product pages link
  RE 20378, not RE 20375.

The ports are the markings the sheets give, P, A, B and T on the
directional valve; where a sheet's drawing names a port and its text does
not, the type says so.
"""
load("@pf/components.star", "Attribute", "ComponentType", "Pin", "Pins", "Port")
load("@pf/specs.star", "Landing", "Mating", "face_id")
load("@pf/symbols.star", "CheckValve", "ProportionalValve43", "ReliefValve")
load("@hardware/interfaces.star", "AnalogOut10V")

def _media(uuid):
    return "https://www.boschrexroth.com/media/" + uuid

def _product(slug):
    return "https://www.boschrexroth.com/en/us/p/" + slug + "/"

# --- The valve connector, DIN EN 175201-804 ----------------------------------------

"""The connector family of a proportional valve's on-board electronics: six
contacts A to F and PE, DIN EN 175201-804."""
EN175201_804 = "DIN EN 175201-804 6+PE"
_CONTACTS = ["A", "B", "C", "D", "E", "F", "PE"]

def _en175201_face(role, gender, source):
    """The seven contacts of an EN 175201-804 face, `face.A` to `face.PE`,
    and its mating record. No page read gives their positions, so the face
    is not drawn."""
    opposite = "plug" if role == "receptacle" else "receptacle"
    return {
        "pins": {"face" + c: "face." + c for c in _CONTACTS},
        "mating": Mating(face = ["face." + c for c in _CONTACTS], family = EN175201_804, role = role,
            cavities = _CONTACTS, mates_with = [face_id(EN175201_804, opposite)],
            correspondence = {c: c for c in _CONTACTS}, gender = gender, arrangement = "6+PE",
            source = source),
    }

_4WREE = _media("57522c0c-5715-437e-8624-ce55a81f55e3")
_4WREE_PAGE = _product("proportional-directional-valve-r900920567")

# The data sheet names the contacts and what each carries; it does not say
# which side has pins. This library takes the valve's as pins and the mating
# connector's as sockets, so that the two mate; that is its choice, recorded
# on the part.
_VALVE_FACE = _en175201_face("receptacle", "male", _4WREE + " page 9")

# What a simulation of this valve needs, as RE 29061 states it (p. 6, 7, 9,
# 15; measured with HLP46 at 40 °C):
#   rated flow 16 l/min at Δp = 10 bar across the whole valve, "inlet
#     pressure pP minus load pressure pL minus return flow pressure pT"
#     (p. 13): through two control edges in series, so 5 bar per edge for a
#     symmetric spool (that split is ours, not the sheet's);
#   recommended maximum flow 80 l/min; 315 bar at P, A, B, 210 bar at T;
#   hysteresis <= 0.1 %, response sensitivity <= 0.05 %;
#   spool E: every port closed in the centre, "sufficient positive overlap"
#     (p. 6); the overlap as a number is not stated;
#   step response: a graph only (p. 15, ps = 10 bar). Read off the curve,
#     not stated: 0 to 100 % in about 30 ms, 100 to 0 in about 25 ms;
#   frequency response: a graph only; the ±100 % curve crosses -3 dB near
#     25 to 30 Hz, read off the curve;
#   command input D against E: ±10 V, Re > 50 kOhm; +10 V gives P to A and
#     B to T;
#   actual value F against C: ±10 V, at most 5 mA;
#   supply 24 V DC, 19.4 to 35 V, Imax < 2 A, pulse 3 A; coil 2.65 Ohm cold.
# Not stated: leakage of spool E as a number, nominal current consumption,
# the actual-value output's impedance, the spool overlap.
"""4WREE 6 E16-2X/G24K31/A1V, R900920567: a 4/3 proportional valve, size
6, spool E, 16 l/min at 10 bar, with on-board electronics, ±10 V command."""
R4WREE6_E16 = ComponentType("rexroth.4WREE6E16-2X_G24K31_A1V",
    # Each contact is a parameter named for what it carries; the face's
    # markings stay the connector's letters.
    pins = {
        "supply": Pin("face.A", doc = "A: supply voltage, 24 V DC, 19.4 to 35 V, Imax 2 A"),
        "zero": Pin("face.B", doc = "B: 0 V of the supply"),
        "command_p": Pin("face.D", doc = "D: differential amplifier input, ±10 V command value, Re > 50 kOhm"),
        "command_n": Pin("face.E", doc = "E: reference potential of the command value"),
        "actual": Pin("face.F", optional = True, doc = "F: measuring output, ±10 V actual value, at most 5 mA"),
        "actual_ref": Pin("face.C", optional = True, doc = "C: reference potential of the actual value at F, Re > 50 kOhm"),
        "pe": Pin("face.PE", doc = "PE: connected to the cooling element and the valve housing"),
        "command": Pins(AnalogOut10V, out = "face.D", ret = "face.E",
            doc = "the command: +10 V at D against E gives P to A and B to T, -10 V P to B and A to T"),
        "feedback": Pins(AnalogOut10V, out = "face.F", ret = "face.C",
            doc = "the actual value the valve reports, the same sign as the command"),
    },
    ports = {"P": Port("P", doc = "pressure, at most 315 bar"), "A": Port("A", doc = "consumer A, at most 315 bar"),
             "B": Port("B", doc = "consumer B, at most 315 bar"), "T": Port("T", doc = "tank, at most 210 bar")},
    mating = _VALVE_FACE["mating"],
    symbol = {"fluidic": ProportionalValve43},
    part = Part(kind = "proportional-directional-valve", manufacturer = "Bosch Rexroth",
        mpn = "R900920567", designation = "4WREE 6 E16-2X/G24K31/A1V", size = "NG6",
        porting = "ISO 4401-03-02-0-05", spool = "E", rated_flow = "16 l/min at 10 bar",
        command = "±10 V", connector = EN175201_804, mating_connector = "R900021267, ordered separately",
        weight = "2.45 kg", status = "phase out",
        ordered = "contact genders are this library's: the data sheet states none",
        datasheet = _4WREE),
    datasheet = _4WREE,
    doc = """Proportional directional valve, 4/3, size 6, spool E, 16 l/min at 10 bar, on-board electronics, ±10 V.

    The amplifier is on the valve: it takes 24 V DC on A and B and a ±10 V
    command on the differential input D against E (input resistance over
    50 kOhm), and reports the spool's actual value as ±10 V on F against C.
    PE is the housing. The connector is 6+PE to DIN EN 175201-804; its
    mating connector, R900021267, is ordered separately. Rexroth recommends
    LiYCY 7 x 0.75 mm² up to 25 m, 7 x 1.0 mm² up to 50 m, the screen on PE
    at the supply end only.

    Spool E closes every port in the centre, with positive overlap. Rated
    flow is 16 l/min at 10 bar across the whole valve; 315 bar at P, A and
    B, 210 bar at T. The step response and the frequency response are
    graphs only: the sheet states no time or bandwidth as a number.
    The 2X series is in phase out.
    """)

_PLUG = _product("plug-in-connector-r900021267")
"""R900021267: the plastic mating connector of the 4WREE's 6+PE plug,
DIN EN 175201-804, Pg11 cable gland."""
R900021267 = ComponentType("rexroth.R900021267",
    pins = _en175201_face("plug", "female", _4WREE + " page 9")["pins"] |
           {"back" + c: "back." + c for c in _CONTACTS},
    nets = [{"name": c, "ports": ["face." + c, "back." + c]} for c in _CONTACTS],
    mating = _en175201_face("plug", "female", _4WREE + " page 9")["mating"],
    # No page read says how a conductor is terminated in it.
    landing = {"back" + c: Landing(source = _4WREE + " page 9 names the part; no page read states its terminations")
               for c in _CONTACTS},
    part = Part(kind = "connector", manufacturer = "Bosch Rexroth", mpn = "R900021267",
        designation = "PLUG-IN CONNECTOR 7P Z31 BF6-3PG11KSPEZ", family = EN175201_804, material = "plastic",
        datasheet = _4WREE),
    datasheet = _4WREE,
    doc = """Mating connector for a valve's 6+PE plug to DIN EN 175201-804, plastic, Pg11 gland.

    RE 29061 names it as the plastic version (R900223890 is the metal one,
    R900217845 the angled one). Each contact passes straight through from
    the face to the back. No page read states how a conductor ends in it, so
    a sheet states the termination, or a finding says nothing does.
    """)

# --- Relief valve ------------------------------------------------------------------

_DBDS = _media("01a0f08c-5de8-7bfb-89af-287fd7fdc68f")

# What a simulation needs, RE 25402 (edition 2026-10): set pressure up to the
# rating, P at most 400 bar, T at most 315 bar, a pressure at T adding 1:1 to
# the set pressure; maximum flow 50 l/min (the product page; the sheet's
# graph runs to 50). The pressure rise with flow is a graph only (p. 8):
# "the more the set pressure value differs from the nominal pressure rating,
# the larger the pressure increase with increasing flow". Not stated: the
# minimum set pressure as a number, hysteresis, leakage, response time.
def _dbds(rating, mpn):
    url = _product("pressure-relief-valve-" + mpn.lower())
    return ComponentType("rexroth.DBDS6G1X_%d" % rating,
        ports = {"P": Port("P", doc = "inlet, G 1/4, at most 400 bar"),
                 "T": Port("T", doc = "to tank, G 1/4, at most 315 bar; its pressure adds 1:1 to the setting")},
        attributes = {"setting": Attribute(bar, required = True,
            doc = "the pressure it is set to open at, up to %d bar" % rating)},
        part = Part(kind = "pressure-relief-valve", manufacturer = "Bosch Rexroth", mpn = mpn,
            designation = "DBDS 6 G1X/%d" % rating, size = "NG6", port_thread = "G 1/4 ISO 228-1",
            rating = bar(rating), max_flow = "50 l/min", weight = "1.5 kg", datasheet = _DBDS),
        part_attributes = {"setting": "setting"},
        symbol = ReliefValve,
        datasheet = _DBDS,
        doc = """Pressure relief valve, direct operated, size 6, threaded body G 1/4, set up to %d bar.

        It opens P to T when the pressure at P passes its setting; a pressure
        at T adds to the setting one for one. Its seat joins nothing in the
        design. Maximum flow 50 l/min. The markings P and T are the data
        sheet's; the setting is the instance's, within the rating.
        """ % rating)

"""DBDS 6 G1X/200, R900423719: relief valve, size 6, G 1/4, up to 200 bar."""
DBDS6G1X_200 = _dbds(200, "R900423719")
"""DBDS 6 G1X/315, R900423720: relief valve, size 6, G 1/4, up to 315 bar."""
DBDS6G1X_315 = _dbds(315, "R900423720")

# --- Check valves ------------------------------------------------------------------

_S = _media("2e44c2d8-bd0c-47b5-b937-bca0e2041318")

# RE 20378: cracking pressure 0.5 bar (code 05), at most 450 bar, maximum
# flow 18 l/min (size 6) or 36 l/min (size 8) from the product pages; leak
# free in the blocking direction, no leakage figure. Not stated: the seat
# diameter, the flow against pressure drop as numbers (a graph).
def _check(size, mpn, thread, flow):
    return ComponentType("rexroth.S%dA05-1X_450J3" % size,
        ports = {"inlet": Port("in", doc = "free flow from here, %s" % thread),
                 "outlet": Port("out", doc = "free flow to here, %s; blocked back to the inlet" % thread)},
        part = Part(kind = "check-valve", manufacturer = "Bosch Rexroth", mpn = mpn,
            designation = "S%dA05-1X/450J3" % size, size = "NG%d" % size, cracking = bar(0.5),
            max_pressure = bar(450), max_flow = flow, port_thread = thread, datasheet = _S),
        symbol = CheckValve,
        datasheet = _S,
        doc = """Check valve, inline, size %d, %s, cracking at 0.5 bar, at most 450 bar and %s.

        Free flow one way, leak-free blocking the other. The body is marked
        with the flow direction; "in" and "out" are this library's names for
        its two ends, which the data sheet does not letter.
        """ % (size, thread, flow))

"""S6A05-1X/450J3, R901454046: check valve, size 6, G 1/4, 0.5 bar, 18 l/min."""
S6A05 = _check(6, "R901454046", "G 1/4", "18 l/min")
"""S8A05-1X/450J3, R901454052: check valve, size 8, G 3/8, 0.5 bar, 36 l/min."""
S8A05 = _check(8, "R901454052", "G 3/8", "36 l/min")
