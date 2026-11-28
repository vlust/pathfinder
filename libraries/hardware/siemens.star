"""Siemens drive and cabinet parts, as Siemens' catalogues and manuals state
them, each linked from its type. Read 28 Nov 2026.

Why these: the pump wants a 4 kW four-pole motor on a frequency converter
that takes a 0-10 V speed reference, a 24 V run command and reports by a
relay; SIMOTICS GP and SINAMICS G120C are the mainstream pair, and the
manual for the G120C names every control terminal. Siemens' product pages
(mall and the data sheet generator) answer automated readers with 403, so
every value here is from a catalogue or manual PDF on
cache.industry.siemens.com, or from a Siemens data sheet a distributor
hosts, which the type says.

- SIMOTICS GP 1LE1003-1BB2 motor: catalogue D 81.1, 05/2018, page 2/14
  (selection table), 1/38 (motor protection) and 1/47 (terminal box). The
  values are the catalogue's for the frame and rating, not a data sheet for
  one full article number.
- SINAMICS G120C 6SL3210-1KE18-8 (4 kW, frame FSA): operating instructions
  09/2017, A5E34263257B AF.
- SIRIUS 3RV2011-4AA10 motor starter protector: catalogue IC 10, 2020,
  chapter 7, page 7/28.
- SIRIUS ACT 3SU1 emergency stop: system manual 06/2016, A5E03457306020A.
- 5SY6102-7 miniature circuit breaker: Siemens data sheet of 27 Feb 2019.
"""
load("@pf/components.star", "Attribute", "ComponentType", "Mount", "Pin", "Pins")
load("@pf/sim.star", "Behaviour", "Command", "Contact", "Drive", "Feed", "Fed", "Model", "Status", "V", "attribute", "kW",
     "ohm")
load("@pf/specs.star", "Form", "Landing", "UNLIMITED")
load("@pf/terminations.star", "Bare")
load("@hardware/ferrules.star", "FERRULES")
load("@pf/symbols.star", "ContactNC", "Motor", "Motor3", "drive")
load("@hardware/interfaces.star", "AnalogOut10V", "DigitalIn24V", "DigitalOut24V", "ThreePhase")

_D81 = "https://cache.industry.siemens.com/dl/files/197/109749197/att_955119/v1/simotics-gp-sd-xp-dp-catalogue-d-81-1-en-2018.pdf"
_G120C = "https://cache.industry.siemens.com/dl/files/317/109751317/att_931919/v1/G120C_op_instr_0917_en-US.pdf"
_IC10 = "https://cache.industry.siemens.com/dl/files/999/109771999/att_1007826/v1/SIRIUS_IC10_chap07_English_2020_201912181335436457.pdf"
_3SU1 = "https://cache.industry.siemens.com/dl/files/462/107542462/att_893544/v1/manual_SIRIUS_ACT_3SU1_en-US.pdf"
_5SY = "https://www.elemon.com.ar/images/productos/hojas-de-datos/siemens/5sy6102-7.pdf"

# Siemens' own data sheet generator (TED), which answers automated readers:
# the technical data of one article number as a PDF. Read 28 Nov 2026.
def _ted(mlfb):
    return "https://apim.industry.siemens.cloud/ted/datasheet?format=pdf&mlfbs=%s&language=en&caller=SIOS" % mlfb

def _unstated(url):
    """A terminal a conductor lands on whose connection data the page read
    does not state: no form, so a sheet states the termination, or a finding
    says nothing does."""
    return Landing(source = url + "; the terminals' connection data was not read on this page")

# --- Motor -------------------------------------------------------------------------

# The terminal box of frame 100/112, D 81.1 page 1/47: TB1F00, six terminals,
# M4 contact screws, at most 4 mm², "the external (line) connections can be
# made without the need for cable lugs". No smallest size and no strip
# length is stated.
_MOTOR_TERMINAL = Landing(gauge = [(mm2(0.5), mm2(4))], insulation = UNLIMITED,
    forms = [Form(Bare, stranding = "solid"), Form(Bare, stranding = "stranded"), Form(Bare, stranding = "fine")],
    source = _D81 + " page 1/47; the lower bound of 0.5 mm² is this library's, the page states only the upper")

