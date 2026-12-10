"""Reusable leaf component types with closed port and attribute declarations.

ComponentType returns a callable constructor. Definitions contain no hardware;
calling one creates exactly one physical Component. A type is written once to
the design's types table, whatever number of instances reference it.
"""
load("@pf/drawing.star", "symbol_uses")
load("@pf/text.star", "clean")
load("@pf/domains.star", "GROUPS", "words")
load("@pf/colours.star", _colour = "colour")

# The domains as net types, as the prelude has them: the prelude loads
# this file for `Channel`, so it does not read the prelude's names.
_NET = net("electrical")
_LINE = net("fluidic")
_LINK = net("network")

def _type_name(ty):
    """What a type is called in a type's record and in an error: a unit by
    its kind, `resistance`, or by its own unit where it is a kind alone,
    `mm`."""
    if type(ty) == "unit":
        return ty.kind
    for constructor, name in [(str, "string"), (int, "int"), (float, "float"),
                              (bool, "bool"), (list, "list"), (dict, "dict"), (Choice, "choice")]:
        if ty == constructor:
            return name
    fail("unsupported attribute type")

def _copy(value):
    if type(value) == "dict":
        return {key: _copy(item) for key, item in value.items()}
    if type(value) in ["list", "tuple"]:
        return [_copy(item) for item in value]
    return value

def _is_choice(value):
    return type(value) == "dict" and value.get("pf") == "choice"

def _matches(ty, value):
    if type(ty) == "unit":
        return (hasattr(value, "unit") and hasattr(value, "value") and value.unit in ty.units and
                type(value.value) in ["int", "float"])
    if ty == Choice:
        return _is_choice(value)
    return type(value) == _type_name(ty)

def _shown(value):
    """A value as a sheet reads it, in an error: a choice by its name, a
    quantity with its unit."""
    if _is_choice(value):
        return value["text"]
    if hasattr(value, "unit") and hasattr(value, "value"):
        return "%s %s" % (value.value, value.unit)
    return repr(value)

def _recorded(value):
    """A value as the design records it: a choice as its text, anything
    else as it is."""
    return value["text"] if _is_choice(value) else value

def Choice(kind, text):
    """One of the values a library offers for an attribute, as a value: a
    chip size, a dielectric, a package. A library exports each as a name,
    and a sheet passes the name, so a choice the library does not offer is
    a name Starlark does not know, at the sheet line. The design records
    its text.

    An attribute takes choices with `Attribute(Choice, allowed = [...])`,
    which lists the ones it takes.

    Args:
      kind: what it is a choice of, `"chip size"`; an error names it.
      text: what the design records, and how the part is known: `"0603"`.

    Examples:

    ```python
    CHIP_0603 = Choice("chip size", "0603")
    ```
    """
    if type(kind) != "string" or not kind.strip() or type(text) != "string" or not text.strip():
        fail("a choice is a kind and its text, both nonempty strings")
    return {"pf": "choice", "kind": kind, "text": text}

def Attribute(ty, default = None, required = False, allowed = None, doc = ""):
    """Declare one attribute of a component type: its type, and what an
    instance may or must give.

    A type's attributes are closed: an instance call with a name the type does
    not declare is an error, and so is a value of the wrong type, a missing
    required one, or one outside `allowed`. Lists and dicts are accepted, their
    contents unchecked. Passing None explicitly is refused.

    Args:
      ty: `str`, `int`, `float`, `bool`, `list`, `dict`, a unit, which
        stands for every quantity of its kind (`Attribute(ohm)` takes
        `kohm(14.7)`), or `Choice`, whose `allowed` lists the choices.
      default: the value an instance has when it gives none.
      required: an instance has to give one; it cannot also have a default.
      allowed: the only values it may take.
      doc: what the attribute means, shown with the type.

    Examples:

    ```python
    attributes = {"rating": Attribute(int, required = True),
                  "finish": Attribute(str, default = "tin", allowed = ["tin", "silver"]),
                  "resistance": Attribute(ohm, required = True)}
    ```
    """
    if ty == Choice and allowed == None:
        fail("an attribute of choices lists the ones it takes in allowed")
    if default != None and not _matches(ty, default):
        fail("attribute default does not match " + _type_name(ty))
    if required and default != None:
        fail("required attributes cannot have a default")
    if allowed != None and (type(allowed) != "list" or not all([_matches(ty, v) for v in allowed])):
        fail("allowed values must match the attribute type")
    if allowed != None and default != None and default not in allowed:
        fail("attribute default is not allowed")
    return {"type": ty, "default": default, "required": required, "allowed": allowed, "doc": doc}

# Python/Starlark keywords and constructor metadata cannot be port parameters.
_RESERVED = ["name", "pins", "ports", "jacks", "nets", "tag", "purpose", "datasheet", "part", "attributes",
    "aspects", "symbol", "representations", "mating", "model", "solid",
    "parameters", "type", "accessories", "fitted"]
_KEYWORDS = ["and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global",
    "if", "import", "in", "is", "lambda", "load", "nonlocal", "not", "or", "pass",
    "raise", "return", "try", "while", "with", "yield", "True", "False", "None"]

def _identifier(name):
    letters = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_"
    return (type(name) == "string" and bool(name) and name[0] in letters and
        all([name[i] in letters + "0123456789" for i in range(1, len(name))]) and
        name not in _KEYWORDS)

def _unreserved(marking):
    """A marking with what a port's name keeps for its path written as a
    hyphen: `T1/U` as `T1-U`."""
    for c in ["/", ":", "#"]:
        marking = marking.replace(c, "-")
    return marking

def _place(domain, physical, required, optional, doc):
    """One place a type declares in a domain: a marking on the part, or
    several, with what an instance owes it."""
    markings = physical if type(physical) == "list" else [physical]
    port = words(domain)["port"]
    if type(physical) == "list" and (len(physical) < 2 or len(physical) != len({m: True for m in physical})):
        fail("a parameter over several %ss names two or more different markings" % port)
    for m in markings:
        if type(m) != "string" or not m.strip() or m != m.strip():
            fail("a %s needs a marking, the text on the part, with nothing around it; got %r" % (port, m))
        reserved = [c for c in ["/", ":", "#"] if c in m]
        if reserved:
            fail(("a %s's marking cannot hold %s, which a port's name keeps for its path: " +
                  "write %r as %r, and keep the printed text in its doc, %s(%r, doc = %r)") % (
                port, " or ".join(reserved), m, _unreserved(m), port[:1].upper() + port[1:],
                _unreserved(m), "marked " + m))
        if any([c in m for c in ["\n", "\r", "\t"]]):
            fail("a %s's marking %r holds a control character" % (port, m))
    if type(required) != "bool" or type(optional) != "bool" or type(doc) != "string":
        fail("%s required and optional must be bool and doc must be string" % port)
    if required and optional:
        fail("a %s cannot be both required and optional" % port)
    return {"physical": physical, "domain": domain, "required": required, "optional": optional, "doc": doc}

def Pin(physical, required = False, optional = False, doc = "", earths = None):
    """An electrical port of a type, in its `pins` group, where a marking alone
    does not say enough: it must or may be left open, it has a doc, or it
    earths metal a person can touch.

    `pins = {"p": "1"}` already binds parameter `p` to marking 1; `Pin` adds
    what an instance owes it. Given a list of markings, the parameter puts one
    net on all of them: a distribution block whose clamps are interchangeable
    places of one node. A type may offer it beside a parameter for each of
    the same pins, and a sheet uses one or the other per pin, never both.
    Used as a conductor's end, it lands on one of its pins that has no
    conductor yet.

    Args:
      physical: the marking on the part, without `/`, `:`, `#` or whitespace,
        or a list of two or more markings.
      required: an instance has to connect it when it is made.
      optional: it may be left open without anyone having forgotten it, a spare
        supply point.
      doc: what the pin is for.
      earths: the exposed conductive part this pin is the earth point of,
        named as its maker names it: an enclosure's `"door"`, a contactor's
        `"heatsink"`. Every such pin of a design has to reach protective
        earth, a node of class `pe`, and the `exposed` check lists each one
        that does not.

    Examples:

    ```python
    pins = {"p": "1", "n": "2", "supply": Pin("Up", optional = True)}
    pins = {"p1": "1", "p2": "2", "p": ["1", "2"]}
    pins = {"door": Pin("PE door", earths = "door", doc = "the M8 earth stud welded to the door")}
    ```
    """
    place = _place("electrical", physical, required, optional, doc)
    if earths != None:
        if type(earths) != "string" or not earths.strip():
            fail("a pin earths an exposed conductive part, named as its maker names it, earths = \"door\"; got %r" % (earths,))
        if type(physical) == "list":
            fail("a pin that earths %s is one earth point, a marking, not a list" % earths)
        place["earths"] = earths.strip()
    return place

def Port(physical, required = False, optional = False, doc = ""):
    """A fluidic port of a type, in its `ports` group, where a marking alone
    does not say enough. It is `Pin` for the fluid domain.

    Args:
      physical: the marking on the part, or a list of two or more markings.
      required: an instance has to connect it when it is made.
      optional: it may be left open without anyone having forgotten it.
      doc: what the port is for.

    Examples:

    ```python
    ports = {"inlet": "P", "outlet": Port("A", doc = "to the consumer")}
    ```
    """
    return _place("fluidic", physical, required, optional, doc)

