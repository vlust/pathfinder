"""A harness with three ends: a controller connector and two legs.

One carrier, not two cables. It has one assembly to open, one part, and one
route; the drawing above it shows it as the bundle it is, with a body of its
own because a two-ended route has nowhere to put a third end.

The legs carry different circuits. Nothing joins them inside the harness, so a
circuit that goes to one node does not reach the other, and following one of
them lights the leg that actually carries it rather than the whole bundle.
"""
CTRL = config("CTRL", Interface)
NODE = config("NODE", Interface)
ctrl_pinout = config("ctrl_pinout", dict)
node_pinout = config("node_pinout", dict)
ctrl = io("ctrl", CTRL)
a = io("a", NODE)
b = io("b", NODE)
# A third leg is built and crimped into ferrules, and nothing has been landed
# on it yet. That is a fact about the harness, so it is declared like the
# others rather than left out until someone connects it.
spare = io("spare", NODE, optional = True)
load("@pf/generics.star", "Connector", "Cable")
load("@pf/terminations.star", "Ferrule", "terminate")
load("@hardware/ferrules.star", "FERRULE_05")
CORES = {"1": "BN", "2": "WH"}

back = CTRL("x1_back")
a_back = NODE("x2_back")
b_back = NODE("x3_back")
X1 = Connector(name = "X1", ITF = CTRL, face = ctrl, back = back, gender = "male", pinout = ctrl_pinout)
X2 = Connector(name = "X2", ITF = NODE, face = a, back = a_back, gender = "male", pinout = node_pinout)
X3 = Connector(name = "X3", ITF = NODE, face = b, back = b_back, gender = "male", pinout = node_pinout)

# Each leg is its own cable, leaving the same connector. Nothing crimps them
# together, so the two legs stay two separate sets of conductors.
leg_a = NODE("leg_a", p = back.a_p, n = back.a_n)
leg_b = NODE("leg_b", p = back.b_p, n = back.b_n)
Cable(name = "W-A", ITF = NODE, A = leg_a, B = a_back, length = mm(900),
      core_map = node_pinout, core_colours = CORES)
Cable(name = "W-B", ITF = NODE, A = leg_b, B = b_back, length = mm(1300),
      core_map = node_pinout, core_colours = CORES)
leg_spare = NODE("leg_spare", p = back.s_p, n = back.s_n)
Cable(name = "W-S", ITF = NODE, A = leg_spare, B = spare, length = mm(1100),
      core_map = node_pinout, core_colours = CORES)
# The spare leg's ends are crimped into ferrules, ready to land.
terminate(Ferrule(FERRULE_05, on = spare))

Harness(name = "W-TRUNK-1")