# What a simulation of the motor needs, D 81.1 page 2/14, the 4 kW 112 M row:
#   4 kW at 50 Hz (4.55 kW at 60 Hz); rated speed 1460 rpm; rated torque
#   26 Nm; efficiency 88.6 / 89.2 / 88.6 % at 4/4, 3/4, 2/4 load; cos φ 0.82;
#   rated current 7.9 A at 400 V; locked-rotor torque 2.4 x rated, current
#   7.1 x rated; breakdown torque 3.7 x rated; moment of inertia 0.017 kg m²;
#   34 kg (IM B3).
# Not stated: the pull-up torque, the slip at breakdown, the torque-speed
#   curve as numbers; a quasi-steady model takes its curve through these
#   points and states the rest assumed.
"""1LE1003-1BB22-2AA4: SIMOTICS GP motor, 4 kW, 4-pole, 112 M, IE3,
230 V delta / 400 V star, IM B3, terminal box on top."""
SIMOTICS_1LE1003_1BB22_2AA4 = ComponentType("siemens.1LE1003-1BB22-2AA4",
    pins = {"U1": Pin("U1", doc = "phase U, to L1 for clockwise rotation seen on the shaft end"),
            "V1": Pin("V1", doc = "phase V, to L2"),
            "W1": Pin("W1", doc = "phase W, to L3"),
            "PE": Pin("PE", doc = "protective earth in the terminal box; the catalogue states no marking, PE is IEC 60445's"),
            "winding": Pins(ThreePhase, u = "U1", v = "V1", w = "W1",
                doc = "the stator winding, linked in star at 400 V: what a drive's output feeds")},
    mounts = {"shaft": Mount("shaft", doc = "the drive end shaft, coupled to what it turns")},
    # D 81.1 page 2/14, the 4 kW 112 M row. The torque-speed curve is not
    # stated as numbers: the class's quasi-steady curve through the rated
    # point and the breakdown torque. Its winding is fed by a trace of the
    # wiring from a drive (Feed and Fed), not simulated as three phases.
    model = Model(
        mechanical = Behaviour("PF.Mechanical.InductionMotor", ports = {"shaft": "shaft"},
            params = {"P_n": kW(4), "U_n": V(400), "I_n": 7.9, "f_n": 50, "n_n": 1460, "cos_phi_n": 0.82,
                      "eta_n": 0.886, "T_b_ratio": 3.7, "pole_pairs": 2, "J": 0.017},
            inputs = ["f"], show = {"speed": "n", "power": "P_el"}),
        circuits = {"winding": Fed("f")}),
    landing = {p: _MOTOR_TERMINAL for p in ["U1", "V1", "W1", "PE"]},
    symbol = {"electrical": Motor3, "mechanical": Motor},
    part = Part(kind = "motor", manufacturer = "Siemens", mpn = "1LE1003-1BB22-2AA4", series = "SIMOTICS GP",
        rating = "4 kW, 1460 rpm, 7.9 A at 400 V", frame = "112 M", efficiency_class = "IE3",
        connection = "star at 400 V (230 VΔ / 400 VY)", mounting = "IM B3", protection = "IP55",
        cable_entry = "2 x M32 x 1.5", weight = "34 kg",
        ordered = "the article number is read from the catalogue's order-code table; no page lists it whole",
        datasheet = _D81),
    datasheet = _D81,
    doc = """Three-phase induction motor, 4 kW, 4-pole, 1460 rpm, 7.9 A at 400 V, IE3, frame 112 M.

    Wound 230 V delta / 400 V star: on a 400 V drive its six-terminal
    board is linked in star, which is the box's own link and no connection
    of the design. U1, V1, W1 to L1, L2, L3 turns it clockwise seen on the
    shaft end. Rated torque 26 Nm; it breaks down at 3.7 times that and
    starts at 2.4 times; rotor inertia 0.017 kg m². No thermistor (the 15th
    position A; B would add a PTC on two auxiliary terminals the catalogue
    does not mark). Two M32 x 1.5 entries for glands of 11 to 21 mm cable.
    """)

# --- Frequency converter -----------------------------------------------------------

