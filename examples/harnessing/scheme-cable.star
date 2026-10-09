"""A generic cable with no manufacturer, coloured by a named scheme.

Nothing states a construction here, so the cable borrows the DIN 47100 core
order and records that it borrowed it. Cores 11 and 12 are the scheme's first
striped rows: past ten cores a colour is decided by the core number and by
nothing else, which is why a scheme is neither a pinout nor a circuit. The
contacts are numbered straight through only because this sheet says so.
"""
load("@hardware/electrical.star", "test_connector")
Connector12 = test_connector(12)
load("@pf/generics.star", "Cable")
Multi = interface(
    c1 = Net,
    c2 = Net,
    c3 = Net,
    c4 = Net,
    c5 = Net,
    c6 = Net,
    c7 = Net,
    c8 = Net,
    c9 = Net,
    c10 = Net,
    c11 = Net,
    c12 = Net,
)
A = Multi("A")
B = Multi("B")
Cable(name = "W1", ITF = Multi, A = A, B = B, length = mm(1500))
Connector12(
    "X1",
    p1 = A.c1,
    p2 = A.c2,
    p3 = A.c3,
    p4 = A.c4,
    p5 = A.c5,
    p6 = A.c6,
    p7 = A.c7,
    p8 = A.c8,
    p9 = A.c9,
    p10 = A.c10,
    p11 = A.c11,
    p12 = A.c12,
)
Connector12(
    "X2",
    p1 = B.c1,
    p2 = B.c2,
    p3 = B.c3,
    p4 = B.c4,
    p5 = B.c5,
    p6 = B.c6,
    p7 = B.c7,
    p8 = B.c8,
    p9 = B.c9,
    p10 = B.c10,
    p11 = B.c11,
    p12 = B.c12,
)
Harness(name = "SCHEME-CABLE")
Presentation(lens = "electrical")
