"""Authoring helpers for the `mating` aspect: a connector's face and what its
manufacturer states about it.

These record what a manufacturer states, in the units it states it. Nothing
here is inferred: two housings are a pair as products because a record says
they mate and says how their cavities correspond, never because they have the
same number of ports or opposite genders. A port accepts a wire because
its accepted sizes say so, never because two numbers in different unit
systems happen to be close.

Which two connectors are a pair as wired is not stated at all. It is derived:
two faces whose ports sit on the same nets are mated. Which wire sits in which
cavity is derived the same way, from the port's own net: its mating end is
on the face, and what shares a net with its other end is the wire.

What is absent is absent. An empty accepted-size list means nobody has said,
which a check reports as insufficient information rather than as a pass.

What a port takes is a `Landing`, stated per port on the component type.
It is the same record for a terminal block's clamping point as for a crimp
port, so the check and the choice of ferrule read one fact.
"""

_ROLES = ["plug", "receptacle"]
_GENDERS = ["male", "female"]

def _size(value, label):
    if not hasattr(value, "unit") or not hasattr(value, "value"):
        fail(label + " must be a quantity such as awg(20) or mm2(0.5)")
    return {"value": value.value, "unit": value.unit}

def _sizes(gauge, label):
    """Accepted conductor sizes: each a size as listed, or a (one end, other
    end) range in one unit."""
    if type(gauge) != "list":
        fail(label + " must be a list of sizes and (from, to) ranges")
    out = []
    for entry in gauge:
        if type(entry) == "tuple":
            if len(entry) != 2:
                fail(label + ": a range is a (from, to) pair")
            ends = [_size(entry[0], label), _size(entry[1], label)]
            if ends[0]["unit"] != ends[1]["unit"]:
                fail(label + ": a range is in one unit")
            out.append({"range": ends})
        else:
            out.append({"size": _size(entry, label)})
    return out

def _range(value, label):
    if type(value) not in ["list", "tuple"] or len(value) != 2:
        fail(label + " must be a (smallest, largest) pair")
    low, high = _size(value[0], label), _size(value[1], label)
    if low["unit"] != high["unit"] or low["value"] > high["value"]:
        fail(label + " must be two values in one unit, smallest first")
    return [low, high]

_STRANDINGS = ["solid", "stranded", "fine"]

def _offers(termination, label):
    """The termination types a form or a landing names, as their record: each
    one's sizes and parts. One type, or a list of types of one form."""
    types = termination if type(termination) == "list" else [termination]
    if not types or not all([type(t) == "termination_type" for t in types]):
        fail(label + " names termination types, as values: Bare, FERRULE_05, FERRULES; " +
             "never a form's name in a string")
    if len({t.form: True for t in types}) != 1 or len({t.takes: True for t in types}) != 1:
        fail(label + ": its termination types are of one form and take one number of ends")
    return types[0].form, types[0].takes, [{"gauge": t.gauge, "parts": t.parts} for t in types]

def Form(termination, stranding = None, conductors = None, gauge = []):
    """One way a conductor end may be finished to land here, and the
    termination types that serve it.

    A landing lists its forms in its order of preference: given a conductor
    alone, the port takes the first form that takes it, with the first of its
    termination types whose size fits. A form none of whose types fits the
    conductor is passed over for the next.

    Args:
      termination: a termination type, or a list of them of one form, as
        values: `Bare`, `FERRULES`, `TWIN_FERRULES`, `RING_LUG_M5`.
      stranding: the stranding it is for: `solid`, `stranded` or `fine`.
      conductors: how many conductors it puts into one landing; by default
        as many as its termination types take, 2 for a twin ferrule. Two
        bare ends in one clamp are `Form(Bare, conductors = 2)`.
      gauge: the sizes the port takes this way, as `Landing` lists them.

    Examples:

    ```python
    Form(FERRULES, stranding = "fine", gauge = [(mm2(0.25), mm2(2.5))])
    ```
    """
    form, takes, offers = _offers(termination, "a form")
    record = {"termination": form, "terminations": offers}
    if stranding != None:
        if stranding not in _STRANDINGS:
            fail("stranding must be one of: " + ", ".join(_STRANDINGS))
        record["stranding"] = stranding
    if conductors == None:
        conductors = takes
    if type(conductors) != "int" or conductors < 1:
        fail("conductors must be a positive whole number")
    if conductors != 1:
        record["conductors"] = conductors
    if gauge:
        record["gauge"] = _sizes(gauge, "form gauge")
    return record

"""A landing's `insulation` for a clamp that takes any insulation, as
opposed to one nobody stated.
"""
UNLIMITED = "unlimited"

