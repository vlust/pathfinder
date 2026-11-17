"""Physical cable definitions: conductors, twist groups, screens and drains.

A cable is a part of its own, bought, listed and routed as one thing, and
each of its conductors is a connection that names it. A product of one
conductor and no screen is no cable: each is only a connection. Pairs
describe construction, never continuity. A screen is a conductor of its
cable too, foil or braid around the others, with no colour of its own; its
drain lies against it for the whole length, so landing the drain is landing
the screen, and the cable has one screen end per side.
"""
load("@pf/components.star", "ConductorType", "Attribute")
load("@pf/colours.star", _colour = "colour")
load("@pf/text.star", "clean")
load("@pf/domains.star", "words")

# What the electrical domain calls what builds a connection, for errors.
_BUILT = words("electrical")["built"]

def Conductor(colour, gauge, insulation = None, stranding = None):
    """One conductor of a cable product, as its datasheet states it.

    Args:
      colour: a code `colour` accepts, which the viewer can paint.
      gauge: its size, `mm2(...)` or `awg(...)`.
      insulation: the insulation's outside diameter in mm, when the datasheet
        gives it; a port may take the gauge and not close over it.
      stranding: `solid`, `stranded` or `fine`, which decides how an end is
        finished.

    Examples:

    ```python
    conductors = {"1": Conductor("WHBU", awg(24)), "2": Conductor("BUWH", awg(24), stranding = "fine")}
    ```
    """
    # A conductor states a code the viewer can actually paint, so an
    # unreadable colour is an authoring error rather than a grey line
    # nobody can explain.
    checked = _colour(colour)
    if not hasattr(gauge, "unit") or gauge.unit not in ["mm2", "AWG"] or gauge.value < 0 or (gauge.unit == "mm2" and gauge.value == 0):
        fail("{built} gauge must be positive mm2 or a valid AWG size".format(built = _BUILT))
    # Insulation diameter is a separate limit from conductor size: a port
    # can accept the gauge and still not close over the insulation. It stays
    # absent unless a datasheet supplies it.
    if insulation != None and (not hasattr(insulation, "unit") or insulation.unit != "mm" or insulation.value <= 0):
        fail("{built} insulation diameter must be a positive mm value".format(built = _BUILT))
    # Stranding decides how an end is finished: a solid conductor goes into a
    # push-in clamp bare, a stranded one takes a ferrule. Absent unless known.
    if stranding not in [None, "solid", "stranded", "fine"]:
        fail("{built} stranding is solid, stranded or fine".format(built = _BUILT))
    return {"colour": checked, "gauge": gauge} | ({"insulation": insulation} if insulation != None else {}) | (
        {"stranding": stranding} if stranding != None else {})

def _single(type_name, conductor, part, datasheet, doc):
    """One conductor and nothing else: a connection type, with its colour and
    gauge fixed by the product."""
    fixed = {"colour": Attribute(str, default = conductor["colour"], allowed = [conductor["colour"]]),
             "gauge": Attribute(awg if conductor["gauge"].unit == "AWG" else mm2,
                                default = conductor["gauge"], allowed = [conductor["gauge"]])}
    for key in ["insulation", "stranding"]:
        if key in conductor:
            fixed[key] = Attribute(mm if key == "insulation" else str,
                default = conductor[key], allowed = [conductor[key]])
    Constructor = ConductorType(type_name,
        attributes = {"length": Attribute(mm, required = True)} | fixed,
        part = part, datasheet = datasheet, doc = doc)

    def instantiate(name, length = None, tag = None, a = None, b = None, describe = False):
        if describe:
            return Constructor(name, describe = True)
        if length == None or not hasattr(length, "unit") or length.unit != "mm" or length.value <= 0:
            fail(type_name + ": length must be positive mm")
        return Constructor(name, a = a, b = b, length = length, tag = tag)

    return instantiate

