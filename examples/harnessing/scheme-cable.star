"""A generic cable with no manufacturer, coloured by a named scheme.

Nothing states a construction here, so the cable borrows the DIN 47100 core
order and records that it borrowed it. Cores 11 and 12 are the scheme's first
striped rows: past ten cores a colour is decided by the core number and by
nothing else, which is why a scheme is neither a pinout nor a circuit. The
contacts are numbered straight through only because this sheet says so.
"""
load("@hardware/electrical.star", "test_connector")
Connector12 = test_connector(12)
Cable = Module("@pf/generics/Cable.star")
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
Connector12("X1", pins = {
    "1": A.c1,
    "2": A.c2,
    "3": A.c3,
    "4": A.c4,
    "5": A.c5,
    "6": A.c6,
    "7": A.c7,
    "8": A.c8,
    "9": A.c9,
    "10": A.c10,
    "11": A.c11,
    "12": A.c12,
})
Connector12("X2", pins = {
    "1": B.c1,
    "2": B.c2,
    "3": B.c3,
    "4": B.c4,
    "5": B.c5,
    "6": B.c6,
    "7": B.c7,
    "8": B.c8,
    "9": B.c9,
    "10": B.c10,
    "11": B.c11,
    "12": B.c12,
})
Harness(name = "SCHEME-CABLE")
View(lens = "electrical")
