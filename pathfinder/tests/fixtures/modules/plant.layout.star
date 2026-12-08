"""STAND-1: the probe's cable to the junction box's X1."""
load("@hardware/cables.star", "TwoCore05")

TwoCore05("W101", length = mm(2500), a1 = probe.tt.p1, a2 = probe.tt.p2, b1 = jb.X1.p, b2 = jb.X1.n)
System(name = "STAND-1", frame = Part(kind = "frame"))
