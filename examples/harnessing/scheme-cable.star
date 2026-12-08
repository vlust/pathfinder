"""A generic cable with no manufacturer, coloured by a named scheme.

Nothing states a construction here, so the cable borrows the DIN 47100
conductor order and records that it borrowed it. Conductors 11 and 12 are the
scheme's first striped rows: past ten conductors a colour is decided by the
conductor's number and by nothing else, which is why a scheme is neither a
pinout nor a circuit. Each conductor is a span of the net of its field. The
contacts are numbered straight through only because this sheet says so.
The cable is scheme-cable.layout.star.
"""
load("@hardware/electrical.star", "test_connector")
Connector12 = test_connector(12)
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
x1 = Connector12("X1", **{"p%d" % n: getattr(A, "c%d" % n) for n in range(1, 13)})
x2 = Connector12("X2", **{"p%d" % n: getattr(A, "c%d" % n) for n in range(1, 13)})

Presentation(lens = ELECTRICAL)
