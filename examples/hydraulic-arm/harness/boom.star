"""Boom harness W-BH1: from the boom bracket's receptacle to the stick
cylinder's measuring system and PT-21.

A D38999 jam nut receptacle with pins, J3, in the bracket on the boom; the
machine harness's P3 plugs in there. It is the boom's own harness: with the
boom unpinned from J1 and P3 unplugged, the boom, C-2 and this harness come
off as one. Each screen arrives through its own contact and is cut back at
the device.

    J3 ── B1 ─┬─ C-2 measuring system, ZT-2
              └─ PT-21
"""
load("@hardware/d38999.star", "D38999", "JAM_NUT", "PINS", "KEY_N", "A_13_35")
load("@hardware/milspec.star", "M27500_22SB2T23")
load("@hardware/rexroth.star", "R900072231")
load("@hardware/lumberg.star", "RKC_4_9")
load("@hardware/interfaces.star", "Loop420")
load("@pf/harness.star", "Breakout", "Labels", "Section")
load("@hardware/markers.star", "TMS_SCE_1_4", "TMS_SCE_1_8")
load("//lib/interfaces.star", "Boom", "MeasuringAtDevice")

boom = io(Boom)
zt2 = io(MeasuringAtDevice)
pt21 = io(Loop420)

Presentation(kind = "boom harness", lens = ELECTRICAL)

# End a at J3, end b at the device.
w1 = M27500_22SB2T23("W1")
w2 = M27500_22SB2T23("W2")
w3 = M27500_22SB2T23("W3")

j3 = D38999("J3", style = JAM_NUT, arrangement = A_13_35, contacts = PINS, key = KEY_N,
    face1 = boom.zt2_supply, face2 = boom.zt2_zero, face3 = boom.zt2_signal, face4 = boom.zt2_ground,
    face5 = boom.zt2_screen_a, face6 = boom.zt2_screen_b, face7 = boom.pt21_p, face8 = boom.pt21_n,
    face9 = boom.pt21_screen,
    back1 = w1.a1, back2 = w1.a2, back3 = w2.a1, back4 = w2.a2, back5 = w1.aS, back6 = w2.aS,
    back7 = w3.a1, back8 = w3.a2, back9 = w3.aS,
    back10 = NotConnected(), back11 = NotConnected(), back12 = NotConnected(), back13 = NotConnected(),
    back14 = NotConnected(), back15 = NotConnected(), back16 = NotConnected(), back17 = NotConnected(),
    back18 = NotConnected(), back19 = NotConnected(), back20 = NotConnected(), back21 = NotConnected(),
    back22 = NotConnected(), purpose = "boom bracket")

# C-2's measuring system: 5 and 6 its supply, 1 its signal, 2 the signal
# ground; 3 and 4 take nothing.
p_zt2 = R900072231("P-ZT2", face5 = zt2.supply, face6 = zt2.zero, face1 = zt2.signal, face2 = zt2.ground,
    back5 = w1.b1, back6 = w1.b2, back1 = w2.b1, back2 = w2.b2,
    back3 = NotConnected(), back4 = NotConnected(), purpose = "C-2 measuring system, ZT-2")
p_pt21 = RKC_4_9("P-PT21", face1 = pt21.p, face3 = pt21.n, back1 = w3.b1, back3 = w3.b2,
    back2 = NotConnected(), back4 = NotConnected(), purpose = "PT-21")
NotConnected(w1.bS)
NotConnected(w2.bS)
NotConnected(w3.bS)

Labels(conductor = TMS_SCE_1_8, cable = TMS_SCE_1_4)

b1 = Breakout("B1")
Section(j3, b1, mm(400))
Section(b1, p_zt2, mm(300))
Section(b1, p_pt21, mm(900))

Harness(name = "W-BH1")
