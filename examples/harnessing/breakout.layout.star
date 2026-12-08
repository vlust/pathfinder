"""How POWER-BREAKOUT is built: four cuts of unequal length, the return
loop between two ports of X1, and a protective sleeve."""
load("@hardware/cables.star", "BlackWire", "RedWire")
load("@hardware/electrical.star", "Heatshrink")

RedWire("W1", a.p1, splice.a, length = mm(250))
RedWire("W2", splice.b, b.p1, length = mm(400))
RedWire("W3", splice.c, b.p2, length = mm(550))
BlackWire("W4", a.p2, a.p3, length = mm(100))

Heatshrink("H1", length = mm(30), diameter = mm(6))

Harness(name = "POWER-BREAKOUT")
