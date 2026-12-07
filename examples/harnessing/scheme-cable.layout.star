"""How SCHEME-CABLE is built: one twelve-core DIN 47100 cable, conductor n
from X1's contact n to X2's."""
load("@hardware/cables.star", "din_cable")

Cable12 = din_cable(12)
Cable12("W1", length = mm(1500), **(
    {"a%d" % n: getattr(x1, "p%d" % n) for n in range(1, 13)} |
    {"b%d" % n: getattr(x2, "p%d" % n) for n in range(1, 13)}))

Harness(name = "SCHEME-CABLE")
