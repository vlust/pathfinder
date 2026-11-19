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
ctrl = io(CTRL)
a = io(NODE)
b = io(NODE)
load("@pf/generics.star", "Connector")
load("@hardware/cables.star", "TwoCore05")
load("@hardware/ferrules.star", "FERRULE_05")

def leg(name, length):
    """One leg's cable; which conductor carries which field is the node's
    configured pinout, read where each end is passed."""
    return TwoCore05(name, length = length)

def side(ends):
    """One side of a leg's cable, `w_a.a`, as the node's interface: each
    field the end of the conductor that carries it."""
    return NODE(**{field: ends[number] for field, number in node_pinout.items()})

# Each leg is its own cable, leaving the same connector. Nothing crimps them
# together, so the two legs stay two separate sets of conductors.
w_a = leg("W-A", mm(900))
w_b = leg("W-B", mm(1300))
w_s = leg("W-S", mm(1100))
at_ctrl = [side(w_a.a), side(w_b.a), side(w_s.a)]

X1 = Connector(name = "X1", ITF = CTRL, face = ctrl, gender = "male", pins = ctrl_pinout,
    back = CTRL(a_p = at_ctrl[0].p, a_n = at_ctrl[0].n, b_p = at_ctrl[1].p, b_n = at_ctrl[1].n,
                s_p = at_ctrl[2].p, s_n = at_ctrl[2].n))
X2 = Connector(name = "X2", ITF = NODE, face = a, gender = "male", pins = node_pinout, back = side(w_a.b))
X3 = Connector(name = "X3", ITF = NODE, face = b, gender = "male", pins = node_pinout, back = side(w_b.b))

# A third leg is built and crimped into ferrules, and nothing has been landed
# on it yet. That is a fact about the harness, so its leads are declared like
# the others rather than left out until someone connects them. Landing on
# nothing, no port finishes them, so the ferrules are stated.
spare = io(NODE(p = FERRULE_05(w_s.b[node_pinout["p"]]),
                n = FERRULE_05(w_s.b[node_pinout["n"]])), optional = True)

Harness(name = "W-TRUNK-1")
