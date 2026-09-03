"""Cabinet wiring helpers and the one pattern the stand reuses.

A pattern is an ordinary Starlark function that instantiates components. It
is the same abstraction mechanism as a PCB subcircuit (pathfinder.md §0).
"""

load("@pf/quantities.star", "mm", "mm2")

Wire  = Module("@pf/generics/Wire.star")     # one core: a = io(Net), b = io(Net), gauge, colour, length
Relay = Module("//parts/Relay.star")

def wire(a, b, gauge = mm2(0.5), colour = None, length = mm(300)):
    """Wire two interfaces (or two nets) field by field inside a cabinet.

    Returns the list of Wire instances. Names are allocated by the enclosing
    module (`W1`, `W2`, ...), which is fine inside a cabinet: nobody labels
    internal wires by hand, the label list is generated.
    """
    if type(a) == "Net":
        return [Wire(a = a, b = b, gauge = gauge, colour = colour, length = length)]
    if type(a) == "list":                      # a slice of a terminal strip against an interface
        b = [b[f] for f in b.type.fields] if type(b) != "list" else b
        check(len(a) == len(b), "wire(): %d nets vs %d" % (len(a), len(b)))
        return [Wire(a = x, b = y, gauge = gauge, colour = colour, length = length) for x, y in zip(a, b)]
    check(a.type == b.type, "wire(): %s vs %s" % (a.type, b.type))
    return [
        Wire(a = a[f], b = b[f], gauge = gauge, colour = colour, length = length)
        for f in a.type.fields
    ]

def relay_output(name, do, supply, field):
    """A DO card channel drives a relay whose contact switches 24 V to a field pair.

    This is the "Beckhoff DO + relay + wiring" building block from the vision
    document. Everything in it stays visible: the relay is in the BOM, both
    wires are on the drawing, and a trace from the card channel steps through
    `K.coil ⇒ K.contact` because the relay declares that behaviour.
    """
    k = Relay(name = name)
    wire(do, k.coil, colour = "BU")
    wire(supply.p, k.contact.a, gauge = mm2(0.75), colour = "RD")
    wire(k.contact.b, field.out, gauge = mm2(0.75), colour = "RD")
    wire(supply.n, field.ret, gauge = mm2(0.75), colour = "BU")
    return k
