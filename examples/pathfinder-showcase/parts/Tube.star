"""Tube run: the fluidic segment, the exact analogue of a cable core.

Joins the lines at its two ends into one node, and carries the attributes
the line list and the isometric are generated from.
"""

load("@pf/quantities.star", "DN", "bar", "mm")

a        = io("a", Line)
b        = io("b", Line)
dn       = config("dn", DN)
pn       = config("pn", bar)
length   = config("length", mm)
material = config("material", str, default = "1.4571")
insulated = config("insulated", bool, default = False)

Component(
    name   = "L",
    prefix = "L",
    ports  = {"a": a, "b": b},
    part   = Part(kind = "tube", spec = {"dn": dn, "pn": pn, "material": material}),
    segments = [segment(a, b, kind = "tube", dn = dn, pn = pn, length = length,
                        material = material, insulated = insulated)],
)
