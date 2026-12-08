"""Loose wires, unequal cut lengths, a three-way splice, and a protective sleeve.

The splice is one barrel the three red wires are crimped into. The return
loop goes between two ports of the same connector, and unused ports stay
visible. The wires, their cut lengths and the sleeve are
breakout.layout.star.
"""
load("@hardware/electrical.star", "TestConnector4", "CrimpSplice3")

# Each circuit, named for the wire that carries it.
w1, w2, w3, w4 = [Net("W%d" % n) for n in range(1, 5)]

a = TestConnector4("X1", p1 = w1, p2 = w4, p3 = w4)
splice = CrimpSplice3("S1", a = w1, b = w2, c = w3)
b = TestConnector4("X2", p1 = w2, p2 = w3)
Presentation(lens = ELECTRICAL)
