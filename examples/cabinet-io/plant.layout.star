"""How IO-STAND is built: each field part reaches CAB-IO on its own
two-conductor cable, onto point 1 of the blocks the cabinet exposes.
Which conductor carries which circuit is a decision, so it is stated here."""
load("@hardware/cables.star", "TwoCore05")
load("@hardware/mechanical.star", "Frame")

W101 = TwoCore05("W101", length = mm(4200), a1 = tt.p, a2 = tt.n, b1 = cab.x1_1.p1, b2 = cab.x1_2.p1)
W102 = TwoCore05("W102", length = mm(3600), a1 = pt.p, a2 = pt.n, b1 = cab.x1_3.p1, b2 = cab.x1_4.p1)
W103 = TwoCore05("W103", length = mm(2800), a1 = fv.A1, a2 = fv.A2, b1 = cab.x1_5.p1, b2 = cab.x1_6.p1)
W104 = TwoCore05("W104", length = mm(2900), a1 = zs.a, a2 = zs.b, b1 = cab.x1_7.p1, b2 = cab.x1_8.p1)

# Nothing here computes a voltage drop yet, so that requirement stays open
# in Validation.
require("max-length", at = [W101, W102, W103, W104], limit = mm(5000))
require("voltage-drop", at = W103, max_percent = 3)

Frame("FRAME")
System(name = "IO-STAND")
