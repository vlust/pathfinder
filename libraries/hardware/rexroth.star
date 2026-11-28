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
- AZPF, RE 10089 (2021-11-24): external gear pumps, size 8 for the 4 kW
  unit. The sheet was read from a copy on a third-party server,
  cdn.dzwigi.net.pl; Rexroth's own media search needs a browser.
- CDH1 and CSH1, RE 17332 (2021-07): mill-type cylinders to ISO 6022, 250
  bar, CSH1 with a magnetostrictive position measuring system inside. Every
  page of the sheet is stamped "Blocked for new application", and CDH2's
  is too; CDT3, the tie-rod series that replaces them for light duty, is
  rated 160 bar, under this machine's pressure, and its sheet was not
  found. CSH1 is typed because its sheet states everything the machine
  needs; a design for production asks Rexroth for the successor.

The ports are the markings the sheets give, P, A, B and T on the
directional valve; where a sheet's drawing names a port and its text does
not, the type says so.
"""
load("@pf/components.star", "Attribute", "ComponentType", "Mount", "Pin", "Pins", "Port")
load("@pf/sim.star", "Behaviour", "Command", "Measure", "Model", "V", "attribute", "from_medium", "lpm", "s")
load("@pf/specs.star", "Form", "Landing", "Mating", "UNLIMITED", "face_id")
load("@pf/terminations.star", "Bare")
load("@pf/symbols.star", "CheckValve", "Cylinder", "LoopSource4", "ProportionalValve43", "Pump", "ReliefValve",
     "ValveElectronics")
load("@hardware/interfaces.star", "AnalogOut10V", "Sensor420")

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
    # Its four ports are the ISO 4401-03 face it is bolted on a subplate or a
    # manifold by: joined by mounting, with no pipe.
    construction = ["P", "T", "A", "B"],
    symbol = {"fluidic": ProportionalValve43,
              "electrical": ValveElectronics(supply = "face.A", zero = "face.B", pe = "face.PE", command = "face.D",
                                             reference = "face.E", actual = "face.F", actual_ref = "face.C")},
    # RE 29061's numbers, above; what it does not state is assumed here and
    # says so. The rated flow is per land at half the valve's 10 bar. The
    # time constant is a third of the 0 to 100 % step read off the curve.
    model = Model(
        fluidic = Behaviour("PF.Fluid.ProportionalValve43", ports = {"P": "P", "T": "T", "A": "A", "B": "B"},
            params = {"Q_nom": lpm(16), "dp_nom": bar(5), "tau": s(0.01),
                      # Not stated: the overlap of spool E ("sufficient
                      # positive overlap") and its leakage. Assumed.
                      "overlap": 0.05, "Q_leak": lpm(0.1), "p_leak": bar(100),
                      "rho": from_medium("rho")},
            inputs = ["command"], show = {"spool": "x"}),
        # The amplifier: its command input, Re > 50 kOhm (the bound the sheet
        # states, taken as the value), commanding only while its 24 V is
        # up, from 19.4 V, the sheet's least supply voltage. Its own draw is
        # not stated (Imax < 2 A is the coil's bound): assumed 0.5 A.
        electrical = Behaviour("PF.Electrical.ValveAmplifier",
            ports = {"p": "face.D", "n": "face.E", "sup": "face.A", "zero": "face.B"},
            params = {"R_in": 50e3, "v_lo": V(-10), "v_hi": V(10), "lo": -1, "hi": 1, "v_on": V(19.4)},
            outputs = ["command"]),
        circuits = {"command": Command("command", lo = -1, hi = 1)}),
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
_RE08006 = "https://files.salhydro.fi/files/products/79590/Rexroth_7PZ31M_R900223890.pdf"
"""R900021267: the plastic mating connector of the 4WREE's 6+PE plug,
DIN EN 175201-804, Pg11 cable gland."""
R900021267 = ComponentType("rexroth.R900021267",
    pins = _en175201_face("plug", "female", _4WREE + " page 9")["pins"] |
           {"back" + c: "back." + c for c in _CONTACTS},
    nets = [{"name": c, "ports": ["face." + c, "back." + c]} for c in _CONTACTS],
    mating = _en175201_face("plug", "female", _4WREE + " page 9")["mating"],
    # RE 08006 (04.12), page 16, as a distributor hosts it: soldered joints,
    # 0.5 to 1.5 mm², a Pg11 gland for 6.5 to 11 mm cable.
    # The AWG sizes within 0.5 to 1.5 mm², our arithmetic: 20 (0.52 mm²) to
    # 16 (1.31 mm²).
    landing = {"back" + c: Landing(gauge = [(mm2(0.5), mm2(1.5)), (awg(20), awg(16))], insulation = UNLIMITED,
        forms = [Form(Bare, stranding = "solid"), Form(Bare, stranding = "stranded"), Form(Bare, stranding = "fine")],
        source = _RE08006 + " page 16: soldered joint, 0.5 to 1.5 mm²") for c in _CONTACTS},
    part = Part(kind = "connector", manufacturer = "Bosch Rexroth", mpn = "R900021267",
        designation = "PLUG-IN CONNECTOR 7P Z31 BF6-3PG11KSPEZ", family = EN175201_804, material = "plastic",
        termination = "solder, 0.5 to 1.5 mm2", cable = (mm(6.5), mm(11)), rating = "24 V, 3 A, IP67",
        datasheet = _4WREE),
    datasheet = _4WREE,
    doc = """Mating connector for a valve's 6+PE plug to DIN EN 175201-804, plastic, Pg11 gland.

    RE 29061 names it as the plastic version (R900223890 is the metal one,
    R900217845 the angled one). Each contact passes straight through from
    the face to the back, where a conductor of 0.5 to 1.5 mm² is soldered
    (RE 08006, page 16); its Pg11 gland takes a cable of 6.5 to 11 mm.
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
        # Its inlet thread may be screwed straight into a block's port.
        construction = ["P"],
        symbol = ReliefValve,
        # The setting is the instance's; 50 l/min the product page's
        # maximum flow. The pressure rise over it is a graph only: assumed.
        model = Model(fluidic = Behaviour("PF.Fluid.ReliefValve", ports = {"P": "P", "T": "T"},
            params = {"p_crack": attribute("setting"), "Q_rated": lpm(50), "dp_override": bar(15),
                      "rho": from_medium("rho")},
            show = {"flow": "Q"})),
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
        # Its inlet thread may be screwed straight into a block's port.
        construction = ["in"],
        symbol = CheckValve(inlet = "in", outlet = "out"),
        # Cracking 0.5 bar and the maximum flow are stated; the drop over
        # cracking at that flow is a graph only, assumed 3 bar. "Leak-free"
        # is the class's default leakage, which is next to none.
        model = Model(fluidic = Behaviour("PF.Fluid.CheckValve", ports = {"a": "in", "b": "out"},
            params = {"p_crack": bar(0.5), "Q_rated": lpm(18 if size == 6 else 36), "dp_rated": bar(3),
                      "rho": from_medium("rho")},
            show = {"flow": "Q"})),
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

