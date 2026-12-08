"""Vehicle harness W-VEH-1: every electrical connection on the vehicle.

Thirteen D38999 connectors: a plug for each of the eight tank devices, a
plug for each of the avionics box's three receptacles and for the battery
box, and the jam nut receptacle on the umbilical plate. Each pressure and
temperature circuit is a screened pair whose screen is terminated in the
device plug's backshell and so on the device's body, and cut back at the
avionics: earthed at one end. The two valves of a tank return on one
conductor, joined in a splice near the tank. The RS-485 screen is earthed
at both ends, as the link's two boxes share the vehicle's structure: at the
avionics through its receptacle, and at the umbilical plate, where splice
SP3 joins it to the ground lead W29, which leaves the harness there and
lands on the structure's ground stud in a ring lug.

    Avionics J1 (LOX)  P1  ──┬── P4 PT-101, P5 TT-101, P6 FV-101, P7 VV-102
    Avionics J2 (LCH4) P2  ──┼── P8 PT-201, P9 TT-201, P10 FV-201, P11 VV-202
    Avionics J3 (power) P3 ──┴── P12 battery box, J-UMB umbilical plate

Every contact is the standard contact its cavity brings. A spare cavity is
passed NotConnected() and takes its contact and a sealing plug. The cables
and wires, labels and route are harness.layout.star.
"""
load("@hardware/d38999.star", "D38999", "PLUG", "JAM_NUT", "SOCKETS", "PINS", "KEY_N", "KEY_A", "KEY_B",
     "A_9_35", "A_9_98", "A_13_98", "A_15_97", "M85049_69_09N")
load("@hardware/milspec.star", "M81824_1_1", "M81824_1_1_Y")
load("@hardware/interfaces.star", "DigitalOut24V", "Loop420", "Rtd2Wire")
load("//lib/interfaces.star", "BatteryAtBox", "PowerAtBox", "TankAtBox", "Umbilical")

# --- What the harness meets ------------------------------------------------------
# Each device's circuit and shell as the device's own receptacle has them,
# and each box's receptacle as the box has it.
pt101 = io(Loop420)
pt101_shell = io(Net)
tt101 = io(Rtd2Wire)
tt101_shell = io(Net)
fv101 = io(DigitalOut24V)
vv102 = io(DigitalOut24V)
pt201 = io(Loop420)
pt201_shell = io(Net)
tt201 = io(Rtd2Wire)
tt201_shell = io(Net)
fv201 = io(DigitalOut24V)
vv202 = io(DigitalOut24V)
lox = io(TankAtBox)
ch4 = io(TankAtBox)
power = io(PowerAtBox)
battery = io(BatteryAtBox)
umbilical = io(Umbilical)
# The structure, where the RS-485 screen's ground lead lands.
structure = io(Net)

Presentation(kind = "vehicle harness", lens = ELECTRICAL)

# --- Circuits inside the harness ------------------------------------------------
# Each named for the conductor that carries it: a single wire's circuit by
# the wire, a screened pair's by the cable, each core and its screen.
Screened = interface(c1 = Net, c2 = Net, S = Net)
w1 = Screened("W1")
w2 = Screened("W2")
w11 = Screened("W11")
w12 = Screened("W12")
w27 = Screened("W27")
w3, w4, w5, w6, w7 = [Net("W%d" % n) for n in range(3, 8)]
w13, w14, w15, w16, w17 = [Net("W%d" % n) for n in range(13, 18)]
w21, w22, w23, w24, w25, w26 = [Net("W%d" % n) for n in range(21, 27)]
w28 = Net("W28")

# --- LOX tank ----------------------------------------------------------------------
p4 = D38999("P4", style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_N, backshell = M85049_69_09N,
    face1 = pt101.p, face2 = pt101.n, shell = pt101_shell,
    back1 = w1.c1, back2 = w1.c2, back3 = NotConnected(), back4 = NotConnected(), back5 = NotConnected(),
    back6 = NotConnected(), screen = w1.S, purpose = "PT-101 LOX tank pressure")
p5 = D38999("P5", style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_A, backshell = M85049_69_09N,
    face1 = tt101.p, face2 = tt101.n, shell = tt101_shell,
    back1 = w2.c1, back2 = w2.c2, back3 = NotConnected(), back4 = NotConnected(), back5 = NotConnected(),
    back6 = NotConnected(), screen = w2.S, purpose = "TT-101 LOX tank temperature")
p6 = D38999("P6", style = PLUG, arrangement = A_9_98, contacts = SOCKETS, key = KEY_B,
    faceA = fv101.out, faceB = fv101.ret, backA = w3, backB = w4, backC = NotConnected(),
    purpose = "FV-101 LOX fill valve")
p7 = D38999("P7", style = PLUG, arrangement = A_9_98, contacts = SOCKETS, key = KEY_B,
    faceA = vv102.out, faceB = vv102.ret, backA = w5, backB = w6, backC = NotConnected(),
    purpose = "VV-102 LOX vent valve")