# The control terminals of frame sizes FSAA to FSC, the operating
# instructions page 84, and their data, page 401: AI 0 switchable 0-10 V or
# ±10 V, "typical current drain 0.1 mA", differential, 12 bit, response
# 10 ms ± 2 ms; digital inputs 2.7 to 4.7 mA at 24 V, high above 11 V; DO 0
# a relay, 30 V DC / 0.5 A resistive. "All terminals with the reference
# potential GND are connected to each other inside the inverter"; DI COM1
# and DI COM2 are isolated from GND.
_CONTROL = [
    ("31", "+24V IN", "optional 24 V supply, 20.4 to 28.8 V, typically 0.5 A"),
    ("32", "GND IN", "reference of terminal 31"),
    ("1", "+10V OUT", "10 V output, at most 10 mA"),
    ("2", "GND", "reference of terminals 1, 9 and 12"),
    ("3", "AI 0+", "analog input, -10 to 10 V or 0/4 to 20 mA; the speed setpoint by default"),
    ("4", "AI 0-", "reference of terminal 3"),
    ("12", "AO 0+", "analog output, 0 to 10 V or 0 to 20 mA"),
    ("13", "GND", "reference of terminals 1, 9 and 12"),
    ("21", "DO 1+", "digital output, at most 0.5 A, 30 V DC"),
    ("22", "DO 1-", "digital output, at most 0.5 A, 30 V DC"),
    ("14", "T1 MOTOR", "motor temperature sensor: PTC, KTY84, Pt1000 or bimetal"),
    ("15", "T2 MOTOR", "motor temperature sensor"),
    ("28", "GND", "reference of terminals 1, 9 and 12"),
    ("69", "DI COM1", "reference of DI 0, DI 2 and DI 4"),
    ("34", "DI COM2", "reference of DI 1, DI 3 and DI 5"),
    ("5", "DI 0", "digital input; ON/OFF1 in the analog default setting 12"),
    ("6", "DI 1", "digital input; reversing in setting 12"),
    ("7", "DI 2", "digital input; acknowledge fault in setting 12"),
    ("8", "DI 3", "digital input"),
    ("16", "DI 4", "digital input"),
    ("17", "DI 5", "digital input"),
    ("19", "DO 0 NO", "relay output, normally open"),
    ("20", "DO 0 COM", "relay output, common"),
    ("18", "DO 0 NC", "relay output, normally closed"),
    ("9", "+24V OUT", "24 V output, at most 100 mA"),
]
# Which terminals a design must reach, and which may stay open.
_USED = ["3", "4", "5", "69", "19", "20"]

# What a simulation of the drive needs, the operating instructions:
#   rated (low overload) 4.0 kW, input 11.4 A, output 8.8 A; high overload
#   3.0 kW, 7.3 A; input 3 AC 380 to 480 V +10 % -20 %, 47 to 63 Hz; output
#   0 V to 0.95 x line voltage; pulse frequency 4 kHz;
#   factory ramp-up p1120 = 10 s, ramp-down p1121 = 10 s; minimum speed
#   p1080 = 0 rpm, maximum p1082 = 1500 rpm (stated in rpm, not Hz);
#   AI 0: 0 to 10 V is p0756 = 0, its switch at U by factory setting; the
#   typical current drain of 0.1 mA at 10 V is about 100 kOhm (our
#   arithmetic; the input resistance is not stated); response 10 ms.
#   DO 0 reports a fault by default (setting 12); to report "ready for
#   operation" it is interconnected to r0052.01 (p0730), a parameter, not
#   wiring.
# Not stated: the input resistance of AI 0 in Ohm; the factory value of
#   p0756; which fieldbus the article number's last letter but one selects,
#   and so which default setting applies; minimum and maximum frequency in Hz.
# The terminals' connection data. Control terminals, the operating
# instructions table 4-9 page 102: solid or finely stranded 0.5 to 1.5 mm²,
# with a non-insulated end sleeve 0.5 to 1.0 mm², two in a twin sleeve 2 x
# 0.5 mm², stripped 8 mm; the kind of clamp is not stated. Line, motor and
# braking resistor of FSAA and FSA, page 73: 1.0 to 2.5 mm², 0.5 Nm, on
# plug-in screw terminals (the TED data sheets of the FSAA 6SL3210-1KE11-8UF2
# and -1KE14-3UF2; the FSA's own sheet was not read); no strip length
# stated. PE is an M4 screw on the housing.
_G120C_CONTROL = Landing(gauge = [(mm2(0.5), mm2(1.5))], insulation = UNLIMITED, strip = (mm(8), mm(8)),
    forms = [Form(Bare, stranding = "solid"), Form(FERRULES, stranding = "fine", gauge = [(mm2(0.5), mm2(1.0))]),
             Form(Bare, stranding = "fine")],
    source = _G120C + " table 4-9, page 102")