def Jack(physical, face, speed = None, shielded = None, required = False, optional = False, doc = ""):
    """A network port of a type, in its `jacks` group: a socket a cord's
    plug goes into, such as an RJ45 or an M12 D-coded one.

    A jack is one place, not the eight contacts behind it: what a sheet
    connects to it is a link, `Link()`, and what builds the link is a cord
    stated in the layout sheet, whose plug has to mate the jack's face.
    Two jacks on one part are two links, even where the part switches
    between them; a part whose jacks are joined straight through, a
    feedthrough, says so with one of its own nets over them.

    Args:
      physical: the marking on the part, `X001`, `P1`.
      face: the socket's face, a value of `@pf/network.star`: `RJ45`,
        `M12_D`, `M12_X`, `M8_D`, `M8_A`.
      speed: the fastest Ethernet it runs, a value of `@pf/network.star`:
        `FAST_ETHERNET` for 10/100 Mbit/s, `GIGABIT` for 10/100/1000,
        `TWO_AND_A_HALF_GIGABIT`, `TEN_GIGABIT`;
        left out where the source does not state it.
      shielded: its shell carries a cable's screen to the part, `True`, or
        it has none, `False`; left out where the source does not say.
      required: an instance has to give it a link when it is made: a
        coupler's EtherCAT in, without which it does nothing.
      optional: it may be left open without anyone having forgotten it.
      doc: what the jack is for.

    Examples:

    ```python
    jacks = {"x001": Jack("X001", face = RJ45, speed = GIGABIT, shielded = True, doc = "Ethernet")}
    ```
    """
    if type(face) != "dict" or face.get("pf") != "network-face":
        fail("a jack's face is a network face, such as RJ45 or M12_D from @pf/network.star; got %s" % type(face))
    if speed != None and (type(speed) != "dict" or speed.get("pf") != "ethernet"):
        fail("a jack's speed is an Ethernet, such as FAST_ETHERNET or GIGABIT from @pf/network.star; got %s" % type(speed))
    if shielded != None and type(shielded) != "bool":
        fail("a jack is shielded or not, True or False, or left out where its source does not say")
    if type(physical) != "string":
        fail("a jack is one socket, with one marking; got %r" % (physical,))
    jack = {"face": {k: v for k, v in face.items() if k != "pf" and v != None}}
    if shielded != None:
        jack["shielded"] = shielded
    if speed != None:
        jack["speed"] = {k: v for k, v in speed.items() if k != "pf"}
    return _place("network", physical, required, optional, doc) | {"jack": jack}

def _circuit(domain, interface, fields, doc, role = None):
    """A parameter that takes one instance of `interface`, each field landing
    on the marking `fields` names for it; `role` says what the group is to
    the part, a signal or a channel, where it is one."""
    port = words(domain)["port"]
    if type(interface) != "interface":
        fail("a parameter for a circuit takes an interface, such as DigitalOut24V; got " + type(interface))
    names = interface.fields
    missing = [f for f in names if f not in fields]
    extra = [f for f in fields if f not in names]
    if missing or extra:
        fail("%s says which %s each field of %s lands on, every field once: %s" % (
            "a " + (role or "circuit"), port, interface.name,
            "; ".join((["missing " + ", ".join(missing)] if missing else []) +
                      (["no field " + ", ".join(extra)] if extra else []))))
    markings = [fields[f] for f in names]
    if not all([type(m) == "string" and m for m in markings]):
        fail("a circuit names each field's %s by its marking, a nonempty string" % port)
    if len(markings) != len({m: True for m in markings}):
        fail("a circuit lands each field on a %s of its own" % port)
    if type(doc) != "string":
        fail("%s doc must be a string" % port)
    return {"circuit": interface, "fields": {f: fields[f] for f in names}, "domain": domain, "doc": doc,
            "role": role}

def Pins(interface, doc = "", **fields):
    """A parameter of a type that takes a whole circuit in one argument: an
    instance of `interface`, each of whose fields lands on the pin named
    here, in the type's `pins` group.

    A circuit that is the part's function is a `Signal` (a valve's coil, a
    transmitter's loop) or a `Channel` (a device's input or output), which
    take the same arguments and are passed the same way. `Pins` is for a
    group that is neither: a supply input. The sheet passes the circuit,
    `coil = fill`, or an instance of the interface whose fields are ends,
    `coil = DigitalOut24V(out = w103.a1, ret = w103.a2)`. An instance of
    another interface stops the build at that line. Interfaces are told
    apart by where they are declared, never by their field names, so a type
    and its sheets load the same one. The pins stay parameters of their own,
    and a pin is given through one parameter or the other, never both.

    Args:
      interface: the interface the parameter takes.
      doc: what the circuit is, shown with the type.
      **fields: each field of the interface to the marking of the pin it
        lands on.

    Examples:

    ```python
    pins = {"p": "1", "n": "2", "supply": Pins(Supply24V, p = "1", n = "2")}
    ```
    """
    return _circuit("electrical", interface, fields, doc)

def Signal(interface, doc = "", **fields):
    """A field part's signal: the pins its function is on, as an instance of
    `interface`, stated where `Pins` would state them and taking the same
    arguments. A valve's coil, a transmitter's loop, a switch's contact.

    The build follows each signal through conductors, terminals and mates,
    and reads which channel of a device shows it. A signal is named by the
    part's `tag` on the sheet line that makes it, or the part's own name
    where it has none, and `tag.parameter` where the type states several;
    the sheet says nothing more. Two parts whose signals have one name is a
    finding.

    Args:
      interface: the interface the signal is of.
      doc: what the signal is, shown with the type.
      **fields: each field of the interface to the marking of the pin it
        lands on.

    Examples:

    ```python
    pins = {"A1": "A1", "A2": "A2", "coil": Signal(DigitalOut24V, out = "A1", ret = "A2")}
    fv = Valve("FV-201", coil = fill, tag = "FV-201")
    ```
    """
    if type(interface) == "bundle":
        fail("a signal is stated by a field part's type, Signal(%s, ...) in its pins; " % interface.interface.name +
             "a sheet names it with the part's tag")
    return _circuit("electrical", interface, fields, doc, role = "signal")

def Channel(interface, doc = "", name = None, **fields):
    """A channel: pins of a device that read or drive one interface, which
    a program addresses by name.

    A device's type states each of its channels in its `pins` group, by the
    marking of the pin each field lands on, as `Pins` does: the parameter is
    the channel's name, and a sheet may pass the whole circuit in it.

    A module that is a device, a sheet with `io`, states a channel over an
    instance of an interface made of its own nets, on the sheet: over an io,
    `Channel(loop)`, named after the io, or over any instance with a name,
    `Channel(DigitalOut24V(out = out1, ret = ground), name = "out1")`. It is
    the module's `device` aspect.

    The build says which signal each channel shows: the one whose fields
    are, field by field, on the nodes of the channel's, on one interface.

    Args:
      interface: in a type, the interface the channel is of; in a sheet, an
        instance of one, whose fields are the module's nets.
      doc: what the channel is and how it reads or drives.
      name: in a sheet, the channel's name where it is not over an io.
      **fields: in a type, each field of the interface to the marking of the
        pin it lands on.

    Examples:

    ```python
    pins = {"in1": "1", "supply1": "2", "ch1": Channel(Loop420, p = "2", n = "1", doc = "input 1")}
    Channel(loop, doc = "reads 4 to 20 mA as 0.4 to 2.0 V on reading")
    Channel(DigitalOut24V(out = out1, ret = ground), name = "out1")
    ```
    """
    if type(interface) != "bundle":
        if name != None:
            fail("a type's channel is named by its parameter; name is for a channel a sheet states")
        return _circuit("electrical", interface, fields, doc, role = "channel")
    if fields:
        fail("a sheet's channel is the instance it is given; it takes no pins, got " + ", ".join(sorted(fields)))
    if name != None and (type(name) != "string" or not name.strip() or name != name.strip()):
        fail("a channel's name is a nonempty string without surrounding space")
    if type(doc) != "string":
        fail("a channel's doc is a string")
    text = clean(doc) if doc else None
    nets = [(field, getattr(interface, field)) for field in interface.fields]
    for field, value in nets:
        if type(value) != "net":
            fail("a channel's fields are nets; field %s of %s is a %s" % (field, interface.interface.name, type(value)))
    aspect("device", {"interface": interface.interface.name, "declared": interface.interface.declared,
                      "fields": [[field, value] for field, value in nets]} |
                     ({"name": name} if name != None else {}) | ({"doc": text} if text != None else {}),
           append = True)

def Ports(interface, doc = "", **fields):
    """A parameter that takes a whole circuit of lines in one argument, in a
    type's `ports` group. It is `Pins` for the fluid domain.

    Args:
      interface: the interface the parameter takes.
      doc: what the circuit is.
      **fields: each field of the interface to the marking of the port it
        lands on.

    Examples:

    ```python
    ports = {"a": "1", "b": "2", "line": Ports(Through, inlet = "1", outlet = "2")}
    ```
    """
    return _circuit("fluidic", interface, fields, doc)

