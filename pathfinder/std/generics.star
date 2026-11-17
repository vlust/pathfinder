"""Generic hardware sized by an interface: a cable with one conductor per field
and a mating connector with one port per field.

The interface only decides how many conductors or ports there are and what
they are called. A cable is one part, and each of its conductors a connection
that names it; a connector is one component whose ports are grouped by side
(`face.*`, `back.*`), with one net per port.
"""
load("@pf/domains.star", "words")
load("@pf/quantities.star", "mm", "mm2")
load("@pf/colours.star", "colour", "din47100")
load("@pf/allocation.star", "allocation")
load("@pf/symbols.star", _connector_symbol = "connector")

load("@pf/harness.star", _cable = "cable")

def _checked(ITF, name, value, label):
    if type(value) == "component":
        missing = [field for field in ITF.fields if not hasattr(value, field)]
        if missing:
            fail("%s of %s is a part with no port for %s" % (label, name, ", ".join(missing)))
        return
    if type(value) == "dict":
        if sorted(value.keys()) != sorted(ITF.fields):
            fail("%s of %s gives a port for %s; the interface has the fields %s" % (
                label, name, ", ".join(sorted(value.keys())), ", ".join(ITF.fields)))
        return
    if not conforms(value, ITF):
        fail("interface mismatch for %s of %s: expected a bundle of fields %s, or a port for each" % (label, name, ", ".join(ITF.fields)))

def _field(value, field):
    return value[field] if type(value) == "dict" else getattr(value, field)

def _conductor_colours(conductor_map, conductor_colours, assigned):
    if conductor_map == None:
        if conductor_colours != None:
            fail("conductor_colours requires conductor_map")
        return None
    if conductor_colours == None or sorted(conductor_colours.keys()) != sorted(assigned.values()):
        fail("allocated cable needs conductor_colours for every physical conductor")
    for id, code in conductor_colours.items():
        if type(code) != "string" or not code.strip():
            fail("conductor_colours: %s %s has no colour" % (words("electrical")["built"], id))
    return {id: colour(code) for id, code in conductor_colours.items()}

_CONNECTOR_DOC = """One mating face and its back connections.

`face.*` ports mate, `back.*` ports are wired inside the assembly, and one net
per port joins each pair. Two connectors whose faces sit on the same nets
are a mated pair; whether they are one male and one female is a check's
question, not a rule of the drawing."""

def Cable(name, ITF, A, B, conductor_map = None, gauge = mm2(0.5), shield = None, twisted = True,
          jacket = "PUR", length = mm(0), colours = None, conductor_colours = None,
          aS = None, bS = None, tag = None):
    """A generic cable with one conductor per field of `ITF`, from end A to
    end B.

    A generic cable has no manufacturer to state its construction, so it takes
    its conductor order from DIN 47100 and records the scheme it used in its
    part. An authored `conductor_colours` is a stated construction and overrides
    the scheme. Each conductor is a connection, `W1/7`, with its colour,
    gauge, length and, when allocated, its circuit. Assignments are design
    data, not a manufacturer's validation.

    An end is an interface instance, whose field's net each conductor lands
    on; a connector made by `Connector` with no `back`, whose back port
    for each field it lands on; or a port for each field,
    `{"p": x1.back1, "n": x1.back2}`.

    Args:
      name: the cable's name.
      ITF: the interface its conductors carry, one per field.
      A: what end A lands on: an interface instance, a connector, or a port
        per field.
      B: what end B lands on.
      conductor_map: field to conductor designation, every field once, as
        `allocation` checks it; without it each is named after its field.
      gauge: every conductor's cross-section.
      shield: an overall screen, `braid` or `foil`, one more conductor.
      twisted: whether the conductors are twisted, recorded in the part.
      jacket: the jacket material, recorded in the part.
      length: the cut length.
      colours: conductor colours in field order, when there is no allocation.
      conductor_colours: conductor designation to colour, required with `conductor_map`.
      aS: what the screen's end A lands on.
      bS: what the screen's end B lands on.
      tag: the cable's tag on drawings.

    Examples:

    ```python
    Cable(name = "W1", ITF = Signals, A = source, B = destination,
        conductor_map = {"enable": "7", "return_": "2"},
        conductor_colours = {"7": "GN", "2": "BN"}, length = mm(1200))
    ```
    """
    _checked(ITF, name, A, "A")
    _checked(ITF, name, B, "B")
    if shield not in [None, "braid", "foil"]:
        fail("%s: shield must be braid, foil, or None" % name)
    if shield == None and (aS != None or bS != None):
        fail("%s: aS and bS land a shield, and this cable has none" % name)
    assigned = allocation(ITF.fields, conductor_map)
    checked_conductors = _conductor_colours(conductor_map, conductor_colours, assigned)
    # The scheme is consulted only when nothing more specific was stated, so a
    # cable with a construction of its own never has to fit a transcribed table.
    from_scheme = checked_conductors == None and colours == None
    checked = None if checked_conductors != None else [colour(code) for code in
        (din47100(len(ITF.fields)) if from_scheme else colours)]
    conductors = {
        assigned[f]: {"gauge": gauge,
            "colour": checked_conductors[assigned[f]] if conductor_map != None else checked[i]} |
           ({"circuit": f} if conductor_map != None else {})
        for i, f in enumerate(ITF.fields)
    }
    ends_a = {assigned[f]: _field(A, f) for f in ITF.fields}
    ends_b = {assigned[f]: _field(B, f) for f in ITF.fields}
    if shield:
        conductors["S"] = {"layers": [shield], "encloses": [assigned[f] for f in ITF.fields]}
        ends_a["S"], ends_b["S"] = aS, bS
    return _cable(name, conductors, length, ends_a = ends_a, ends_b = ends_b,
        record = {"name": "pf.Cable", "by": "conductor",
                  "doc": "A generic cable, one conductor per field of an interface."},
        part = {"spec": {"conductors": len(ITF.fields), "gauge": gauge,
                "shield": shield, "twisted": twisted, "jacket": jacket} |
                ({"colour_scheme": "DIN 47100"} if from_scheme else {})},
        purpose = "%d conductors, %s jacket" % (len(ITF.fields), jacket),
        tag = tag)

