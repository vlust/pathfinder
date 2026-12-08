"""Two twisted pairs in a shielded cable with a single-ended chassis termination.

Pair 1 uses contacts 1/2. Pair 2 crosses contacts 3/4 at the far connector.
Only the A-end drain is landed on chassis; the B-end screen/drain are isolated
from the far chassis. Screen and drain remain continuous within the cable,
which is shielded-link.layout.star.
"""
load("@hardware/electrical.star", "TestConnector4", "EarthStud")

# Each circuit, named for the conductor of W1 that carries it.
c1, c2, c3, c4, screen = [Net(["W1", id]) for id in ["1", "2", "3", "4", "S"]]
a = TestConnector4("X1", p1 = c1, p2 = c2, p3 = c3, p4 = c4)
b = TestConnector4("X2", p1 = c1, p2 = c2, p3 = c4, p4 = c3)
earth = EarthStud("PE1", PE = screen)
Presentation(lens = ELECTRICAL)
