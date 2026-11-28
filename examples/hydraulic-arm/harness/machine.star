"""Machine harness W-MH1: from the bulkhead on the pedestal to every device
on the power unit and the arm.

The bulkhead's two D38999 jam nut receptacles with pins, J1 for the valves
and J2 for the sensors, are where the trunk plugs in; they are this
harness's and sit in the pedestal's bulkhead plate. From their backs a
branch runs to each device and ends in the device's own mating connector:
Rexroth's R900021267 on each valve, its R900072231 on C-1's measuring
system, a Lumberg RKC M12 on ZT-3 and on each pressure transmitter, a
Hirschmann GDM form A socket on the filter's clogging switch. The stick's
circuits leave through a D38999 plug, P3, to the boom's own harness, so the
boom comes off the machine with its cylinder and harness by unplugging one
connector at its bracket.

Each screen arrives through its own contact at J1 or J2 and is cut back at
the device, earthed only at the cabinet; P3 carries the stick's screens on
to the boom harness. A device connector's spare contacts take nothing.

What is not right yet: the M27500 cables are 3 to 4 mm across and the
device connectors' glands seal from 6 mm (RKC PG9 6 to 8, GDM PG11 6 to 9,
R900021267 6.5 to 11 mm), so each branch's end needs a sleeve built up to
the gland, which no library part states.

    bulkhead J1 ── B1 ─┬─ YV-1, YV-2                     (power unit)
    bulkhead J2 ───────┴─ B2 ─┬─ PT-1, F-1               (power unit)
                              └─ B3 ─┬─ C-1, PT-11, ZT-3  (pedestal)
                                     └─ P3 to the boom harness
"""
load("@hardware/d38999.star", "D38999", "JAM_NUT", "PLUG", "PINS", "SOCKETS", "KEY_A", "KEY_N",
     "A_13_35", "A_15_19", "A_15_35", "M85049_69_13N")
load("@hardware/milspec.star", "M22759_16_20_2", "M22759_16_20_5", "M22759_16_20_6", "M27500_20SB2T23",
    "M27500_22SB2T23", "M27500_22SB3T23")
load("@hardware/rexroth.star", "R900021267", "R900072231")
load("@hardware/lumberg.star", "RKC_4_9", "RKC_5_9")
load("@hardware/hirschmann.star", "GDM_3011_J")
load("@hardware/interfaces.star", "DigitalIn24V", "Loop420", "Sensor420")
load("@pf/harness.star", "Breakout", "Labels", "Section")
load("@hardware/sleeving.star", "PTN0_25", "PTN0_50")
load("@hardware/markers.star", "TMS_SCE_1_4", "TMS_SCE_1_8")
load("//lib/interfaces.star", "Boom", "MeasuringAtDevice", "Sensors", "ValveAtDevice", "Valves")

valves = io(Valves)
sensors = io(Sensors)
boom = io(Boom)
yv1 = io(ValveAtDevice)
yv2 = io(ValveAtDevice)
zt1 = io(MeasuringAtDevice)
zt3 = io(Sensor420)
pt1 = io(Loop420)
pt11 = io(Loop420)
f1 = io(DigitalIn24V)

Presentation(kind = "machine harness", lens = ELECTRICAL)

# --- The conductors and cables -----------------------------------------------------------
# End a is at the bulkhead, end b at the device or at P3.
w1 = M22759_16_20_2("W1")
w2 = M22759_16_20_6("W2")
w3 = M27500_20SB2T23("W3")
w4 = M22759_16_20_5("W4")
w5 = M22759_16_20_2("W5")
w6 = M22759_16_20_6("W6")
w7 = M27500_20SB2T23("W7")
w8 = M22759_16_20_5("W8")
w11 = M27500_22SB2T23("W11")
w12 = M27500_22SB2T23("W12")
w13 = M27500_22SB2T23("W13")
w14 = M27500_22SB2T23("W14")
w15 = M27500_22SB3T23("W15")
w16 = M27500_22SB2T23("W16")
w17 = M27500_22SB2T23("W17")
w18 = M27500_22SB2T23("W18")
w19 = M27500_22SB2T23("W19")

