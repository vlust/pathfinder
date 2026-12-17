"""Vehicle: two propellant tanks, their valves and instruments, the avionics
and battery boxes, and the harness that joins them. Mil spec throughout:
every connector is a D38999.

    LOX  fill ── FV-101 ── TK-101 ── VV-102 ── vent    PT-101 on N2, TT-101 in the well
    LCH4 fill ── FV-201 ── TK-201 ── VV-202 ── vent    PT-201 on N2, TT-201 in the well

Each device takes its circuit in one argument, on its own receptacle; the
harness's plug meets it there. The umbilical plate is where the station's
umbilical mates: its D38999 receptacle is the harness's, and its two fill
couplings are the plate's; beside it, the structure's ground stud, where the
data link's screen is earthed.

The vehicle is a system of its own: its boxes are bodies, its tanks,
valves and instruments the parts between them, and its Layout is how the
harness and the lines run between them. The battery box is drawn open on
this sheet. The P&ID's flow is stated beside it, vehicle.flow.json; the
lines' tubes are vehicle.layout.star.
"""
load("@hardware/d38999.star", "D38999", "PLUG", "JAM_NUT", "SOCKETS", "PINS", "KEY_N", "KEY_A", "KEY_B", "A_13_98", "A_15_97")
load("@hardware/milspec.star", "M81824_1_1", "M81824_1_1_Y", "M27500_22SB2T23")
load("@hardware/electrical.star", "EarthStud")
load("@hardware/process.star", "VentBoundary")
load("@hardware/interfaces.star", "DigitalOut24V", "Loop420", "Rtd2Wire")
load("//lib/interfaces.star", "BatteryAtBox", "Fill", "PowerAtBox", "TankAtBox", "UmbilicalAtVehicle")
load("//lib/parts.star", "FillCoupling", "PropellantTank")

Valve = Module("valve.star")
AvionicsBox = Module("avionics/avionics.star")
Monitoring = Module("monitoring.star")
BatteryBox = Module("battery.star")

umbilical = io(UmbilicalAtVehicle)
fill = io(Fill)

Presentation(kind = "vehicle")

# --- Circuits ------------------------------------------------------------------------
# The vehicle's structure, at its ground stud.
structure = Net("structure")
# At the boxes, as their receptacles have them.
lox = TankAtBox("LOX")
ch4 = TankAtBox("LCH4")
power = PowerAtBox("power")
battery = BatteryAtBox("battery")

# --- Lines -----------------------------------------------------------------------------
# Each line by its number; its tube, length and rating are the layout
# sheet's.
l101 = Line("L-101")
l102 = Line("L-102")
l103 = Line("L-103")
l104 = Line("L-104")
l201 = Line("L-201")
l202 = Line("L-202")
l203 = Line("L-203")
l204 = Line("L-204")

# --- Umbilical plate: the fill couplings ------------------------------------------
qd101 = FillCoupling("QD-101", umbilical = fill.lox, vehicle = l101, purpose = "LOX fill")
qd201 = FillCoupling("QD-201", umbilical = fill.ch4, vehicle = l201, purpose = "LCH4 fill")

# --- Circuits inside the harness ------------------------------------------------
# Each named for the conductor that carries it: a single wire's circuit by
# the wire, a screened pair's by the cable, each core and its screen.
Screened = interface(c1 = Net, c2 = Net, S = Net)
w1 = Loop420("W1")
w2 = Rtd2Wire("W2")
w11 = Loop420("W11")
w12 = Rtd2Wire("W12")
w27 = Screened("W27")
w3, w4, w5, w6, w7 = [Net("W%d" % n) for n in range(3, 8)]
w13, w14, w15, w16, w17 = [Net("W%d" % n) for n in range(13, 18)]
w21, w22, w23, w24, w25, w26 = [Net("W%d" % n) for n in range(21, 27)]
w28 = Net("W28")

# --- Avionics box ------------------------------------------------------------------
# Each receptacle is keyed apart, so no plug fits the wrong one.
p1 = D38999("P1", style = PLUG, arrangement = A_13_98, contacts = SOCKETS, key = KEY_N,
    face = lox,
    backA = w1.p, backB = w1.n, backC = w2.p, backD = w2.n, backE = w3, backF = w5, backG = w7,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "avionics J1, LOX tank")
p2 = D38999("P2", style = PLUG, arrangement = A_13_98, contacts = SOCKETS, key = KEY_A,
    face = ch4,
    backA = w11.p, backB = w11.n, backC = w12.p, backD = w12.n, backE = w13, backF = w15, backG = w17,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "avionics J2, LCH4 tank")
p3 = D38999("P3", style = PLUG, arrangement = A_13_98, contacts = SOCKETS, key = KEY_B,
    face = power,
    backA = w21, backB = w22, backC = w25, backD = w26, backE = w27.c1, backF = w27.c2, backG = w27.S,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "avionics J3, power and data")

