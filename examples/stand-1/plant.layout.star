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
TwoCore05("W101", length = mm(2500), a1 = tt.p, a2 = tt.n, b1 = jb.temperature.p, b2 = jb.temperature.n)
TwoCore05("W102", length = mm(2000), a1 = pt.p, a2 = pt.n, b1 = jb.pressure.p, b2 = jb.pressure.n)
TwoCore05("W103", length = mm(2000), a1 = fv.A1, a2 = fv.A2, b1 = jb.fill.out, b2 = jb.fill.ret)
TwoCore05("W104", length = mm(3000), a1 = vv.A1, a2 = vv.A2, b1 = jb.vent.out, b2 = jb.vent.ret)

# The harness's leads, each on its own terminal of side a.
land(harness.jb, jb.field)

Frame("FRAME")
System(name = "STAND-1")
