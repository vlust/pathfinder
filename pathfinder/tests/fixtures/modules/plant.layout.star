"""STAND-1: the probe's cable to the junction box's X1."""
load("@hardware/cables.star", "TwoCore05")
load("@pf/generics.star", "ENCLOSURE")
load("@pf/components.star", "part_with")

TwoCore05("W101", length = mm(2500), a1 = probe.tt.p1, a2 = probe.tt.p2, b1 = jb.rtd.p, b2 = jb.rtd.n)
System(name = "STAND-1", frame = part_with(ENCLOSURE))
