"""Field harness between the cabinet and the junction box.

The cabinet end is a male connector, so the harness can be unplugged without
disturbing the cabinet wiring. The junction-box end is flying leads: every
conductor is crimped into a ferrule and lands on its own terminal. Each
circuit runs from the connector's face to its back, and on to the junction
box: the cable that carries it, and its leads, are harness.layout.star.
"""
load("//lib/interfaces.star", "Field")
load("@pf/generics.star", "connector")

cab = io(Field)
jb = io(Field)

# Each circuit mates on the connector's face, and leaves its back for the
# junction box.
MaleConnector8 = connector(8, "male")
X1 = MaleConnector8("X1",
    face1 = cab.loop_p, face2 = cab.loop_n, face3 = cab.fill_out, face4 = cab.fill_ret,
    face5 = cab.vent_out, face6 = cab.vent_ret, face7 = cab.rtd1_p, face8 = cab.rtd1_n,
    back1 = jb.loop_p, back2 = jb.loop_n, back3 = jb.fill_out, back4 = jb.fill_ret,
    back5 = jb.vent_out, back6 = jb.vent_ret, back7 = jb.rtd1_p, back8 = jb.rtd1_n)
