"""How STAND-1 is built: the tubes between the process parts, the four
field cables into JB-1's strip, and where the harness's leads land."""
load("@hardware/cables.star", "TwoCore05")
load("@hardware/mechanical.star", "Frame")
load("@hardware/process.star", "Tube")

# Each line's tube, its length and its rating.
Tube("L-001", gn2.port, hv.a, length = mm(1500), pn = bar(250))
Tube("L-002", hv.b, reg.inlet, length = mm(400), pn = bar(250))
Tube("L-003", reg.outlet, fv.a, length = mm(600), pn = bar(40))
Tube("L-004", fv.b, tank.N1, length = mm(800), pn = bar(40))
Tube("L-005", tank.N4, vv.a, length = mm(500), pn = bar(40))
Tube("L-006", vv.b, vent.port, length = mm(3000), pn = bar(40), dn = DN(10))

# Every short cable from its field part to side b of JB-1's strip.
TwoCore05("W101", length = mm(2500), a1 = tt.p, a2 = tt.n, b1 = jb.x2.t7.b, b2 = jb.x2.t8.b)
TwoCore05("W102", length = mm(2000), a1 = pt.p, a2 = pt.n, b1 = jb.x2.t1.b, b2 = jb.x2.t2.b)
TwoCore05("W103", length = mm(2000), a1 = fv.A1, a2 = fv.A2, b1 = jb.x2.t3.b, b2 = jb.x2.t4.b)
TwoCore05("W104", length = mm(3000), a1 = vv.A1, a2 = vv.A2, b1 = jb.x2.t5.b, b2 = jb.x2.t6.b)

# The harness's leads, each on its own terminal of side a.
land(harness.w1.b1, jb.x2.t1.a)
land(harness.w1.b2, jb.x2.t2.a)
land(harness.w1.b3, jb.x2.t3.a)
land(harness.w1.b4, jb.x2.t4.a)
land(harness.w1.b5, jb.x2.t5.a)
land(harness.w1.b6, jb.x2.t6.a)
land(harness.w1.b7, jb.x2.t7.a)
land(harness.w1.b8, jb.x2.t8.a)

Frame("FRAME")
System(name = "STAND-1")