# --- Gear pump ---------------------------------------------------------------------

_AZPF = "https://cdn.dzwigi.net.pl/b/v2/0510225006/Document/AZPF.pdf"

# What a simulation of this pump needs, RE 10089 (series 1X, size 8):
#   displacement Vg 8 cm³; continuous pressure p1 250 bar, intermittent p2
#   280 bar, peaks p3 300 bar; speed 500 rpm minimum below 100 bar, 1000
#   rpm at 100 to 180 bar, 1400 rpm from 180 bar to p2 (at 12 mm²/s);
#   maximum 4000 rpm at p2 (the product page says 3500: the two sources
#   disagree); suction 0.7 to 3 bar absolute at S.
# Not stated: volumetric, hydro-mechanical or overall efficiency as a number.
#   The sheet gives the formulas qv = Vg·n·ηv/1000, M = Vg·Δp/(20π·ηhm) and
#   curves measured at 32 mm²/s and 50 °C, and no value: a model of it states
#   its efficiencies as assumed.
# Sizing, arithmetic of ours: 8 cm³ at 1450 rpm is 11.6 l/min before
#   losses, 3.5 kW of hydraulic power at 180 bar; on a 4 kW motor that holds
#   only if the overall efficiency is 0.87 or better, which the sheet does
#   not state. Size 11 (16 l/min) would need 4.8 kW at 180 bar.
"""AZPF-11-008RCB20MB, 0 510 425 009: external gear pump, 8 cm³, clockwise,
tapered shaft 1:5, rectangular flange ⌀80 mm, square flange ports."""
AZPF_008 = ComponentType("rexroth.AZPF-11-008RCB20MB",
    ports = {"S": Port("S", doc = "suction, square flange 20/40 mm, 0.7 to 3 bar absolute"),
             "P": Port("P", doc = "pressure, square flange 15/35 mm, M6, at most 250 bar continuous")},
    mounts = {"shaft": Mount("shaft", doc = "the drive shaft, tapered 1:5, coupled to the motor's")},
    # 8 cm³ is stated; the efficiencies are not (formulas and curves only):
    # 0.93 and 0.88 are assumed, typical of a gear pump near its rated
    # point. The rotating group's inertia is not stated either: assumed.
    model = Model(
        fluidic = Behaviour("PF.Fluid.Pump", ports = {"inlet": "S", "outlet": "P"},
            params = {"displacement": 8e-6, "eta_v": 0.93, "eta_hm": 0.88, "p_rated": bar(180),
                      "n_rated": 1450, "rho": from_medium("rho")},
            inputs = ["w"], outputs = ["tau"], show = {"flow": "Q", "power": "P_hyd"}),
        mechanical = Behaviour("PF.Mechanical.PumpShaft", ports = {"shaft": "shaft"},
            params = {"J": 0.002}, inputs = ["tau"], outputs = ["w"], show = {"speed": "w"})),
    symbol = Pump(inlet = "S", outlet = "P"),
    part = Part(kind = "gear-pump", manufacturer = "Bosch Rexroth", mpn = "0510425009",
        designation = "AZPF-11-008RCB20MB", displacement = "8 cm3", rotation = "clockwise",
        shaft = "tapered 1:5", flange = "rectangular ⌀80 mm", ports = "square flange (code 20)",
        continuous_pressure = bar(250), intermittent_pressure = bar(280), weight = "3.3 kg",
        datasheet = _AZPF),
    datasheet = _AZPF,
    doc = """External gear pump, 8 cm³ a revolution, clockwise, up to 250 bar continuous.

    At 1450 rpm it delivers about 11.6 l/min before volumetric losses. Its
    minimum speed rises with pressure: 1400 rpm above 180 bar. The data sheet
    states no efficiency as a number, only curves. S is the suction port as
    the sheet names it; P, the pressure port, is this library's letter for
    the port the sheet draws opposite it. The shaft is the motor's coupling,
    which the mechanical domain will state.
    """)

