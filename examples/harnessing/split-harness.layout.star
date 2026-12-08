"""How SPLIT-HARNESS is built: three cuts joined at the splice, two that
pass the breakout unchanged, and one nobody has routed."""
load("@hardware/cables.star", "BlackWire", "RedWire", "ThinWire", "UnmeasuredWire")

RedWire("W1", x1.p1, splice.a, length = mm(700))
RedWire("W2", splice.b, x2.p1, length = mm(500))
RedWire("W3", splice.c, x3.p1, length = mm(600))
BlackWire("W4", x1.p2, x2.p2, length = mm(1100))
ThinWire("W5", x1.p3, x3.p2, length = mm(900))
UnmeasuredWire("W6", x1.p4, x2.p3, length = mm(1100))

Harness(name = "SPLIT-HARNESS")