_G120C_POWER = Landing(gauge = [(mm2(1.0), mm2(2.5))], insulation = UNLIMITED,
    forms = [Form(Bare, stranding = "solid"), Form(Bare, stranding = "stranded"), Form(Bare, stranding = "fine")],
    source = _G120C + " page 73; plug-in screw terminals per " + _ted("6SL3210-1KE11-8UF2"))

"""6SL3210-1KE18-8UF1: SINAMICS G120C, 4 kW, 3 AC 380-480 V, frame FSA,
without filter."""
G120C_6SL3210_1KE18_8UF1 = ComponentType("siemens.6SL3210-1KE18-8UF1",
    pins = {"L1": Pin("L1", doc = "mains, 3 AC 380 to 480 V"), "L2": Pin("L2", doc = "mains"),
            "L3": Pin("L3", doc = "mains"), "PE": Pin("PE", doc = "protective earth"),
            "U2": Pin("U2", doc = "motor phase U"), "V2": Pin("V2", doc = "motor phase V"),
            "W2": Pin("W2", doc = "motor phase W"),
            "R1": Pin("R1", optional = True, doc = "braking resistor"),
            "R2": Pin("R2", optional = True, doc = "braking resistor")} |
           {"t" + n: Pin(n, optional = n not in _USED, doc = name + ": " + what) for n, name, what in _CONTROL} |
           {"reference": Pins(AnalogOut10V, out = "3", ret = "4",
                doc = "the speed setpoint, 0 to 10 V on AI 0+ against AI 0-"),
            "run": Pins(DigitalOut24V, out = "5", ret = "69",
                doc = "ON/OFF1 on DI 0, its reference DI COM1 on the controller's 0 V"),
            "ready": Pins(DigitalIn24V, feed = "20", sig = "19",
                doc = "the DO 0 relay's normally open contact, COM 20 to NO 19; it reports what p0730 connects"),
            "motor": Pins(ThreePhase, u = "U2", v = "V2", w = "W2", doc = "the motor output, 0 V to 0.95 x line")},
    attributes = {
        "ramp_up": Attribute(float, default = 10.0, doc = "p1120, ramp-up time to the maximum speed, s (factory 10 s)"),
        "ramp_down": Attribute(float, default = 10.0, doc = "p1121, ramp-down time from the maximum speed, s (factory 10 s)"),
        "f_max": Attribute(float, default = 50.0,
            doc = "the output frequency at full reference, Hz: p1082 is 1500 rpm, 50 Hz on a 4-pole motor"),
    },
    # What the drive does is its function: a ramp to the frequency its
    # reference asks, ready unless in fault. Its control terminals are its
    # electrical side, simulated at the depths that simulate wiring; its
    # power output is traced to the motor (Feed), never simulated.
    model = Model(
        function = Behaviour("PF.Drives.Vfd",
            params = {"f_max": attribute("f_max"), "t_acc": attribute("ramp_up"), "t_dec": attribute("ramp_down")},
            inputs = ["ref", "run"], outputs = ["f", "ready"], show = {"frequency": "f"}),
        electrical = Behaviour("PF.Drives.VfdTerminals",
            ports = {"ai": "3", "agnd": "4", "di": "5", "dcom": "69", "ro_com": "20", "ro_no": "19"},
            # AI 0's input resistance is our arithmetic from its 0.1 mA at
            # 10 V; DI 0's from its 2.7 to 4.7 mA at 24 V, the middle; the
            # relay's contact resistance is not stated, assumed.
            params = {"R_ai": 100e3, "v_ref": V(10), "R_di": 6500, "threshold": V(11), "R_on": 0.05},
            inputs = ["ready"], outputs = ["ref", "run"]),
        circuits = {"reference": Command("ref", lo = 0, hi = 1, v_lo = V(0), v_hi = V(10)),
                    "run": Drive("run"), "ready": Status("ready"), "motor": Feed("f")}),
    nets = [{"name": "GND", "ports": ["2", "13", "28"]}],
    landing = {m: _G120C_POWER for m in ["L1", "L2", "L3", "U2", "V2", "W2", "R1", "R2"]} |
              {"PE": _unstated(_ted("6SL3210-1KE11-8UF2") + ": PE on the housing, an M4 screw; no lug is typed")} |
              {n: _G120C_CONTROL for n, _, _ in _CONTROL},
    symbol = {"electrical": drive("g120c", ["L1", "L2", "L3"], ["U2", "V2", "W2"],
        ["R1", "R2"] + [n for n, _, _ in _CONTROL])},
    part = Part(kind = "frequency-converter", manufacturer = "Siemens", mpn = "6SL3210-1KE18-8UF1",
        series = "SINAMICS G120C", rating = "4.0 kW, 8.8 A out (LO); 3.0 kW, 7.3 A (HO)",
        input = "3 AC 380-480 V, 11.4 A", frame = "FSA", filter = "none",
        width = mm(73), height = mm(196), depth = mm(226), weight = "1.7 kg",
        protection_upstream = "fuse 3NA3805, or 3RV2011-4AA.. up to 16 A",
        motor_cable = "screened 150 m, unscreened 150 m without filter",
        ordered = "the fieldbus the U.1 suffix selects is not stated in the manual read", datasheet = _G120C),
    datasheet = _G120C,
    doc = """Frequency converter SINAMICS G120C, 4 kW, 3 AC 380-480 V, frame FSA, no line filter.

    Mains on L1, L2, L3 and PE, the motor on U2, V2, W2. Its control
    terminals are the manual's: the speed setpoint on AI 0 (3 against 4,
    0 to 10 V by default, a differential input drawing typically 0.1 mA),
    the run command ON/OFF1 on DI 0 (5) against DI COM1 (69), which is tied
    to the controller's 0 V when an external 24 V switches the input, and a
    relay DO 0 (COM 20, NO 19, NC 18). By default the relay reports a
    fault; that it reports "ready" is a parameter (p0730 = r0052.01). The
    GND terminals 2, 13 and 28 are one node. Upstream: a 3NA3805 fuse or a
    3RV2011-4AA motor starter protector of at most 16 A. Factory ramps 10 s
    up and down, 0 to 1500 rpm. 73 x 196 x 226 mm.
    """)

