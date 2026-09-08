# A route section ends at placed hardware or at a branch point. A name that is
# neither is a run to somewhere the drawing does not have.
load("@pf/routing.star", "place", "section")
Component("X1", pins = {"1": Net()})
Harness(name = "REJECT")
Layout(placements = {"X1": place(at = (0, 0))},
       sections = {"S1": section("X1", "B9", length = mm(100), carries = ["X1"])})
