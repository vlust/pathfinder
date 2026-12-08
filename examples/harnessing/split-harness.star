"""A branched harness: one trunk, a breakout, a splice, and two legs.

This sheet says what is connected to what; the wires that make it are
split-harness.layout.star. Where the hardware sits and which
run of harness carries which wire is the formboard, a file of its own beside
this one (split-harness.formboard.json) that names these instances by path and
can never create a connection.

B1 is a breakout: the bundle divides there and the conductors do not. W4 enters
it from the trunk and leaves it towards X2 as the same wire. SP1 is a splice,
sitting on a short stub in the same place — and it is a component with ports of
its own, because a conductor that actually divides is a joint someone crimps.

The cut lengths and the route dimensions are separate quantities. W5 is the
one that does not work: it is cut 900 mm and has 1100 mm of harness to cross.
W6 is real hardware nobody has routed, so where it runs is simply not recorded.
"""
load("@hardware/electrical.star", "TestConnector4", "CrimpSplice3")

# Each circuit, named for the wire that carries it.
w1, w2, w3, w4, w5, w6 = [Net("W%d" % n) for n in range(1, 7)]

x1 = TestConnector4("X1", p1 = w1, p2 = w4, p3 = w5, p4 = w6)
splice = CrimpSplice3("SP1", a = w1, b = w2, c = w3)
x2 = TestConnector4("X2", p1 = w2, p2 = w4, p3 = w6)
x3 = TestConnector4("X3", p1 = w3, p2 = w5)
Presentation(lens = ELECTRICAL)