# --- Cabinet protection --------------------------------------------------------------

# The catalogue states the rating and the setting range; it does not print
# the terminal markings on the page read. 1/2, 3/4 and 5/6 are the IEC
# 60947-1 numbering of a three-pole main circuit, which the device carries.
_POLES = {"L1": "1", "T1": "2", "L2": "3", "T2": "4", "L3": "5", "T3": "6"}

# Its screw terminals, M3, the TED data sheet page 4 and IC 10 page 7/23: two
# conductors each, solid or stranded 0.75 to 2.5 mm² (or two of 4 mm²),
# finely stranded with end sleeves 0.5 to 1.5 or 0.75 to 2.5 mm²; 0.8 to 1.2
# Nm. No strip length stated.
_3RV2_TERMINAL = Landing(gauge = [(mm2(0.5), mm2(4))], conductors = 2, insulation = UNLIMITED,
    forms = [Form(Bare, stranding = "solid", gauge = [(mm2(0.75), mm2(4))]),
             Form(Bare, stranding = "stranded", gauge = [(mm2(0.75), mm2(4))]),
             Form(Bare, stranding = "solid", conductors = 2, gauge = [(mm2(0.75), mm2(2.5))]),
             Form(Bare, stranding = "stranded", conductors = 2, gauge = [(mm2(0.75), mm2(2.5))]),
             Form(FERRULES, stranding = "fine", gauge = [(mm2(0.5), mm2(2.5))])],
    source = _ted("3RV2011-4AA10") + " page 4; " + _IC10 + " page 7/23")

