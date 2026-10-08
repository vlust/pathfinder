"""Generic cable with physical core links and an optional shield.

CableSpec defaults, geometry, and segregation rules are omitted. Length is
an ordinary config value. One component records all physical core links.
"""
load("@pf/quantities.star", "mm", "mm2")
load("@pf/colours.star", "colour", "din47100")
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
# A generic cable has no manufacturer to state its construction, so it takes
# its core order from a named scheme and records which one it used. An
# authored core_colours is a stated construction and overrides the scheme.
colours = config("colours", list, default = None)
core_colours = config("core_colours", dict, default = None)
def check_core_colours():
    if core_map == None:
        if core_colours != None:
            fail("core_colours requires core_map")
        return None
    if core_colours == None or sorted(core_colours.keys()) != sorted(assigned.values()):
        fail("allocated cable needs core_colours for every physical core")
    for core, code in core_colours.items():
        if type(code) != "string" or not code.strip():
            fail("core_colours: core %s has no colour" % core)
    return {core: colour(code) for core, code in core_colours.items()}

checked_cores = check_core_colours()
# The scheme is consulted only when nothing more specific was stated, so a cable
# with a construction of its own never has to fit within a transcribed table.
from_scheme = checked_cores == None and colours == None
checked = None if checked_cores != None else [colour(code) for code in
    (din47100(len(ITF.fields)) if from_scheme else colours)]
View(kind = "cable", purpose = "%d cores, %s jacket" % (len(ITF.fields), jacket), lens = "electrical")

cores = [
    link("A." + assigned[f], "B." + assigned[f], role = "conductor", kind = "core", gauge = gauge, length = length,
        colour = checked_cores[assigned[f]] if core_map != None else checked[i],
        **({"core": assigned[f], "circuit": f} if core_map != None else {}))
    for i, f in enumerate(ITF.fields)
]
shd = io("shd", interface(a = Net, b = Net), optional = True)
drain = link("A.S", "B.S", role = "screen", kind = "shield", length = length) if shield else None

Component(
    name = "W", prefix = "W",
    pins = {"A." + assigned[f]: A[f] for f in ITF.fields} | {"B." + assigned[f]: B[f] for f in ITF.fields} |
        ({"A.S": shd.a, "B.S": shd.b} if shield else {}),
    part = Part(kind = "cable", spec = {"cores": len(ITF.fields), "gauge": gauge,
                "shield": shield, "twisted": twisted, "jacket": jacket} |
                ({"colour_scheme": "DIN 47100"} if from_scheme else {})),
    links = cores + ([drain] if drain else []),
    properties = {"length": length},
)
