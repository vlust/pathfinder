"""CAB-IO in its enclosure, reached on the field side of strip X1."""
load("@hardware/mechanical.star", "CabinetEnclosure")

CabinetEnclosure("ENCLOSURE")
expose(fuse.p1, zero[0].p1, x1_pe.p1, rtd_p, rtd_n, loop_p, loop_n, valve_out, valve_ret, switch_feed, switch_sig)
Cabinet(name = "CAB-IO")
