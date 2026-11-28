"""Trunk W-T1: the cabinet's two wall receptacles to the machine's bulkhead.

Four D38999 straight plugs with sockets: P10 and P11 at the cabinet, mating
J10 and J11 on its bottom; P1 and P2 at the pedestal's bulkhead, mating
the machine harness's jam nut receptacles J1 and J2. Each pair is keyed as
the receptacles it mates, A for the valves, N for the sensors, so no plug
fits the other's receptacle. Shrink boot adapters close each backshell.

The valves' supply, 0 V and housing earth run on M22759/16 20 AWG wire, red,
blue and green; each command on an M27500 screened 20 AWG pair, in size 20
contacts. The sensors run on M27500 screened 22 AWG pairs and a triple, in
22D contacts. No backshell here terminates a screen, so every screen is
carried through a contact of its own at each plug, through the bulkhead,
to the cabinet's PE strip at one end and cut back at the device at the
other: earthed at one end, at the cabinet, as Rexroth asks for the valves'
cable, and unbroken at every connector on the way.

    CAB-1 J10 ── P10 ─┐                     ┌─ P1 ── bulkhead J1
    CAB-1 J11 ── P11 ─┴─ B1 ──── 7.5 m ─── B2 ─┴─ P2 ── bulkhead J2
"""
load("@hardware/d38999.star", "D38999", "PLUG", "SOCKETS", "KEY_A", "KEY_N", "A_15_19", "A_15_35", "M85049_69_15N")
load("@hardware/milspec.star", "M22759_16_20_2", "M22759_16_20_5", "M22759_16_20_6", "M27500_20SB2T23",
    "M27500_22SB2T23", "M27500_22SB3T23")
load("@pf/harness.star", "Breakout", "Labels", "Section")
load("@hardware/sleeving.star", "PTN0_50")
load("@hardware/markers.star", "TMS_SCE_1_4", "TMS_SCE_1_8")
load("//lib/interfaces.star", "Sensors", "Valves")

cabinet_valves = io(Valves)
cabinet_sensors = io(Sensors)
machine_valves = io(Valves)
machine_sensors = io(Sensors)

Presentation(kind = "trunk harness", lens = ELECTRICAL)

# --- The conductors and cables -----------------------------------------------------------
# End a is at the cabinet, end b at the bulkhead.
w1 = M22759_16_20_2("W1")
w2 = M22759_16_20_6("W2")
w3 = M27500_20SB2T23("W3")
w4 = M22759_16_20_5("W4")
w5 = M22759_16_20_2("W5")
w6 = M22759_16_20_6("W6")
w7 = M27500_20SB2T23("W7")
w8 = M22759_16_20_5("W8")
# ZT-1 and ZT-2: a pair for the supply, a pair for the signal and its ground.
w11 = M27500_22SB2T23("W11")
w12 = M27500_22SB2T23("W12")
w13 = M27500_22SB2T23("W13")
w14 = M27500_22SB2T23("W14")
w15 = M27500_22SB3T23("W15")
w16 = M27500_22SB2T23("W16")
w17 = M27500_22SB2T23("W17")
w18 = M27500_22SB2T23("W18")
w19 = M27500_22SB2T23("W19")

# --- Cabinet end ---------------------------------------------------------------------
p10 = D38999("P10", style = PLUG, arrangement = A_15_19, contacts = SOCKETS, key = KEY_A,
    backshell = M85049_69_15N,
    faceA = cabinet_valves.yv1_supply, faceB = cabinet_valves.yv1_zero, faceC = cabinet_valves.yv1_cmd_p, faceD = cabinet_valves.yv1_cmd_n,
    faceE = cabinet_valves.yv1_screen, faceF = cabinet_valves.yv1_pe,
    faceG = cabinet_valves.yv2_supply, faceH = cabinet_valves.yv2_zero, faceJ = cabinet_valves.yv2_cmd_p, faceK = cabinet_valves.yv2_cmd_n,
    faceL = cabinet_valves.yv2_screen, faceM = cabinet_valves.yv2_pe,
    backA = w1, backB = w2, backC = w3.a1, backD = w3.a2, backE = w3.aS, backF = w4,
    backG = w5, backH = w6, backJ = w7.a1, backK = w7.a2, backL = w7.aS, backM = w8,
    backN = NotConnected(), backP = NotConnected(), backR = NotConnected(), backS = NotConnected(),
    backT = NotConnected(), backU = NotConnected(), backV = NotConnected(), purpose = "to CAB-1 J10, valves")
