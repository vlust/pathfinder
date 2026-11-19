"""Generic hardware sized by an interface: a mating connector with one port
per field.

The interface only decides how many ports there are and what they are
called. A connector is one component whose ports are grouped by side
(`face.*`, `back.*`), with one net per port. `connector(n, gender)` is the
same connector as a type for a count, for a sheet that writes each contact
out. A cable is a cable type of a library, generic ones too:
`@hardware/cables.star`.
"""
load("@pf/quantities.star", "mm", "mm2")
load("@pf/specs.star", "Landing")
load("@pf/allocation.star", "allocation")
load("@pf/symbols.star", _connector_symbol = "connector")


def _checked(ITF, name, value, label):
    if type(value) == "component":
        missing = [field for field in ITF.fields if not hasattr(value, field)]
        if missing:
            fail("%s of %s is a part with no port for %s" % (label, name, ", ".join(missing)))
        return
    if not conforms(value, ITF):
        fail("interface mismatch for %s of %s: expected a bundle of fields %s, or a part with a port for each" % (label, name, ", ".join(ITF.fields)))

_CONNECTOR_DOC = """One mating face and its back connections.

`face.*` ports mate, `back.*` ports are wired inside the assembly, and one net
per port joins each pair. Two connectors whose faces sit on the same nets
are a mated pair; whether they are one male and one female is a check's
question, not a rule of the drawing."""

def _connector_type(designations):
    """The type of a generic connector with these pins: one type per set of
    pins, as `din_cable(n)` makes one cable type per count, since a type
    lists the ports it has. `pf.Connector4` has pins 1 to 4; any other set
    is named by its pins, `pf.Connector(a, b)`.

    A conductor lands on each back port; a generic connector has no datasheet
    to say how it ends there, so the landing states no form. Its faces take a
    net only: they mate."""
    numbered = all([d.isdigit() for d in designations])
    pins = sorted(designations, key = lambda d: int(d)) if numbered else sorted(designations)
    if numbered and pins == [str(i + 1) for i in range(len(pins))]:
        name = "pf.Connector%d" % len(pins)
    else:
        name = "pf.Connector(%s)" % ", ".join(pins)
    generic = Landing(source = "generic: no datasheet behind it")
    return {"name": name, "doc": _CONNECTOR_DOC,
            "landing": {"back." + pin: generic for pin in pins}}

def Connector(name, ITF, face, gender, back = None, pins = None, tag = None):
    """A generic mating connector with one port per field of `ITF`,
    `face.*` to `back.*`.

    Each port is one net joining its mating end and the end a conductor
    lands on. Two connectors whose faces sit on the same nets are a mated
    pair; whether their port assignments and genders agree is a check's finding, not
    an evaluation error. Each back port is also reached by its field,
    `X1.loop_p`.

    Args:
      name: the connector's name.
      ITF: the interface its ports carry.
      face: the interface instance its mating face is on.
      back: the interface instance its back ports are on, each field a net
        or a conductor's end that lands there, `Signals(enable = w1.a7, ...)`;
        left out, each is on a net of its own.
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
        type = _connector_type([assigned[f] for f in ITF.fields]),
        attributes = {"gender": gender} | ({"tag": tag} if tag != None else {}),
        aspects = {
            "part": {"kind": "connector", "gender": gender},
            "presentation": {"purpose": gender + " mating connector", "symbol": {"default": symbol}},
            "mating": {"face": ["face." + assigned[f] for f in ITF.fields], "gender": gender} |
                      ({"allocation": assigned} if pins != None else {}),
        })

def connector(contacts, gender):
    """The generic mating connector with `contacts` contacts numbered 1 up,
    as a type, for a sheet that writes each contact out: as `din_cable(n)`
    makes a cable type for a count. Its instances are those `Connector`
    makes for pins 1 to n, `pf.Connector8` for eight, with a parameter for
    each contact's mating end and each's back, `face1` and `back1`.

    Args:
      contacts: how many, 1 to 64.
      gender: `male` or `female`, recorded in each instance's part.

    Examples:

    ```python
    MaleConnector8 = connector(8, "male")
    x1 = MaleConnector8("X1", face1 = cab.loop_p, back1 = w1.a1)
    ```
    """
    if type(contacts) != "int" or contacts < 1 or contacts > 64:
        fail("a generic connector has 1 to 64 contacts")
    if gender not in ["male", "female"]:
        fail("connector gender must be male or female")
    pins = [str(i + 1) for i in range(contacts)]
    parameters = ["face" + p for p in pins] + ["back" + p for p in pins]
    symbol = _connector_symbol(contacts, gender)(
        **({"face" + p: "face." + p for p in pins} | {"back" + p: "back." + p for p in pins}))

    def make(name, tag = None, **given):
        for key in given:
            if key not in parameters:
                fail("%s: a %d-contact connector has no %s; it takes face1 to face%d and back1 to back%d" % (
                    name, contacts, key, contacts, contacts))
        return Component(name,
            ports = {"face." + p: given.get("face" + p) for p in pins} |
                    {"back." + p: given.get("back" + p) for p in pins},
            # One net per contact: its mating end and the end a wire lands on.
            nets = [{"name": p, "ports": ["face." + p, "back." + p]} for p in pins],
            type = _connector_type(pins),
            attributes = {"gender": gender} | ({"tag": tag} if tag != None else {}),
            aspects = {
                "part": {"kind": "connector", "gender": gender},
                "presentation": {"purpose": gender + " mating connector", "symbol": {"default": symbol}},
                "mating": {"face": ["face." + p for p in pins], "gender": gender},
            })
    return make
