"""Generic hardware sized by an interface: a cable with one core per field and a
mating connector with one contact per field.

Both are component types, like any part in a library: one component each, whose
pins are grouped by end (`A.*`, `B.*`) or side (`face.*`, `back.*`). The
interface only decides how many pins there are and what they are called.
"""
load("@pf/components.star", "ComponentType", "Attribute", "Conductor", "Screen", "Contact")
load("@pf/quantities.star", "mm", "mm2")
load("@pf/colours.star", "colour", "din47100")
load("@pf/allocation.star", "allocation")
load("@pf/symbols.star", _connector_symbol = "connector")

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

_CABLE_DOC = """Generic cable with physical core links and an optional shield.

CableSpec defaults, geometry, and segregation rules are omitted. Length is an
ordinary attribute. One component records all physical core links: `A.*` and
`B.*` are its two ends, `A.S`/`B.S` the shield when there is one."""

_CONNECTOR_DOC = """One mating face and its back connections; identity belongs to the face bundle.

`face.*` pins mate, `back.*` pins are wired inside the assembly, and a contact
link joins each pair. Two connectors given the same `face` bundle are a mated
pair, and must be one male and one female."""

def Cable(name, ITF, A, B, core_map = None, gauge = mm2(0.5), shield = None, twisted = True,
          jacket = "PUR", length = mm(0), colours = None, core_colours = None, shd = None, tag = None):
    """Generic cable with one physical core per field of `ITF`, from end A to end B.

    A generic cable has no manufacturer to state its construction, so it takes
    its core order from a named scheme and records which one it used. An
    authored `core_colours` is a stated construction and overrides the scheme.
    """
    _checked(ITF, name, A, "A")
    _checked(ITF, name, B, "B")
    if shield not in [None, "braid", "foil"]:
        fail("%s: shield must be braid, foil, or None" % name)
    assigned = allocation(ITF.fields, core_map)
    checked_cores = _core_colours(core_map, core_colours, assigned)
    # The scheme is consulted only when nothing more specific was stated, so a
    # cable with a construction of its own never has to fit a transcribed table.
    from_scheme = checked_cores == None and colours == None
    checked = None if checked_cores != None else [colour(code) for code in
        (din47100(len(ITF.fields)) if from_scheme else colours)]
    cores = [
        Conductor("A." + assigned[f], "B." + assigned[f], kind = "core",
            attributes = {"gauge": "gauge", "length": "length"},
            fixed = {"colour": checked_cores[assigned[f]] if core_map != None else checked[i]} |
                ({"core": assigned[f], "circuit": f} if core_map != None else {}))
        for i, f in enumerate(ITF.fields)
    ]
    screen = [Screen("A.S", "B.S", attributes = {"length": "length"})] if shield else []
    ends = {"A." + assigned[f]: A[f] for f in ITF.fields} | {"B." + assigned[f]: B[f] for f in ITF.fields}
    shielded = {"A.S": shd.a, "B.S": shd.b} if shield and shd != None else {}
    Type = ComponentType("pf.Cable",
        pins = {pin: Net for pin in ends} | ({"A.S": Net, "B.S": Net} if shield else {}),
        attributes = {"gauge": Attribute(mm2), "length": Attribute(mm)},
        part = {"kind": "cable", "spec": {"cores": len(ITF.fields), "gauge": gauge,
                "shield": shield, "twisted": twisted, "jacket": jacket} |
                ({"colour_scheme": "DIN 47100"} if from_scheme else {})},
        purpose = "%d cores, %s jacket" % (len(ITF.fields), jacket),
        doc = _CABLE_DOC,
        links = cores + screen)
    return Type(name, pins = ends | shielded, tag = tag, gauge = gauge, length = length)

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
    Type = ComponentType("pf.Connector",
        pins = {"face." + assigned[f]: Net for f in ITF.fields} | {"back." + assigned[f]: Net for f in ITF.fields},
        part = {"kind": "connector", "gender": gender},
        purpose = gender + " mating connector",
        doc = _CONNECTOR_DOC,
        symbol = symbol,
        links = [Contact("face." + assigned[f], "back." + assigned[f]) for f in ITF.fields])
    x = Type(name, tag = tag,
        pins = {"face." + assigned[f]: face[f] for f in ITF.fields} | {"back." + assigned[f]: back[f] for f in ITF.fields})
    _connector_face(face, gender, x, pinout = assigned if pinout != None else {})
    return x
