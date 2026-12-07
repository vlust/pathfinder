"""CAB-IO in its enclosure, hand-wired, reached on the field side of strip X1."""
load("@pf/colours.star", "BU", "RD", "WH")
load("@hardware/cables.star", "hookup_wire")
load("@hardware/mechanical.star", "CabinetEnclosure")

Signal = hookup_wire(WH)
Positive = hookup_wire(RD)
Return = hookup_wire(BU)

# One wire per connection, each between the two points it joins.
Positive("W-F1", fuse.p2, positive.p1, length = mm(90))
Positive("W-K1", positive.p2, coupler.us_p, length = mm(250))
Positive("W-K2", positive.p3, coupler.up_p, length = mm(250))
Return("W-K3", zero[1].p2, coupler.us_n, length = mm(250))
Return("W-K4", zero[2].p2, coupler.up_n, length = mm(250))
Signal("W-T1", rtd_p.p2, rtd.ch1_p, length = mm(320))
Signal("W-T2", rtd_n.p2, rtd.ch1_n, length = mm(320))
Signal("W-P1", loop_p.p2, loop.supply1, length = mm(300))
Signal("W-P2", loop_n.p2, loop.in1, length = mm(300))
Signal("W-V1", valve_out.p2, outputs.out1, length = mm(280))
Return("W-V2", valve_ret.p2, returns.p1, length = mm(260))
Positive("W-S1", positive.p4, switch_feed.p2, length = mm(120))
Signal("W-S2", switch_sig.p2, inputs.in1, length = mm(240))

CabinetEnclosure("ENCLOSURE")
expose(fuse.p1, zero[0].p1, x1_pe.p1, rtd_p, rtd_n, loop_p, loop_n, valve_out, valve_ret, switch_feed, switch_sig)
Cabinet(name = "CAB-IO")
