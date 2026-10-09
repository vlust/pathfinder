"""Two cuts of one material, one measured and one awaiting a cut dimension.

`spec` exists so a review build can re-specify the stock without touching the
instances that are cut from it, which moves them to a different part group.
"""
load("@pf/components.star", "ComponentType", "Attribute", "Conductor")
load("@hardware/electrical.star", "Heatshrink")
count = config("count", int)
spec = config("spec", str, default = "0.5 mm2 copper")
Wire = ComponentType("review.BulkWire", pins = {"a": Net, "b": Net},
    attributes = {"length": Attribute(mm)},
    part = Part(kind = "bulk-wire", specification = spec),
    links = [Conductor("a", "b", kind = "wire")])
Wire("W1", length = mm(100 * count))
Wire("W2")
Heatshrink("SLEEVE", length = mm(30), diameter = mm(6))
Harness()
