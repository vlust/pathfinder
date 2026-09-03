"""Generic cable: a module over the interface it carries.

Used like an interface at the call site:

    Cable(name = "W101", ITF = Rtd2Wire, A = probe.rtd, B = jb.rtd,
          gauge = mm2(0.5), length = mm(2500), shield = "braid")

but it *evaluates* to a component with two faces and one segment per core,
so the path survives (pathfinder.md §4). The nets at A and B stay distinct
nets; the cores join them into one node each.

The standard library ships this as `@pf/generics/Cable.star`. It is copied
here so the reader can see there is nothing magic in it.
"""

load("@pf/quantities.star", "mm", "mm2")
load("@pf/colours.star", "iec_pair_colours")

ITF     = config("ITF", Interface)            # the interface type carried
A       = io("A", ITF)                        # face A, same type
B       = io("B", ITF)                        # face B
gauge   = config("gauge", mm2)
length  = config("length", mm)
shield  = config("shield", str, default = None, allowed = [None, "braid", "foil"])
jacket  = config("jacket", str, default = "PUR")
colours = config("colours", list, default = iec_pair_colours(len(ITF.fields)))

# One core per field of the interface. `segment` is unconditional continuity
# with attributes attached; it is what the wire list, the cut list and the
# continuity tester are generated from.
cores = [
    segment(A[f], B[f], kind = "core", gauge = gauge, length = length, colour = colours[i])
    for i, f in enumerate(ITF.fields)
]

# A shield is a real object with real failure modes, so it is a conductor
# too, with one end at each face. A harness decides where to land it.
shd   = io("shd", interface(a = Net, b = Net), optional = True)
drain = segment(shd.a, shd.b, kind = "shield", length = length) if shield else None

Component(
    name    = "W",
    prefix  = "W",
    pins    = {"A." + f: A[f] for f in ITF.fields} | {"B." + f: B[f] for f in ITF.fields},
    part    = Part(kind = "cable", spec = {"cores": len(ITF.fields), "gauge": gauge, "shield": shield, "jacket": jacket}),
    segments = cores + ([drain] if drain else []),
    properties = {"length": length},
)
