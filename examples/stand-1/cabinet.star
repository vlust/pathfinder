"""Control cabinet: field connector, terminal strip, and IO cards.

Field circuits arrive on connector X10, cross terminal strip X1, and continue
to the card pins. Each crossing keeps two named connections at one potential.
"""
load("@hardware/electrical.star", "CurrentInput", "DigitalOutput", "rtd_input")
load("@hardware/mechanical.star", "CabinetEnclosure")
ITF = config("ITF", Interface)
pinout = config("pinout", dict)
positions = config("positions", dict)
n_terminals = config("n_terminals", int, default = len(ITF.fields))
_allocation = None if n_terminals >= len(ITF.fields) else fail("X1 has %d terminals, allocation needs %d" % (n_terminals, len(ITF.fields)))
x10 = io("x10", ITF)
load("@pf/generics.star", "Connector")
Strip = Module("@hardware/TerminalStrip.star")
back = ITF("back")
card = ITF("card")
X10 = Connector(name = "X10", ITF = ITF, face = x10, back = back, gender = "female", pinout = pinout)
Strip(name = "X1", ITF = ITF, a = back, b = card, n = n_terminals, positions = positions)
RtdInput = rtd_input(1)
RtdInput("A_RTD", ch1_p = card.rtd1_p, ch1_n = card.rtd1_n)
CurrentInput("A_AI", p = card.loop_p, n = card.loop_n)
DigitalOutput(
    "A_DO",
    out1 = card.fill_out,
    ret1 = card.fill_ret,
    out2 = card.vent_out,
    ret2 = card.vent_ret,
)
CabinetEnclosure("ENCLOSURE")
Cabinet(name = "CAB-1")
expose("x10", at = X10.face, kind = "connector")
