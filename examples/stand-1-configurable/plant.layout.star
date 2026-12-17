"""How STAND-1 is built: the tubes between the process parts, a field cable
from each field part into side b of JB-1's strip, and the harness's leads
on side a, each on the terminal its field is allocated."""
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

probe_cables = [TwoCore05("W101" if i == 0 else "W%d" % (104 + i), length = mm(2500),
    a1 = probes[i]["1"], a2 = probes[i]["2"], b1 = jb.rtd[i].p, b2 = jb.rtd[i].n)
    for i in range(n_probes)]
w102 = TwoCore05("W102", length = mm(2000), a1 = pt["1"], a2 = pt["2"], b1 = jb.loop.p, b2 = jb.loop.n)
w103 = TwoCore05("W103", length = mm(2000), a1 = fv.A1, a2 = fv.A2, b1 = jb.do[0].out, b2 = jb.do[0].ret)
w104 = TwoCore05("W104", length = mm(3000), a1 = vv.A1, a2 = vv.A2, b1 = jb.do[1].out, b2 = jb.do[1].ret)

land(harness.jb, jb.field)

Frame("FRAME")
System(name = "STAND-1")
