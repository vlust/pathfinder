"""Wiring by rule: the one policy a project states so that its sheets need
not state their conductors.

A sheet says which ports must be one: its nets. Where an assembly has a
policy, `pf-wiring` adds the connections that build those nets: which ports a
conductor joins, its colour and its size. A derived conductor is a connection
of the policy's conductor type, like an authored one, marked as derived; the
net stays as the sheet stated it. A conductor or a cable the layout sheet
states on a net is part of how it is built: the policy wires the rest of the
net around it, from the points it leaves free, and derives nothing on a net
whose stated conductors join it all. A mating face is joined by what mates
with it; the rest of its net is wired from the connector's other side.

    load("@pf/wiring.star", "Star", "WiringPolicy", "Wired")
    load("@pf/generics.star", "TERMINAL_BLOCK")
    load("@pf/colours.star", "BK", "BU", "GNYE", "RD", "WH")
    load("@hardware/cables.star", "HookupWire")

    ControlWiring = WiringPolicy(
        conductor = HookupWire,
        gauge = {AcL: mm2(1.5), AcN: mm2(1.5), Pe: mm2(1.5)},
        default_gauge = mm2(0.5),
        colour = {Dc24: RD, Dc0: BU, Pe: GNYE, AcL: BK, AcN: BU},
        default_colour = WH,
        strategy = Star(hub = TERMINAL_BLOCK))

    # F2 feeds the valve block at 6 A: its branch is wired in 1 mm2.
    Wired(valves_24v, gauge = mm2(1))

    Cabinet(name = "CAB-IO", wiring = ControlWiring)

The colours and sizes are a project's convention, not a norm. A derived
conductor takes what the layout sheet's `Wired` gives its net, else what the
policy gives its net's class, else the policy's default; a conductor the
sheet states is built as stated.
"""

load("@pf/colours.star", _colour = "colour")
load("@pf/components.star", "word_of")
load("@pf/generics.star", "TERMINAL_BLOCK")

def Star(hub = TERMINAL_BLOCK):
    """Build a net as a star: one conductor from a hub to every other group of
    points on it.

    Where the hub has fewer free points than the groups it feeds, the
    groups it has no point for are fed from groups with a point to spare:
    a net is wired once it has a free point for every end its conductors
    land, and one in every group. A net short of that is a finding that
    says, for the net as a whole, how many ends its conductors land, how
    many points it has, and how many more it needs; that many more on any
    of its groups settles it.

    Args:
      hub: the type a hub is chosen under, `TERMINAL_BLOCK` from
        `@pf/generics.star`, which takes every part under it, feed-through,
        PE, fuse and disconnect; the hub is the group with one of them and
        the most free points, and without one the groups are chained.

    Examples:

    ```python
    WiringPolicy(conductor = HookupWire, default_gauge = mm2(0.5), strategy = Star(hub = TERMINAL_BLOCK))
    ```
    """
    if type(hub) != "function":
        fail("Star(hub = ...) takes the type a hub is chosen under, such as TERMINAL_BLOCK from @pf/generics.star; got " +
             (repr(hub) if type(hub) == "string" else type(hub)))
    return {"kind": "star", "hub": word_of(hub)}

def Chain():
    """Build a net as a chain, from group to group in path order. Where a
    group in the middle has one free point, its neighbours are fed from a
    group with a point to spare, as a star's are.

    Examples:

    ```python
    WiringPolicy(conductor = HookupWire, default_gauge = mm2(0.5), strategy = Chain())
    ```
    """
    return {"kind": "chain"}

def _is_colour(value):
    return type(value) == "dict" and value.get("pf") == "colour"

def _is_size(value):
    return hasattr(value, "unit") and value.unit in ["mm2", "AWG"]

def _size(value):
    return {"value": value.value, "unit": value.unit}

def _by_class(what, mapping, example, valid, given, convert):
    # A net type with a class to a value, as `colour` and `gauge` map one.
    if type(mapping) != "dict":
        fail("%s maps a net type to %s, %s" % (what, given, example))
    by_class = {}
    for key, value in mapping.items():
        if type(key) != "net_type" or key.netclass == None:
            fail("%s maps a net type with a class, such as Dc24, to %s; got %s" % (what, given,
                 type(key) if type(key) != "net_type" else "a net type with no class"))
        if not valid(value):
            fail("%s gives %s %s; got %s" % (what, key.netclass, given, type(value)))
        by_class[key.netclass] = convert(value)
    return by_class