"""3RV2011-4AA10: SIRIUS motor starter protector, size S00, class 10, 10 to
16 A, screw terminals."""
S3RV2011_4AA10 = ComponentType("siemens.3RV2011-4AA10",
    pins = {p: Pin(m, doc = ("line side, pole %s" if p.startswith("L") else "load side, pole %s") % p[1]) for p, m in _POLES.items()},
    attributes = {"setting": Attribute(float, required = True,
        doc = "the overload release's setting in A, 10 to 16")},
    part = Part(kind = "motor-starter-protector", manufacturer = "Siemens", mpn = "3RV2011-4AA10",
        series = "SIRIUS 3RV2", size = "S00", trip_class = "CLASS 10", rated_current = "16 A",
        setting_range = "10 to 16 A", instantaneous = "208 A", breaking_capacity = "55 kA at 400 V",
        width = mm(45), height = mm(97), depth = mm(97),
        terminals = "1/2, 3/4, 5/6 by IEC 60947-1; not printed on the page read", datasheet = _IC10),
    part_attributes = {"setting": "setting"},
    landing = {p: _3RV2_TERMINAL for p in _POLES.keys()},
    datasheet = _IC10,
    doc = """Motor starter protector, three poles, 16 A, overload set from 10 to 16 A, class 10.

    The G120C's manual names it as the drive's branch protection, up to
    16 A. Its contacts join nothing in the design: whether it is on is a
    state. The terminal markings are IEC 60947-1's, which the catalogue
    page does not print.
    """)

# Its contact module 3SU1400-1AA10-1CA0, screw terminals, the TED data sheet
# page 2 and the system manual page 368: two conductors each; solid 1.0 to
# 1.5 mm² bare, 0.5 to 0.75 mm² with an end sleeve; finely stranded 0.5 to
# 1.5 mm² with an end sleeve, 1.0 to 1.5 mm² without; stripped 7 mm.
_3SU1_TERMINAL = Landing(gauge = [(mm2(0.5), mm2(1.5))], conductors = 2, insulation = UNLIMITED,
    strip = (mm(7), mm(7)),
    forms = [Form(Bare, stranding = "solid", gauge = [(mm2(1.0), mm2(1.5))]),
             Form(FERRULES, stranding = "fine", gauge = [(mm2(0.5), mm2(1.5))]),
             Form(Bare, stranding = "fine", gauge = [(mm2(1.0), mm2(1.5))])],
    source = _ted("3SU1400-1AA10-1CA0") + " page 2; " + _3SU1 + " page 368")

"""3SU1100-1HB20-1CG0: SIRIUS ACT emergency stop mushroom, 40 mm, red, plastic,
rotate to unlatch, one NC contact, screw terminals, with its yellow backing
plate."""
S3SU1100_1HB20_1CG0 = ComponentType("siemens.3SU1100-1HB20-1CG0",
    pins = {"a": Pin("11", doc = "NC contact, 1-2 numbered by EN 50013, identification 1"),
            "b": Pin("12", doc = "NC contact"),
            "contact": Pins(DigitalIn24V, feed = "11", sig = "12",
                doc = "closed while the button is out; opened, and latched, when it is pressed")},
    symbol = {"electrical": ContactNC(a = "11", b = "12")},
    landing = {p: _3SU1_TERMINAL for p in ["a", "b"]},
    # Pressed by hand, and at rest it is closed: `closed` starts at 1, and a
    # run presses it with `set(world("S1").closed, False)`.
    model = Model(electrical = Behaviour("PF.Electrical.Contact", ports = {"a": "11", "b": "12"},
        inputs = ["closed"], start = {"closed": 1}), circuits = {"contact": Contact("closed")}),
    part = Part(kind = "emergency-stop", manufacturer = "Siemens", mpn = "3SU1100-1HB20-1CG0",
        series = "SIRIUS ACT", contacts = "1 NC", rating = "Ui 500 V, Ith 10 A, DC-13 3 A at 24 V",
        hole = mm(22.3), ordered = "the article number is read from the manual's code letters", datasheet = _3SU1),
    datasheet = _3SU1,
    doc = """Emergency stop push button, 40 mm red mushroom, rotate to release, one NC contact.

    The contact is closed at rest and opens when the button is pressed,
    and it stays open until the mushroom is turned: a broken wire reads as
    a stop. Ui 500 V, 3 A at 24 V DC-13. The terminal numbers are EN 50013's
    as the manual states them, 1-2 for an NC contact with its position as
    the tens digit. It is read by a digital input here; a safety relay is a
    later design step, not in this library.
    """)

