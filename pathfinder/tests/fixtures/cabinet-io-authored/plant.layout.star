"""How IO-STAND is built: each instrument on its own two-conductor cable
to the block of CAB-IO's strip that its circuit enters on."""
load("@hardware/cables.star", "TwoCore05")
load("@hardware/mechanical.star", "Frame")

# Which conductor carries which circuit is a decision, so it is stated here.
W101 = TwoCore05("W101", length = mm(4200), a1 = tt.p, a2 = tt.n, b1 = cab.rtd_p.p1, b2 = cab.rtd_n.p1)
W102 = TwoCore05("W102", length = mm(3600), a1 = pt.p, a2 = pt.n, b1 = cab.loop_p.p1, b2 = cab.loop_n.p1)
W103 = TwoCore05("W103", length = mm(2800), a1 = fv.A1, a2 = fv.A2, b1 = cab.valve_out.p1, b2 = cab.valve_ret.p1)
W104 = TwoCore05("W104", length = mm(2900), a1 = zs.a, a2 = zs.b, b1 = cab.switch_feed.p1, b2 = cab.switch_sig.p1)

# Stated constraints are checks. The engine verifies what it implements and
# reports the rest as unverified, never as passed: nothing here computes a
# voltage drop yet, so that requirement stays open in Validation.
require("max-length", at = [W101, W102, W103, W104], limit = mm(5000))
require("voltage-drop", at = W103, max_percent = 3)

Frame("FRAME")
System(name = "IO-STAND")