def cable(name, conductors, length, ends_a = {}, ends_b = {}, record = None, part = {}, purpose = None, tag = None):
    """One cable: the part, and one connection per conductor that lands
    anywhere, each naming the cable.

    A conductor whose two ends are both free is spare: it is no connection,
    and the cable's part record lists it. A conductor is designated by the
    cable and its own id, `W1/3`.

    Args:
      name: the cable's name.
      conductors: conductor id to its record: `colour`, `gauge` and the rest
        of what `Conductor` gives, or a screen's `layers` and `drain`.
      length: every conductor's cut length.
      ends_a: conductor id to what end A lands on, a port or a net.
      ends_b: conductor id to what end B lands on.
      record: the cable's type record, with a `name`.
      part: the cable's part record, beside `kind = "cable"`.
      purpose: what the cable is, shown under its name.
      tag: the cable's tag on drawings.

    Examples:

    ```python
    cable("W1", {"1": {"colour": "RD", "gauge": mm2(0.5)}}, mm(1200),
        ends_a = {"1": x1.p1}, ends_b = {"1": x2.p1})
    ```
    """
    unknown = [id for id in list(ends_a) + list(ends_b) if id not in conductors]
    if unknown:
        fail("%s: no {built} %s".format(built = _BUILT) % (name, unknown[0]))
    made = Component(name, ports = {}, type = record,
        attributes = {"length": length} | ({"tag": tag} if tag != None else {}),
        aspects = {"part": {"kind": "cable"} | part} |
                  {"presentation": {"kind": "cable"} | ({"purpose": purpose} if purpose != None else {})})
    for id, spec in conductors.items():
        a, b = ends_a.get(id), ends_b.get(id)
        if a == None and b == None:
            continue
        Connection([name, id], a = a, b = b, by = "conductor", designator = name + "/" + id,
            type = record["name"] if record != None else None, cable = made,
            attributes = {key: value for key, value in spec.items() if key != "id"} | {"length": length})
    return made