def WiringPolicy(conductor, gauge = {}, default_gauge = None, colour = {}, default_colour = None, strategy = None, designators = "W{n}"):
    """How an assembly's nets are built when its sheets do not say.

    It steers which conductors are derived and what they are, and nothing
    else: how each end is finished is the business of the port it lands
    on, its type's `Landing`.

    A derived conductor's size and colour follow the class of the net it
    builds, as a project's convention gives them: 400 V and earth heavier
    than 24 V, and 24 V heavier than a signal. One net that its class does
    not size or colour well, a fused branch, says so in its layout sheet with
    `Wired`; one conductor that has to be a particular way is stated there.

    An assembly takes it as `Cabinet(wiring = ...)`, and every assembly inside
    it that states none of its own follows it. `pf lock` ports the conductors it
    derives, so a later change to a rule or a sheet is a finding and a diff.

    Args:
      conductor: a conductor type with `colour` and `gauge` attributes; every
        derived conductor is one.
      gauge: a net type with a class to the size of a conductor on a node of
        that class, `{AcL: mm2(1.5), Pe: mm2(1.5)}`.
      default_gauge: the size on any other node, `mm2(0.75)`. A policy
        sizes its conductors by one of the two at least.
      colour: a net type with a class to the colour of a conductor on a
        node of that class, `{Dc24: RD}`.
      default_colour: the colour on any other node, a value such as `WH`.
      strategy: `Star()` or `Chain()`; a star by default.
      designators: how derived conductors are named, `{n}` from 1, skipping
        names already taken in the assembly.

    Examples:

    ```python
    ControlWiring = WiringPolicy(conductor = HookupWire,
        gauge = {AcL: mm2(1.5), AcN: mm2(1.5), Pe: mm2(1.5)}, default_gauge = mm2(0.5),
        colour = {Dc24: RD, Dc0: BU, Pe: GNYE}, default_colour = WH)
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
    if _is_size(gauge):
        fail("gauge maps a net type with a class to a size, {AcL: mm2(1.5)}; " +
             "a size for every net is default_gauge = %s(%s)" % (gauge.unit.lower(), gauge.value))
    sizes = _by_class("gauge", gauge, "{AcL: mm2(1.5)}", _is_size, "a size such as mm2(1.5)", _size)
    if default_gauge != None and not _is_size(default_gauge):
        fail("default_gauge is a conductor size such as mm2(0.75); got " + type(default_gauge))
    if not sizes and default_gauge == None:
        fail("a policy sizes the conductors it derives: gauge = {AcL: mm2(1.5)} by class, " +
             "default_gauge = mm2(0.75) for every other net")
    colours = _by_class("colour", colour, "{Dc24: RD}", _is_colour, "a colour value such as RD", _colour)
    if default_colour != None and not _is_colour(default_colour):
        fail("default_colour is a colour value such as WH; got " + type(default_colour))
    if type(designators) != "string" or "{n}" not in designators:
        fail("designators must contain {n}")
    return {
        "pf": "wiring-policy",
        "conductor": described,
        "gauge": sizes,
        "default_gauge": _size(default_gauge) if default_gauge != None else None,
        "colour": colours,
        "default_colour": _colour(default_colour) if default_colour != None else None,
        "strategy": strategy if strategy != None else Star(),
        "designators": designators,
    }

def Wired(*nets, gauge = None, colour = None):
    """Size or colour the conductors the wiring policy derives on these nets,
    where their class is not enough: a fused 24 V branch heavier than the
    rest of 24 V, a circuit fed from outside in orange.

    It is a statement of the layout sheet, about nets its schematic made,
    and it states no conductor: the policy still says which ports each
    derived conductor joins. A conductor the sheet states is built as
    stated, and a net is given in one `Wired` at most.

    Args:
      *nets: the nets, as values: `fused_k1`, never a name in a string.
      gauge: the size of each derived conductor on them, `mm2(1.5)`.
      colour: the colour of each, a value such as `OG`.

    Examples:

    ```python
    # F10 protects the valve branch at 6 A: it is wired in 1 mm2.
    Wired(valves_24v, gauge = mm2(1))
    ```
    """
    layout_only("Wired(...) says how a net is built")
    if not nets:
        fail("Wired names the nets it sizes or colours, Wired(fused_k1, gauge = mm2(1.5))")
    seen = []
    for one in nets:
        if type(one) != "net":
            fail("Wired takes nets, such as fused_k1; got " + type(one))
        if one.domain != "electrical":
            fail("Wired sizes conductors, and %s is a %s net" % (one.id, one.domain))
        if one in seen:
            fail("Wired names %s twice" % one.id)
        seen.append(one)
    if gauge == None and colour == None:
        fail("Wired gives the nets a gauge, a colour or both: Wired(fused_k1, gauge = mm2(1.5))")
    if gauge != None and not _is_size(gauge):
        fail("gauge is a conductor size such as mm2(1.5); got " + type(gauge))
    if colour != None and not _is_colour(colour):
        fail("colour is a colour value such as RD; got " + type(colour))
    stated = {"nets": list(nets)}
    if gauge != None:
        stated["gauge"] = _size(gauge)
    if colour != None:
        stated["colour"] = _colour(colour)
    aspect("pf.wired", stated, append = True)