# --- Battery box -------------------------------------------------------------------
p12 = D38999("P12", style = PLUG, arrangement = A_15_97, contacts = SOCKETS, key = KEY_N,
    face = battery,
    backD = w21, backE = w22, backL = w23, backM = w24, backA = w25, backB = w26,
    backC = NotConnected(), backF = NotConnected(), backG = NotConnected(), backH = NotConnected(),
    backJ = NotConnected(), backK = NotConnected(), purpose = "battery box J1")

# --- Umbilical plate ----------------------------------------------------------------
# A jam nut receptacle with pins: the umbilical's plug brings the sockets,
# since the station's side is the live one. The present loop is a jumper
# between E and F.
j_umb = D38999("J-UMB", style = JAM_NUT, arrangement = A_15_97, contacts = PINS, key = KEY_N,
    face = umbilical,
    backC = w23, backG = w24, backA = w27.c1, backB = w27.c2, backE = w28, backF = w28,
    backD = NotConnected(), backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(),
    backL = NotConnected(), backM = NotConnected(), purpose = "umbilical plate, charge and data")
# The RS-485 screen meets its ground lead at the plate.
sp3 = M81824_1_1("SP3", a = w27.S, b = structure, purpose = "RS-485 screen to its ground lead")

data = M27500_22SB2T23("W27", a1 = j_umb.backA, b1 = p3.backE, a2 = j_umb.backB, b2 = p3.backF,
    aS = sp3.a, bS = p3.backG)
ground = EarthStud("GND-1", PE = structure, purpose = "structure ground at the umbilical plate")
avionics = AvionicsBox(name = "AV-1", lox = lox, ch4 = ch4, power = power)
BatteryBox(name = "BAT-1", battery = battery)

# The two valve returns of each tank share a single wire to the wall.
sp1 = M81824_1_1_Y("SP1", b = w4, c = w6, a = w7, purpose = "LOX valve returns")
sp2 = M81824_1_1_Y("SP2", b = w14, c = w16, a = w17, purpose = "LCH4 valve returns")

# --- LOX tank --------------------------------------------------------------------------
tk101 = PropellantTank("TK-101", N1 = l102, N4 = l103, N2 = Line("TK-101.N2"), well1 = Line("TK-101.well"),
    volume_l = 60, purpose = "LOX tank")
fv101_valve = Valve("LOX fill", tag = "FV-101", purpose = "LOX fill valve", plug_number = 6,
    a = l101, b = l102, drive = DigitalOut24V(out = p1.backE, ret = sp1.b), common = sp1.a,
    at_box = DigitalOut24V(out = lox.E, ret = lox.G))
vv102_valve = Valve("LOX vent", tag = "VV-102", purpose = "LOX vent valve", plug_number = 7,
    a = l103, b = l104, drive = DigitalOut24V(out = p1.backF, ret = sp1.c), common = sp1.a,
    at_box = DigitalOut24V(out = lox.F, ret = lox.G))

oxygen = Monitoring("LOX monitoring", tag = "101", purpose = "LOX",
    tap = tk101.N2, well = tk101.well1, first_plug = 4, first_wire = 1, cut = mm(2600),
    pressure_pair = Loop420(p = p1.backA, n = p1.backB), temperature_pair = Rtd2Wire(p = p1.backC, n = p1.backD),
    pressure_input = Loop420(p = lox.A, n = lox.B), temperature_input = Rtd2Wire(p = lox.C, n = lox.D))
lox_vent = VentBoundary("LOX-VENT", port = l104)

# --- LCH4 tank -------------------------------------------------------------------------
tk201 = PropellantTank("TK-201", N1 = l202, N4 = l203, N2 = Line("TK-201.N2"), well1 = Line("TK-201.well"),
    volume_l = 60, purpose = "LCH4 tank")
fv201_valve = Valve("LCH4 fill", tag = "FV-201", purpose = "LCH4 fill valve", plug_number = 10,
    a = l201, b = l202, drive = DigitalOut24V(out = p2.backE, ret = sp2.b), common = sp2.a,
    at_box = DigitalOut24V(out = ch4.E, ret = ch4.G))
vv202_valve = Valve("LCH4 vent", tag = "VV-202", purpose = "LCH4 vent valve", plug_number = 11,
    a = l203, b = l204, drive = DigitalOut24V(out = p2.backF, ret = sp2.c), common = sp2.a,
    at_box = DigitalOut24V(out = ch4.F, ret = ch4.G))

fuel = Monitoring("LCH4 monitoring", tag = "201", purpose = "LCH4",
    tap = tk201.N2, well = tk201.well1, first_plug = 8, first_wire = 11,
    pressure_pair = Loop420(p = p2.backA, n = p2.backB), temperature_pair = Rtd2Wire(p = p2.backC, n = p2.backD),
    pressure_input = Loop420(p = ch4.A, n = ch4.B), temperature_input = Rtd2Wire(p = ch4.C, n = ch4.D))
lch4_vent = VentBoundary("LCH4-VENT", port = l204)
