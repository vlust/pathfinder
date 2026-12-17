"""The harness is one two-core cable between its connectors' backs."""
load("@hardware/cables.star", "TwoCore05")

TwoCore05("W1", length = length, a1 = X1.p, a2 = X1.n, b1 = X2.p, b2 = X2.n)
bind(cab, X1.face)
bind(jb, X2.face)
Harness()
