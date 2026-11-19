"""Field harness between the cabinet and the junction box.

The cabinet end is a male connector, so the harness can be unplugged without
disturbing the cabinet wiring. The junction-box end is flying leads: every
conductor is crimped into a ferrule and lands on its own terminal. Each
conductor runs from the connector's back to its lead; the connector only mates
its face to its back, and a ferrule is how an end is finished, not a
connection.
"""
load("//lib/interfaces.star", "Field")
load("@pf/generics.star", "connector")
load("@hardware/cables.star", "din_cable")
load("@hardware/ferrules.star", "FERRULE_05")

cab = io(Field)

# Eight conductors, numbered and coloured by DIN 47100: conductor 1 carries
# loop_p, and on in the field's order.
Cable8 = din_cable(8)
w1 = Cable8("W1", length = mm(18000))

# Each conductor runs from the connector's back to its lead.
MaleConnector8 = connector(8, "male")
X1 = MaleConnector8("X1",
    face1 = cab.loop_p, face2 = cab.loop_n, face3 = cab.fill_out, face4 = cab.fill_ret,
    face5 = cab.vent_out, face6 = cab.vent_ret, face7 = cab.rtd1_p, face8 = cab.rtd1_n,
    back1 = w1.a1, back2 = w1.a2, back3 = w1.a3, back4 = w1.a4,
    back5 = w1.a5, back6 = w1.a6, back7 = w1.a7, back8 = w1.a8)

# The conductors' junction-box ends are the leads, each crimped into a ferrule
# here, where the harness is built, and each leaving on the net the plant
# gives its field. The ferrule is stated because JB-1's spring terminals are
# generic: their type states no form, so nothing there could choose one.
jb = io(Field(
    loop_p = FERRULE_05(w1.b1),
    loop_n = FERRULE_05(w1.b2),
    fill_out = FERRULE_05(w1.b3),
    fill_ret = FERRULE_05(w1.b4),
    vent_out = FERRULE_05(w1.b5),
    vent_ret = FERRULE_05(w1.b6),
    rtd1_p = FERRULE_05(w1.b7),
    rtd1_n = FERRULE_05(w1.b8),
))

Harness(name = "W-FIELD-1")
