"""How RELAY-STAND is built: each field part on its own two-conductor
cable to point 1 of its blocks on the cabinet's field strips."""
load("@hardware/cables.star", "TwoCore05")

def cables(i, at):
    TwoCore05("W2%d" % (i + 1), length = mm(6000 + 1500 * i), a1 = at["zs"].a, a2 = at["zs"].b,
        b1 = cab.switches[i][0].p1, b2 = cab.switches[i][1].p1)
    TwoCore05("W3%d" % (i + 1), length = mm(5000 + 1500 * i), a1 = at["fv"].A1, a2 = at["fv"].A2,
        b1 = cab.valves[i][0].p1, b2 = cab.valves[i][1].p1)

stated = [cables(i, at) for i, at in enumerate(fields)]
System(name = "RELAY-STAND")
