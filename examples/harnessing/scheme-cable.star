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
Multi = interface(**{"c" + str(i + 1): Net for i in range(12)})
A = Multi("A")
B = Multi("B")
Cable(name = "W1", ITF = Multi, A = A, B = B, length = mm(1500))
Connector12("X1", pins = {str(i + 1): A["c" + str(i + 1)] for i in range(12)})
Connector12("X2", pins = {str(i + 1): B["c" + str(i + 1)] for i in range(12)})
Harness(name = "SCHEME-CABLE")
View(lens = "electrical")
