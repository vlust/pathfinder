"""How CAB-IO is built: in its enclosure, wired by the project's policy,
reached on the field side of strip X1. Where each part sits is measured,
in cabinet.layout.json."""
load("//lib/wiring.star", "ControlWiring")
load("@hardware/mechanical.star", "CabinetEnclosure")

CabinetEnclosure("ENCLOSURE")

# The supply lands on the fuse, the first 0 V block and the PE block; each
# field cable on point 1 of its blocks.
expose(fuse.p1, zero[0].p1, x1_pe.p1, x1_1, x1_2, x1_3, x1_4, x1_5, x1_6, x1_7, x1_8)
Cabinet(name = "CAB-IO", wiring = ControlWiring)
