"""Generic hardware sized by an interface: a cable with one core per field and a
mating connector with one contact per field.

The interface only decides how many conductors or contacts there are and what
they are called. A cable is a module of core components, because a core has
identity of its own; a connector is one component whose pins are grouped by
side (`face.*`, `back.*`), with one net per contact.
"""
load("@pf/quantities.star", "mm", "mm2")
load("@pf/colours.star", "colour", "din47100")
load("@pf/allocation.star", "allocation")
load("@pf/symbols.star", _connector_symbol = "connector")

_Cable = Module("@pf/Cable.star")

def _checked(ITF, name, value, label):
    if not conforms(value, ITF):
        fail("interface mismatch for %s of %s: expected a bundle of fields %s" % (label, name, ", ".join(ITF.fields)))

def _core_colours(core_map, core_colours, assigned):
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

_CONNECTOR_DOC = """One mating face and its back connections.

`face.*` pins mate, `back.*` pins are wired inside the assembly, and one net
per contact joins each pair. Two connectors whose faces sit on the same nets
are a mated pair; whether they are one male and one female is a check's
question, not a rule of the drawing."""

def Cable(name, ITF, A, B, core_map = None, gauge = mm2(0.5), shield = None, twisted = True,
          jacket = "PUR", length = mm(0), colours = None, core_colours = None,
          aS = None, bS = None, tag = None):
    """Generic cable with one core per field of `ITF`, from end A to end B.

    A generic cable has no manufacturer to state its construction, so it takes
    its core order from a named scheme and records which one it used. An
    authored `core_colours` is a stated construction and overrides the scheme.
    A `shield` is one more conductor, with ends `aS` and `bS` of its own.
    """
    _checked(ITF, name, A, "A")
    _checked(ITF, name, B, "B")
    if shield not in [None, "braid", "foil"]:
        fail("%s: shield must be braid, foil, or None" % name)
    if shield == None and (aS != None or bS != None):
        fail("%s: aS and bS land a shield, and this cable has none" % name)
    assigned = allocation(ITF.fields, core_map)
    checked_cores = _core_colours(core_map, core_colours, assigned)
    # The scheme is consulted only when nothing more specific was stated, so a
    # cable with a construction of its own never has to fit a transcribed table.
    from_scheme = checked_cores == None and colours == None
    checked = None if checked_cores != None else [colour(code) for code in
        (din47100(len(ITF.fields)) if from_scheme else colours)]
    conductors = {
        f: {"id": assigned[f], "kind": "core", "gauge": gauge,
            "colour": checked_cores[assigned[f]] if core_map != None else checked[i]} |
           ({"circuit": f} if core_map != None else {})
        for i, f in enumerate(ITF.fields)
    }
    ends = {key: value for key, value in [("aS", aS), ("bS", bS)] if value != None}
    return _Cable(name, ITF = ITF, A = A, B = B, conductors = conductors, length = length,
        screen = {"id": "S", "layers": [shield]} if shield else None,
        part = {"spec": {"cores": len(ITF.fields), "gauge": gauge,
                "shield": shield, "twisted": twisted, "jacket": jacket} |
                ({"colour_scheme": "DIN 47100"} if from_scheme else {})},
        purpose = "%d cores, %s jacket" % (len(ITF.fields), jacket),
        tag = tag, **ends)

def Connector(name, ITF, face, back, gender, pinout = None, tag = None):
    """A mating connector with one contact per field of `ITF`, `face.*` to `back.*`."""
    _checked(ITF, name, face, "face")
    _checked(ITF, name, back, "back")
    if gender not in ["male", "female"]:
        fail("%s: connector gender must be male or female" % name)
    assigned = allocation(ITF.fields, pinout)
    # Drawing anchors are not pin numbers: rows are numbered, and bound to the
    # allocated contacts in field order.
    fields = sorted(ITF.fields) if pinout == None else ITF.fields
    symbol = _connector_symbol(len(ITF.fields), gender)(
        **({"face%d" % (i + 1): "face." + assigned[f] for i, f in enumerate(fields)} |
           {"back%d" % (i + 1): "back." + assigned[f] for i, f in enumerate(fields)}))
    return Component(name,
        pins = {"face." + assigned[f]: face[f] for f in ITF.fields} |
               {"back." + assigned[f]: back[f] for f in ITF.fields},
        # One net per contact: its mating end and the end a wire lands on.
        nets = [{"name": assigned[f], "ports": ["face." + assigned[f], "back." + assigned[f]]}
                for f in ITF.fields],
        type = {"name": "pf.Connector", "doc": _CONNECTOR_DOC},
        attributes = {"gender": gender} | ({"tag": tag} if tag != None else {}),
        aspects = {
            "part": {"kind": "connector", "gender": gender},
            "presentation": {"purpose": gender + " mating connector", "symbol": {"default": symbol}},
            "mating": {"face": ["face." + assigned[f] for f in ITF.fields], "gender": gender} |
                      ({"pinout": assigned} if pinout != None else {}),
        })