# The two valve returns enter side B of the splice, the one to the avionics
# leaves side A.
sp1 = M81824_1_1_Y("SP1", b = w4, c = w6, a = w7, purpose = "LOX valve returns")

# --- LCH4 tank ---------------------------------------------------------------------
p8 = D38999("P8", style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_N, backshell = M85049_69_09N,
    face1 = pt201.p, face2 = pt201.n, shell = pt201_shell,
    back1 = w11.c1, back2 = w11.c2, back3 = NotConnected(), back4 = NotConnected(), back5 = NotConnected(),
    back6 = NotConnected(), screen = w11.S, purpose = "PT-201 LCH4 tank pressure")
p9 = D38999("P9", style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_A, backshell = M85049_69_09N,
    face1 = tt201.p, face2 = tt201.n, shell = tt201_shell,
    back1 = w12.c1, back2 = w12.c2, back3 = NotConnected(), back4 = NotConnected(), back5 = NotConnected(),
    back6 = NotConnected(), screen = w12.S, purpose = "TT-201 LCH4 tank temperature")
p10 = D38999("P10", style = PLUG, arrangement = A_9_98, contacts = SOCKETS, key = KEY_B,
    faceA = fv201.out, faceB = fv201.ret, backA = w13, backB = w14, backC = NotConnected(),
    purpose = "FV-201 LCH4 fill valve")
p11 = D38999("P11", style = PLUG, arrangement = A_9_98, contacts = SOCKETS, key = KEY_B,
    faceA = vv202.out, faceB = vv202.ret, backA = w15, backB = w16, backC = NotConnected(),
    purpose = "VV-202 LCH4 vent valve")
sp2 = M81824_1_1_Y("SP2", b = w14, c = w16, a = w17, purpose = "LCH4 valve returns")

# --- Avionics box ------------------------------------------------------------------
# Each receptacle is keyed apart, so no plug fits the wrong one.
p1 = D38999("P1", style = PLUG, arrangement = A_13_98, contacts = SOCKETS, key = KEY_N,
    faceA = lox.p_p, faceB = lox.p_n, faceC = lox.t_p, faceD = lox.t_n, faceE = lox.fill_out,
    faceF = lox.vent_out, faceG = lox.valve_ret,
    backA = w1.c1, backB = w1.c2, backC = w2.c1, backD = w2.c2, backE = w3, backF = w5, backG = w7,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "avionics J1, LOX tank")
p2 = D38999("P2", style = PLUG, arrangement = A_13_98, contacts = SOCKETS, key = KEY_A,
    faceA = ch4.p_p, faceB = ch4.p_n, faceC = ch4.t_p, faceD = ch4.t_n, faceE = ch4.fill_out,
    faceF = ch4.vent_out, faceG = ch4.valve_ret,
    backA = w11.c1, backB = w11.c2, backC = w12.c1, backD = w12.c2, backE = w13, backF = w15, backG = w17,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "avionics J2, LCH4 tank")
p3 = D38999("P3", style = PLUG, arrangement = A_13_98, contacts = SOCKETS, key = KEY_B,
    faceA = power.bus_p, faceB = power.bus_n, faceC = power.coil_out, faceD = power.coil_ret,
    faceE = power.data_a, faceF = power.data_b, faceG = power.data_screen,
    backA = w21, backB = w22, backC = w25, backD = w26, backE = w27.c1, backF = w27.c2, backG = w27.S,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "avionics J3, power and data")

# --- Battery box -------------------------------------------------------------------
p12 = D38999("P12", style = PLUG, arrangement = A_15_97, contacts = SOCKETS, key = KEY_N,
    faceD = battery.bus_p, faceE = battery.bus_n, faceL = battery.charge_p, faceM = battery.charge_n,
    faceA = battery.coil_out, faceB = battery.coil_ret,
    backD = w21, backE = w22, backL = w23, backM = w24, backA = w25, backB = w26,
    backC = NotConnected(), backF = NotConnected(), backG = NotConnected(), backH = NotConnected(),
    backJ = NotConnected(), backK = NotConnected(), purpose = "battery box J1")

# --- Umbilical plate ----------------------------------------------------------------
# A jam nut receptacle with pins: the umbilical's plug brings the sockets,
# since the station's side is the live one. The present loop is a jumper
# between E and F.
j_umb = D38999("J-UMB", style = JAM_NUT, arrangement = A_15_97, contacts = PINS, key = KEY_N,
    faceC = umbilical.charge_p, faceG = umbilical.charge_n, faceA = umbilical.data_a, faceB = umbilical.data_b,
    faceE = umbilical.present_feed, faceF = umbilical.present_sig,
    backC = w23, backG = w24, backA = w27.c1, backB = w27.c2, backE = w28, backF = w28,
    backD = NotConnected(), backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(),
    backL = NotConnected(), backM = NotConnected(), purpose = "umbilical plate, charge and data")
# The RS-485 screen meets its ground lead at the plate.
sp3 = M81824_1_1("SP3", a = w27.S, b = structure, purpose = "RS-485 screen to its ground lead")
