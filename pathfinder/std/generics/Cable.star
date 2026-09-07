"""Generic cable with physical core segments and an optional shield.

CableSpec defaults, geometry, and segregation rules are omitted. Length is
an ordinary config value. One component records all physical core segments.
"""
load("@pf/quantities.star", "mm", "mm2")
load("@pf/colours.star", "iec_pair_colours")
load("@pf/allocation.star", "allocation")

ITF = config("ITF", Interface)
core_map = config("core_map", dict, default = None)
assigned = allocation(ITF.fields, core_map)
A = io("A", ITF)
B = io("B", ITF)
gauge = config("gauge", mm2, default = mm2(0.5))
shield = config("shield", str, default = None, allowed = [None, "braid", "foil"])
twisted = config("twisted", bool, default = True)
jacket = config("jacket", str, default = "PUR")
length = config("length", mm, default = mm(0))
colours = config("colours", list, default = iec_pair_colours(len(ITF.fields)))
core_colours = config("core_colours", dict, default = None)
def check_core_colours():
    if core_map != None:
        if core_colours == None or sorted(core_colours.keys()) != sorted(assigned.values()):
            fail("allocated cable needs core_colours for every physical core")
        if not all([type(c) == "string" and c.strip() for c in core_colours.values()]):
            fail("core colours must be nonempty strings")
    elif core_colours != None:
        fail("core_colours requires core_map")

check_core_colours()
View(kind = "cable", purpose = "%d cores, %s jacket" % (len(ITF.fields), jacket), lens = "electrical")

cores = [
    segment(A[f], B[f], kind = "core", gauge = gauge, length = length,
        colour = core_colours[assigned[f]] if core_map != None else colours[i],
        **({"core": assigned[f], "circuit": f} if core_map != None else {}))
    for i, f in enumerate(ITF.fields)
]
shd = io("shd", interface(a = Net, b = Net), optional = True)
drain = segment(shd.a, shd.b, kind = "shield", length = length) if shield else None

Component(
    name = "W", prefix = "W",
    pins = {"A." + assigned[f]: A[f] for f in ITF.fields} | {"B." + assigned[f]: B[f] for f in ITF.fields} |
        ({"A.S": shd.a, "B.S": shd.b} if shield else {}),
    part = Part(kind = "cable", spec = {"cores": len(ITF.fields), "gauge": gauge,
                "shield": shield, "twisted": twisted, "jacket": jacket}),
    segments = cores + ([drain] if drain else []),
    properties = {"length": length},
)