# A 5SY's terminals, the TED data sheets of 5SY6102-7 and 5SY6306-7: solid
# or stranded 0.75 to 35 mm², finely stranded with an end sleeve 0.75 to 25
# mm², 2.5 to 3.5 Nm. No strip length stated.
def _5sy_terminal(mlfb):
    return Landing(gauge = [(mm2(0.75), mm2(35))], insulation = UNLIMITED,
        forms = [Form(Bare, stranding = "solid"), Form(Bare, stranding = "stranded"),
                 Form(FERRULES, stranding = "fine", gauge = [(mm2(0.75), mm2(25))])],
        source = _ted(mlfb) + " page 2")
_5SY_TERMINAL = _5sy_terminal("5SY6102-7")

"""5SY6102-7: miniature circuit breaker, one pole, C characteristic, 2 A."""
S5SY6102_7 = ComponentType("siemens.5SY6102-7",
    pins = {"supply": Pin("1", doc = "line side"), "out": Pin("2", doc = "load side")},
    part = Part(kind = "circuit-breaker", manufacturer = "Siemens", mpn = "5SY6102-7", poles = 1,
        characteristic = "C", rated_current = "2 A", breaking_capacity = "6 kA EN 60898, 15 kA DC IEC 60947-2",
        width = mm(18), height = mm(90), depth = mm(76),
        terminals = "1 and 2: not stated on the sheet read", datasheet = _5SY),
    landing = {p: _5SY_TERMINAL for p in ["supply", "out"]},
    # Closed, as a simulation runs it: its resistance is not stated on the
    # sheet read, 0.05 Ohm assumed. It does not trip.
    model = Model(electrical = Behaviour("PF.Electrical.Fuse", ports = {"p": "1", "n": "2"},
        params = {"R": ohm(0.05)})),
    datasheet = _5SY,
    doc = """Miniature circuit breaker, one pole, C 2 A, for AC and DC, 18 mm wide.

    Siemens' data sheet, as a distributor hosts it, states AC 400 V and a
    DC breaking capacity of 15 kA, and no rated DC voltage; the markings 1
    and 2 are not stated on it. It protects the 24 V control circuit. Its
    contact joins nothing in the design: whether it is on is a state.
    """)

_5SY3 = _ted("5SY6306-7")
_5SY3_TERMINAL = _5sy_terminal("5SY6306-7")

"""5SY6306-7: miniature circuit breaker, three poles, C characteristic, 6 A."""
S5SY6306_7 = ComponentType("siemens.5SY6306-7",
    pins = {"L1": Pin("1", doc = "line side, pole 1"), "T1": Pin("2", doc = "load side, pole 1"),
            "L2": Pin("3", doc = "line side, pole 2"), "T2": Pin("4", doc = "load side, pole 2"),
            "L3": Pin("5", doc = "line side, pole 3"), "T3": Pin("6", doc = "load side, pole 3")},
    part = Part(kind = "circuit-breaker", manufacturer = "Siemens", mpn = "5SY6306-7", poles = 3,
        characteristic = "C", rated_current = "6 A", breaking_capacity = "6 kA EN 60898",
        width = mm(54), height = mm(90), depth = mm(76),
        terminals = "1, 3, 5 line and 2, 4, 6 load, the data sheet's circuit diagram page 4", datasheet = _5SY3),

    landing = {p: _5SY3_TERMINAL for p in ["L1", "T1", "L2", "T2", "L3", "T3"]},
    datasheet = _5SY3,
    doc = """Miniature circuit breaker, three poles, C 6 A, 6 kA, 54 mm wide.

    What Phoenix's QUINT4-PS/3AC asks for upstream: "3x 6 A (Characteristic
    B, C or comparable)". Terminals 1, 3 and 5 line, 2, 4 and 6 load, as
    Siemens' data sheet draws them; 54 x 90 x 76 mm, its data sheet page 2. Its contacts
    join nothing in the design: whether it is on is a state.
    """)
