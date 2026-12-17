"""How CAB-1 is built: in its enclosure, reached through the face of X10,
which the harness plug mates with."""
load("@hardware/mechanical.star", "CabinetEnclosure")

CabinetEnclosure("ENCLOSURE")
bind(x10, X10.face)
Cabinet(name = "CAB-1")
