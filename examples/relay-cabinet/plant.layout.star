"""How RELAY-STAND is built: each field part on its own two-conductor
cable to point 1 of its blocks on the cabinet's field strips."""
load("@hardware/cables.star", "TwoCore05")

def cables(i, at):
    switch = getattr(cab, "in%d" % (i + 1))
    valve = getattr(cab, "out%d" % (i + 1))
    TwoCore05("W2%d" % (i + 1), length = mm(6000 + 1500 * i), a1 = at["zs"].a, a2 = at["zs"].b,
        b1 = switch.feed, b2 = switch.sig)
    TwoCore05("W3%d" % (i + 1), length = mm(5000 + 1500 * i), a1 = at["fv"].A1, a2 = at["fv"].A2,
        b1 = valve.out, b2 = valve.ret)

stated = [cables(i, at) for i, at in enumerate(fields)]
System(name = "RELAY-STAND")
