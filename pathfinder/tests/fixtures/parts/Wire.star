"""Two conductors between two connectors, each end at a port of a part.

A conductor is a connection: it makes no component and has no ports of its
own. Each is passed into the two ports it joins; given no net, it makes its
own, named after it.
"""

load("@pf/components.star", "Attribute", "ConductorType")
load("@pf/quantities.star", "mm", "mm2")
load("@pf/specs.star", "Landing")

Wire = ConductorType("fixture.Wire", attributes = {"gauge": Attribute(mm2), "length": Attribute(mm)},
    part = Part(kind = "conductor"))

w11 = Wire("W1.1", gauge = mm2(0.5), length = mm(2500))
w12 = Wire("W1.2", gauge = mm2(0.5), length = mm(2500))

# A conductor lands on each port of the two connectors; nothing here says
# how its end is finished there.
Terminals = {"name": "fixture.Terminals", "landing": {"1": Landing(), "2": Landing()}}
source = Component(name = "X1", type = Terminals, ports = {"1": w11, "2": w12})
sink = Component(name = "X2", type = Terminals, ports = {"1": w11, "2": w12})
