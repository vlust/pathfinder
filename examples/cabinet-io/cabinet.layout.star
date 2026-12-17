"""How CAB-IO is built: in its enclosure, wired by the project's policy,
reached on the field side of strip X1. Where each part sits is measured,
in cabinet.layout.json."""
load("//lib/wiring.star", "ControlWiring")
load("@hardware/mechanical.star", "CabinetEnclosure")

CabinetEnclosure("ENCLOSURE")

# The supply lands on the fuse, the first 0 V block and the PE block; each
# field cable on point 1 of its blocks.
bind(supply, p = fuse.p1, n = zero[0].p1, pe = x1_pe.p1)
bind(temperature, p = x1_1.p1, n = x1_2.p1)
bind(pressure, p = x1_3.p1, n = x1_4.p1)
bind(valve, out = x1_5.p1, ret = x1_6.p1)
bind(position, feed = x1_7.p1, sig = x1_8.p1)
Cabinet(name = "CAB-IO", wiring = ControlWiring)
