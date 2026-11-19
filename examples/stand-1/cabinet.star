"""Control cabinet: field connector, terminal strip, and IO cards.

Field circuits arrive on connector X10, cross terminal strip X1, and continue
to the card pins. Each crossing keeps two named connections at one node.
"""
load("//lib/interfaces.star", "Field")
load("@pf/generics.star", "connector")
load("@hardware/electrical.star", "CurrentInput", "DigitalOutput", "rtd_input")
load("@hardware/mechanical.star", "CabinetEnclosure")

x10 = io(Field)

# The nets behind the wall connector, and those from the strip to the cards.
back = Field("back")
card = Field("card")

# The wall connector: each circuit on the contact its harness plug mates.
FemaleConnector8 = connector(8, "female")
X10 = FemaleConnector8("X10",
    face1 = x10.loop_p, face2 = x10.loop_n, face3 = x10.fill_out, face4 = x10.fill_ret,
    face5 = x10.vent_out, face6 = x10.vent_ret, face7 = x10.rtd1_p, face8 = x10.rtd1_n,
    back1 = back.loop_p, back2 = back.loop_n, back3 = back.fill_out, back4 = back.fill_ret,
    back5 = back.vent_out, back6 = back.vent_ret, back7 = back.rtd1_p, back8 = back.rtd1_n)

# Terminal strip X1, between the connector and the cards.
Strip = Module("strip.star")
Strip(name = "X1", a = back, b = card)

# The IO cards.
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
