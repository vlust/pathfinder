"""Two twisted pairs in a shielded cable with a single-ended chassis termination.

Pair 1 uses contacts 1/2. Pair 2 crosses contacts 3/4 at the far connector.
Only the A-end drain is landed on chassis; the B-end screen/drain are isolated
from the far chassis. Screen and drain remain continuous within the cable.
"""
load("@hardware/cables.star", "Belden9842")
load("@hardware/electrical.star", "TestConnector4", "EarthStud")

w1 = Belden9842("W1", length = mm(2500))
a = TestConnector4("X1", p1 = w1.a1, p2 = w1.a2, p3 = w1.a3, p4 = w1.a4)
b = TestConnector4("X2", p1 = w1.b1, p2 = w1.b2, p3 = w1.b4, p4 = w1.b3)
earth = EarthStud("PE1", PE = w1.aS)

Harness(name = "DATA-LINK")
Presentation(lens = "electrical")
