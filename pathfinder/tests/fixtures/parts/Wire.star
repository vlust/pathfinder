"""Two conductors between two connectors, each end at a port of a part.

A conductor is a connection: it makes no component and has no ports of its
own. This sheet puts each pair of ports on a net; Wire.layout.star states
the conductor that is the span of each.
"""

load("@pf/specs.star", "Landing")

w11 = Net("W1.1")
w12 = Net("W1.2")

# A conductor lands on each port of the two connectors; nothing here says
# how its end is finished there.
Terminals = {"name": "fixture.Terminals", "landing": {"1": Landing(), "2": Landing()}}
source = Component(name = "X1", type = Terminals, ports = {"1": w11, "2": w12})
sink = Component(name = "X2", type = Terminals, ports = {"1": w11, "2": w12})
