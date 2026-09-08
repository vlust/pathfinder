"""A branched harness: one trunk, a breakout, a splice, and two legs.

The layout is the second thing this sheet says. The first is what is connected
to what, which is the same story the schematic tells; the layout adds where the
hardware sits and which run of harness carries which cable, and the two share
one set of instances, ports, and conductors.

B1 is a breakout: the bundle divides there and the conductors do not. W4 enters
it from the trunk and leaves it towards X2 as the same wire. SP1 is a splice,
sitting on a short stub in the same place — and it is a component with ports of
its own, because a conductor that actually divides is a joint someone crimps.

The cut lengths and the route dimensions are separate quantities. W5 is the
one that does not work: it is cut 900 mm and has 1100 mm of harness to cross.
W6 is real hardware nobody has routed, so where it runs is simply not recorded.
"""
load("@hardware/cables.star", "RedWire", "BlackWire", "ThinWire", "UnmeasuredWire")
load("@hardware/electrical.star", "TestConnector4", "Splice3")
load("@pf/routing.star", "place", "branch", "section")

x1 = TestConnector4("X1")
x2 = TestConnector4("X2")
x3 = TestConnector4("X3")
splice = Splice3("SP1")

# Three cuts joined at the splice, two that pass the breakout unchanged, and
# one nobody has routed.
RedWire("W1", pins = {"A.1": x1["1"], "B.1": splice["1"]}, length = mm(700))
RedWire("W2", pins = {"A.1": splice["2"], "B.1": x2["1"]}, length = mm(500))
RedWire("W3", pins = {"A.1": splice["3"], "B.1": x3["1"]}, length = mm(600))
BlackWire("W4", pins = {"A.1": x1["2"], "B.1": x2["2"]}, length = mm(1100))
ThinWire("W5", pins = {"A.1": x1["3"], "B.1": x3["2"]}, length = mm(900))
UnmeasuredWire("W6", pins = {"A.1": x1["4"], "B.1": x2["3"]}, length = mm(1100))

Harness(name = "SPLIT-HARNESS")
View(lens = "electrical")

Layout(
    placements = {
        "X1": place(at = (0, 150), label = "Controller end"),
        "X2": place(at = (760, 60)),
        "X3": place(at = (760, 250)),
        "SP1": place(at = (470, 300)),
    },
    branches = {"B1": branch(at = (420, 150), label = "Breakout")},
    sections = {
        "S1": section("X1", "B1", length = mm(600), carries = ["W1", "W4", "W5"],
                      label = "Trunk"),
        "S2": section("B1", "X2", length = mm(400), carries = ["W2", "W4"]),
        "S3": section("B1", "X3", length = mm(500), carries = ["W3", "W5"]),
        "S4": section("B1", "SP1", length = mm(60), carries = ["W1", "W2", "W3"],
                      label = "Splice stub"),
    },
    source = "authored flattened layout; the sheet is not to scale",
    doc = """A trunk from X1 to the breakout, two legs, and a splice on a stub.

    The drawing is a diagram: its coordinates order the sheet and are not
    measured. Every dimension here is the authored length of a route section,
    and none of them is a cable's cut length.
    """,
)
