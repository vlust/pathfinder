"""Wiring by rule: the one policy a project states so that its sheets need
not state their conductors.

A sheet says which ports must be one: its nets. Where an assembly has a
policy, `pf-wiring` adds the connections that build those nets: which ports a
conductor joins, its colour and its gauge. A derived conductor is a connection
of the policy's conductor type, like an authored one, marked as derived; the
net stays as the sheet stated it. A net the sheet builds itself, by stating
one conductor on it, is left alone.

    load("@pf/wiring.star", "Star", "TERMINAL_BLOCKS", "WiringPolicy")
    load("@pf/colours.star", "BU", "GNYE", "RD", "WH")
    load("@hardware/cables.star", "HookupWire")

    ControlWiring = WiringPolicy(
        conductor = HookupWire,
        gauge = mm2(0.5),
        colour = {Dc24: RD, Dc0: BU, Pe: GNYE},
        default_colour = WH,
        strategy = Star(hub = TERMINAL_BLOCKS))

    Cabinet(name = "CAB-IO", wiring = ControlWiring)

The colours are a project's convention, not a norm.
"""

load("@pf/colours.star", _colour = "colour")

"""The parts a star's hub is chosen among: terminal blocks of every kind,
feed-through, ground and fuse, as their library's part kind says.
"""
TERMINAL_BLOCKS = {"pf": "part-kinds", "contains": "terminal-block"}

def Star(hub = TERMINAL_BLOCKS):
    """Build a net as a star: one conductor from a hub to every other group of
    points on it.

    Args:
      hub: the parts a hub is chosen among, `TERMINAL_BLOCKS`; the hub is
        the group with one of them and the most free points, and without
        one the groups are chained.

    Examples:

    ```python
    WiringPolicy(conductor = HookupWire, gauge = mm2(0.5), strategy = Star(hub = TERMINAL_BLOCKS))
    ```
    """
    if type(hub) != "dict" or hub.get("pf") != "part-kinds":
        fail("Star(hub = ...) takes the parts a hub is chosen among, such as TERMINAL_BLOCKS; got " + type(hub))
    return {"kind": "star", "hub": hub["contains"]}

def Chain():
    """Build a net as a chain, from group to group in path order.

    Examples:

    ```python
    WiringPolicy(conductor = HookupWire, gauge = mm2(0.5), strategy = Chain())
    ```
    """
    return {"kind": "chain"}

def _is_colour(value):
    return type(value) == "dict" and value.get("pf") == "colour"

def WiringPolicy(conductor, gauge, colour = {}, default_colour = None, strategy = None, designators = "W{n}"):
    """How an assembly's nets are built when its sheets do not say.

    It steers which conductors are derived and nothing else: how each end
    is finished is the business of the port it lands on, its type's
    `Landing`.

    An assembly takes it as `Cabinet(wiring = ...)`, and every assembly inside
    it that states none of its own follows it. `pf lock` ports the conductors it
    derives, so a later change to a rule or a sheet is a finding and a diff.

    Args:
      conductor: a conductor type with `colour` and `gauge` attributes; every
        derived conductor is one.
      gauge: every derived conductor's size.
      colour: a net type with a class to the colour of a conductor on a
        node of that class, `{Dc24: RD}`.
      default_colour: the colour on any other node, a value such as `WH`.
      strategy: `Star()` or `Chain()`; a star by default.
      designators: how derived conductors are named, `{n}` from 1, skipping
        names already taken in the assembly.

    Examples:

    ```python
    ControlWiring = WiringPolicy(conductor = HookupWire, gauge = mm2(0.5),
        colour = {Dc24: RD, Dc0: BU}, default_colour = WH)
    ```
    """
    if type(conductor) != "function":
        fail("conductor takes a conductor type, such as HookupWire")
    described = conductor(None, describe = True)
    if type(described) != "dict" or described.get("type", {}).get("by") != "conductor":
        fail("conductor must be a conductor type: ConductorType(...)")
    attributes = described["type"].get("attributes", {})
    for key in ["colour", "gauge"]:
        if key not in attributes:
            fail("the conductor type needs a %s attribute for the policy to set" % key)
    if not hasattr(gauge, "unit"):
        fail("gauge must be a quantity such as mm2(0.5)")
    if type(colour) != "dict":
        fail("colour maps a net type to a colour, {Dc24: RD}")
    by_class = {}
    for key, value in colour.items():
        if type(key) != "net_type" or key.netclass == None:
            fail("colour maps a net type with a class, such as Dc24, to a colour; got " +
                 (type(key) if type(key) != "net_type" else "a net type with no class"))
        if not _is_colour(value):
            fail("colour gives %s a colour value such as RD; got %s" % (key.netclass, type(value)))
        by_class[key.netclass] = _colour(value)
    if default_colour != None and not _is_colour(default_colour):
        fail("default_colour is a colour value such as WH; got " + type(default_colour))
    if type(designators) != "string" or "{n}" not in designators:
        fail("designators must contain {n}")
    return {
        "pf": "wiring-policy",
        "conductor": described,
        "gauge": {"value": gauge.value, "unit": gauge.unit},
        "colour": by_class,
        "default_colour": _colour(default_colour) if default_colour != None else None,
        "strategy": strategy if strategy != None else Star(),
        "designators": designators,
    }
