"""A branched harness: one trunk, a breakout, a splice, and two legs.

This sheet says what is connected to what. Where the hardware sits and which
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
load("@hardware/cables.star", "RedWire", "BlackWire", "ThinWire", "UnmeasuredWire")
load("@hardware/electrical.star", "TestConnector4", "CrimpSplice")

x1 = TestConnector4("X1")
x2 = TestConnector4("X2")
x3 = TestConnector4("X3")
splice = CrimpSplice("SP1")

# Three cuts joined at the splice, two that pass the breakout unchanged, and
# one nobody has routed.
RedWire("W1", a = x1.p1, b = splice.p, length = mm(700))
RedWire("W2", a = splice.p, b = x2.p1, length = mm(500))
RedWire("W3", a = splice.p, b = x3.p1, length = mm(600))
BlackWire("W4", a = x1.p2, b = x2.p2, length = mm(1100))
ThinWire("W5", a = x1.p3, b = x3.p2, length = mm(900))
UnmeasuredWire("W6", a = x1.p4, b = x2.p3, length = mm(1100))

Harness(name = "SPLIT-HARNESS")
Presentation(lens = "electrical")
