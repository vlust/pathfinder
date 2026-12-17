"""How W-FIELD-1 is built: one eight-conductor cable from the connector's
back, its far ends flying leads crimped into ferrules.

The conductors are numbered and coloured by DIN 47100: conductor 1 carries
loop_p, and on in the field's order. The ferrule is stated because JB-1's
spring terminals are generic: their type states no form, so nothing there
could choose one. Where each lead lands is the plant's to say.
"""
load("@hardware/cables.star", "din_cable")
load("@hardware/ferrules.star", "FERRULE_05")

Cable8 = din_cable(8)
w1 = Cable8("W1", length = mm(18000),
    a1 = X1.back["1"], a2 = X1.back["2"], a3 = X1.back["3"], a4 = X1.back["4"],
    a5 = X1.back["5"], a6 = X1.back["6"], a7 = X1.back["7"], a8 = X1.back["8"])
FERRULE_05(w1.b1)
FERRULE_05(w1.b2)
FERRULE_05(w1.b3)
FERRULE_05(w1.b4)
FERRULE_05(w1.b5)
FERRULE_05(w1.b6)
FERRULE_05(w1.b7)
FERRULE_05(w1.b8)

# The plug mates with CAB-1's X10; the leads land in JB-1.
bind(cab, X1.face)
bind(jb, w1)
Harness(name = "W-FIELD-1")
