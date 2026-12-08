"""How JB-1 is built: strip X2 in its enclosure, both sides of it landed on
from outside, the harness on side a and the field cables on side b."""
load("@hardware/mechanical.star", "JunctionEnclosure")

JunctionEnclosure("ENCLOSURE")
expose(X2)
Cabinet(name = "JB-1")
