"""The harness's materials: two cuts of one wire stock and a sleeve."""
load("@pf/components.star", "Attribute", "ComponentType")
load("@hardware/electrical.star", "Heatshrink")

# A cut of stock that nothing is joined by yet is a part on the bill, not a
# conductor: a conductor is a span between two ends.
Wire = ComponentType("review.BulkWire",
    attributes = {"length": Attribute(mm)},
    part = Part(kind = "bulk-wire", specification = spec))
Wire("W1", length = mm(100 * count))
Wire("W2")
Heatshrink("SLEEVE", length = mm(30), diameter = mm(6))
Harness()