# --- The bulkhead -------------------------------------------------------------------------
# Jam nut receptacles with pins: the trunk's plugs bring the sockets, keyed
# as the cabinet's receptacles are.
j1 = D38999("J1", style = JAM_NUT, arrangement = A_15_19, contacts = PINS, key = KEY_A,
    faceA = valves.yv1_supply, faceB = valves.yv1_zero, faceC = valves.yv1_cmd_p, faceD = valves.yv1_cmd_n,
    faceE = valves.yv1_screen, faceF = valves.yv1_pe,
    faceG = valves.yv2_supply, faceH = valves.yv2_zero, faceJ = valves.yv2_cmd_p, faceK = valves.yv2_cmd_n,
    faceL = valves.yv2_screen, faceM = valves.yv2_pe,
    backA = w1, backB = w2, backC = w3.a1, backD = w3.a2, backE = w3.aS, backF = w4,
    backG = w5, backH = w6, backJ = w7.a1, backK = w7.a2, backL = w7.aS, backM = w8,
    backN = NotConnected(), backP = NotConnected(), backR = NotConnected(), backS = NotConnected(),
    backT = NotConnected(), backU = NotConnected(), backV = NotConnected(), purpose = "bulkhead, valves")
j2 = D38999("J2", style = JAM_NUT, arrangement = A_15_35, contacts = PINS, key = KEY_N,
    face1 = sensors.zt1_supply, face2 = sensors.zt1_zero, face3 = sensors.zt1_signal, face4 = sensors.zt1_ground,
    face5 = sensors.zt1_screen_a, face6 = sensors.zt1_screen_b,
    face7 = sensors.zt2_supply, face8 = sensors.zt2_zero, face9 = sensors.zt2_signal, face10 = sensors.zt2_ground,
    face11 = sensors.zt2_screen_a, face12 = sensors.zt2_screen_b,
    face13 = sensors.zt3_supply, face14 = sensors.zt3_zero, face15 = sensors.zt3_signal, face16 = sensors.zt3_screen,
    face17 = sensors.pt1_p, face18 = sensors.pt1_n, face19 = sensors.pt1_screen,
    face20 = sensors.pt11_p, face21 = sensors.pt11_n, face22 = sensors.pt11_screen,
    face23 = sensors.pt21_p, face24 = sensors.pt21_n, face25 = sensors.pt21_screen,
    face26 = sensors.f1_feed, face27 = sensors.f1_sig, face28 = sensors.f1_screen,
    back1 = w11.a1, back2 = w11.a2, back3 = w12.a1, back4 = w12.a2, back5 = w11.aS, back6 = w12.aS,
    back7 = w13.a1, back8 = w13.a2, back9 = w14.a1, back10 = w14.a2, back11 = w13.aS, back12 = w14.aS,
    back13 = w15.a1, back14 = w15.a2, back15 = w15.a3, back16 = w15.aS,
    back17 = w16.a1, back18 = w16.a2, back19 = w16.aS,
    back20 = w17.a1, back21 = w17.a2, back22 = w17.aS,
    back23 = w18.a1, back24 = w18.a2, back25 = w18.aS,
    back26 = w19.a1, back27 = w19.a2, back28 = w19.aS,
    back29 = NotConnected(), back30 = NotConnected(), back31 = NotConnected(), back32 = NotConnected(),
    back33 = NotConnected(), back34 = NotConnected(), back35 = NotConnected(), back36 = NotConnected(),
    back37 = NotConnected(), purpose = "bulkhead, sensors")

# --- The valves ----------------------------------------------------------------------------
# A and B the supply, D and E the command, PE the housing; the actual value
# on F and C is not read, so they take nothing.
p_yv1 = R900021267("P-YV1", faceA = yv1.supply, faceB = yv1.zero, faceD = yv1.cmd_p, faceE = yv1.cmd_n,
    facePE = yv1.pe, backA = w1, backB = w2, backD = w3.b1, backE = w3.b2, backPE = w4,
    backC = NotConnected(), backF = NotConnected(), purpose = "YV-1")
p_yv2 = R900021267("P-YV2", faceA = yv2.supply, faceB = yv2.zero, faceD = yv2.cmd_p, faceE = yv2.cmd_n,
    facePE = yv2.pe, backA = w5, backB = w6, backD = w7.b1, backE = w7.b2, backPE = w8,
    backC = NotConnected(), backF = NotConnected(), purpose = "YV-2")
NotConnected(w3.bS)
NotConnected(w7.bS)

