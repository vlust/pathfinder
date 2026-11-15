"""Physical cable definitions: cores, twist groups, screens, and drain wires.

A cable with several conductors is a module of core components, built by
@pf/Cable.star; a single wire is one component with one net. Pairs describe
construction, never electrical continuity. A screen and its drain wire are
real conductors, at one potential along their whole length: the cable exposes
each screen end once, and the drain is internal to it.
"""
load("@pf/components.star", "ConductorType", "Attribute")
load("@pf/colours.star", _colour = "colour")
load("@pf/text.star", "clean")

_Cable = Module("@pf/Cable.star")

def Core(colour, gauge, insulation = None, stranding = None):
    # A core states a code the viewer can actually paint, so an unreadable
    """One conductor of a cable product, as its datasheet states it.

    Args:
      colour: a code `colour` accepts, which the viewer can paint.
      gauge: its size, `mm2(...)` or `awg(...)`.
      insulation: the insulation's outside diameter in mm, when the datasheet
        gives it; a contact may take the gauge and not close over it.
      stranding: `solid`, `stranded` or `fine`, which decides how an end is
        finished.

    Examples:

    ```python
    cores = {"1": Core("WHBU", awg(24)), "2": Core("BUWH", awg(24), stranding = "fine")}
    ```
    """
    # colour is an authoring error rather than a grey line nobody can explain.
    checked = _colour(colour)
    if not hasattr(gauge, "unit") or gauge.unit not in ["mm2", "AWG"] or gauge.value < 0 or (gauge.unit == "mm2" and gauge.value == 0):
        fail("core gauge must be positive mm2 or a valid AWG size")
    # Insulation diameter is a separate limit from conductor size: a contact
    # can accept the gauge and still not close over the insulation. It stays
    # absent unless a datasheet supplies it.
    if insulation != None and (not hasattr(insulation, "unit") or insulation.unit != "mm" or insulation.value <= 0):
        fail("core insulation diameter must be a positive mm value")
    # Stranding decides how an end is finished: a solid conductor goes into a
    # push-in clamp bare, a stranded one takes a ferrule. Absent unless known.
    if stranding not in [None, "solid", "stranded", "fine"]:
        fail("core stranding is solid, stranded or fine")
    return {"colour": checked, "gauge": gauge} | ({"insulation": insulation} if insulation != None else {}) | (
        {"stranding": stranding} if stranding != None else {})

def _wire(type_name, core, part, datasheet, doc):
    """One conductor and nothing else: a component, with one net."""
    fixed = {"colour": Attribute(str, default = core["colour"], allowed = [core["colour"]]),
             "gauge": Attribute(awg if core["gauge"].unit == "AWG" else mm2,
                                default = core["gauge"], allowed = [core["gauge"]])}
    if "insulation" in core:
        fixed["insulation"] = Attribute(mm, default = core["insulation"], allowed = [core["insulation"]])
    if "stranding" in core:
        fixed["stranding"] = Attribute(str, default = core["stranding"], allowed = [core["stranding"]])
    Constructor = ConductorType(type_name,
        attributes = {"length": Attribute(mm, required = True)} | fixed,
        part = part, datasheet = datasheet, doc = doc)

    def instantiate(name, length = None, tag = None, a = None, b = None, describe = False):
        # A type can be described without being instantiated, as
        # ComponentType's constructors can.
        if describe:
            return Constructor(name, describe = True)
        if length == None or not hasattr(length, "unit") or length.unit != "mm" or length.value <= 0:
            fail(type_name + ": length must be positive mm")
        ends = {key: value for key, value in [("a", a), ("b", b)] if value != None}
        return Constructor(name, length = length, tag = tag, **ends)

    return instantiate

