"""Generic cable: a module over the interface it carries.

Used like an interface at the call site:

    Cable(name = "W101", ITF = Rtd2Wire, A = probe.rtd, B = jb.rtd, length = mm(2500))

Gauge, shield and twisting default from the cable spec the interface
carries: they are functions of the signal class, so the interface is where
they live. Length is a function of routing, so it is `geometry(...)`: the
authored value is an estimate and the routing overlay (geometry/) is the
truth. See pathfinder.md §9, "Where Pathfinder stops and CAD starts".

but it *evaluates* to a component with two faces and one segment per core,
so the path survives (pathfinder.md §4). The nets at A and B stay distinct
nets; the cores join them into one node each.

The standard library ships this as `@pf/generics/Cable.star`. It is copied
here so the reader can see there is nothing magic in it.
"""

load("@pf/quantities.star", "mm", "mm2")
load("@pf/colours.star", "iec_pair_colours")
load("@pf/harness.star", "segregate")

ITF     = config("ITF", Interface)            # the interface type carried
A       = io("A", ITF)                        # face A, same type
B       = io("B", ITF)                        # face B
gauge   = config("gauge", mm2, default = ITF.cable.gauge)
shield  = config("shield", str, default = ITF.cable.shield, allowed = [None, "braid", "foil"])
twisted = config("twisted", bool, default = ITF.cable.twisted)
jacket  = config("jacket", str, default = "PUR")
length  = geometry("length", mm)              # estimate here; the routing overlay owns it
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
    part    = Part(kind = "cable", spec = {"cores": len(ITF.fields), "gauge": gauge, "shield": shield,
                                           "twisted": twisted, "jacket": jacket}),
    constraints = [segregate(ITF.cable.class_)],  # to CAD: route with its own class only
    segments = cores + ([drain] if drain else []),
    properties = {"length": length},
)
