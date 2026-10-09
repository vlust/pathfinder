"""Control cabinet: field connector, terminal strip, and IO cards.

Field circuits arrive on connector X10, cross terminal strip X1, and continue
to the card pins. Each crossing keeps two named connections at one potential.
"""
load("@hardware/electrical.star", "CurrentInput", "DigitalOutput", "rtd_input")
load("@hardware/mechanical.star", "CabinetEnclosure")
ITF = config("ITF", Interface)
pinout = config("pinout", dict)
positions = config("positions", dict)
n_probes = config("n_probes", int)
n_terminals = config("n_terminals", int, default = len(ITF.fields))
_allocation = None if n_terminals >= len(ITF.fields) else fail("X1 has %d terminals, allocation needs %d (n_probes = %d)" % (n_terminals, len(ITF.fields), n_probes))
x10 = io("x10", ITF)
load("@pf/generics.star", "Connector")
Strip = Module("@hardware/TerminalStrip.star")
back = ITF("back")
card = ITF("card")
X10 = Connector(name = "X10", ITF = ITF, face = x10, back = back, gender = "female", pinout = pinout)
Strip(name = "X1", ITF = ITF, a = back, b = card, n = n_terminals, positions = positions)
RtdInput = rtd_input(n_probes)
RtdInput("A_RTD", pins = {str(2 * i + offset + 1): card["rtd%d_%s" % (i + 1, pole)]
    for i in range(n_probes) for offset, pole in enumerate(["p", "n"])})
CurrentInput("A_AI", pins = {"1": card.loop_p, "2": card.loop_n})
DigitalOutput("A_DO", pins = {"1": card.fill_out, "2": card.fill_ret, "3": card.vent_out, "4": card.vent_ret})
CabinetEnclosure("ENCLOSURE")
Cabinet(name = "CAB-1")
expose("x10", at = X10.face, kind = "connector")
