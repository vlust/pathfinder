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
Belden9842("W1", length = mm(2500), pins = {
    "A.1": a["1"], "A.2": a["2"], "A.3": a["3"], "A.4": a["4"],
    "B.1": b["1"], "B.2": b["2"], "B.3": b["4"], "B.4": b["3"], "A.D": earth.PE})
Harness(name = "DATA-LINK")
View(lens = "electrical")