def _group(type_name, keyword, group, domain):
    """A type's places in one domain, as (parameter, place): a list names
    markings that are their own parameters; a dict maps a parameter to a
    marking, to several, or to `Pin(...)` or `Port(...)`."""
    port = words(domain)["port"]
    if type(group) == "list":
        group = {marking: marking for marking in group}
    if type(group) != "dict":
        fail(type_name + ": " + keyword + " is a list of markings or a dictionary of parameters")
    places = []
    for parameter, value in group.items():
        if type(value) == "dict" and "circuit" in value:
            if value["domain"] != domain:
                fail("%s: %s holds %s places; %r is declared for another domain" % (type_name, keyword, words(domain)["name"].lower(), parameter))
            places.append((parameter, value))
            continue
        if type(value) == "dict":
            if value.get("domain") != domain:
                fail("%s: %s holds %s places; %r is declared for another domain" % (type_name, keyword, words(domain)["name"].lower(), parameter))
            place = value
        elif type(value) in ["string", "list"]:
            place = _place(domain, value, False, False, "")
        else:
            fail("%s: %s %r is a marking, a list of markings, %s(...) or a circuit" % (type_name, port, parameter, port[:1].upper() + port[1:]))
        places.append((parameter, place))
    return places

def _own_nets(type_name, nets, declared_ports):
    """A type's own nets: each the physical ports one junction inside the part
    joins, always. A bare list is named after its first port. A relay's
    switch or a valve's seat joins only in a state, and the design knows no
    state, so it is no net."""
    checked = []
    joined = {}
    for net in nets:
        record = {"ports": net} if type(net) == "list" else net
        if type(record) != "dict" or type(record.get("ports")) != "list" or any([key not in ["ports", "name"] for key in record]):
            fail(type_name + ": a net is a list of port names, or a record with ports and a name")
        ports = record["ports"]
        if len(ports) < 2:
            fail(type_name + ": a net joins at least two ports")
        for port in ports:
            if port not in declared_ports:
                fail(type_name + ": a net names %r, which the type does not declare" % port)
            if declared_ports[port] != declared_ports[ports[0]]:
                fail(type_name + ": a net cannot cross domains")
            if port in joined:
                fail(type_name + ": %s %r is on two nets; one junction is one net" % (words(declared_ports[port])["port"], port))
            joined[port] = True
        checked.append(net)
    return checked

# What a port takes: one net, with more or less said about it. A port stands
# for the net it is on; a conductor, an end of a cable's conductor or a
# termination applied to ends is one net too. Two ends reach one port only
# as one termination over both, a twin ferrule.
_CONNECTS = ["net", "port", "parameter", "conductor", "conductor_end", "termination"]

def _connects(value, domain):
    return type(value) in _CONNECTS and (type(value) == "parameter" or value.domain == domain)

def _schema(attributes):
    def record(value):
        if type(value) == "list":
            return [_recorded(one) for one in value]
        return _recorded(value)
    return {key: {k: record(v) for k, v in value.items() if k != "type"} | {"type": _type_name(value["type"])}
            for key, value in attributes.items()}

def _expected(field):
    """What an attribute takes, for an error: a quantity by its kind and
    units, a choice by the choices."""
    ty = field["type"]
    if type(ty) == "unit":
        return "a quantity in %s" % " or ".join(ty.units)
    if ty == Choice:
        return "one of " + ", ".join([_shown(one) for one in field["allowed"]])
    return _type_name(ty)

def _signature(parameters, several, circuits, attributes, declared_ports):
    """What a call of a type takes, for an error that has to say: each port
    parameter by name with its marking, whether it must or may be left
    open, each circuit, each attribute, and the markings only `pins = {...}`
    reaches."""
    by_domain = {}
    reached = {}
    for parameter, field in parameters.items():
        notes = []
        if parameter != field["physical"]:
            notes.append("marked " + field["physical"])
        if field["required"]:
            notes.append("required")
        if field["optional"]:
            notes.append("optional")
        by_domain.setdefault(field["domain"], []).append(parameter + (" (" + ", ".join(notes) + ")" if notes else ""))
        reached[field["physical"]] = True
    for parameter, field in several.items():
        by_domain.setdefault(field["domain"], []).append("%s (one net on %s)" % (parameter, ", ".join(field["physical"])))
        for marking in field["physical"]:
            reached[marking] = True
    for parameter, field in circuits.items():
        by_domain.setdefault(field["domain"], []).append("%s (a %s)" % (parameter, field["circuit"].name))
        for marking in field["fields"].values():
            reached[marking] = True
    said = []
    for keyword, domain in GROUPS.items():
        if domain in by_domain:
            said.append(keyword + " " + ", ".join(by_domain[domain]))
        left = [m for m, d in declared_ports.items() if d == domain and m not in reached]
        if left:
            said.append("%s = {...} for %s" % (keyword, ", ".join(left)))
    if attributes:
        said.append("attributes " + ", ".join([key + (" (required)" if field["required"] else "")
                                               for key, field in attributes.items()]))
    if not said:
        return "no parameter but name, tag, purpose and fitted"
    return "; ".join(said) + "; and name, tag, purpose and fitted"

def _resolve(type_name, attributes, values):
    """An instance's attribute values: what it gave, else the default, each
    checked against its declaration."""
    resolved = {}
    for key, field in attributes.items():
        if key not in values and field["required"]:
            fail(type_name + ": missing required attribute " + key)
        value = values.get(key, field["default"])
        if value == None:
            if key in values or field["required"]:
                fail(type_name + ": attribute " + key + " cannot be None")
        elif not _matches(field["type"], value):
            fail("%s: attribute %s expects %s; got %s" % (type_name, key, _expected(field), _shown(value)))
        if value != None and field["allowed"] != None and value not in field["allowed"]:
            fail("%s: attribute %s is not allowed; it takes %s, got %s" % (
                type_name, key, ", ".join([_shown(one) for one in field["allowed"]]), _shown(value)))
        if value != None:
            resolved[key] = _recorded(value)
    return resolved

def _check_footprint(type_name, footprint, declared_ports, attributes):
    """A footprint a type states: a file, or a generic whose pins name an
    io for every pin of the type and whose configs are its attributes."""
    if type(footprint) != "dict" or footprint.get("pf") != "footprint":
        fail(type_name + ": footprint takes Footprint(...) or Generic(...) from @pf/board.star")
    generic = footprint.get("generic")
    if generic == None:
        return
    pins = generic["pins"]
    for marking in pins:
        if declared_ports.get(marking) != "electrical":
            fail("%s: Generic names an io for pin %s, which is not one of its pins" % (type_name, marking))
    for marking, domain in declared_ports.items():
        if domain == "electrical" and marking not in pins:
            fail("%s: Generic names no io of %s for pin %s" % (type_name, generic["module"], marking))
    for name in list(footprint["configs"]) + footprint["tolerances"].values():
        if name not in attributes:
            fail("%s: Generic passes attribute %s, which the type does not declare" % (type_name, name))

def _footprint_of(footprint, resolved):
    """The `footprint` aspect of one instance: the file, or the generic with
    the instance's own values for the attributes it passes."""
    if "file" in footprint:
        return {"file": footprint["file"]}
    generic = dict(footprint["generic"])
    args = {argument: resolved[name] for name, argument in footprint["configs"].items() if name in resolved}
    # A tolerance goes with the value it is of, in one argument, as Zener
    # takes it: `value="14.7kOhm 1%"`.
    for argument, name in footprint["tolerances"].items():
        if argument in args and name in resolved:
            args[argument] = {"value": args[argument].value, "unit": args[argument].unit, "tolerance": resolved[name]}
    generic["args"] = generic["args"] | args
    return {"generic": generic}

def _drawn_as(uses):
    """The `presentation` aspect's symbol: each lens's drawing by name, with
    the anchors it binds to ports."""
    return {view: {"name": use["name"]} | ({"anchors": use["anchors"]} if use["anchors"] else {})
            for view, use in uses.items()}

def _text_of(value):
    return value.get("text") if type(value) == "dict" else value

def _named_pins(places):
    """Each electrical marking to the parameter a sheet passes into it, for
    an error that names both."""
    return {field["physical"]: parameter for parameter, field in places
            if "circuit" not in field and type(field["physical"]) == "string" and field["domain"] == "electrical"}

def _check_kicad(type_name, use, electrical, parameters):
    """A symbol read from KiCad has a pin for each of the type's pins, and
    none other: its numbers are the markings."""
    kicad = use["definition"].get("kicad")
    if kicad == None:
        return
    reaches = {use["anchors"].get(anchor, anchor): anchor for anchor in use["definition"]["anchors"]}
    where = "%s in %s" % (kicad["name"], kicad["file"])
    pin = lambda marking: marking + (" (%s)" % parameters[marking] if parameters.get(marking, marking) != marking else "")
    missing = [pin(marking) for marking in electrical if marking not in reaches]
    if missing:
        fail("%s: symbol %s has no pin for its pin%s %s" % (type_name, where, "s" if len(missing) > 1 else "", ", ".join(missing)))
    extra = sorted([port for port in reaches if port not in electrical])
    if extra:
        fail("%s: symbol %s has pin%s %s, which the type has no pin for" % (
            type_name, where, "s" if len(extra) > 1 else "", ", ".join(extra)))

