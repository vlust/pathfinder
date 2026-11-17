"""Loose wires, unequal cut lengths, a three-way splice, and a protective sleeve.

The splice is one barrel the three red wires are crimped into. The return
loop goes between two ports of the same connector, and unused ports stay
visible.
"""
load("@hardware/cables.star", "RedWire", "BlackWire")
load("@hardware/electrical.star", "TestConnector4", "CrimpSplice", "Heatshrink")
a = TestConnector4("X1")
b = TestConnector4("X2")
splice = CrimpSplice("S1")
RedWire("W1", a = a.p1, b = splice.p, length = mm(250))
RedWire("W2", a = splice.p, b = b.p1, length = mm(400))
RedWire("W3", a = splice.p, b = b.p2, length = mm(550))
BlackWire("W4", a = a.p2, b = a.p3, length = mm(100))
Heatshrink("H1", length = mm(30), diameter = mm(6))
Harness(name = "POWER-BREAKOUT")
Presentation(lens = "electrical")
