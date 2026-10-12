"""Two twisted pairs in a shielded cable with a single-ended chassis termination.

Pair 1 uses contacts 1/2. Pair 2 crosses contacts 3/4 at the far connector.
Only the A-end drain is landed on chassis; the B-end screen/drain are isolated
from the far chassis. Screen and drain remain continuous within the cable.
"""
load("@hardware/cables.star", "Belden9842")
load("@hardware/electrical.star", "TestConnector4", "EarthStud")
a = TestConnector4("X1")
b = TestConnector4("X2")
earth = EarthStud("PE1")
Belden9842(
    "W1",
    length = mm(2500),
    a1 = a.p1,
    a2 = a.p2,
    a3 = a.p3,
    a4 = a.p4,
    b1 = b.p1,
    b2 = b.p2,
    b3 = b.p4,
    b4 = b.p3,
    aS = earth.PE,
)
Harness(name = "DATA-LINK")
Presentation(lens = "electrical")