def Connector(name, ITF, face, gender, back = None, pins = None, tag = None):
    """A generic mating connector with one port per field of `ITF`,
    `face.*` to `back.*`.

    Each port is one net joining its mating end and the end a conductor
    lands on. Two connectors whose faces sit on the same nets are a mated
    pair; whether their port assignments and genders agree is a check's finding, not
    an evaluation error. Each back port is also reached by its field,
    `X1.loop_p`, so a cable can land on the connector itself:
    `Cable(..., A = X1)`.

    Args:
      name: the connector's name.
      ITF: the interface its ports carry.
      face: the interface instance its mating face is on.
      back: the interface instance its back ports are on; left out, they
        are on nothing until a conductor lands on them.
      gender: `male` or `female`, recorded in its part.
      pins: field to pin designation, every field once; without it each
        pin is named after its field.
      tag: the connector's tag on drawings.

    Examples:

    ```python
    Connector(name = "J1", ITF = Signals, face = mating, back = internal,
        gender = "female", pins = {"enable": "7", "return_": "2"})
    ```
    """
    _checked(ITF, name, face, "face")
    if back != None:
        _checked(ITF, name, back, "back")
    if gender not in ["male", "female"]:
        fail("%s: connector gender must be male or female" % name)
    assigned = allocation(ITF.fields, pins)
    # Drawing anchors are not port numbers: rows are numbered, and bound to the
    # allocated ports in field order.
    fields = sorted(ITF.fields) if pins == None else ITF.fields
    symbol = _connector_symbol(len(ITF.fields), gender)(
        **({"face%d" % (i + 1): "face." + assigned[f] for i, f in enumerate(fields)} |
           {"back%d" % (i + 1): "back." + assigned[f] for i, f in enumerate(fields)}))
    return Component(name,
        ports = {"face." + assigned[f]: face[f] for f in ITF.fields} |
               {"back." + assigned[f]: back[f] if back != None else None for f in ITF.fields},
        parameters = {f: "back." + assigned[f] for f in ITF.fields},
        # One net per port: its mating end and the end a wire lands on.
        nets = [{"name": assigned[f], "ports": ["face." + assigned[f], "back." + assigned[f]]}
                for f in ITF.fields],
        type = {"name": "pf.Connector", "doc": _CONNECTOR_DOC},
        attributes = {"gender": gender} | ({"tag": tag} if tag != None else {}),
        aspects = {
            "part": {"kind": "connector", "gender": gender},
            "presentation": {"purpose": gender + " mating connector", "symbol": {"default": symbol}},
            "mating": {"face": ["face." + assigned[f] for f in ITF.fields], "gender": gender} |
                      ({"allocation": assigned} if pins != None else {}),
        })
