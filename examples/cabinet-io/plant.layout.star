"""How IO-STAND is built: each field part reaches CAB-IO on its own
two-conductor cable, onto point 1 of the blocks the cabinet exposes.
Which conductor carries which circuit is a decision, so it is stated here."""
load("@hardware/cables.star", "TwoCore05")
load("@hardware/mechanical.star", "Frame")

W101 = TwoCore05("W101", length = mm(4200), a1 = tt.p, a2 = tt.n, b1 = cab.temperature.p, b2 = cab.temperature.n)
W102 = TwoCore05("W102", length = mm(3600), a1 = pt.p, a2 = pt.n, b1 = cab.pressure.p, b2 = cab.pressure.n)
W103 = TwoCore05("W103", length = mm(2800), a1 = fv.A1, a2 = fv.A2, b1 = cab.valve.out, b2 = cab.valve.ret)
W104 = TwoCore05("W104", length = mm(2900), a1 = zs.a, a2 = zs.b, b1 = cab.position.feed, b2 = cab.position.sig)

# The generic coil and cable leave current and resistance_per_km open.
require("max-length", at = [W101, W102, W103, W104], limit = mm(5000))
require("voltage-drop", at = W103, max_percent = 3, voltage = V(24))

Frame("FRAME")
System(name = "IO-STAND")
