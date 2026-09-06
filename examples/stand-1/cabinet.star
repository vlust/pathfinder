"""Control cabinet: field connector, terminal strip, and IO cards.

Field circuits arrive on connector X10, cross terminal strip X1, and continue
to the card pins. Each crossing keeps two named connections at one potential.
"""
ITF = config("ITF", Interface)
n_probes = config("n_probes", int)
n_terminals = config("n_terminals", int, default = len(ITF.fields))
_allocation = None if n_terminals >= len(ITF.fields) else fail("X1 has %d terminals, allocation needs %d (n_probes = %d)" % (n_terminals, len(ITF.fields), n_probes))
x10 = io("x10", ITF)
Connector = Module("@pf/generics/Connector.star")
Strip = Module("strip.star")
back = ITF("back")
card = ITF("card")
Connector(name = "X10", ITF = ITF, face = x10, back = back, gender = "female")
Strip(name = "X1", ITF = ITF, a = back, b = card, n = n_terminals)
Component("A_RTD", pins = {"ch%d.%s" % (i + 1, pole): card["rtd%d_%s" % (i + 1, pole)]
    for i in range(n_probes) for pole in ["p", "n"]},
    part = Part(kind = "rtd-input-card", channels = n_probes))
Component("A_AI", pins = {"ch1.p": card.loop_p, "ch1.n": card.loop_n}, part = Part(kind = "current-input-card"))
Component("A_DO", pins = {"ch1.out": card.fill_out, "ch1.ret": card.fill_ret,
    "ch2.out": card.vent_out, "ch2.ret": card.vent_ret}, part = Part(kind = "digital-output-card"))
Component("ENCLOSURE", part = Part(kind = "cabinet-enclosure"))
Cabinet(name = "CAB-1")