def CableType(type_name, conductors, pairs = {}, screens = {}, jacket = "", part = {}, datasheet = None, doc = None, parameters = {}):
    """Define a cable product: its conductors, how they are twisted and
    screened.

    The result is a constructor taking `name`, `length`, `tag` and the
    conductor ends. A cable of several conductors is a part of its own with
    one connection per conductor that lands; a product of one conductor and
    no screen is no cable, and each is one connection with ends `a` and `b`.
    Pair membership joins nothing. A drain lies against its screen, so the
    cable has one screen end per side, and landing the drain is landing it.
    Without a parameter an end is reached through `ends = {"A.1": ...}`.

    Args:
      type_name: the product's name, `library.Name`.
      conductors: conductor id to `Conductor(...)`.
      pairs: pair name to its two conductor ids.
      screens: screen id to `{"encloses": [...], "layers": ["foil", "braid"],
        "drain": id, "drain_gauge": awg(24)}`.
      jacket: the jacket material.
      part: the cable's part record.
      datasheet: an http(s) link to the product's page.
      doc: what the product is.
      parameters: a parameter for each conductor end, `{"a1": "A.1", "aS": "A.S"}`.

    Examples:

    ```python
    Belden9842 = CableType("hardware.Belden9842",
        conductors = {"1": Conductor("WHBU", awg(24)), "2": Conductor("BUWH", awg(24))},
        pairs = {"P1": ["1", "2"]}, parameters = {"a1": "A.1", "b1": "B.1"})
    Belden9842("W1", a1 = x1.p1, b1 = x2.p1, length = mm(2500))
    ```
    """
    if not conductors:
        fail("a cable needs at least one {built}".format(built = _BUILT))
    pair_for = {}
    for pair, members in pairs.items():
        if len(members) != 2 or members[0] == members[1]:
            fail("twisted pairs must contain two distinct {built}s".format(built = _BUILT))
        for id in members:
            if id not in conductors or id in pair_for:
                fail("unknown or multiply paired {built}: ".format(built = _BUILT) + id)
            pair_for[id] = pair
    records = {}
    drains = []
    for id, spec in conductors.items():
        checked = Conductor(spec["colour"], spec["gauge"], spec.get("insulation"), spec.get("stranding"))
        records[id] = checked | ({"pair": pair_for[id]} if id in pair_for else {})
    for screen, spec in screens.items():
        if any([key not in ["encloses", "layers", "drain", "drain_gauge"] for key in spec]):
            fail("undeclared screen construction attribute")
        if screen in records or screen in drains:
            fail("duplicate cable {built}: ".format(built = _BUILT) + screen)
        if not spec.get("encloses") or not all([id in conductors for id in spec["encloses"]]):
            fail("a screen must identify the {built}s it encloses".format(built = _BUILT))
        if not spec.get("layers") or not all([layer in ["foil", "braid"] for layer in spec["layers"]]):
            fail("screen layers must be foil or braid")
        # A screen has no colour and no gauge of its own. Where it has a
        # drain, what lands is the drain, so its end is the drain's size.
        records[screen] = {"layers": spec["layers"], "encloses": spec["encloses"]}
        drain = spec.get("drain")
        if drain != None:
            if drain in records or drain in drains:
                fail("duplicate cable {built}: ".format(built = _BUILT) + drain)
            drains.append(drain)
            gauge = spec.get("drain_gauge")
            Conductor("SN", gauge)
            records[screen] = records[screen] | {"drain": drain, "gauge": gauge}
    if not all([type(id) == "string" and id and not any([c in id for c in ["/", ":", ".", "#"]]) for id in list(records) + drains]):
        fail("cable {built} IDs must be simple nonempty strings".format(built = _BUILT))
    spec = {"conductors": conductors, "pairs": pairs, "screens": screens, "jacket": jacket}
    stated = {"type": type_name, "spec": spec} | part | \
             ({"datasheet": datasheet} if datasheet != None else {}) | \
             ({"doc": clean(doc)} if clean(doc) != None else {})
    if len(records) == 1 and not screens:
        if parameters:
            fail(type_name + ": a single {built}'s ends are a and b; it takes no parameters".format(built = _BUILT))
        return _single(type_name, list(conductors.values())[0], {"spec": spec} | part, datasheet, doc)

    known = [end + "." + id for end in ["A", "B"] for id in records]
    names = dict(parameters)
    if any([physical not in known for physical in names.values()]):
        fail("a cable parameter names an unknown {built} end; a drain is landed as its screen".format(built = _BUILT))
    if len(names.values()) != len({physical: True for physical in names.values()}):
        fail("two cable parameters name one {built} end".format(built = _BUILT))
    if any([parameter in known or parameter in ["name", "ends", "length", "tag"] for parameter in names]):
        fail("a cable parameter must not shadow a {built} end or a constructor parameter".format(built = _BUILT))
    record = {"name": type_name, "by": "conductor"} | ({"doc": clean(doc)} if clean(doc) != None else {}) | \
             ({"datasheet": datasheet} if datasheet != None else {})

    def instantiate(name, ends = {}, length = None, tag = None, describe = False, **given):
        # A type can be described without being instantiated: the library
        # listing reads what it makes.
        if describe:
            return {"kind": "cable", "aspects": {"part": stated}, "type": record}
        if length == None or not hasattr(length, "unit") or length.unit != "mm" or length.value <= 0:
            fail(type_name + ": length must be positive mm")
        landed = {"A": {}, "B": {}}
        for parameter, value in given.items():
            if parameter not in names:
                fail(type_name + ": unknown parameter " + parameter + "; expected " + ", ".join(sorted(names)))
            if names[parameter] in ends:
                fail(type_name + ": " + names[parameter] + " supplied through both ends and " + parameter)
        for physical, value in list(ends.items()) + [(names[p], v) for p, v in given.items()]:
            if physical not in known:
                fail(type_name + ": unknown {built} end ".format(built = _BUILT) + str(physical))
            end, id = physical.split(".", 1)
            landed[end][id] = value
        n = len(conductors)
        return cable(name, records, length, ends_a = landed["A"], ends_b = landed["B"],
            record = record, part = stated, tag = tag,
            purpose = ("%d conductor%s" % (n, "" if n == 1 else "s")) + (", screened" if screens else "") +
                      (", %s jacket" % jacket if jacket else ""))

    return instantiate
