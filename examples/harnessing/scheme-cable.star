"""A generic cable with no manufacturer, coloured by a named scheme.

Nothing states a construction here, so the cable borrows the DIN 47100
conductor order and records that it borrowed it. Conductors 11 and 12 are the
scheme's first striped rows: past ten conductors a colour is decided by the
conductor's number and by nothing else, which is why a scheme is neither a
pinout nor a circuit. Each conductor is a span of the net of its field. The
contacts are numbered straight through only because this sheet says so.
"""
load("@hardware/electrical.star", "test_connector")
Connector12 = test_connector(12)
load("@hardware/cables.star", "din_cable")
Cable12 = din_cable(12)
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
w1 = Cable12("W1", length = mm(1500),
    c1 = A.c1, c2 = A.c2, c3 = A.c3, c4 = A.c4, c5 = A.c5, c6 = A.c6,
    c7 = A.c7, c8 = A.c8, c9 = A.c9, c10 = A.c10, c11 = A.c11, c12 = A.c12)
x1 = Connector12(
    "X1",
    p1 = w1.a1,
    p2 = w1.a2,
    p3 = w1.a3,
    p4 = w1.a4,
    p5 = w1.a5,
    p6 = w1.a6,
    p7 = w1.a7,
    p8 = w1.a8,
    p9 = w1.a9,
    p10 = w1.a10,
    p11 = w1.a11,
    p12 = w1.a12,
)
x2 = Connector12(
    "X2",
    p1 = w1.b1,
    p2 = w1.b2,
    p3 = w1.b3,
    p4 = w1.b4,
    p5 = w1.b5,
    p6 = w1.b6,
    p7 = w1.b7,
    p8 = w1.b8,
    p9 = w1.b9,
    p10 = w1.b10,
    p11 = w1.b11,
    p12 = w1.b12,
)

Harness(name = "SCHEME-CABLE")
Presentation(lens = "electrical")