def _direction(value, what):
    if type(value) not in ["tuple", "list"] or len(value) != 3 or not all([type(c) in ["int", "float"] for c in value]):
        fail("a solid's %s is a direction of its model, three numbers such as (0, 0, 1); got %r" % (what, value))
    if abs(value[0] * value[0] + value[1] * value[1] + value[2] * value[2] - 1) > 1e-6:
        fail("a solid's %s is a unit direction, such as (0, 0, 1); %r is not one long" % (what, value))
    return [float(c) for c in value]

def _length(value, what):
    if not hasattr(value, "unit") or value.unit != "mm":
        fail("%s is a length, mm(36.2); got %r" % (what, value))
    return value

"""Every crease the maker modelled, in a drawing of a part from its solid; see `Solid`."""
FINE = {"pf": "detail", "detail": "fine"}
"""What a reader recognises a part by, without the modelling's small change: the default; see `Solid`."""
CALM = {"pf": "detail", "detail": "calm"}
"""A part's main shapes only; see `Solid`."""
COARSE = {"pf": "detail", "detail": "coarse"}

def Solid(file, right = (1, 0, 0), up = (0, 1, 0), origin = (mm(0), mm(0), mm(0)), detail = None):
    """The maker's 3D model of a part, a STEP file, for a part no footprint
    carries one for: a cabinet's or a harness's, and how it lies.

    A part has a frame of its own. Seen from the front, x runs right along
    its width, y up along its height and z out of the wall along its depth.
    The origin is its bottom left corner on the plane it is mounted at:
    the rail's front face on a rail, the wall's face on a wall (`mount`).
    Behind that plane is only what reaches into what carries it, such as
    the hooks that hold it on a rail. A maker draws a model in axes of its
    own, so the solid states which of them are the part's right and up,
    and which point of the model is the part's origin. The defaults fit a
    model drawn in the part's frame.

    The model's axes are the ones the file places it in, as a CAD viewer
    and pf's library explorer show it. A file that places its part in an
    assembly (an `ITEM_DEFINED_TRANSFORMATION` near its end, as Phoenix
    Contact's do) moves it from the coordinates its faces are written in:
    read the axes and the origin off the placed model, never off the
    points in the file's text.

    A build reads the model and draws each part of the type on a cabinet's
    or a rack's plate as the model is seen from the front: the edges a
    reader sees, projected onto the part's frame, where its body is. A
    model that does not read is a warning, and its parts are drawn as
    boxes. STEP AP214 and AP242 B-rep models read, and STL meshes as they
    are, without tessellating them again; a STEP file that is only
    triangles, or that holds no solid, does not.

    Named as `load()` names a file, from the file that states it, and
    checked to exist there. A board part's model is in its footprint,
    which places it on its pads. This is not `model`, which is what a
    simulation puts in a part's place.

    Args:
      file: the `.step` or `.stp` file, or an `.stl` mesh, a printed part
        as OpenSCAD writes it, its units taken as mm: relative to the file
        that states it, `//...` from the root sheet's directory, or
        `@library/...`.
      right: the model's direction that is the part's right, along its
        width, as a unit vector: `(0, 0, 1)` is the model's z.
      up: the model's direction that is the part's up, along its height,
        at right angles to `right`. Out of the wall is right × up.
      origin: the model point at the part's origin, in the model's axes:
        three lengths.
      detail: how much of the model a drawing of the part from the front
        draws: `CALM`, the default, what a reader recognises the part by;
        `FINE`, every crease the maker modelled; `COARSE`, its main shapes.

    Examples:

    ```python
    # The model stands on its height axis, x, its width along z, and puts
    # its origin on the rail's centre line, 36.2 mm above its bottom.
    INPUTS = ComponentType("acme.INPUTS8",
        pins = {...},
        part = Part(kind = "digital-input-terminal", width = mm(12), height = mm(100)),
        solid = Solid("solids/inputs8.stp", right = (0, 0, 1), up = (1, 0, 0),
                      origin = (mm(-36.2), mm(0), mm(0))),
        mount = OnRail(mm(36.2)))
    ```
    """
    if type(file) != "string" or not [one for one in [".step", ".stp", ".stl"] if file.lower().endswith(one)]:
        fail("a solid is a STEP file, .step or .stp, or an STL mesh, .stl; got %r" % (file,))
    right, up = _direction(right, "right"), _direction(up, "up")
    if abs(right[0] * up[0] + right[1] * up[1] + right[2] * up[2]) > 1e-6:
        fail("a solid's right %r and up %r are not at right angles" % (right, up))
    if type(origin) not in ["tuple", "list"] or len(origin) != 3:
        fail("a solid's origin is a point of its model, three lengths; got %r" % (origin,))
    origin = [_length(c, "each coordinate of a solid's origin") for c in origin]
    solid = {"pf": "solid", "file": File(file), "right": right, "up": up, "origin": origin}
    if detail != None:
        if type(detail) != "dict" or detail.get("pf") != "detail":
            fail("a solid's detail is FINE, CALM or COARSE; got %r" % (detail,))
        solid["detail"] = detail["detail"]
    return solid

def Made(source, process):
    """A part that is made rather than bought: what it is made from and how.
    A part record carries it as `made = Made(...)`; the bill lists such a
    part with what makes it instead of a part number, and `pf check` says
    where its `solid` is older than its source, so the model is made again.

    Args:
      source: the file it is made from, a generator or an OpenSCAD `.scad`,
        named as `load()` names a file.
      process: how it is made, in words: `"3D print, PETG"`.

    Examples:

    ```python
    DIN_CLIP = Part(kind = "din-clip", width = mm(12), height = mm(40), depth = mm(10),
        made = Made("//mechanical/din-clip.scad", process = "3D print, PETG"),
        solid = Solid("//mechanical/din-clip.stl"))
    ```
    """
    if type(process) != "string" or not process.strip():
        fail("Made needs a process, such as \"3D print, PETG\"")
    return {"pf": "made", "source": File(source), "process": process.strip()}

def Fitted(part, role, at = None, offset = (mm(0), mm(0), mm(0)), right = (1, 0, 0), up = (0, 1, 0)):
    """A part fitted to a component and bought or made with it: a housing,
    a printed holder. It has no connectivity of its own; the bill lists it
    with its host, and a drawing places it with its host, in the host's
    frame (`Solid`): `offset` is where the fitted part's origin is, and
    `right` and `up` are the host's directions that are its own.

    Given to a type, `ComponentType(fitted = [...])`, every part of the type
    has it; given to one component, `fitted = [...]`, that one does.

    Args:
      part: the fitted part's record, from a library; a `solid` in it is
        drawn where it is placed.
      role: what it is to its host, in words: `"rail holder"`.
      at: the host's port it is fitted at, where it is one: a contact in a
        cavity.
      offset: where its origin is in its host's frame: three lengths.
      right: the host's direction that is the fitted part's right.
      up: the host's direction that is its up.

    Examples:

    ```python
    SHUNT = ComponentType("acme.SHUNT", ...,
        fitted = [Fitted(SHUNT_HOLDER, role = "rail holder", offset = (mm(0), mm(-10), mm(0)))])
    ```
    """
    if type(part) != "dict" or "kind" not in part:
        fail("Fitted takes a part record from a library")
    if type(role) != "string" or not role.strip():
        fail("Fitted needs the role the part has, such as \"rail holder\"")
    right, up = _direction(right, "right"), _direction(up, "up")
    if abs(right[0] * up[0] + right[1] * up[1] + right[2] * up[2]) > 1e-6:
        fail("a fitted part's right %r and up %r are not at right angles" % (right, up))
    if type(offset) not in ["tuple", "list"] or len(offset) != 3:
        fail("a fitted part's offset is a point of its host's frame, three lengths; got %r" % (offset,))
    fitted = {"role": role.strip(), "part": part, "place": {
        "offset": [_length(c, "each coordinate of a fitted part's offset") for c in offset],
        "right": right, "up": up}}
    if at != None:
        fitted["at"] = at
    return fitted

def Mechanical(name, part, mount = None, purpose = None):
    """A part with no connectivity at all, standing in an assembly on its
    own: a printed stand on a shelf, a blank on a rack's posts, a cable
    clip on a rail. It is on its assembly's bill and in its 3D view, and is
    placed as any part is, in a `Stack(...)`, a `Unit(...)` or a `Row(...)`;
    the electrical checks have nothing to say about it.

    Args:
      name: what the sheet calls it, `H1`.
      part: its record, from a library: what it is, its size, and where it
        has one, its `solid` and how it is `made`.
      mount: what carries it, `OnRail(...)` or `OnWall()`, for one on a rail
        or a plate.
      purpose: what this one is for.

    Examples:

    ```python
    h1 = Mechanical("H1", part = SCOPE_STAND, purpose = "stand for M1 and M2")
    ```
    """
    if type(part) != "dict" or "kind" not in part:
        fail("Mechanical takes a part record from a library, such as SCOPE_STAND")
    aspects = {"part": {key: value for key, value in part.items() if key != "solid"}}
    solid = part.get("solid")
    if solid != None:
        if type(solid) != "dict" or solid.get("pf") != "solid":
            fail("a part's solid takes Solid(...)")
        aspects["solid"] = {key: solid[key] for key in ["file", "right", "up", "origin", "detail"] if key in solid}
    if mount != None:
        if type(mount) != "dict" or mount.get("pf") != "mount":
            fail("Mechanical: mount takes OnRail(...) or OnWall()")
        aspects["mount"] = {key: value for key, value in mount.items() if key != "pf"}
    if purpose != None:
        if type(purpose) != "string" or not purpose.strip():
            fail("Mechanical: purpose must not be empty")
        aspects["presentation"] = {"purpose": purpose.strip()}
    return Component(name, ports = {}, aspects = aspects)