def Landing(gauge = [], insulation = None, strip = None, conductors = 1, forms = [], contact = None, source = None):
    """What one port takes, as its manufacturer states it, in its own units.

    A terminal block's clamping point and the crimp contact behind a connector
    cavity are both a landing: the check that verifies a wire and the pass that
    finishes its end read this one record. What is absent is absent: a
    check reports it as insufficient, never as a pass.

    A landing says which of three kinds its port is. A port with no landing
    takes a net only, as a mating face does: nothing lands there. A landing
    with a `contact` is a cavity whose contact the connector brings: it takes
    a net or a conductor, puts its contact on every end that lands, bills it
    with the connector, and refuses a termination a layout sheet states. A landing
    with `forms`, or with none, takes a net, a conductor or a termination:
    a conductor that names it alone gets the first form that takes it, and
    with no form the layout sheet states the termination or a finding says
    nothing does.

    Args:
      gauge: conductor sizes: a size as listed (`mm2(0.5)`), or a range
        (`(mm2(0.25), mm2(4))`, or `(awg(24), awg(12))` either way round).
      insulation: the (smallest, largest) diameter a crimp barrel closes over,
        or `UNLIMITED` for a clamp that takes any; left out, nobody has said.
      strip: the strip length, or its (shortest, longest) range, in mm.
      conductors: how many separate conductors the port takes.
      forms: the ways an end may be finished to land here, `Form(...)`, in
        the order the port takes them.
      contact: the contact the connector brings, a termination type such as
        `Crimp(...)`; its sizes are the landing's unless `gauge` says.
      source: where the figures came from: a page, a table.

    Examples:

    ```python
    POINT = Landing(gauge = [(mm2(0.14), mm2(2.5))], insulation = UNLIMITED,
        strip = (mm(8), mm(10)), forms = [Form(Bare, stranding = "solid")])
    CAVITY = Landing(contact = DEMO_CONTACT, insulation = (mm(1.3), mm(2.1)))
    ```
    """
    if type(conductors) != "int" or conductors < 1:
        fail("conductors must be a positive whole number")
    landing = {"conductors": conductors}
    if contact != None:
        if forms:
            fail("a landing states the contact its connector brings or the forms a sheet may " +
                 "state, never both")
        form, takes, offers = _offers(contact, "a landing's contact")
        if takes != 1 or type(contact) == "list":
            fail("a landing's contact is one termination type that takes one end")
        landing["contact"] = {"termination": form} | offers[0]
        if not gauge:
            landing["gauge"] = offers[0]["gauge"]
    if gauge:
        landing["gauge"] = _sizes(gauge, "landing gauge")
    if insulation == UNLIMITED:
        landing["insulation"] = UNLIMITED
    elif insulation != None:
        landing["insulation"] = _range(insulation, "insulation")
    if strip != None:
        landing["strip"] = _range(strip, "strip length")
    if type(forms) != "list":
        fail("forms must be a list of Form(...)")
    if forms:
        landing["forms"] = forms
    if source != None:
        landing["source"] = source
    return landing

def Mating(face, family = None, role = None, key = None, shell = None, cavities = [],
           mates_with = [], correspondence = {}, gender = None,
           allocation = {}, arrangement = None, source = None):
    """One mating face of a connector, as the `mating` aspect records it.

    A check requires both housings to state the pairing, because a pairing only
    one side agrees with is not a pairing. What the port in each cavity
    takes is the type's landing table, on the port behind the cavity; a cavity
    with none has no port anybody specified.

    Args:
      face: the ports that meet the other connector.
      family: the connector family, as its manufacturer names it.
      role: `plug` or `receptacle`.
      key: the keying, where the family has several.
      shell: the shell size or style.
      cavities: the housing's cavities, one per face port, in the same order.
      mates_with: face identities, `face_id(...)`, this housing is stated to mate.
      correspondence: this housing's cavity to the cavity it meets there.
      gender: `male` or `female`.
      allocation: the port designations a generic housing was allocated.
      arrangement: the cavity layout two faces must share to mate, as the
        standard or the maker names it, `11-35`.
      source: where the statement came from.

    Examples:

    ```python
    mating = Mating(face = ["face.1", "face.2"], family = "demo-4", role = "plug",
        cavities = ["1", "2"], mates_with = [face_id("demo-4", "receptacle")],
        correspondence = {"1": "1", "2": "2"})
    ```
    """
    if type(face) != "list" or not face or not all([type(port) == "string" and port for port in face]):
        fail("a mating face needs the list of ports that mate")
    if len(face) != len({port: True for port in face}):
        fail("a port is on the mating face twice")
    if family != None and (type(family) != "string" or not family.strip()):
        fail("a mating family is a nonempty name")
    if role != None and role not in _ROLES:
        fail("housing role must be one of: " + ", ".join(_ROLES))
    if gender != None and gender not in _GENDERS:
        fail("connector gender must be male or female")
    if type(cavities) != "list" or not all([type(cavity) == "string" and cavity.strip() for cavity in cavities]):
        fail("cavity designations must be nonempty strings")
    if len(cavities) != len({cavity: True for cavity in cavities}):
        fail("duplicate cavity in the layout")
    if cavities and len(cavities) != len(face):
        fail("a face has one cavity per port, in the same order")
    if type(mates_with) != "list" or not all([type(id) == "string" for id in mates_with]):
        fail("mates_with must be a list of face identities")
    for cavity in correspondence:
        if cavity not in cavities:
            fail("correspondence names cavity " + cavity + ", which this housing does not have")
    stated = {"face": face}
    for name, value in [("family", family), ("role", role), ("key", key), ("shell", shell),
                        ("gender", gender), ("arrangement", arrangement), ("source", source)]:
        if value != None:
            stated[name] = value
    for name, value in [("cavities", cavities), ("mates_with", mates_with),
                        ("correspondence", correspondence), ("allocation", allocation)]:
        if value:
            stated[name] = value
    return stated

def face_id(family, role, key = None):
    """The name a compatible housing has to use in its `mates_with`.

    Args:
      family: the connector family.
      role: `plug` or `receptacle`.
      key: the keying; `-` when there is none.

    Examples:

    ```python
    face_id("demo-4", "receptacle", "A")  # "demo-4/receptacle/A"
    ```
    """
    if role not in _ROLES:
        fail("housing role must be one of: " + ", ".join(_ROLES))
    return "%s/%s/%s" % (family, role, key if key != None else "-")
