"""Loose wires, unequal cut lengths, a three-way splice, and a protective sleeve.

The splice explicitly owns three joined wire entries. The return loop goes
between two contacts of the same connector, and unused contacts stay visible.
"""
load("@hardware/cables.star", "RedWire", "BlackWire")
load("@hardware/electrical.star", "TestConnector4", "Splice3", "Heatshrink")
a = TestConnector4("X1")
b = TestConnector4("X2")
splice = Splice3("S1")
RedWire("W1", pins = {"A.1": a["1"], "B.1": splice["1"]}, length = mm(250))
RedWire("W2", pins = {"A.1": splice["2"], "B.1": b["1"]}, length = mm(400))
RedWire("W3", pins = {"A.1": splice["3"], "B.1": b["2"]}, length = mm(550))
BlackWire("W4", pins = {"A.1": a["2"], "B.1": a["3"]}, length = mm(100))
Heatshrink("H1", length = mm(30), diameter = mm(6))
Harness(name = "POWER-BREAKOUT")
View(lens = "electrical")