def OnRail(line):
    """A part that snaps onto a mounting rail, a DIN rail, and where the
    rail runs across it: its `mount`.

    A cabinet's layout seats it on its rail at that line, and its 3D scene
    shows it on the rail.

    Args:
      line: the height of the rail's centre line above the part's bottom
        edge, seen from the front, in mm. A maker's dimensional drawing
        gives it, or its model does: where the hooks are.

    Examples:

    ```python
    mount = OnRail(mm(36.2))
    ```
    """
    if not hasattr(line, "unit") or line.unit != "mm" or line.value < 0:
        fail("a rail's line is the height of its centre above the part's bottom, mm(36.2); got %r" % (line,))
    return {"pf": "mount", "on": "rail", "line": line}

def OnWall():
    """A part screwed flat to a wall, its back on the wall's face: a
    cabinet's mounting plate, or a wall of the plant. Its `mount`. A
    cabinet's `Panel` places it on the plate, in its order as a rail or in
    an `OnPlate(...)`, never on a rail.

    Examples:

    ```python
    mount = OnWall()
    ```
    """
    return {"pf": "mount", "on": "wall"}

def Shaft(at, axis = (0, 0, 1), size = None, overlap = None):
    """Where a part is turned by a shaft, as its part record states it,
    `Part(..., shaft = Shaft(...))`: a switch turned through its
    enclosure's door, and the door handle that turns it.

    A switch states the point its shaft comes out at, on its front, in its
    own frame (`Solid`): from its bottom left corner, across its width, up
    its height, and out from the plane it is mounted at; and the direction
    it comes out in. A door handle states where the shaft enters it on its
    front, seen from outside from its bottom left corner, and how much of a
    shaft it and its switch take up: a shaft is longer than the distance
    from the switch's front, where it comes out, to the door's outside by
    at least the least `overlap` and at most the most. A layout sheet ties
    the two with `Through(switch, handle)`: the handle stands on the door
    where the shaft meets it, and the shaft is the shortest it is sold in
    that the overlap allows.

    A maker's catalogue gives the door's distance from the switch's back
    that each shaft length serves, `L` from `L min` to `L max` for a shaft
    `A` long: the overlap is the switch's front height less `L max - A`,
    up to its front height less `L min - A`.

    Args:
      at: where its shaft is: on a switch, three lengths, across, up and
        out; on a handle, two, across and up its front.
      axis: on a switch, the direction its shaft comes out in, in its own
        frame: `(0, 0, 1)`, straight out of its front, the default.
      size: the shaft it takes, across: `mm(6)` for a 6 mm square shaft.
      overlap: on a handle, the least and the most a shaft runs into it and
        its switch together, `(mm(31), mm(48))`; None for an end the maker
        does not state.

    Examples:

    ```python
    SWITCH_25A = ComponentType("acme.SWITCH_25A", ...,
        part = Part(kind = "switch-disconnector", ...,
            shaft = Shaft(at = (mm(17.5), mm(34), mm(56.15)), size = mm(6))))
    DOOR_HANDLE = Part(kind = "door-handle", ..., width = mm(65), height = mm(65),
        shaft = Shaft(at = (mm(32.5), mm(32.5)), size = mm(6), overlap = (mm(31), mm(48))),
        shafts = [SHAFT_120, SHAFT_160, SHAFT_250])
    ```
    """
    if type(at) not in ["tuple", "list"] or len(at) not in [2, 3]:
        fail("a shaft's at is where it is: three lengths on a switch, two on a handle's front; got %r" % (at,))
    point = [_length(c, "each coordinate of a shaft's at") for c in at]
    if type(axis) not in ["tuple", "list"] or len(axis) != 3 or not all([type(c) in ["int", "float"] for c in axis]) or \
       abs(axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2] - 1) > 1e-6:
        fail("a shaft's axis is a unit direction of its part's frame, such as (0, 0, 1); got %r" % (axis,))
    shaft = {"pf": "shaft", "at": point, "axis": [float(c) for c in axis]}
    if size != None:
        shaft["size"] = _length(size, "a shaft's size")
    if overlap != None:
        if type(overlap) not in ["tuple", "list"] or len(overlap) != 2 or overlap == [None, None] or overlap == (None, None):
            fail("a shaft's overlap is its least and its most, (mm(31), mm(48)), either None where it is not stated; got %r" % (overlap,))
        least, most = [None if one == None else _length(one, "a shaft's overlap") for one in overlap]
        if least != None and most != None and least.value > most.value:
            fail("a shaft's overlap is its least, then its most; %r is more than %r" % (least, most))
        shaft["overlap"] = {key: value for key, value in [("least", least), ("most", most)] if value != None}
    return shaft

def Datasheet(url, read = None, unread = {}):
    """Where a type's values were read, on which day, and what that source
    does not state.

    A type's `datasheet` takes this, or a bare link where nothing more is
    known. What it says is data, not a comment beside the type: the library
    explorer marks a type with values left unread, and `pf library check`
    counts them.

    Args:
      url: an http(s) link to the manufacturer's datasheet or product page.
      read: the day the values were read from it, as "YYYY-MM-DD".
      unread: each value a reader would look for that the source does not
        state, by what it is, with why, and where the type takes it from
        instead if it has it at all: `{"height": "the page gives no
        height"}`. Never a guess written as if it were read.

    Examples:

    ```python
    PSU = ComponentType("company.PSU", pins = {"l": "L", "n": "N"},
        datasheet = Datasheet("https://example.com/psu", read = "2026-11-14",
            unread = {"markings": "the page names no terminal markings"}))
    ```
    """
    if type(url) != "string" or not (url.startswith("https://") or url.startswith("http://")):
        fail("Datasheet: the url is an HTTP(S) link, not %r" % (url,))
    if read != None and not _day(read):
        fail("Datasheet: read is the day the values were read, \"YYYY-MM-DD\", not %r" % (read,))
    if type(unread) != "dict" or not all([type(k) == "string" and k.strip() and type(v) == "string" and v.strip()
                                          for k, v in unread.items()]):
        fail("Datasheet: unread maps each value the source does not state to why: {\"height\": \"the page gives no height\"}")
    return {"pf": "datasheet", "url": url, "read": read, "unread": dict(unread)}

def _day(text):
    if type(text) != "string" or len(text) != 10 or text[4] != "-" or text[7] != "-":
        return False
    return all([c.isdigit() for c in (text[:4] + text[5:7] + text[8:]).elems()]) and \
        1 <= int(text[5:7]) and int(text[5:7]) <= 12 and 1 <= int(text[8:]) and int(text[8:]) <= 31

def datasheet_fields(type_name, datasheet):
    """The fields a type's record takes from its `datasheet`: `datasheet`,
    the link, and `sourced`, the day it was read and what it does not state,
    when `Datasheet(...)` says so. For a library that writes its own type
    constructor; `ComponentType` and `ConductorType` call it.

    Args:
      type_name: the type's name, for the error.
      datasheet: None, an http(s) link, or `Datasheet(...)`.

    Examples:

    ```python
    record = {"name": "company.Thing"} | datasheet_fields("company.Thing", "https://example.com/thing")
    ```
    """
    if datasheet == None:
        return {}
    if type(datasheet) == "string":
        if not (datasheet.startswith("https://") or datasheet.startswith("http://")):
            fail("%s: datasheet must be an HTTP(S) URL or Datasheet(...)" % type_name)
        return {"datasheet": datasheet}
    if type(datasheet) != "dict" or datasheet.get("pf") != "datasheet":
        fail("%s: datasheet must be an HTTP(S) URL or Datasheet(...)" % type_name)
    sourced = {}
    if datasheet["read"] != None:
        sourced["read"] = datasheet["read"]
    if datasheet["unread"]:
        sourced["unread"] = datasheet["unread"]
    return {"datasheet": datasheet["url"]} | ({"sourced": sourced} if sourced else {})

