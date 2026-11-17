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
x1 = Connector12(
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
x2 = Connector12("X2")
Cable(name = "W1", ITF = Multi, A = A, length = mm(1500), B = {
    "c1": x2.p1, "c2": x2.p2, "c3": x2.p3, "c4": x2.p4, "c5": x2.p5, "c6": x2.p6,
    "c7": x2.p7, "c8": x2.p8, "c9": x2.p9, "c10": x2.p10, "c11": x2.p11, "c12": x2.p12,
})
Harness(name = "SCHEME-CABLE")
Presentation(lens = "electrical")