# --- Cylinders -----------------------------------------------------------------------

_CDH1 = _media("7ebcaa34-0216-4393-8091-850530916e83")

# RE 17332, page 14, and the dimension and weight tables: per bore and rod,
# the areas, the line port thread (version B, ISO 228-1), the maximum
# stroke velocity, the rod thread and the self-aligning clevis bolt (MP5),
# the weight with and without the measuring system at zero stroke and per
# 100 mm, and the measuring system's longest stroke.
_BORES = {
    # XO of MP5 at zero stroke (CDH1 page 21, CSH1 page 33: longer by the
    # measuring system) plus CH of the swivel head CGAK 22 or 28 (page 61):
    # 265 + 60 and 430 + 60; 302 + 70 and 480 + 70.
    (50, 28): {"xo_cdh1": mm(325), "xo_csh1": mm(490),
               "A1": 19.63, "A3": 13.47, "port": "G 1/2", "v_max": "0.20 m/s", "rod_thread": "M22x1.5",
               "bolt": mm(30), "weight": ("10 kg", "16.5 kg", "1.2 kg"), "sensor_stroke": mm(1000)},
    (63, 36): {"xo_cdh1": mm(372), "xo_csh1": mm(550),
               "A1": 31.17, "A3": 20.99, "port": "G 3/4", "v_max": "0.28 m/s", "rod_thread": "M28x1.5",
               "bolt": mm(35), "weight": ("16 kg", "25.5 kg", "2.1 kg"), "sensor_stroke": mm(2000)},
}

# The integrated measuring system's connector: an M16 6-pole male, its
# mating connector R900072231 ordered separately. RE 17332's pin table:
# 1 position (4-20 mA), 2 DC ground, 3 not used, 4 DC ground, 5 +12 to 30
# V DC ±20 %, 6 DC ground (0 V). Temposonics' own sheet for the same D60
# connector (Data_Sheet_R-SeriesV_RH5_Analog_552061_EN) calls 2 and 4
# "Signal Ground", separate from 6, "DC Ground (0 V)".
M16_6 = "M16 6-pole (Rexroth R900072231)"
_M16 = ["1", "2", "3", "4", "5", "6"]

def _m16_face(role, gender):
    opposite = "plug" if role == "receptacle" else "receptacle"
    return Mating(face = ["face." + c for c in _M16], family = M16_6, role = role, cavities = _M16,
        mates_with = [face_id(M16_6, opposite)], correspondence = {c: c for c in _M16}, gender = gender,
        arrangement = "6-pole", source = _CDH1 + " (analog measuring system, pin assignment)")

