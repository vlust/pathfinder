"""Two cuts of one material, one measured and one awaiting a cut dimension.

`spec` exists so a review build can re-specify the stock without touching the
instances that are cut from it, which moves them to a different part group.
"""
load("@pf/components.star", "ComponentType", "Attribute")
load("@hardware/electrical.star", "Heatshrink")
count = config("count", int)
spec = config("spec", str, default = "0.5 mm2 copper")
# A cut of stock that nothing is joined by yet is a part on the bill, not a
# conductor: a conductor is a span between two ends.
Wire = ComponentType("review.BulkWire",
    attributes = {"length": Attribute(mm)},
    part = Part(kind = "bulk-wire", specification = spec))
Wire("W1", length = mm(100 * count))
Wire("W2")
Heatshrink("SLEEVE", length = mm(30), diameter = mm(6))
Harness()
