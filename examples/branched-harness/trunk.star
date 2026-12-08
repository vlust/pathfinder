"""A harness with three ends: a controller connector and two legs.

One carrier, not two cables. It has one assembly to open, one part, and one
route; the drawing above it shows it as the bundle it is, with a body of its
own because a two-ended route has nowhere to put a third end.

The legs carry different circuits. Nothing joins them inside the harness, so a
circuit that goes to one node does not reach the other, and following one of
them lights the leg that actually carries it rather than the whole bundle.
Each leg is a circuit from the controller connector's back to its node
connector's back; the cables that carry them are trunk.layout.star.
"""
CTRL = config("CTRL", Interface)
NODE = config("NODE", Interface)
ctrl_pinout = config("ctrl_pinout", dict)
node_pinout = config("node_pinout", dict)
ctrl = io(CTRL)
a = io(NODE)
b = io(NODE)
# The third leg reaches no node yet: its circuits leave the harness on an io
# nobody has to pass.
spare = io(NODE, optional = True)
load("@pf/generics.star", "Connector")

leg_a = NODE("leg_a")
leg_b = NODE("leg_b")
X1 = Connector(name = "X1", ITF = CTRL, face = ctrl, gender = "male", pins = ctrl_pinout,
    back = CTRL(a_p = leg_a.p, a_n = leg_a.n, b_p = leg_b.p, b_n = leg_b.n,
                s_p = spare.p, s_n = spare.n))
X2 = Connector(name = "X2", ITF = NODE, face = a, gender = "male", pins = node_pinout, back = leg_a)
X3 = Connector(name = "X3", ITF = NODE, face = b, gender = "male", pins = node_pinout, back = leg_b)