def _cylinder(series, bore, rod):
    """A CDH1 or CSH1 cylinder of one bore and rod, mounted MP5 (self-aligning
    clevis at the base) with a swivel head on the rod: the stroke is the
    instance's."""
    d = _BORES[(bore, rod)]
    sensed = series == "CSH1"
    # The ordering code, with the stroke the instance gives; built from the
    # sheet's fields: no cushioning (U) with the measuring system, which
    # offers none below a 45 mm rod, self-adjusting (D) without it.
    if sensed:
        code = "%sMP5/%d/%d/<stroke>A3X/B11CGUMZTCWAWWWW" % (series, bore, rod)
    else:
        code = "%sMP5/%d/%d/<stroke>A3X/B11CGDMW" % (series, bore, rod)
    pins = {}
    extra = {"symbol": {"fluidic": Cylinder, "mechanical": Cylinder}}
    if sensed:
        pins = {
            "position": Pin("face.1", doc = "1: position, 4 to 20 mA, load 0 to 500 Ohm"),
            "dc_ground": Pin("face.2", doc = "2: DC ground; Temposonics: signal ground, the position current's return"),
            "unused": Pin("face.3", optional = True, doc = "3: not used"),
            "dc_ground2": Pin("face.4", optional = True, doc = "4: DC ground; Temposonics: signal ground"),
            "supply": Pin("face.5", doc = "5: +12 to 30 V DC ±20 % (9.6 to 36 V)"),
            "zero": Pin("face.6", doc = "6: DC ground (0 V)"),
            "sensor": Pins(Sensor420, supply = "face.5", zero = "face.6", signal = "face.1",
                doc = "the measuring system: supplied on 5 and 6, its 4-20 mA on 1, returned on 2"),
        }
        extra = {"mating": _m16_face("receptacle", "male"),
                 "symbol": {"fluidic": Cylinder, "mechanical": Cylinder,
                            "electrical": LoopSource4(supply = "face.5", zero = "face.6", signal = "face.1",
                                                          ground = "face.2")}}
    # The fluid side is the bore and rod and the instance's stroke; the oil
    # the line's medium. The mechanical side is the force between the eyes,
    # its eye-to-eye length retracted XO (clevis bolt to the rod's thread
    # shoulder, "including stroke length", MP5 table page 21 for CDH1, page
    # 33 for CSH1) plus the swivel head's CH (bolt to its thread face, page
    # 61): our sum, the sheet states the two apart.
    # Friction is not stated as a number: the class's defaults, assumed.
    # Dead volumes are not stated: the class's defaults, assumed.
    behaviours = {
        "fluidic": Behaviour("PF.Fluid.Cylinder", ports = {"A": "A", "B": "B"},
            params = {"bore": bore * 1e-3, "rod": rod * 1e-3, "stroke": attribute("stroke"),
                      "K": from_medium("K"), "rho": from_medium("rho")},
            inputs = ["s", "v"], outputs = ["F"], show = {"force": "F", "pressure": "pA"}),
        "mechanical": Behaviour("PF.Mechanical.LinearActuator", ports = {"a": "cap", "b": "rod"},
            params = {"L_retracted": attribute("stroke", plus = d["xo_csh1" if sensed else "xo_cdh1"]),
                      "stroke": attribute("stroke")},
            inputs = ["F"], outputs = ["s", "v"], show = {"stroke": "s", "speed": "v"}),
    }
    circuits = {}
    if sensed:
        # The measuring system: 4 to 20 mA over the stroke (RE 17332). Its
        # own draw, under 3.25 W, is not stated in mA: assumed 1200 Ohm at
        # 24 V, 20 mA; its headroom is assumed too.
        behaviours["electrical"] = Behaviour("PF.Electrical.CurrentOutputSensor",
            ports = {"sup": "face.5", "zero": "face.6", "sig": "face.1"},
            params = {"lo": 0, "hi": attribute("stroke"), "R_own": 1200},
            inputs = {"pv": "s"})
        circuits = {"sensor": Measure("s", lo = 0, hi = attribute("stroke"))}
    return ComponentType("rexroth.%sMP5_%d_%d" % (series, bore, rod),
        pins = pins,
        mounts = {"cap": Mount("cap", doc = "the base's self-aligning clevis, MP5, bolt %s mm" % d["bolt"].value),
                  "rod": Mount("rod", doc = "the swivel head on the rod, CGAK, thread %s" % d["rod_thread"])},
        model = Model(circuits = circuits, **behaviours),
        ports = {"A": Port("A", doc = "cap side, %s; oil here extends the rod over %s cm²" % (d["port"], d["A1"])),
                 "B": Port("B", doc = "rod side, %s; oil here retracts it over %s cm²" % (d["port"], d["A3"]))},
        attributes = {"stroke": Attribute(mm, required = True,
            doc = "the stroke ordered, up to 2000 mm%s" % (
                (", %s mm with the measuring system" % d["sensor_stroke"].value) if sensed else ""))},
        part = Part(kind = "hydraulic-cylinder", manufacturer = "Bosch Rexroth", series = series,
            designation = code, standard = "ISO 6022", nominal_pressure = bar(250), bore = mm(bore), rod = mm(rod),
            piston_area = "%s cm2" % d["A1"], annulus_area = "%s cm2" % d["A3"], port_thread = d["port"],
            mounting = "MP5, self-aligning clevis at base", rod_end = "thread %s for swivel head CGAK" % d["rod_thread"],
            clevis_bolt = d["bolt"], max_velocity = d["v_max"],
            weight = "%s at zero stroke, %s per 100 mm" % (d["weight"][1] if sensed else d["weight"][0], d["weight"][2]),
            status = "blocked for new application",
            measuring = "magnetostrictive, 4 to 20 mA, M16 6-pole" if sensed else "none",
            datasheet = _CDH1),
        part_attributes = {"stroke": "stroke"},
        # A fitting screwed into a line port joins it by mounting; a hose
        # with its fitting is a pipe.
        construction = ["A", "B"],
        datasheet = _CDH1,
        doc = """%s mill-type cylinder %d/%d, ISO 6022, 250 bar, clevis at the base, swivel head on the rod%s.

        Piston area %s cm², annulus %s cm² (RE 17332, page 14); ports %s,
        which RE 17332 calls the line connections at head and base: A and B
        are this library's names for the base (cap) and head (rod) sides.
        The stroke is ordered per instance.%s Every page of the data sheet is
        stamped "Blocked for new application".
        """ % (series, bore, rod, ", with a magnetostrictive position measuring system" if sensed else "",
               d["A1"], d["A3"], d["port"],
               """ The measuring system reports the
        rod's position as 4 to 20 mA over the stroke on an M16 6-pole
        connector: 12 to 30 V DC on 5 and 6, the current out on 1, returned
        on 2, a ground separate from the 0 V on 6. A load of 0 to 500 Ohm.
        Cushioning is not offered with it below a 45 mm rod.""" if sensed else ""),
        **extra)