def ComponentType(type_name, pins = {}, ports = {}, jacks = {}, attributes = {}, part = None, datasheet = None,
                  symbol = None, doc = None, nets = [], purpose = None, part_attributes = {},
                  representations = [], mating = None, model = None, draw = None,
                  aspects = {}, construction = [], foot = None, opens = [],
                  landing = {}, accessories = {}, footprint = None, solid = None, mount = None, shown = [],
                  fitted = []):
    """Define a component type: a library record and the constructor that makes
    one component of it.

    A type states its ports in one group per domain, each named by the
    domain's word for a port (`@pf/domains.star`): `pins` holds the
    electrical ones, `ports` the fluidic ones and `jacks` the network ones,
    and a part in several domains has each. A group is a list of markings, each its own parameter, or a
    dictionary from a parameter to a marking, to a list of markings (one
    parameter that puts one net on all of them), or to `Pin(...)` or
    `Port(...)` where the place must or may be left open or has a doc.

    Calling the result makes exactly one component: its `name` first, a net or
    port for each parameter, and a value for each attribute, with `tag` and
    `purpose` beside them. An omitted port gets a net of its own, reachable
    through the returned handle. The record is written once to the design's
    `types`, whatever number of instances use it: ports, own nets, attribute
    schema, datasheet, documentation and drawings.

    Args:
      type_name: the type's name, `library.Name`.
      pins: the electrical ports, as a list of markings or parameter to a
        marking, a list of markings, or `Pin(...)`; and the circuits over
        them, `Signal(...)`, `Channel(...)` or `Pins(...)`.
      ports: the fluidic ports, the same way, with `Port(...)`.
      jacks: the network ports, each a `Jack(...)`, which says its face.
      attributes: name to `Attribute(...)`.
      part: the `part` aspect every instance carries, as `Part(...)`.
      datasheet: an http(s) link to the manufacturer's page, or
        `Datasheet(...)`: the link, the day its values were read, and what
        it does not state.
      symbol: how a schematic draws it: one `symbol`, one per lens, or
        `symbol_by(...)`, chosen by an attribute. A symbol read from KiCad,
        `KicadSymbol(...)`, has a pin for each of the type's pins and none
        other: its pin numbers are the markings.
      doc: what the type is; every instance shares it.
      nets: the part's own junctions, each the physical ports one joins, always;
        a relay switch or a valve seat joins only in a state, and is no net.
      purpose: the `presentation` purpose every instance carries.
      part_attributes: part field to attribute name, so an instance's value
        reaches the part and the bill groups it apart.
      representations: physical views, made with `representation`.
      mating: the `mating` aspect, as `Mating(...)` from specs.star.
      model: the `model` aspect: what a simulation puts in its place.
      draw: `BOX` or `CONNECTION`, overriding how a parent draws an instance:
        a connection, a tee, is drawn as its ports meeting at one point,
        with no box and no name. A part whose every pin is a `construction`
        port, all on one net, a jumper bar, is drawn as a connection
        without it.
      aspects: a library's own aspects, under namespaced keys.
      construction: the ports joined by mounting rather than by a conductor:
        power rails between bus terminals, a bridge's shaft.
      foot: the pin by which the rail it snaps onto joins it, a PE block's
        foot. A sheet gives it no net: the rail joins the feet of every part
        on it, at the potential the layout sheet states for that rail,
        `Rail(..., potential = pe)`.
      opens: pairs of pins a link joins in service that can be opened
        without a conductor being touched, a disconnect block's knife:
        `[("1", "2")]`. The two sides are two nodes, as a fuse's are. A
        `Bond` is made through such a part, so an insulation test can lift
        it.
      landing: what each port a wire lands on takes, `Landing(...)` by port
        parameter or marking.
      accessories: parts the family needs beside it with no connectivity of
        their own, by role: `{"end-cover": END_COVER}`.
      footprint: how it is made on a printed circuit board, the `footprint`
        aspect every instance carries: `Footprint(...)`, a `.kicad_mod` file
        whose pads are the markings of its pins, or `Generic(...)`, a Zener
        module that makes it from the instance's attributes
        (`@pf/board.star`).
      solid: the maker's 3D model of it, the `solid` aspect every instance
        carries: `Solid(...)`, a STEP file. A board part's is in its
        footprint.
      mount: what carries it, the `mount` aspect every instance carries:
        `OnRail(...)`, a rail across it at a line, or `OnWall()`, a
        plate or a wall behind it.
      fitted: parts every component of the type has fitted to it,
        `Fitted(...)`: a printed holder its maker's model leaves out.
      shown: the attributes a drawing writes beside a part, in order, as
        its value: `["value", "tolerance"]` reads `14.7 kΩ 1%`. With none,
        a part shows its part number.

    Examples:

    ```python
    Terminal = ComponentType("company.Terminal",
        pins = {"a": "1", "b": "2"}, nets = [["1", "2"]],
        attributes = {"rating": Attribute(int, required = True)},
        part = Part(kind = "terminal", width = mm(5.2)), doc = "A through-terminal.")
    x = Terminal("X1", a = supply, rating = 24)
    ```
    """
    made = made_by()
    attributes = _copy(attributes)
    part = _copy(part)
    part_attributes = _copy(part_attributes)
    if type(type_name) != "string" or not type_name.strip():
        fail("component type needs a name")
    sources = datasheet_fields(type_name, datasheet)
    declared_ports = {}
    # The parameter that first named each marking.
    marked = {}
    declared = {}
    parameters = {}
    # A parameter over several ports declares each of them, as a parameter
    # for one does; a port may be reached by both kinds.
    several = {}
    # A parameter that takes a circuit: an interface instance, each field
    # landing on a pin the type declares on its own.
    circuits = {}
    places = []
    for keyword, group in [("pins", pins), ("ports", ports), ("jacks", jacks)]:
        places += _group(type_name, keyword, group, GROUPS[keyword])
    for parameter, field in places:
        if field["domain"] == "network" and "jack" not in field:
            fail("%s: jack %s says what socket it is: Jack(%r, face = RJ45)" % (type_name, parameter, field["physical"]))
    for parameter, field in places:
        if "circuit" in field:
            if not _identifier(parameter) or parameter in _RESERVED or parameter in attributes:
                fail(type_name + ": invalid or conflicting parameter " + str(parameter))
            circuits[parameter] = field
            continue
        physical = field["physical"]
        port = words(field["domain"])["port"]
        # A marking that is its own parameter is one where it can be; any
        # other parameter has to be one a sheet can write.
        named = parameter != physical
        if named and (not _identifier(parameter) or parameter in _RESERVED or parameter in attributes):
            fail(type_name + ": invalid or conflicting parameter " + str(parameter))
        if type(physical) == "list":
            several[parameter] = field
            continue
        if physical in declared_ports:
            fail(("%s: %ss %s and %s are both marked %r, and a marking names one %s. Where the part " +
                  "prints it twice, mark them apart, %r and %r, and say which is which in each doc; " +
                  "where they are one node, give them one parameter over both, %r: [%r, %r], " +
                  "and one of the type's nets") % (
                type_name, port, marked[physical], parameter, physical, port,
                physical + ".1", physical + ".2", marked[physical], physical + ".1", physical + ".2"))
        declared_ports[physical] = field["domain"]
        marked[physical] = parameter
        declared[physical] = field
        if named or (_identifier(parameter) and parameter not in _RESERVED and parameter not in attributes):
            parameters[parameter] = field
    for parameter, field in several.items():
        for marking in field["physical"]:
            if marking not in declared_ports:
                declared_ports[marking] = field["domain"]
                declared[marking] = field | {"physical": marking, "required": False}
            elif declared_ports[marking] != field["domain"]:
                fail(type_name + ": parameter " + parameter + " names places in two domains")
        if parameter in declared_ports:
            fail("%s: parameter %s shadows the %s %s" % (type_name, parameter, words(declared_ports[parameter])["port"], parameter))
    for parameter, field in circuits.items():
        for marking in field["fields"].values():
            if declared_ports.get(marking) != field["domain"]:
                fail("%s: circuit %s lands a field on %s, which is not one of its %ss" % (
                    type_name, parameter, marking, words(field["domain"])["port"]))
        if parameter in declared_ports or parameter in parameters or parameter in several:
            fail("%s: parameter %s is declared twice" % (type_name, parameter))
    for parameter, field in parameters.items():
        if parameter in declared_ports and field["physical"] != parameter:
            fail("%s: parameter %s shadows the %s %s" % (type_name, parameter, words(declared_ports[parameter])["port"], parameter))
    for key in attributes:
        if key in _RESERVED:
            fail("reserved component attribute: " + key)
    schema = _schema(attributes)
    if part_attributes and type(part) != "dict":
        fail("part_attributes requires a part dictionary")
    if not all([field in attributes for field in part_attributes.values()]):
        fail("part_attributes must reference declared attributes")
    own = _own_nets(type_name, nets, declared_ports)
    # Drawings belong to the type, beside its ports: every instance of a part
    # looks the same, and only where it sits belongs to an assembly. An
    # anchor or a region names a port, so it is checked against the ports.
    # A drawing chosen by a value: each choice's drawing is the type's, and
    # an instance is drawn as the one its value is.
    choices = []
    if type(symbol) == "dict" and symbol.get("pf") == "symbol-by":
        if symbol["attribute"] not in attributes:
            fail("%s: symbol_by chooses by %s, which is not one of its attributes" % (type_name, symbol["attribute"]))
        choices = [(value, symbol_uses(uses, declared_ports)) for value, uses in symbol["choices"]]
        used = choices[0][1]
    else:
        used = symbol_uses(symbol, declared_ports) if symbol != None else {}
    electrical = sorted([port for port, domain in declared_ports.items() if domain == "electrical"])
    for uses in [used] + [uses for _, uses in choices]:
        for use in uses.values():
            _check_kicad(type_name, use, electrical, _named_pins(places))
    if type(shown) != "list" or not all([name in attributes for name in shown]):
        fail("%s: shown lists the attributes a drawing writes as its value; it has %s" % (
            type_name, ", ".join(sorted(attributes)) or "none"))
    if type(representations) != "list":
        fail("representations must be a list of representation() values")
    views = {}
    for view in representations:
        if type(view) != "dict" or "id" not in view:
            fail("representations must contain representation() values")
        if view["id"] in views:
            fail("%s is attached to this component twice" % view["id"])
        for region in view.get("regions", []):
            if region["port"] not in declared_ports:
                fail("%s binds port region %s to %r, which is not one of this component's ports" % (view["id"], region["id"], region["port"]))
        views[view["id"]] = view
    for key in aspects:
        if "." not in key:
            fail(type_name + ": a library's own aspect needs a namespaced name such as library.name; got " + key)
    text = clean(doc)
    if doc != None and text == None:
        fail(type_name + ": doc must not be empty")

    # What the type says about every instance, written once per design.
    named = {field["physical"]: parameter for parameter, field in parameters.items()}
    record = {
        "name": type_name,
        "ports": {physical: {"domain": field["domain"]} |
                     ({"parameter": named[physical]} if named.get(physical, physical) != physical else {}) |
                     ({"required": True} if field["required"] else {}) |
                     ({"optional": True} if field["optional"] else {}) |
                     ({"doc": field["doc"]} if field["doc"] else {}) |
                     ({"earths": field["earths"]} if "earths" in field else {}) |
                     ({"jack": field["jack"]} if "jack" in field else {})
                 for physical, field in declared.items()},
        # The ports in the order the type declares them, which the map above,
        # keyed by name, does not keep.
        "port_order": list(declared),
    }
    if own:
        record["nets"] = own
    if circuits:
        # Each field with its marking in the order the interface declares
        # them, which a dictionary in the record would not keep; and where
        # the interface is declared, which tells it apart from another of
        # the same name.
        record["circuits"] = {parameter: {"interface": field["circuit"].name, "declared": field["circuit"].declared,
                                          "fields": [[f, marking] for f, marking in field["fields"].items()]} |
                                         ({"role": field["role"]} if field["role"] else {}) |
                                         ({"doc": field["doc"]} if field["doc"] else {})
                              for parameter, field in circuits.items()}
    if type(construction) != "list" or [port for port in construction if port not in declared]:
        fail(type_name + ": construction must list physical ports of the type")
    if construction:
        record["construction"] = list(construction)
    if foot != None:
        if type(foot) != "string" or declared_ports.get(foot) != "electrical":
            fail("%s: foot names the pin the rail joins, one of its pins; got %r" % (type_name, foot))
        if foot in construction:
            fail("%s: %s is its foot, which the rail joins; it is not also a construction port" % (type_name, foot))
        if declared[foot]["required"]:
            fail("%s: %s is its foot, which a sheet gives no net, so it is not required" % (type_name, foot))
        record["foot"] = foot
    if type(opens) != "list":
        fail("%s: opens is a list of pairs of pins, [(\"1\", \"2\")]" % type_name)
    for pair in opens:
        if type(pair) not in ["list", "tuple"] or len(pair) != 2 or pair[0] == pair[1]:
            fail("%s: opens is a list of pairs of two pins, [(\"1\", \"2\")]; got %r" % (type_name, pair))
        for marking in pair:
            if declared_ports.get(marking) != "electrical":
                fail("%s: opens names %r, which is not one of its pins" % (type_name, marking))
        if [net for net in own if pair[0] in (net if type(net) == "list" else net["ports"]) and
                                  pair[1] in (net if type(net) == "list" else net["ports"])]:
            fail("%s: %s and %s are on one of its own nets, joined for good; a link that opens joins two nodes" % (
                type_name, pair[0], pair[1]))
    if opens:
        record["opens"] = [list(pair) for pair in opens]
    if type(landing) != "dict":
        fail(type_name + ": landing must map ports to Landing(...)")
    physical_of = {parameter: field["physical"] for parameter, field in parameters.items()}
    landed = {}
    for port, spec in landing.items():
        physical = physical_of.get(port, port)
        if physical not in declared:
            fail(type_name + ": landing names port " + port + ", which the type does not have")
        if type(spec) != "dict" or "conductors" not in spec:
            fail(type_name + ": landing for port " + port + " must be Landing(...)")
        landed[physical] = spec
    if landed:
        record["landing"] = landed
    if type(accessories) != "dict" or not all([type(k) == "string" and type(v) == "dict" and "kind" in v
                                              for k, v in accessories.items()]):
        fail(type_name + ": accessories maps a role, such as \"end-cover\", to a part record")
    if accessories:
        record["accessories"] = _copy(accessories)
    if schema:
        record["attributes"] = schema
    record.update(sources)
    if text != None:
        record["doc"] = text
    if used:
        record["symbols"] = {use["name"]: use["definition"]
                             for uses in [used] + [uses for _, uses in choices] for use in uses.values()}
    if shown:
        record["shown"] = list(shown)
    if views:
        record["representations"] = views
    if draw != None and (type(draw) != "dict" or draw.get("pf") != "draw" or draw["draw"] not in ["box", "connection"]):
        fail(type_name + ": draw takes BOX or CONNECTION")
    presentation = {"draw": draw["draw"]} if draw != None else {}
    # A part whose every pin is a construction leg, pushed into the parts it
    # joins and never wired, all on one net, a jumper bar or a plug-in
    # bridge, is drawn as the joint between what it bridges: no box.
    if draw == None and construction and sorted(construction) == sorted(declared) and len(own) == 1 and \
       sorted(own[0] if type(own[0]) == "list" else own[0]["ports"]) == sorted(declared):
        presentation["draw"] = "connection"
    if used:
        presentation["symbol"] = _drawn_as(used)
    if views:
        presentation["representations"] = list(views)
    fixed = {}
    for key, value in [("mating", mating), ("model", model)]:
        if value != None:
            fixed[key] = _copy(value)
    if solid != None:
        if type(solid) != "dict" or solid.get("pf") != "solid":
            fail(type_name + ": solid takes Solid(...), a STEP file")
        fixed["solid"] = {key: solid[key] for key in ["file", "right", "up", "origin", "detail"] if key in solid}
    if mount != None:
        if type(mount) != "dict" or mount.get("pf") != "mount":
            fail(type_name + ": mount takes OnRail(...) or OnWall()")
        fixed["mount"] = {key: value for key, value in mount.items() if key != "pf"}
    fixed = fixed | _copy(aspects)
    if footprint != None:
        _check_footprint(type_name, footprint, declared_ports, attributes)

    if type(fitted) != "list" or not all([type(f) == "dict" and "part" in f and "role" in f for f in fitted]):
        fail(type_name + ": fitted is a list of Fitted(...)")
    fitted_to_every = list(fitted)

    def instantiate(name, pins = {}, ports = {}, jacks = {}, tag = None, purpose = purpose, describe = False, fitted = [], **values):
        # A type can be described without being instantiated: the library
        # listing reads what it makes.
        if describe:
            return {"name": type_name, "type": record, "aspects": fixed | ({"part": part} if type(part) == "dict" else {}) |
                    ({"presentation": presentation} if presentation else {}) |
                    ({"footprint": _footprint_of(footprint, {})} if footprint != None else {})} | \
                   ({"made_by": made} if made else {})
        # A place no parameter reaches is given by its marking, in its
        # domain's group: `pins = {"Up +24 V": supply}`.
        by_marking = {}
        for keyword, given in [("pins", pins), ("ports", ports), ("jacks", jacks)]:
            if type(given) != "dict":
                fail(type_name + ": " + keyword + " must be a dictionary of markings")
            for marking, value in given.items():
                if declared_ports.get(marking) != GROUPS[keyword]:
                    fail("%s: %r is not one of its %s" % (type_name, marking, keyword))
                if type(value) == "list":
                    fail("%s: %s %s is given a list; it takes one value" % (type_name, words(GROUPS[keyword])["port"], marking))
                by_marking[marking] = value
        if purpose != None and (type(purpose) != "string" or not purpose.strip()):
            fail(type_name + ": purpose must be a nonempty string")
        if tag != None and type(tag) != "string":
            fail(type_name + ": tag must be a string")
        unknown = [key for key in values if key not in attributes and key not in parameters and
                   key not in several and key not in circuits]
        if unknown:
            fail("%s: unknown parameter%s %s; it takes %s" % (type_name, "s" if len(unknown) > 1 else "",
                ", ".join(unknown), _signature(parameters, several, circuits, attributes, declared_ports)))
        supplied = dict(by_marking)
        given_by = {marking: "pins" if marking in pins else ("ports" if marking in ports else "jacks")
                    for marking in by_marking}
        for parameter, field in list(parameters.items()) + list(several.items()):
            if parameter not in values:
                continue
            if values[parameter] == None:
                fail(type_name + ": parameter " + parameter + " cannot be None")
            if type(values[parameter]) == "list":
                fail("%s: parameter %s is given a list; it takes one value" % (type_name, parameter))
            physical = field["physical"]
            for marking in physical if type(physical) == "list" else [physical]:
                if marking in supplied:
                    port = words(declared_ports[marking])["port"]
                    fail("%s: %s %s is given through both %s and %s; a %s is given once" % (
                        type_name, port, marking, given_by[marking], parameter, port))
                supplied[marking] = values[parameter]
                given_by[marking] = parameter
        # A circuit given whole: each field lands on its pin, as though
        # passed into it.
        for parameter, field in circuits.items():
            if parameter not in values:
                continue
            given = values[parameter]
            interface = field["circuit"]
            if not conforms(given, interface):
                got = ("an instance of %s with fields %s" % ("another interface" if type(given) == "bundle" else type(given),
                       ", ".join(given.fields))) if type(given) == "bundle" else "a " + type(given)
                fail("%s: %s takes one %s, fields %s; it is given %s" % (
                    type_name, parameter, interface.name, ", ".join(interface.fields), got))
            for each, marking in field["fields"].items():
                if marking in supplied:
                    port = words(declared_ports[marking])["port"]
                    fail("%s: %s %s is given through both %s and %s; a %s is given once" % (
                        type_name, port, marking, given_by[marking], parameter + "." + each, port))
                supplied[marking] = getattr(given, each)
                given_by[marking] = parameter + "." + each
        # The rail joins a foot, at the potential its layout sheet states;
        # a net a sheet gave it would join every foot on it, whatever rail
        # each stands on.
        if foot != None and supplied.get(foot) != None and type(supplied[foot]) != "not_connected":
            fail(("%s: %s is the foot %s stands on its rail by, and the rail joins it: give it no net, " +
                  "and state the rail's potential in the layout sheet, Rail(..., potential = pe)") % (
                type_name, given_by[foot], name))
        # Everything required and left out, said at once.
        missing = ["%s %s (marked %s)" % (words(field["domain"])["port"], parameter, field["physical"])
                   for parameter, field in parameters.items()
                   if field["required"] and supplied.get(field["physical"]) == None]
        missing += ["attribute " + key for key, field in attributes.items() if field["required"] and key not in values]
        if missing:
            fail("%s: missing required %s; it takes %s" % (type_name, ", ".join(missing),
                _signature(parameters, several, circuits, attributes, declared_ports)))
        resolved = _resolve(type_name, attributes, values)
        # A port given nothing is handed its domain, and gets a net of its own
        # named after the component and the port. A port marked NotConnected()
        # gets the same net, and the record that nobody forgot it.
        connected = {}
        for port, domain in declared_ports.items():
            value = supplied.get(port)
            if value == None:
                connected[port] = net(domain)
            elif type(value) == "not_connected":
                connected[port] = NotConnected(net(domain))
            elif not _connects(value, domain):
                said = words(domain)
                got = ("%s %s" % (value.domain, type(value))) if type(value) in _CONNECTS and type(value) != "parameter" else type(value)
                fail("%s: %s %s is given %s %s; it takes a %s, %s, %s, an end of one, or a termination on one, in the %s domain" % (
                    type_name, said["port"], port, "an" if got[0] in "aeiou" else "a", got,
                    said["net"], said["port"], said["built"] or "connection", domain))
            else:
                connected[port] = value
        stated = dict(fixed)
        if type(part) == "dict":
            stated["part"] = part | {key: resolved[field] for key, field in part_attributes.items() if field in resolved}
        if footprint != None:
            stated["footprint"] = _footprint_of(footprint, resolved)
        drawn = presentation | ({"purpose": purpose.strip()} if purpose != None else {})
        if choices:
            value = resolved.get(symbol["attribute"])
            picked = [uses for choice, uses in choices if value != None and value in [choice, _text_of(choice)]]
            drawn = drawn | {"symbol": _drawn_as(picked[0] if picked else used)}
        if drawn:
            stated["presentation"] = drawn
        # Parts bought with this one and fitted to it, each with its role
        # and where it goes: a connector's housing, its spare cavities'
        # contacts and plugs. The bill lists them beside it.
        if type(fitted) != "list" or not all([type(f) == "dict" and "part" in f and "role" in f for f in fitted]):
            fail(type_name + ": fitted is a list of {\"role\": ..., \"part\": ...}")
        fitted = fitted_to_every + fitted
        if fitted:
            stated["pf.parts"] = fitted
        return Component(name, ports = connected,
            parameters = {parameter: field["physical"] for parameter, field in parameters.items() if parameter != field["physical"]} |
                         {parameter: field["physical"] for parameter, field in several.items()},
            nets = own, type = record,
            attributes = resolved | ({"tag": tag} if tag != None else {}),
            aspects = stated)

    return instantiate

