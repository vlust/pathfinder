"""How JB-1 is built: strip X2 in its enclosure, both sides of it landed on
from outside, the harness on side a and the field cables on side b."""
load("@hardware/mechanical.star", "JunctionEnclosure")

JunctionEnclosure("ENCLOSURE")
bind(field, x2.a)
bind(temperature, x2.b)
bind(pressure, x2.b)
bind(fill, x2.b)
bind(vent, x2.b)
Cabinet(name = "JB-1")