# What a simulation of a cylinder needs, RE 17332: bore and rod (the areas
# above), the stroke (the instance's), 250 bar nominal, the port thread,
# the maximum stroke velocity. Not stated: friction as a number (only a
# suitability table per seal), the mass of the moving parts apart from the
# weights above, the dead volumes at the end positions.
# The measuring system, RE 17332 and Temposonics 552061: 4 to 20 mA over the
# stroke, 16 bit, linearity < ±0.01 % F.S. (at least ±50 µm), update time
# 0.5 ms up to 1200 mm stroke, power < 3.25 W; its current consumption in
# mA is not stated.
"""CSH1 63/36 with the measuring system: the boom cylinder."""
CSH1_63_36 = _cylinder("CSH1", 63, 36)
"""CSH1 50/28 with the measuring system: the stick cylinder."""
CSH1_50_28 = _cylinder("CSH1", 50, 28)
"""CDH1 63/36 without a measuring system."""
CDH1_63_36 = _cylinder("CDH1", 63, 36)
"""CDH1 50/28 without a measuring system."""
CDH1_50_28 = _cylinder("CDH1", 50, 28)

"""R900072231: the 6-pole M16 mating connector of a CSH1's measuring system."""
R900072231 = ComponentType("rexroth.R900072231",
    pins = {"face" + c: "face." + c for c in _M16} | {"back" + c: "back." + c for c in _M16},
    nets = [{"name": c, "ports": ["face." + c, "back." + c]} for c in _M16],
    mating = _m16_face("plug", "female"),
    landing = {"back" + c: Landing(source = _CDH1 + " names the part; no page read states its terminations") for c in _M16},
    part = Part(kind = "connector", manufacturer = "Bosch Rexroth", mpn = "R900072231", family = M16_6,
        datasheet = _CDH1),
    datasheet = _CDH1,
    doc = """The 6-pole mating connector RE 17332 names for the measuring system's M16, ordered separately.

    The sheet calls it an "amphenol mating connector" and states nothing
    else of it: not its contacts' gender, nor how a conductor ends in it.
    This library takes the cylinder's side as pins and this one as sockets.
    """)
