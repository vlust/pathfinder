"""Control cabinet: field connector, terminal strip, and IO cards.

Field circuits arrive on connector X10, cross terminal strip X1, and continue
to the card pins. Each crossing keeps two named connections at one potential.
"""
ITF = config("ITF", Interface)
pinout = config("pinout", dict)
positions = config("positions", dict)
n_probes = config("n_probes", int)
n_terminals = config("n_terminals", int, default = len(ITF.fields))
_allocation = None if n_terminals >= len(ITF.fields) else fail("X1 has %d terminals, allocation needs %d (n_probes = %d)" % (n_terminals, len(ITF.fields), n_probes))
x10 = io("x10", ITF)
Connector = Module("@pf/generics/Connector.star")
Strip = Module("strip.star")
back = ITF("back")
card = ITF("card")
Connector(name = "X10", ITF = ITF, face = x10, back = back, gender = "female", pinout = pinout)
Strip(name = "X1", ITF = ITF, a = back, b = card, n = n_terminals, positions = positions)
Component("A_RTD", pins = {str(2 * i + offset + 1): card["rtd%d_%s" % (i + 1, pole)]
    for i in range(n_probes) for offset, pole in enumerate(["p", "n"])},
    part = Part(kind = "rtd-input-card", channels = n_probes))
Component("A_AI", pins = {"1": card.loop_p, "2": card.loop_n}, part = Part(kind = "current-input-card"))
Component("A_DO", pins = {"1": card.fill_out, "2": card.fill_ret,
    "3": card.vent_out, "4": card.vent_ret}, part = Part(kind = "digital-output-card"))
Component("ENCLOSURE", part = Part(kind = "cabinet-enclosure"))
Cabinet(name = "CAB-1")
