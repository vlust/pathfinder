"""A cable: a module with one component per conductor, from end A to end B.

A cable carries several circuits, so it is not itself a conductor: it is a
bundle of them, bought as one part.

A core has a colour, a gauge, a cut length and a row in a continuity test, so
it is a component, and the thing that owns several of them is a module. Each
core joins its two ends with a net of its own; nothing joins one core to
another, so a circuit that enters on one core leaves on the same one.

A screen is a component too, and where it has a drain wire the drain is a
core lying against it: both ends of the two sit on one net, because that is
one potential, and the cable exposes it once. Landing the drain on earth is
landing the screen end.

Call this through `Cable` in @pf/generics.star for a generic cable sized by
an interface, or through `CableType` in @pf/harness.star for a product.
"""
"""The interface the cable carries: one conductor per field."""
ITF = config(Interface)
"""Each field's conductor: `{"id": ..., "kind": "core" | "screen", ...}`,
its attributes, and for a screen its `drain`.
"""
conductors = config(dict)
"""The cut length, every conductor's."""
length = config(mm)
"""The cable's part record, beside `kind = "cable"`."""
part = config(dict, default = {})
"""What this cable is for, shown under its name."""
purpose = config(str, default = None)
"""The cable's tag on drawings."""
tag = config(str, default = None)
"""An overall screen that is no field's conductor, with ends of its own."""
screen = config(dict, default = None)
"""The interface instance end A lands on."""
A = io(ITF)
"""The interface instance end B lands on."""
B = io(ITF)

# An overall screen that is not one of the interface's circuits has ends of
# its own, declared only when the cable has one.
"""What the overall screen's end A lands on, when there is one."""
aS = io(Net, optional = True) if screen != None else None
"""What the overall screen's end B lands on, when there is one."""
bS = io(Net, optional = True) if screen != None else None

_PINS = {"a": {"domain": "electrical"}, "b": {"domain": "electrical"}}
_CORE = {"name": "pf.Core", "pins": _PINS, "nets": [["a", "b"]],
         "doc": "One insulated conductor of a cable or a harness, end a to end b."}
_SCREEN = {"name": "pf.Screen", "pins": _PINS, "nets": [["a", "b"]],
           "doc": "A braid or foil enclosing other conductors, end a to end b."}

def _one(spec, a, b):
    kind = spec.get("kind", "core")
    if kind not in ["core", "screen"]:
        fail("a cable conductor is a core or a screen, not " + str(kind))
    Component(spec["id"], pins = {"a": a, "b": b}, nets = [["a", "b"]],
        type = _SCREEN if kind == "screen" else _CORE,
        attributes = {key: value for key, value in spec.items() if key not in ["id", "kind", "drain"]} |
                     {"length": length},
        aspects = {"presentation": {"kind": kind}, "conductor": {"a": "a", "b": "b"}})

def _conductor(spec, a, b):
    _one(spec, a, b)
    # The drain lies against the screen for its whole length: one potential
    # at each end, so the drain's ends are the screen's.
    drain = spec.get("drain")
    if drain != None:
        _one({"kind": "core", "shield": spec["id"]} | drain, a, b)

def _build():
    for field in ITF.fields:
        if field not in conductors:
            fail("no conductor is stated for " + field)
        _conductor(conductors[field], A[field], B[field])
    if screen != None:
        _conductor({"kind": "screen"} | screen, aS, bS)

_build()
aspect("part", {"kind": "cable"} | part)
Presentation(kind = "cable", purpose = purpose)