p11 = D38999("P11", style = PLUG, arrangement = A_15_35, contacts = SOCKETS, key = KEY_N,
    backshell = M85049_69_15N,
    face1 = cabinet_sensors.zt1_supply, face2 = cabinet_sensors.zt1_zero, face3 = cabinet_sensors.zt1_signal, face4 = cabinet_sensors.zt1_ground,
    face5 = cabinet_sensors.zt1_screen_a, face6 = cabinet_sensors.zt1_screen_b,
    face7 = cabinet_sensors.zt2_supply, face8 = cabinet_sensors.zt2_zero, face9 = cabinet_sensors.zt2_signal, face10 = cabinet_sensors.zt2_ground,
    face11 = cabinet_sensors.zt2_screen_a, face12 = cabinet_sensors.zt2_screen_b,
    face13 = cabinet_sensors.zt3_supply, face14 = cabinet_sensors.zt3_zero, face15 = cabinet_sensors.zt3_signal, face16 = cabinet_sensors.zt3_screen,
    face17 = cabinet_sensors.pt1_p, face18 = cabinet_sensors.pt1_n, face19 = cabinet_sensors.pt1_screen,
    face20 = cabinet_sensors.pt11_p, face21 = cabinet_sensors.pt11_n, face22 = cabinet_sensors.pt11_screen,
    face23 = cabinet_sensors.pt21_p, face24 = cabinet_sensors.pt21_n, face25 = cabinet_sensors.pt21_screen,
    face26 = cabinet_sensors.f1_feed, face27 = cabinet_sensors.f1_sig, face28 = cabinet_sensors.f1_screen,
    back1 = w11.a1, back2 = w11.a2, back3 = w12.a1, back4 = w12.a2, back5 = w11.aS, back6 = w12.aS,
    back7 = w13.a1, back8 = w13.a2, back9 = w14.a1, back10 = w14.a2, back11 = w13.aS, back12 = w14.aS,
    back13 = w15.a1, back14 = w15.a2, back15 = w15.a3, back16 = w15.aS,
    back17 = w16.a1, back18 = w16.a2, back19 = w16.aS,
    back20 = w17.a1, back21 = w17.a2, back22 = w17.aS,
    back23 = w18.a1, back24 = w18.a2, back25 = w18.aS,
    back26 = w19.a1, back27 = w19.a2, back28 = w19.aS,
    back29 = NotConnected(), back30 = NotConnected(), back31 = NotConnected(), back32 = NotConnected(),
    back33 = NotConnected(), back34 = NotConnected(), back35 = NotConnected(), back36 = NotConnected(),
    back37 = NotConnected(), purpose = "to CAB-1 J11, sensors")

# --- Bulkhead end --------------------------------------------------------------------
p1 = D38999("P1", style = PLUG, arrangement = A_15_19, contacts = SOCKETS, key = KEY_A,
    backshell = M85049_69_15N,
    faceA = machine_valves.yv1_supply, faceB = machine_valves.yv1_zero, faceC = machine_valves.yv1_cmd_p, faceD = machine_valves.yv1_cmd_n,
    faceE = machine_valves.yv1_screen, faceF = machine_valves.yv1_pe,
    faceG = machine_valves.yv2_supply, faceH = machine_valves.yv2_zero, faceJ = machine_valves.yv2_cmd_p, faceK = machine_valves.yv2_cmd_n,
    faceL = machine_valves.yv2_screen, faceM = machine_valves.yv2_pe,
    backA = w1, backB = w2, backC = w3.b1, backD = w3.b2, backE = w3.bS, backF = w4,
    backG = w5, backH = w6, backJ = w7.b1, backK = w7.b2, backL = w7.bS, backM = w8,
    backN = NotConnected(), backP = NotConnected(), backR = NotConnected(), backS = NotConnected(),
    backT = NotConnected(), backU = NotConnected(), backV = NotConnected(), purpose = "to the bulkhead's J1, valves")
p2 = D38999("P2", style = PLUG, arrangement = A_15_35, contacts = SOCKETS, key = KEY_N,
    backshell = M85049_69_15N,
    face1 = machine_sensors.zt1_supply, face2 = machine_sensors.zt1_zero, face3 = machine_sensors.zt1_signal, face4 = machine_sensors.zt1_ground,
    face5 = machine_sensors.zt1_screen_a, face6 = machine_sensors.zt1_screen_b,
    face7 = machine_sensors.zt2_supply, face8 = machine_sensors.zt2_zero, face9 = machine_sensors.zt2_signal, face10 = machine_sensors.zt2_ground,
    face11 = machine_sensors.zt2_screen_a, face12 = machine_sensors.zt2_screen_b,
    face13 = machine_sensors.zt3_supply, face14 = machine_sensors.zt3_zero, face15 = machine_sensors.zt3_signal, face16 = machine_sensors.zt3_screen,
    face17 = machine_sensors.pt1_p, face18 = machine_sensors.pt1_n, face19 = machine_sensors.pt1_screen,
    face20 = machine_sensors.pt11_p, face21 = machine_sensors.pt11_n, face22 = machine_sensors.pt11_screen,
    face23 = machine_sensors.pt21_p, face24 = machine_sensors.pt21_n, face25 = machine_sensors.pt21_screen,
    face26 = machine_sensors.f1_feed, face27 = machine_sensors.f1_sig, face28 = machine_sensors.f1_screen,
    back1 = w11.b1, back2 = w11.b2, back3 = w12.b1, back4 = w12.b2, back5 = w11.bS, back6 = w12.bS,
    back7 = w13.b1, back8 = w13.b2, back9 = w14.b1, back10 = w14.b2, back11 = w13.bS, back12 = w14.bS,
    back13 = w15.b1, back14 = w15.b2, back15 = w15.b3, back16 = w15.bS,
    back17 = w16.b1, back18 = w16.b2, back19 = w16.bS,
    back20 = w17.b1, back21 = w17.b2, back22 = w17.bS,
    back23 = w18.b1, back24 = w18.b2, back25 = w18.bS,
    back26 = w19.b1, back27 = w19.b2, back28 = w19.bS,
    back29 = NotConnected(), back30 = NotConnected(), back31 = NotConnected(), back32 = NotConnected(),
    back33 = NotConnected(), back34 = NotConnected(), back35 = NotConnected(), back36 = NotConnected(),
    back37 = NotConnected(), purpose = "to the bulkhead's J2, sensors")

# --- Labels: on every conductor end at a connector, and on every cable end;
# their texts come from the designators.
Labels(conductor = TMS_SCE_1_8, cable = TMS_SCE_1_4)

# --- Where it runs: the plugs of each end together, and 7.5 m between them in
# a sleeve, along the floor duct from the cabinet to the pedestal.
b1 = Breakout("B1")
b2 = Breakout("B2")
Section(p10, b1, mm(250))
Section(p11, b1, mm(250))
Section(b1, b2, mm(7500), cover = PTN0_50)
Section(b2, p1, mm(250))
Section(b2, p2, mm(250))

Harness(name = "W-T1")
