"""Wiring by rule: the one policy a project states so that its sheets need
not state their conductors.

A sheet says which ports must be one: its nets. Where an assembly has a
policy, `pf-wiring` adds the connections that build those nets: which ports a
conductor joins, its colour and its gauge. A derived conductor is a connection
of the policy's conductor type, like an authored one, marked as derived; the
net stays as the sheet stated it. A net the sheet builds itself, by stating
one conductor on it, is left alone.

    load("@pf/wiring.star", "Star", "WiringPolicy")
    load("@hardware/cables.star", "HookupWire")

    ControlWiring = WiringPolicy(
        conductor = HookupWire,
        gauge = mm2(0.5),
        colour = {"dc24v": "RD", "dc0v": "BU", "pe": "GNYE"},
        default_colour = "WH",
        strategy = Star(hub = "terminal-block"))

    Cabinet(name = "CAB-IO", wiring = ControlWiring)

The colours are a project's convention, not a norm.
"""

def Star(hub = "terminal-block"):
    """Build a net as a star: one conductor from a hub to every other group of
    points on it.

    Args:
      hub: the hub is the group with a part whose kind contains this, and the
        most free points; without one, the groups are chained.

    Examples:

    ```python
    WiringPolicy(conductor = HookupWire, gauge = mm2(0.5), strategy = Star())
    ```
    """
    if type(hub) != "string" or not hub:
        fail("Star(hub = ...) names a part kind, such as \"terminal-block\"")
    return {"kind": "star", "hub": hub}

def Chain():
    """Build a net as a chain, from group to group in path order.

    Examples:

    ```python
    WiringPolicy(conductor = HookupWire, gauge = mm2(0.5), strategy = Chain())
    ```
    """
    return {"kind": "chain"}

_ENDS = ["ferrule-if-stranded", "ferrule", "bare-if-allowed"]

def WiringPolicy(conductor, gauge, colour = {}, default_colour = None, strategy = None, designators = "W{n}",
                 ends = "ferrule-if-stranded", catalogue = []):
    """How an assembly's nets are built when its sheets do not say.

    An assembly takes it as `Cabinet(wiring = ...)`, and every assembly inside
    it that states none of its own follows it. `pf lock` ports the conductors it
    derives, so a later change to a rule or a sheet is a finding and a diff.

    Args:
      conductor: a conductor type with `colour` and `gauge` attributes; every
        derived conductor is one.
      gauge: every derived conductor's size.
      colour: a net class to the colour of a conductor on a node of that
        class.
      default_colour: the colour on any other node.
      strategy: `Star()` or `Chain()`; a star by default.
      designators: how derived conductors are named, `{n}` from 1, skipping
        names already taken.
      ends: how an end nobody terminated is finished, among the forms its
        landing allows: `ferrule-if-stranded` (bare if solid), `ferrule`, or
        `bare-if-allowed`.
      catalogue: the parts to choose from, each `{"form": ..., "gauge": ...,
        "part": Part(...)}`; with none, nothing is terminated by rule.

    Examples:

    ```python
    ControlWiring = WiringPolicy(conductor = HookupWire, gauge = mm2(0.5),
        colour = {"dc24v": "RD", "dc0v": "BU"}, default_colour = "WH", catalogue = FERRULES)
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
    if type(colour) != "dict" or not all([type(k) == "string" and type(v) == "string" for k, v in colour.items()]):
        fail("colour maps a net class to a colour code")
    if default_colour != None and type(default_colour) != "string":
        fail("default_colour is a colour code")
    if type(designators) != "string" or "{n}" not in designators:
        fail("designators must contain {n}")
    if ends not in _ENDS:
        fail("ends must be one of: " + ", ".join(_ENDS))
    if type(catalogue) != "list" or not all([type(e) == "dict" and "form" in e and "part" in e for e in catalogue]):
        fail("catalogue lists entries with a form, a gauge and a part")
    return {
        "pf": "wiring-policy",
        "conductor": described,
        "gauge": {"value": gauge.value, "unit": gauge.unit},
        "colour": colour,
        "default_colour": default_colour,
        "strategy": strategy if strategy != None else Star(),
        "designators": designators,
        "ends": ends,
        "catalogue": catalogue,
    }