# --- The power unit's sensors -----------------------------------------------------------------
p_pt1 = RKC_4_9("P-PT1", face1 = pt1.p, face3 = pt1.n, back1 = w16.b1, back3 = w16.b2,
    back2 = NotConnected(), back4 = NotConnected(), purpose = "PT-1")
p_f1 = GDM_3011_J("P-F1", face1 = f1.feed, face3 = f1.sig, back1 = w19.b1, back3 = w19.b2,
    back2 = NotConnected(), backPE = NotConnected(), purpose = "F-1 clogging switch")
NotConnected(w16.bS)
NotConnected(w19.bS)

# --- The pedestal's sensors ----------------------------------------------------------------------
# C-1's measuring system: 5 and 6 its supply, 1 its signal, 2 the signal
# ground; 3 and 4 take nothing.
p_zt1 = R900072231("P-ZT1", face5 = zt1.supply, face6 = zt1.zero, face1 = zt1.signal, face2 = zt1.ground,
    back5 = w11.b1, back6 = w11.b2, back1 = w12.b1, back2 = w12.b2,
    back3 = NotConnected(), back4 = NotConnected(), purpose = "C-1 measuring system, ZT-1")
# ZT-3: 1 supply, 3 its 0 V, 2 the current; 4, the voltage output, is not
# read, and 5, teach, stays free as Turck asks.
p_zt3 = RKC_5_9("P-ZT3", face1 = zt3.supply, face3 = zt3.zero, face2 = zt3.signal,
    back1 = w15.b1, back3 = w15.b2, back2 = w15.b3, back4 = NotConnected(), back5 = NotConnected(), purpose = "ZT-3")
p_pt11 = RKC_4_9("P-PT11", face1 = pt11.p, face3 = pt11.n, back1 = w17.b1, back3 = w17.b2,
    back2 = NotConnected(), back4 = NotConnected(), purpose = "PT-11")
NotConnected(w11.bS)
NotConnected(w12.bS)
NotConnected(w15.bS)
NotConnected(w17.bS)

# --- To the boom harness ------------------------------------------------------------------------
# A plug with sockets, mating the boom bracket's receptacle J3; the stick's
# screens carried on through 5, 6 and 9.
p3 = D38999("P3", style = PLUG, arrangement = A_13_35, contacts = SOCKETS, key = KEY_N, backshell = M85049_69_13N,
    face1 = boom.zt2_supply, face2 = boom.zt2_zero, face3 = boom.zt2_signal, face4 = boom.zt2_ground,
    face5 = boom.zt2_screen_a, face6 = boom.zt2_screen_b, face7 = boom.pt21_p, face8 = boom.pt21_n,
    face9 = boom.pt21_screen,
    back1 = w13.b1, back2 = w13.b2, back3 = w14.b1, back4 = w14.b2, back5 = w13.bS, back6 = w14.bS,
    back7 = w18.b1, back8 = w18.b2, back9 = w18.bS,
    back10 = NotConnected(), back11 = NotConnected(), back12 = NotConnected(), back13 = NotConnected(),
    back14 = NotConnected(), back15 = NotConnected(), back16 = NotConnected(), back17 = NotConnected(),
    back18 = NotConnected(), back19 = NotConnected(), back20 = NotConnected(), back21 = NotConnected(),
    back22 = NotConnected(), purpose = "to the boom harness's J3")

# --- Labels: on every conductor end at a connector, and on every cable end.
Labels(conductor = TMS_SCE_1_8, cable = TMS_SCE_1_4)

# --- Where it runs -----------------------------------------------------------------------------
# From the bulkhead along the base frame to the power unit, and up the
# pedestal to C-1's barrel, J1 and the boom's bracket.
b1 = Breakout("B1")
b2 = Breakout("B2")
b3 = Breakout("B3")
Section(j1, b1, mm(150))
Section(j2, b1, mm(150))
Section(b1, b2, mm(900), cover = PTN0_50)
Section(b2, p_yv1, mm(600))
Section(b2, p_yv2, mm(700))
Section(b2, p_pt1, mm(500))
Section(b2, p_f1, mm(900))
Section(b1, b3, mm(400), cover = PTN0_25)
Section(b3, p_zt1, mm(500))
Section(b3, p_pt11, mm(700))
Section(b3, p_zt3, mm(1200))
Section(b3, p3, mm(1800))

Harness(name = "W-MH1")
