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

def terminal(field):
    """The terminal of JB-1's strip a field is allocated."""
    return jb.X2.used[assigned[field]]

# A field cable from each part, conductor 1 on the first circuit.
def cable(name, length, a1, a2, first, second):
    return TwoCore05(name, length = length, a1 = a1, a2 = a2,
        b1 = terminal(first).b, b2 = terminal(second).b)

probe_cables = [cable("W101" if i == 0 else "W%d" % (104 + i), mm(2500),
    probes[i]["1"], probes[i]["2"], "rtd%d_p" % (i + 1), "rtd%d_n" % (i + 1))
    for i in range(n_probes)]
w102 = cable("W102", mm(2000), pt["1"], pt["2"], "loop_p", "loop_n")
w103 = cable("W103", mm(2000), fv.A1, fv.A2, "fill_out", "fill_ret")
w104 = cable("W104", mm(3000), vv.A1, vv.A2, "vent_out", "vent_ret")

# Each of the harness's leads on side a of its field's terminal.
landed = [land(harness.w1.b[number], terminal(field).a) for field, number in assigned.items()]

Frame("FRAME")
System(name = "STAND-1")
