"""Generic cable with physical core segments and an optional shield.

CableSpec defaults, geometry, and segregation rules are omitted. Length is
an ordinary config value. One component records all physical core segments.
"""
load("@pf/quantities.star", "mm", "mm2")
load("@pf/colours.star", "iec_pair_colours")

ITF = config("ITF", Interface)
A = io("A", ITF)
B = io("B", ITF)
gauge = config("gauge", mm2, default = mm2(0.5))
shield = config("shield", str, default = None, allowed = [None, "braid", "foil"])
twisted = config("twisted", bool, default = True)
jacket = config("jacket", str, default = "PUR")
length = config("length", mm, default = mm(0))
colours = config("colours", list, default = iec_pair_colours(len(ITF.fields)))
View(kind = "cable", purpose = "%d cores, %s jacket" % (len(ITF.fields), jacket), lens = "electrical")

cores = [
    segment(A[f], B[f], kind = "core", gauge = gauge, length = length, colour = colours[i])
    for i, f in enumerate(ITF.fields)
]
shd = io("shd", interface(a = Net, b = Net), optional = True)
drain = segment(shd.a, shd.b, kind = "shield", length = length) if shield else None

Component(
    name = "W", prefix = "W",
    pins = {"A." + f: A[f] for f in ITF.fields} | {"B." + f: B[f] for f in ITF.fields},
    part = Part(kind = "cable", spec = {"cores": len(ITF.fields), "gauge": gauge,
                "shield": shield, "twisted": twisted, "jacket": jacket}),
    segments = cores + ([drain] if drain else []),
    properties = {"length": length},
)
