"""Two conductors between two connectors, each end at a port of a part.

A conductor is a connection: it makes no component and has no ports of its
own. A port nobody joined to a net joins the net at the conductor's other end.
"""

load("@pf/components.star", "Attribute", "ConductorType")
load("@pf/quantities.star", "mm", "mm2")

Wire = ConductorType("fixture.Wire", attributes = {"gauge": Attribute(mm2), "length": Attribute(mm)},
    part = Part(kind = "conductor"))

source = Component(name = "X1", ports = {"1": Net, "2": Net})
sink = Component(name = "X2", ports = {"1": None, "2": None})

Wire("W1.1", a = source["1"], b = sink["1"], gauge = mm2(0.5), length = mm(2500))
Wire("W1.2", a = source["2"], b = sink["2"], gauge = mm2(0.5), length = mm(2500))
