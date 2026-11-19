"""Loose wires, unequal cut lengths, a three-way splice, and a protective sleeve.

The splice is one barrel the three red wires are crimped into. The return
loop goes between two ports of the same connector, and unused ports stay
visible.
"""
load("@hardware/cables.star", "RedWire", "BlackWire")
load("@hardware/electrical.star", "TestConnector4", "CrimpSplice3", "Heatshrink")

w1 = RedWire("W1", length = mm(250))
w2 = RedWire("W2", length = mm(400))
w3 = RedWire("W3", length = mm(550))
w4 = BlackWire("W4", length = mm(100))

a = TestConnector4("X1", p1 = w1, p2 = w4, p3 = w4)
splice = CrimpSplice3("S1", a = w1, b = w2, c = w3)
b = TestConnector4("X2", p1 = w2, p2 = w3)

Heatshrink("H1", length = mm(30), diameter = mm(6))

Harness(name = "POWER-BREAKOUT")
Presentation(lens = "electrical")