def ConductorType(type_name, domain = _NET, attributes = {}, part = None, datasheet = None, doc = None,
                  part_attributes = {}):
    """Define a conductor or a pipe: one built span of a net, with two ends.

    Calling the result states one connection, built by a conductor for `Net`
    and by a pipe for `Line`, and makes no component: a conductor has no
    ports of its own. It is stated in a layout sheet, and names the two
    ports it joins, `HookupWire("W1", f1.p2, x1_p1.p1)`, which the
    schematic put on one net: a port, a parameter over ports one net goes
    on, or a termination stated on a port, `FERRULE_075(f1.p2)`; an end
    given none is free. It is a span of that net and joins nothing. Its
    values are the connection's attributes, and its designator is its name.
    A cable carries several conductors and is a part of its own:
    `CableType`.

    Args:
      type_name: the type's name, `library.Name`.
      domain: `Net` for a conductor, `Line` for a pipe.
      attributes: name to `Attribute(...)`; `length`, `colour`, `gauge`.
      part: the `part` aspect each one carries, as `Part(...)`.
      datasheet: an http(s) link to the manufacturer's page, or
        `Datasheet(...)`.
      doc: what the type is.
      part_attributes: part field to attribute name, so a value reaches the
        part and the bill groups it apart.

    Examples:

    ```python
    Wire = ConductorType("company.Wire", attributes = {"length": Attribute(mm)},
        part = Part(kind = "conductor"))
    w1 = Wire("W1", f1.p2, x1.p1, length = mm(250))
    w2 = Wire("W2", FERRULE_075(k1.a1), x1.p2)
    ```
    """
    made = made_by()
    attributes = _copy(attributes)
    part = _copy(part)
    part_attributes = _copy(part_attributes)
    if type(type_name) != "string" or not type_name.strip():
        fail("a conductor type needs a name")
    if part_attributes and type(part) != "dict":
        fail("part_attributes requires a part dictionary")
    if not all([field in attributes for field in part_attributes.values()]):
        fail("part_attributes must reference declared attributes")
    if domain not in [_NET, _LINE]:
        fail(type_name + ": domain must be Net or Line")
    sources = datasheet_fields(type_name, datasheet)
    for key in attributes:
        if key in ["name", "net", "tag", "describe"]:
            fail(type_name + ": reserved conductor attribute " + key)
    text = clean(doc)
    if doc != None and text == None:
        fail(type_name + ": doc must not be empty")
    by = "pipe" if domain == _LINE else "conductor"
    record = {"name": type_name, "by": by, "domain": domain.domain}
    if attributes:
        record["attributes"] = _schema(attributes)
    record.update(sources)
    if text != None:
        record["doc"] = text
    aspects = {"part": part} if type(part) == "dict" else {}

    def instantiate(name, *ends, tag = None, describe = False, **values):
        # A type can be described without being stated: a wiring policy
        # carries the record and aspects of the conductors it will derive.
        if describe:
            return {"name": type_name, "type": record, "aspects": aspects} | ({"made_by": made} if made else {})
        layout_only("%s is a %s" % (name, by), ", between the ports it joins; a schematic passes the net it carries")
        unknown = [key for key in values if key not in attributes]
        if unknown:
            fail("%s: unknown parameter%s %s; it takes the two ports it joins, then %s" % (
                type_name, "s" if len(unknown) > 1 else "", ", ".join(unknown),
                _signature({}, {}, {}, attributes, {}).replace("name, tag, purpose and fitted", "tag")))
        if tag != None and type(tag) != "string":
            fail(type_name + ": tag must be a string")
        # The ports its two ends land on, end a first.
        if len(ends) > 2:
            fail("%s: %s has two ends; it is given %d ports" % (type_name, name, len(ends)))
        a = ends[0] if len(ends) > 0 else None
        b = ends[1] if len(ends) > 1 else None
        # A colour is stated as a value, `RD`, as a wiring policy states it,
        # and recorded as its code.
        if values.get("colour") != None and type(values["colour"]) == "dict":
            values["colour"] = _colour(values["colour"])
        resolved = _resolve(type_name, attributes, values)
        stated = dict(aspects)
        if type(part) == "dict":
            stated["part"] = part | {key: resolved[field] for key, field in part_attributes.items() if field in resolved}
        return Connection(name, a = a, b = b, by = by, domain = domain, type = record,
            attributes = resolved | ({"tag": tag} if tag != None else {}), aspects = stated)

    return instantiate