def CableType(type_name, cores, pairs = {}, screens = {}, jacket = "", part = {}, datasheet = None, doc = None, pin_names = {}):
    """Define a cable product: its cores, how they are twisted and screened.

    The result is a constructor taking `name`, `length`, `tag` and the
    conductor ends. A cable of several conductors is a module with one
    component per core and screen; a cable of one core and no screen is a
    wire, one component with ends `a` and `b`. Pair membership joins nothing.
    A drain lies against its screen, so the two are one potential at each end
    and the cable exposes it once: landing the drain is landing the screen end.
    Without a parameter an end is reached through `pins = {"A.1": ...}`.

    Args:
      type_name: the product's name, `library.Name`.
      cores: core id to `Core(...)`.
      pairs: pair name to its two core ids.
      screens: screen id to `{"cores": [...], "layers": ["foil", "braid"],
        "drain": id, "drain_gauge": awg(24)}`.
      jacket: the jacket material.
      part: the cable's part record.
      datasheet: an http(s) link to the product's page.
      doc: what the product is.
      pin_names: a parameter for each conductor end, `{"a1": "A.1", "aS": "A.S"}`.

    Examples:

    ```python
    Belden9842 = CableType("hardware.Belden9842",
        cores = {"1": Core("WHBU", awg(24)), "2": Core("BUWH", awg(24))},
        pairs = {"P1": ["1", "2"]}, pin_names = {"a1": "A.1", "b1": "B.1"})
    Belden9842("W1", a1 = x1.p1, b1 = x2.p1, length = mm(2500))
    ```
    """
    if not cores:
        fail("a cable needs at least one core")
    pair_for = {}
    for pair, members in pairs.items():
        if len(members) != 2 or members[0] == members[1]:
            fail("twisted pairs must contain two distinct cores")
        for core in members:
            if core not in cores or core in pair_for:
                fail("unknown or multiply paired core: " + core)
            pair_for[core] = pair
    conductors = {}
    drains = []
    for core, spec in cores.items():
        checked = Core(spec["colour"], spec["gauge"], spec.get("insulation"))
        conductors[core] = {"id": core, "kind": "core"} | checked | ({"pair": pair_for[core]} if core in pair_for else {})
    for screen, spec in screens.items():
        if any([key not in ["cores", "layers", "drain", "drain_gauge"] for key in spec]):
            fail("undeclared screen construction attribute")
        if screen in conductors or screen in drains:
            fail("duplicate cable conductor: " + screen)
        if not spec.get("cores") or not all([core in cores for core in spec["cores"]]):
            fail("a screen must identify the cores it encloses")
        if not spec.get("layers") or not all([layer in ["foil", "braid"] for layer in spec["layers"]]):
            fail("screen layers must be foil or braid")
        conductors[screen] = {"id": screen, "kind": "screen", "layers": spec["layers"], "cores": spec["cores"]}
        drain = spec.get("drain")
        if drain != None:
            if drain in conductors or drain in drains:
                fail("duplicate cable conductor: " + drain)
            drains.append(drain)
            conductors[screen]["drain"] = {"id": drain} | Core("SN", spec.get("drain_gauge"))
    if not all([type(id) == "string" and id and not any([c in id for c in ["/", ":", ".", "#"]]) for id in list(conductors) + drains]):
        fail("cable conductor IDs must be simple nonempty strings")
    spec = {"cores": cores, "pairs": pairs, "screens": screens, "jacket": jacket}
    stated = {"kind": "cable", "type": type_name, "spec": spec} | part | \
             ({"datasheet": datasheet} if datasheet != None else {}) | \
             ({"doc": clean(doc)} if clean(doc) != None else {})
    if len(conductors) == 1 and not screens:
        if pin_names:
            fail(type_name + ": a single wire's ends are a and b; it takes no pin_names")
        return _wire(type_name, list(cores.values())[0], {"kind": "cable", "spec": spec} | part, datasheet, doc)

    ends = [end + "." + id for end in ["A", "B"] for id in conductors]
    names = dict(pin_names)
    if any([physical not in ends for physical in names.values()]):
        fail("cable pin_names refers to an unknown conductor end; a drain is internal to its screen")
    if len(names.values()) != len({physical: True for physical in names.values()}):
        fail("cable pin_names assigns a conductor end more than once")
    if any([parameter in ends or parameter in ["name", "pins", "length", "tag"] for parameter in names]):
        fail("cable pin_names must not shadow conductor ends or constructor parameters")
    Ends = interface(**{id: Net for id in conductors})

    def instantiate(name, pins = {}, length = None, tag = None, describe = False, **connections):
        if describe:
            return {"kind": "cable", "aspects": {"part": stated},
                    "type": {"name": type_name} | ({"doc": clean(doc)} if clean(doc) != None else {})}
        if length == None or not hasattr(length, "unit") or length.unit != "mm" or length.value <= 0:
            fail(type_name + ": length must be positive mm")
        landed = {"A": {}, "B": {}}
        for parameter, value in connections.items():
            if parameter not in names:
                fail(type_name + ": unknown parameter " + parameter + "; expected " + ", ".join(sorted(names)))
            if names[parameter] in pins:
                fail(type_name + ": " + names[parameter] + " supplied through both pins and " + parameter)
        for physical, value in list(pins.items()) + [(names[p], v) for p, v in connections.items()]:
            if physical not in ends:
                fail(type_name + ": unknown conductor end " + str(physical))
            end, id = physical.split(".", 1)
            landed[end][id] = value
        # An end nobody landed still has a potential of its own, named after
        # the cable, the end and the conductor.
        return _Cable(name, ITF = Ends, conductors = conductors, length = length,
            A = Ends([name, "A"], **landed["A"]), B = Ends([name, "B"], **landed["B"]),
            part = stated, tag = tag,
            purpose = ("%d cores" % len(cores)) + (", screened" if screens else "") +
                      (", %s jacket" % jacket if jacket else ""))

    return instantiate
