# Where hardware sits and how it is routed is assembly data. A module that is
# not an assembly draws no loom of its own.
load("@pf/routing.star", "place")
Component("X1", pins = {"1": Net()})
Layout(placements = {"X1": place(at = (0, 0))})
