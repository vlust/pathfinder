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
    `mm`; a shape of quantities by its kind and the shape, `current range`."""
    return _shape_name(shape_of(ty))

def _shape_name(shape):
    if shape["shape"] == "quantity":
        return shape["quantity"]
    if shape["shape"] in ["range", "steps", "pair"]:
        return "%s %s" % (shape["quantity"], shape["shape"])
    if shape["shape"] == "record":
        return shape["record"]
    if shape["shape"] == "any":
        return " or ".join([_shape_name(one) for one in shape["of"]])
    return shape["shape"]

def _quantities(name, unit):
    if type(unit) != "unit":
        fail("%s takes a unit, such as %s(A); got %s" % (name, name, type(unit)))
    return {"pf": "shape", "shape": name.lower(), "unit": unit}

def Range(unit):
    """An attribute's shape: a `(min, max)` pair of quantities of `unit`'s
    kind, in one unit, the smaller first: an adjustable overload's setting,
    a part's operating temperature.

    Args:
      unit: a unit of the kind, `A`; every unit of its kind is taken.

    Examples:

    ```python
    "setting": Attribute(Range(A), doc = "an adjustable overload's current")
    ```
    """
    return _quantities("Range", unit)

def Steps(unit):
    """An attribute's shape: a list of quantities of `unit`'s kind, the
    steps a selector offers.

    Args:
      unit: a unit of the kind, `A`.

    Examples:

    ```python
    "settings": Attribute(Steps(A), doc = "the currents a selector offers")
    ```
    """
    return _quantities("Steps", unit)

def Pair(unit):
    """An attribute's shape: two quantities of `unit`'s kind that are no
    range, a width and a height, in either order: a cut-out, a front.

    Args:
      unit: a unit of the kind, `mm`.

    Examples:

    ```python
    "cutout": Attribute(Pair(mm), doc = "the hole it needs, width by height")
    ```
    """
    return _quantities("Pair", unit)

"""An attribute's shape: a list of `Rating` records (`@pf/ratings.star`),
a rating that holds under conditions: `Attribute(Ratings, doc = ...)`."""
Ratings = {"pf": "shape", "shape": "ratings"}

def shape_of(ty):
    """What an attribute takes, as data a record and a query can read:
    `{"shape": "quantity", "quantity": "current", "unit": "A", "units":
    [...]}`, `{"shape": "range", ...}`, `{"shape": "ratings"}`,
    `{"shape": "string"}`, `{"shape": "record", "record": "solid"}`, or
    `{"shape": "any", "of": [...]}` for a list of shapes, any of which is
    taken. `Attribute` states it as its `shape`.

    Args:
      ty: what `Attribute` takes as its type.

    Examples:

    ```python
    shape_of(Range(A))["shape"]   # "range"
    ```
    """
    if type(ty) == "unit":
        return {"shape": "quantity", "quantity": ty.kind, "unit": ty.unit, "units": list(ty.units)}
    if type(ty) == "list":
        if len(ty) < 2:
            fail("an attribute of several shapes lists two or more, [mm, Pair(mm)]")
        return {"shape": "any", "of": [shape_of(one) for one in ty]}
    if type(ty) == "dict" and ty.get("pf") == "shape":
        if ty["shape"] == "ratings":
            return {"shape": "ratings"}
        unit = ty["unit"]
        return {"shape": ty["shape"], "quantity": unit.kind, "unit": unit.unit, "units": list(unit.units)}
    for constructor, name in [(str, "string"), (int, "int"), (float, "float"),
                              (bool, "bool"), (list, "list"), (dict, "dict"), (Choice, "choice")]:
        if ty == constructor:
            return {"shape": name}
    for constructor, name in _RECORDS:
        if ty == constructor:
            return {"shape": "record", "record": name}
    fail("unsupported attribute type %r: it takes str, int, float, bool, list, dict, Choice, a unit, " % (ty,) +
         "Range(unit), Steps(unit), Pair(unit), Ratings, Solid, Shaft, Made, Datasheet, or a list of them")

def _is_quantity(value, shape):
    return (hasattr(value, "unit") and hasattr(value, "value") and value.unit in shape["units"] and
            type(value.value) in ["int", "float"])

def shape_fits(shape, value):
    """Whether `value` is of `shape`, as `shape_of` gives it: what a part's
    value and an instance's attribute are checked by.

    Args:
      shape: an attribute's shape.
      value: the value.

    Examples:

    ```python
    shape_fits(shape_of(Range(A)), (A(1), A(2.5)))   # True
    ```
    """
    kind = shape["shape"]
    if kind == "quantity":
        return _is_quantity(value, shape)
    if kind in ["range", "pair"]:
        if type(value) not in ["tuple", "list"] or len(value) != 2 or not all([_is_quantity(end, shape) for end in value]):
            return False
        # The smaller first: in AWG the smaller wire has the larger number.
        return kind == "pair" or (value[0].unit == value[1].unit and
                                  (value[0].value >= value[1].value if value[0].unit == "AWG" else
                                   value[0].value <= value[1].value))
    if kind == "steps":
        return type(value) in ["tuple", "list"] and len(value) > 0 and all([_is_quantity(one, shape) for one in value])
    if kind == "ratings":
        return type(value) == "list" and len(value) > 0 and all([type(one) == "dict" and len(one) > 0 for one in value])
    if kind == "choice":
        return _is_choice(value)
    if kind == "record":
        if shape["record"] == "datasheet" and type(value) == "string":
            return value.startswith("https://") or value.startswith("http://")
        return type(value) == "dict" and value.get("pf") == shape["record"]
    if kind == "any":
        return any([shape_fits(one, value) for one in shape["of"]])
    return type(value) == kind

def shape_said(shape):
    """What a shape takes, in words, for an error: `a quantity in A, kA or
    mA`, `a list of Rating records, [AC(...)]`.

    Args:
      shape: an attribute's shape, as `shape_of` gives it.

    Examples:

    ```python
    fail("rated_current takes " + shape_said(shape_of(A)))
    ```
    """
    kind = shape["shape"]
    units = " or ".join(shape.get("units", []))
    if kind == "quantity":
        return "a quantity in %s, %s(1)" % (units, shape["unit"])
    if kind == "range":
        return "a (min, max) range in one of %s, the smaller first, (%s(1), %s(2)), (awg(26), awg(20))" % (units, shape["unit"], shape["unit"])
    if kind == "pair":
        return "two quantities in %s, (%s(1), %s(2))" % (units, shape["unit"], shape["unit"])
    if kind == "steps":
        return "a list of quantities in %s, [%s(1), %s(2)]" % (units, shape["unit"], shape["unit"])
    if kind == "ratings":
        return "a list of Rating records, [AC(current = A(16), voltage = V(400))]"
    if kind == "record":
        return {"solid": "Solid(...)", "shaft": "Shaft(...)", "made": "Made(...)",
                "datasheet": "an http(s) link or Datasheet(...)"}[shape["record"]]
    if kind == "any":
        return " or ".join([shape_said(one) for one in shape["of"]])
    if kind == "choice":
        return "a choice"
    return {"string": "a string", "int": "an int", "float": "a float", "bool": "True or False",
            "list": "a list", "dict": "a dictionary"}[kind]

def shape_takes(kind_shape, shape):
    """Whether an attribute of `shape` gives what one of `kind_shape`
    takes: an instance's attribute that a part's kind declares lands in its
    part, so it has to be of the kind's shape. A choice gives a string, as
    the design records it; a quantity, any unit of its kind.

    Args:
      kind_shape: the shape the kind declares.
      shape: the instance attribute's shape.

    Examples:

    ```python
    shape_takes(shape_of(str), shape_of(Choice))   # True
    ```
    """
    if kind_shape["shape"] == "any":
        return any([shape_takes(one, shape) for one in kind_shape["of"]])
    if shape["shape"] == "any":
        return all([shape_takes(kind_shape, one) for one in shape["of"]])
    if shape["shape"] == "choice":
        return kind_shape["shape"] in ["string", "choice"]
    if kind_shape["shape"] != shape["shape"]:
        return False
    if "quantity" in shape:
        return shape["quantity"] == kind_shape["quantity"]
    if shape["shape"] == "record":
        return shape["record"] == kind_shape["record"]
    return True

def _copy(value):
    if type(value) == "dict":
        return {key: _copy(item) for key, item in value.items()}
    if type(value) in ["list", "tuple"]:
        return [_copy(item) for item in value]
    return value

def _is_choice(value):
    return type(value) == "dict" and value.get("pf") == "choice"

def _matches(ty, value):
    return shape_fits(shape_of(ty), value)

def _shown(value):
    """A value as a sheet reads it, in an error: a choice by its name, a
    quantity with its unit."""
    if _is_choice(value):
        return value["text"]
    if hasattr(value, "unit") and hasattr(value, "value"):
        return "%s %s" % (value.value, value.unit)
    if type(value) in ["tuple", "list"]:
        shown = ", ".join([_shown(v) for v in value])
        return "(%s)" % shown if type(value) == "tuple" else "[%s]" % shown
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

def _declared(sort, ty, default, required, allowed, doc):
    shape = shape_of(ty)
    if type(required) != "bool" or type(doc) != "string":
        fail("%s's required is True or False and its doc a string" % ("a setting" if sort == "setting" else "an attribute"))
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
    return {"sort": sort, "type": ty, "shape": shape, "default": default, "required": required, "allowed": allowed,
            "doc": doc}

def Attribute(ty, default = None, required = False, allowed = None, doc = ""):
    """Declare a value of the part: what is bought, which a type states in
    `part = Part(...)` or, a generic that names no part number, leaves to
    each instance.

    A type takes every attribute its parents declare, and its part's values
    are closed by them: `Part(...)` with a name no one of them declares, or
    a value of the wrong shape, stops the build at the type, naming the
    nearest attribute. A required one that a type with a part number
    neither states nor names in its datasheet's `unread` is a gap `pf
    library check` lists; the build goes on. An instance of a generic
    states what the generic leaves open, and its value lands in that
    instance's part; an instance may state a value its type fixes only as
    the type fixes it. What each instance sets and is never bought, a
    motor starter's setting, a tube's cut length, is a `Setting`.

    Args:
      ty: `str`, `int`, `float`, `bool`, `list`, `dict`; a unit, which
        stands for every quantity of its kind (`Attribute(ohm)` takes
        `kohm(14.7)`); `Range(unit)`, a `(min, max)` pair of them;
        `Steps(unit)`, a list of them; `Pair(unit)`, two that are no range;
        `Ratings`, a list of `Rating` records; `Solid`, `Shaft`, `Made` or
        `Datasheet`, the record each makes; `Choice`, whose `allowed` lists
        the choices; or a list of these, any of which it takes.
      default: the value an instance of a generic has when it states none,
        a chip size.
      required: a part of it states it; it cannot also have a default.
      allowed: the only values it may take.
      doc: what the value means, shown with the type.

    Examples:

    ```python
    attributes = {"resistance": Attribute(ohm, required = True, doc = "its resistance"),
                  "setting": Attribute(Range(A), doc = "the overload's adjustable current"),
                  "finish": Attribute(str, allowed = ["tin", "silver"], doc = "its contacts' plating")}
    ```
    """
    return _declared("value", ty, default, required, allowed, doc)

def Setting(ty, default = None, required = False, allowed = None, doc = ""):
    """Declare a setting of a use: what each instance sets and is never
    part of what is bought, a motor starter's overload set to its motor, a
    tube's cut length, a chosen probe count. An instance states it, and it
    stays the instance's alone, among its attributes.

    A type's settings are closed: an instance call with a name the type and
    its parents do not declare is an error, and so is a value of the wrong
    type, a missing required one, or one outside `allowed`. Lists and dicts
    are accepted, their contents unchecked. Passing None explicitly is
    refused.

    Args:
      ty: what it takes, as `Attribute` says.
      default: the value an instance has when it gives none.
      required: an instance has to give one; it cannot also have a default.
      allowed: the only values it may take.
      doc: what the setting means, shown with the type.

    Examples:

    ```python
    settings = {"set": Setting(A, required = True, doc = "the overload's current, its motor's rated current"),
                "length": Setting(mm, doc = "the length it is cut to")}
    ```
    """
    return _declared("setting", ty, default, required, allowed, doc)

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

def Pin(physical, required = False, optional = False, doc = "", earths = None, supply = None):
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
      supply: the name of a required supply input, such as "X60". The
        supply-input check looks for an external connection at each pin
        of this input, including its returns. Leave this off pass-through
        outputs. This checks connectivity only.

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
    if supply != None:
        if type(supply) != "string" or not supply.strip() or optional or type(physical) == "list":
            fail("supply names a required input on a single pin, e.g. Pin('X60.1', supply = 'X60')")
        place["supply"] = supply.strip()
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

def _entry(field):
    """One attribute as a type's record writes it."""
    def record(value):
        if type(value) == "list":
            return [_recorded(one) for one in value]
        return _recorded(value)
    return {k: record(v) for k, v in field.items() if k not in ["type", "entry"]} | {"type": _type_name(field["type"])}

def _schema(attributes):
    """Each attribute as a type's record writes it: written once where it
    is declared, and shared by every child that keeps it."""
    return {key: value["entry"] if "entry" in value else _entry(value) for key, value in attributes.items()}

def _expected(field):
    """What an attribute takes, for an error: a quantity by its kind and
    units, a choice by the choices."""
    ty = field["type"]
    if type(ty) == "unit":
        return "a quantity in %s" % " or ".join(ty.units)
    if ty == Choice:
        return "one of " + ", ".join([_shown(one) for one in field["allowed"]])
    if field["shape"]["shape"] in ["string", "int", "float", "bool", "list", "dict"]:
        return _type_name(ty)
    return shape_said(field["shape"])

def _signature(parameters, several, circuits, stated_by_instance, declared_ports):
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
    # What every part has, its maker and its size, is named once, not
    # listed: the root of the tree declares it, and `pf library show` shows it.
    named = [key + (" (required)" if field["required"] else "") for key, field in stated_by_instance.items()
             if field["sort"] == "value" and (field["required"] or field.get("declared") != "pf.Part")]
    every = [key for key, field in stated_by_instance.items()
             if field["sort"] == "value" and not field["required"] and field.get("declared") == "pf.Part"]
    if named or every:
        said.append("values it leaves open " + ", ".join(named + (["what every part has (pf library show pf.Part)"] if every else [])))
    settings = [key + (" (required)" if field["required"] else "") for key, field in stated_by_instance.items()
                if field["sort"] == "setting"]
    if settings:
        said.append("settings " + ", ".join(settings))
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
    INPUTS = ComponentType("acme.INPUTS8", parent = IO_MODULE,
        pins = {...},
        part = Part(signal = "digital", direction = "input", channels = 8, width = mm(12), height = mm(100)),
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
    DIN_CLIP = ComponentType("acme.DIN_CLIP", parent = BRACKET, part = Part(width = mm(12), height = mm(40), depth = mm(10),
        made = Made("//mechanical/din-clip.scad", process = "3D print, PETG"),
        solid = Solid("//mechanical/din-clip.stl")))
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
      part: the fitted part's type, from a library; a `solid` in it is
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
    part = part_of(part, "Fitted")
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
      part: its type, from a library, one with no ports: its size, and where it
        has one, its `solid` and how it is `made`.
      mount: what carries it, `OnRail(...)` or `OnWall()`, for one on a rail
        or a plate.
      purpose: what this one is for.

    Examples:

    ```python
    h1 = Mechanical("H1", part = SCOPE_STAND, purpose = "stand for M1 and M2")
    ```
    """
    part = part_of(part, "Mechanical")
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
    SWITCH_25A = ComponentType("acme.SWITCH_25A", parent = SWITCH_DISCONNECTOR, ...,
        part = Part(...,
            shaft = Shaft(at = (mm(17.5), mm(34), mm(56.15)), size = mm(6))))
    HANDLE = part_with(DOOR_HANDLE, ..., width = mm(65), height = mm(65),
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

# The records an attribute can take, by the function that makes each.
_RECORDS = [(Solid, "solid"), (Shaft, "shaft"), (Made, "made"), (Datasheet, "datasheet")]

_LETTERS = "abcdefghijklmnopqrstuvwxyz"

def _kind_word(word):
    return (type(word) == "string" and bool(word) and word[0] in _LETTERS and word[-1] != "-" and
            all([c in _LETTERS + "0123456789-" for c in word.elems()]) and "--" not in word)

def _distance(a, b):
    """How many letters change one name into another."""
    row = list(range(len(b) + 1))
    for i in range(1, len(a) + 1):
        last, row[0] = row[0], i
        for j in range(1, len(b) + 1):
            last, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, last + (0 if a[i - 1] == b[j - 1] else 1))
    return row[len(b)]

def closest(name, names):
    """The one of `names` nearest `name` as written, where one is near
    enough to be what was meant, else None: what an error names.

    Args:
      name: the name written.
      names: the names that would have been taken.

    Examples:

    ```python
    closest("rated_curent", ["rated_current", "rated_voltage"])   # "rated_current"
    ```
    """
    best = None
    for one in sorted(names):
        far = _distance(name, one)
        if far <= max(2, len(name) // 3) and (best == None or far < best[0]):
            best = (far, one)
    return best[1] if best != None else None

def Part(**values):
    """The values of a part, as a type states them:
    `ComponentType(..., part = Part(manufacturer = ..., mpn = ..., ...))`.

    What a part may state is its type's: the attributes the type and its
    parents declare, each in its shape. A name none of them declares, or a
    value of another shape, stops the build at the type, naming the nearest
    attribute. What a part is comes from its type too: the record a design
    carries keeps `kind`, the nearest word the tree gives it, and `kinds`,
    the words from the root down; a type says a word only where the tree
    introduces it, `ComponentType(..., kind = "contactor")`.

    A part states its dimensions as the datasheet gives them: `width` along
    a rail, `height` on the panel, `depth` off it. Mounting hardware a
    layout names, a rail, a duct, an end bracket, a rack's panel, is a type
    with no ports, and states its maker's model as a value, `solid =
    Solid(...)`.

    Args:
      **values: what it states: `manufacturer`, `mpn`, `designation`,
        dimensions, ratings.

    Examples:

    ```python
    Part(manufacturer = "Acme", mpn = "T-2.5", width = mm(5.2), rated_current = A(24))
    ```
    """
    if "kind" in values or "kinds" in values:
        word = values.get("kind")
        generic = word.upper().replace("-", "_") if type(word) == "string" else "CONTACTOR"
        fail(("Part: what a part is, is its type's: ComponentType(..., parent = %s, part = Part(...)), " +
              "a generic of @pf/generics.star (pf library show %s) or a library's type under one; a type " +
              "that introduces a word of its own says ComponentType(..., parent = ..., kind = %r)") % (
            generic, word if type(word) == "string" else "contactor", word if type(word) == "string" else "word"))
    for key, value in values.items():
        if value == None:
            fail("Part: %s cannot be None; leave out what the source does not state, and name it in its datasheet's unread" % key)
    return {"pf": "part", "values": dict(values)}

def declaration(value, what = "parent"):
    """What a type says of every part and instance of it, as its children
    inherit it: its ports with their parameters, its attributes and
    settings, its part's values, the words it is known by and its
    ancestors, and its drawing. `ComponentType(..., parent = ...)` reads
    it; so does what takes a type to ask what it is.

    Args:
      value: a type, as `ComponentType` returns it.
      what: what the value was given as, for the error.

    Examples:

    ```python
    declaration(CONTACTOR)["kinds"]   # ["part", "switchgear", "contactor"]
    ```
    """
    said = value(None, describe = "declaration") if type(value) == "function" else None
    if type(said) != "dict" or said.get("pf") != "declaration":
        fail("%s takes a type, such as CONTACTOR from @pf/generics.star or a library's; got %s" % (
            what, "a " + type(value) if type(value) != "function" else "a function that is no component type"))
    return said

def word_of(value):
    """The word a type is known by: the nearest one its tree gives it,
    `"contactor"` for every contactor's type.

    Args:
      value: a type.

    Examples:

    ```python
    word_of(TERMINAL_BLOCK)   # "terminal-block"
    ```
    """
    kinds = declaration(value, "word_of")["kinds"]
    if not kinds:
        fail("word_of: %s stands outside the tree of types; it has no parent" % declaration(value)["name"])
    return kinds[-1]

def part_of(value, what = "part"):
    """The part record a type gives each part of it: what a layout, a rack
    or a termination takes from a library's type with no ports, a rail, a
    duct, a ferrule. A part record itself, as a design carries it, is taken
    as it is.

    Args:
      value: a type with a part, or a part record with its `kinds`.
      what: what the value was given as, for the error.

    Examples:

    ```python
    part_of(TS35_RAIL)["width"]
    ```
    """
    if type(value) == "dict" and "kind" in value and "kinds" in value:
        return value
    if type(value) == "function":
        described = value(None, describe = True)
        part = described.get("aspects", {}).get("part") if type(described) == "dict" else None
        if type(part) == "dict" and "kinds" in part:
            return part
    fail("%s takes a part's type, ComponentType(..., parent = ..., part = Part(...)), a library's or a generic of @pf/generics.star; got %s" % (
        what, ("a record with no kinds, %s" % value.get("kind")) if type(value) == "dict" else type(value)))

def _closed(type_name, attributes, base, values):
    """A part's values: `base`, the ones its parents state, with `values`
    stated over them, each an attribute the type declares, in its shape and
    among what it allows. A child's value wins over its parent's: a part
    under a generic that states two poles may have three."""
    stated = dict(base)
    for key, value in values.items():
        field = attributes.get(key)
        if field == None or field["sort"] != "value":
            near = closest(key, [name for name, one in attributes.items() if one["sort"] == "value"])
            fail("%s: no type it is under declares %s%s; its part takes %s" % (type_name, key,
                (", did you mean %s?" % near) if near != None else "",
                ", ".join(sorted([name for name, one in attributes.items() if one["sort"] == "value"])) or "nothing"))
        if not shape_fits(field["shape"], value):
            fail("%s: its part's %s takes %s; got %s" % (type_name, key, _expected(field), _shown(value)))
        if field["allowed"] != None and value not in field["allowed"] and _recorded(value) not in [_recorded(one) for one in field["allowed"]]:
            fail("%s: its part's %s is one of %s; got %s" % (type_name, key,
                ", ".join([_shown(one) for one in field["allowed"]]), _shown(value)))
        stated[key] = _recorded(value)
    return stated

def makes(parent, function):
    """A function that makes types, as the tree lists it: the type its
    types are under. A connector of any count, a cable of any number of
    conductors, is a type a function makes, `connector(8, "male")`; `pf
    library show` and `pf library find` list the function under `parent`,
    beside the parts there, with its parameters and its usage: the example
    its docstring gives, which `pf library check` evaluates.

    The function is called as it was; what it makes is a child of
    `parent`. A library rebinds the function's name to what this returns,
    so a sheet loads it by its own name.

    Args:
      parent: the type its types are under, `CONNECTOR`.
      function: the function, whose docstring says what each parameter is
        and gives one use of it under Examples, a call whose result is
        placed, that evaluates as it is written.

    Examples:

    ```python
    def din_cable(conductors):
        # A DIN 47100 cable of `conductors` conductors; its docstring's
        # example is din_cable(4)("W1", length = mm(2000)).
        return CableType("hardware.DinCable%d" % conductors, parent = CABLE, ...)
    din_cable = makes(CABLE, din_cable)
    ```
    """
    said = declaration(parent, "makes")
    if type(function) != "function":
        fail("makes takes the function that makes the types; got %s" % type(function))
    maker = {"pf": "maker", "parent": said["name"], "lineage": said["lineage"], "kinds": said["kinds"]}

    def made(*args, describe = False, **values):
        # The library listing reads what it is, and the function whose doc
        # it shows.
        if describe == "function":
            return function
        if describe:
            return maker
        return function(*args, **values)
    return made

def part_with(value, **values):
    """A type's part record with more values, checked as `Part` is checked
    against the type: what a constructor adds to the part a library's type
    gives it, a cordset's length.

    Args:
      value: a type with a part.
      **values: what it states besides, each an attribute of the type.

    Examples:

    ```python
    part_with(M12_CORDSET, length = mm(1500), moulded = True)
    ```
    """
    said = declaration(value, "part_with")
    if not said["kinds"]:
        fail("part_with: %s stands outside the tree of types; it has no parent" % said["name"])
    return {"kind": said["kinds"][-1], "kinds": list(said["kinds"])} | \
           _closed(said["name"], {k: f for k, f in said["fields"].items() if f["sort"] == "value"}, said["part"], values)

def part_is(part, value):
    """Whether a part is of the type a word names, or of one under it: the
    question the tree answers, by the part's `kinds`.

    Args:
      part: a part record, or a type.
      value: a type, `TERMINAL_BLOCK`; its word is asked.

    Examples:

    ```python
    part_is(part_of(X1_TYPE), TERMINAL_BLOCK)
    ```
    """
    word = word_of(value)
    if type(part) == "function":
        part = part_of(part)
    if type(part) != "dict":
        return False
    return word in part.get("kinds", [part.get("kind")])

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

def _declarations(type_name, inherited, own, sort, keyword, introduces):
    """A type's attributes or settings: its parent's, with its own beside
    them. A child keeps every one its parents declare, each in its shape;
    it may say more of one, a default, a narrower `allowed`, that it is
    required. A value required by a type that introduces a word, `kind =
    "contactor"`, is one every part under it states, and a gap where a
    library's part does not; one required by a type that introduces none, a
    library's generic, a hookup wire's colour, is one each of its instances
    states, `asked`."""
    maker = "Setting" if sort == "setting" else "Attribute"
    if type(own) != "dict":
        fail("%s: %s maps a name to %s(...)" % (type_name, keyword, maker))
    merged = dict(inherited)
    for key, field in own.items():
        if not _identifier(key) or key in ["kind", "kinds", "name", "pins", "ports", "jacks", "tag", "purpose", "describe", "fitted"]:
            fail("%s: %r cannot be the name of an attribute or a setting" % (type_name, key))
        if type(field) != "dict" or field.get("sort") not in ["value", "setting"]:
            fail("%s: %s %s takes %s(...)" % (type_name, keyword, key, maker))
        if field["sort"] != sort:
            fail(("%s: %s is a %s, and %s holds %ss: a value of what is bought is an Attribute(...) in " +
                  "attributes, what each instance sets is a Setting(...) in settings") % (
                type_name, key, "setting" if field["sort"] == "setting" else "value of the part", keyword,
                "setting" if sort == "setting" else "value"))
        before = inherited.get(key)
        asked = {"asked": True} if field["required"] and not introduces else {}
        if before == None:
            merged[key] = field | {"declared": type_name} | asked
            merged[key] = merged[key] | {"entry": _entry(merged[key])}
            continue
        if before["sort"] != sort:
            fail("%s: %s declares %s as a %s; a child keeps it so" % (
                type_name, before["declared"], key, "setting" if before["sort"] == "setting" else "value of the part"))
        if not shape_takes(before["shape"], field["shape"]):
            fail("%s: %s declares %s as %s; a child keeps its shape, and %s declares it as %s" % (
                type_name, before["declared"], key, shape_said(before["shape"]), type_name, shape_said(field["shape"])))
        merged[key] = field | {"declared": before["declared"]} | asked
        merged[key] = merged[key] | {"entry": _entry(merged[key])}
    return merged

def _tree(type_name, parent, kind, attributes, settings, part):
    """Where a type stands in the one tree of types, and what it takes from
    it: its parent's declaration, the words from the root to it, its
    ancestors' names and its own, every attribute and setting, and its
    part's values."""
    inherited = declaration(parent, type_name + ": parent") if parent != None else None
    if kind != None and not _kind_word(kind):
        fail("%s: kind is the word the type introduces, lowercase words joined by hyphens, such as \"solid-state-contactor\"; got %r" % (
            type_name, kind))
    if kind != None and inherited == None and kind != "part":
        fail("%s introduces %r with no parent: a word stands in std's tree, ComponentType(..., parent = PART or another type of @pf/generics.star, kind = %r)" % (
            type_name, kind, kind))
    if kind != None and inherited != None and kind in inherited["kinds"]:
        fail("%s: %r is a word one of its parents introduces already; a child introduces a word of its own, or none" % (type_name, kind))
    if inherited == None and kind == None and (part != None or attributes):
        fail(("%s: a type with a part's values has a parent, ComponentType(%r, parent = ..., part = Part(...)): " +
              "a generic of @pf/generics.star, or a library's type under one") % (type_name, type_name))
    if part != None and (type(part) != "dict" or part.get("pf") != "part"):
        fail("%s: part takes Part(...), the part's values" % type_name)
    fields = _declarations(type_name, inherited["fields"] if inherited else {}, attributes, "value", "attributes",
                           kind != None)
    fields = _declarations(type_name, fields, settings, "setting", "settings", kind != None)
    stated = _closed(type_name, fields, inherited["part"] if inherited else {}, part["values"] if part != None else {})
    kinds = (inherited["kinds"] if inherited else []) + ([kind] if kind != None else [])
    return {"inherited": inherited, "kinds": kinds,
            "lineage": (inherited["lineage"] if inherited else []) + [type_name] if kinds else [],
            "fields": fields, "part": stated}

def _remarked_symbol(symbol, moved):
    """A parent's drawing, its anchors moved to the markings a child gives
    the parent's ports."""
    if not moved or type(symbol) != "dict":
        return symbol
    if "anchors" in symbol:
        return symbol | {"anchors": {anchor: moved.get(port, port) for anchor, port in symbol["anchors"].items()}}
    if symbol.get("pf") == "symbol-by" or "definition" in symbol:
        return symbol
    return {view: _remarked_symbol(one, moved) for view, one in symbol.items()}

def _stateable(fields, part, orderable, ports = {}):
    """What a call states of the part besides its ports: its settings, and
    the values a generic leaves open. A port's parameter takes its name
    before a value of the part, a coil port before the coil's rating: that
    value is then a child's to state, in its `Part(...)`. A part number is
    never a call's: a part with one is a type of its own."""
    return [key for key, field in fields.items()
            if field["sort"] == "setting" or (not orderable and key not in part and key not in ports and key != "mpn")]

def _not_stated(type_name, key, part):
    """Why a value of the part is no parameter of a type's call, for the
    error at the line that states it: the part states it, or it is one
    part's, or it is a part number."""
    if key in part:
        return "%s has no parameter %s: the part states it itself (%s). Remove it from this line." % (
            type_name, key, _shown(part[key]))
    if key == "mpn":
        return ("%s has no parameter mpn: a part number is a type of its own, a library's type under %s " +
                "that states it in part = Part(mpn = ...). Remove it from this line.") % (type_name, type_name)
    return ("%s has no parameter %s: it is one part, %s, and a value its part leaves open is its datasheet's " +
            "to state, never a sheet's; pf library check lists it. Remove it from this line.") % (type_name, key, part.get("mpn"))

def _given(type_name, fields, values):
    """The part's values an instance states, each one its type leaves open,
    checked against its declaration."""
    given = {}
    for key, value in values.items():
        field = fields[key]
        if value == None:
            fail("%s: attribute %s cannot be None" % (type_name, key))
        if not shape_fits(field["shape"], value):
            fail("%s: attribute %s expects %s; got %s" % (type_name, key, _expected(field), _shown(value)))
        if field["allowed"] != None and value not in field["allowed"]:
            fail("%s: attribute %s is not allowed; it takes %s, got %s" % (
                type_name, key, ", ".join([_shown(one) for one in field["allowed"]]), _shown(value)))
        given[key] = _recorded(value)
    return given

def _defaults(fields, part, given, orderable):
    """What a generic's instance takes where it states nothing: each
    attribute's default."""
    if orderable:
        return {}
    return {key: _recorded(field["default"]) for key, field in fields.items()
            if field["sort"] == "value" and field["default"] != None and key not in part and key not in given}

def ComponentType(type_name, parent = None, kind = None, pins = {}, ports = {}, jacks = {}, attributes = {},
                  settings = {}, part = None, datasheet = None,
                  symbol = None, doc = None, nets = [], purpose = None,
                  representations = [], mating = None, model = None, draw = None,
                  aspects = {}, construction = [], foot = None, opens = [],
                  landing = {}, accessories = {}, footprint = None, solid = None, mount = None, shown = [],
                  fitted = [], fittings = {}, units = None):
    """Define a component type: a library record and the constructor that makes
    one component of it.

    Every type of a part stands in one tree. A type has a parent and takes
    from it its attributes and settings, its ports with their parameters,
    its part's values, and what it says of every instance where the child
    says none of its own: its symbol, own nets, purpose, construction,
    foot, links that open, landing, drawing style, model, footprint, shown
    values and mount. A child may give the parent's ports its own markings
    (by parameter), add ports, attributes and settings, state values over
    its parent's, its own winning, and draw itself otherwise; it never
    drops or renames a port parameter or an attribute, nor changes an
    attribute's shape. So a sheet line written for the parent builds with
    the child in its place, as far as its ports and settings go: a value
    the child states is the part's, and the line that stated it says so.
    Std's generics (`@pf/generics.star`) are the upper levels; a library
    adds its parts under them, and may add generics of its own. Types that
    differ in their ports, a contactor's poles, are types of their own
    under one parent.

    Every type is placed by calling it, a part number or none, ports or
    none. One without a part number is a generic, its part not chosen yet:
    it builds, its instances state what it leaves open, and the build says
    it is not chosen. A type with no ports is placed whole, a contactor not
    yet known to the pin, an end cover; and a layout or a termination
    takes such a type as the part it places, a rail, a ferrule.

    A call takes exactly its ports, the values the type leaves open and
    its settings. A value the type or one above it states is the part's: a
    call that states it, even as the part does, stops the build at that
    line, `<type> has no parameter <name>: the part states it itself
    (<value>)`. A type with a part number leaves an instance none of its
    part's values: what it does not state is a gap its datasheet fills.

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
      parent: the type it is one of: a type of `@pf/generics.star`, or a
        library's type under one; the one whose ports it has. Only std's
        root has none, and a type with no part, a sheet's own abstraction,
        may stand outside the tree.
      kind: the word for what it is, where the tree introduces one:
        `"contactor"` on std's contactor. Its children inherit it; one
        that is a narrower thing says its own. A library's part says none
        unless it introduces one.
      pins: the electrical ports, as a list of markings or parameter to a
        marking, a list of markings, or `Pin(...)`; and the circuits over
        them, `Signal(...)`, `Channel(...)` or `Pins(...)`.
      ports: the fluidic ports, the same way, with `Port(...)`.
      jacks: the network ports, each a `Jack(...)`, which says its face.
      attributes: name to `Attribute(...)`: the values of the part it adds
        to its parents'.
      settings: name to `Setting(...)`: what each instance sets and is
        never bought, which it adds to its parents'.
      part: its part's values, `Part(...)`, closed by its attributes and
        its parents': each a value one of them declares, in its shape. A
        type that names an `mpn` is one orderable part, and what it leaves
        open is a gap `pf library check` lists. A generic names none, and
        each instance states what it leaves open, which lands in that
        instance's part; never what the type states. Every instance carries
        the part, with `kind`, its nearest word, and `kinds`, the words
        from the root down.
      datasheet: an http(s) link to the manufacturer's page, or
        `Datasheet(...)`: the link, the day its values were read, and what
        it does not state.
      units: named partial symbols such as {"coil": Coil, "contact": NO}.
        On a sheet sharing only those ports, the matching unit replaces
        the whole symbol. Each anchor reaches one distinct physical pin.
        The full device keeps its own drawing and every port.
      symbol: how a schematic draws it: one `symbol`, one per lens, or
        `symbol_by(...)`, chosen by an attribute. A symbol read from KiCad,
        `KicadSymbol(...)`, has a pin for each of the type's pins and none
        other: its pin numbers are the markings.
      doc: what the type is; every instance shares it.
      nets: the part's own junctions, each the physical ports one joins, always;
        a relay switch or a valve seat joins only in a state, and is no net.
      purpose: the `presentation` purpose every instance carries.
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
      accessories: parts its series needs beside it with no connectivity of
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
      fittings: optional named parts. Each function takes the selected type and
        the host part and returns the checked Fitted record.
      fitted: parts every component of the type has fitted to it,
        `Fitted(...)`: a printed holder its maker's model leaves out.
      shown: the attributes a drawing writes beside a part, in order, as
        its value: `["value", "tolerance"]` reads `14.7 kΩ 1%`. With none,
        a part shows its part number.

    Examples:

    ```python
    Terminal = ComponentType("company.Terminal", parent = FEED_THROUGH_TERMINAL_BLOCK,
        part = Part(manufacturer = "Company", mpn = "T-2.5", rated_current = A(24), width = mm(5.2)),
        settings = {"label": Setting(str, doc = "what its marker says")},
        doc = "A through-terminal.")
    x = Terminal("X1", p1 = supply, label = "24V")
    ```
    """
    made = made_by()
    if type(type_name) != "string" or not type_name.strip():
        fail("component type needs a name")
    tree = _tree(type_name, parent, kind, attributes, settings, part)
    inherited, kinds, fields, stated_part = tree["inherited"], tree["kinds"], tree["fields"], tree["part"]
    orderable = "mpn" in stated_part
    own_places = []
    for keyword, group in [("pins", pins), ("ports", ports), ("jacks", jacks)]:
        own_places += _group(type_name, keyword, group, GROUPS[keyword])
    # A child keeps its parent's ports by parameter, in the parent's order,
    # and may give one its own marking; what the parent said by marking
    # follows the marking.
    moved = {}
    places = own_places
    # A drawing taken whole from the parent is the parent's, already read.
    kept_symbol = inherited != None and symbol == None
    if inherited != None:
        mine = {parameter: field for parameter, field in own_places}
        places = []
        for parameter, field in inherited["places"]:
            new = mine.get(parameter)
            if new == None:
                places.append((parameter, field))
                continue
            if ("circuit" in field) != ("circuit" in new) or new["domain"] != field["domain"]:
                fail("%s: %s takes its parent's %s %s as its parent declares it, in the %s domain" % (
                    type_name, parameter, words(field["domain"])["port"], parameter, field["domain"]))
            if "circuit" not in field and type(field["physical"]) == "string" and type(new["physical"]) == "string":
                moved[field["physical"]] = new["physical"]
            places.append((parameter, new))
        names = [parameter for parameter, _ in inherited["places"]]
        places += [(parameter, field) for parameter, field in own_places if parameter not in names]
        remark = lambda markings: [moved.get(m, m) for m in markings]
        if symbol == None:
            symbol = _remarked_symbol(inherited["symbol"], moved)
        if units == None:
            units = _remarked_symbol(inherited.get("units"), moved)
        if not nets:
            nets = [remark(net) if type(net) == "list" else net | {"ports": remark(net["ports"])} for net in inherited["nets"]]
        if purpose == None:
            purpose = inherited["purpose"]
        if not construction:
            construction = remark(inherited["construction"])
        if foot == None and inherited["foot"] != None:
            foot = moved.get(inherited["foot"], inherited["foot"])
        if not opens:
            opens = [remark(list(pair)) for pair in inherited["opens"]]
        if not landing:
            landing = {moved.get(port, port): spec for port, spec in inherited["landing"].items()}
        if draw == None:
            draw = inherited["draw"]
        if model == None:
            model = inherited["model"]
        if footprint == None:
            footprint = inherited["footprint"]
        if not shown:
            shown = inherited["shown"]
        if mount == None:
            mount = inherited["mount"]
    attributes = fields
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
    for parameter, field in places:
        if field["domain"] == "network" and "jack" not in field:
            fail("%s: jack %s says what socket it is: Jack(%r, face = RJ45)" % (type_name, parameter, field["physical"]))
    # What an instance names besides its ports.
    port_names = {parameter: True for parameter, _ in places}
    stateable = _stateable(fields, stated_part, orderable, port_names)
    for parameter, field in places:
        if "circuit" in field:
            if not _identifier(parameter) or parameter in _RESERVED or parameter in stateable:
                fail(type_name + ": invalid or conflicting parameter " + str(parameter))
            circuits[parameter] = field
            continue
        physical = field["physical"]
        port = words(field["domain"])["port"]
        # A marking that is its own parameter is one where it can be; any
        # other parameter has to be one a sheet can write.
        named = parameter != physical
        if named and (not _identifier(parameter) or parameter in _RESERVED or parameter in stateable):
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
        if named or (_identifier(parameter) and parameter not in _RESERVED and parameter not in stateable):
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
    schema = _schema(attributes)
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
    elif kept_symbol and not moved and inherited.get("used") != None:
        used = inherited["used"]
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
                     ({"supply": field["supply"]} if "supply" in field else {}) |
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
    if type(accessories) != "dict" or not all([type(k) == "string" for k in accessories]):
        fail(type_name + ": accessories maps a role, such as \"end-cover\", to a part's type")
    if accessories:
        record["accessories"] = {role: part_of(one, "accessories") for role, one in accessories.items()}
    if schema:
        record["attributes"] = schema
    if inherited != None:
        record["parent"] = inherited["name"]
    if kinds:
        record["lineage"] = tree["lineage"]
    if kind != None:
        record["kind"] = kind
    record.update(sources)
    if text != None:
        record["doc"] = text
    if used:
        record["symbols"] = {use["name"]: use["definition"]
                             for uses in [used] + [uses for _, uses in choices] for use in uses.values()}
    if units != None:
        if type(units) != "dict":
            fail(type_name + ": units maps unit names to symbols")
        views_by_unit = {}
        selected = {}
        for unit, drawing in units.items():
            if type(unit) != "string" or not unit.strip():
                fail(type_name + ": a symbol unit needs a name")
            uses = symbol_uses(drawing, declared_ports)
            for view, use in uses.items():
                pins_of_unit = [use["anchors"].get(a, a) for a in use["definition"]["anchors"]]
                if not pins_of_unit or len({pin: True for pin in pins_of_unit if pin in declared_ports}) != len(pins_of_unit):
                    fail("%s: unit %s needs distinct, declared pins for its anchors" % (type_name, unit))
                key = (view, tuple(sorted(pins_of_unit)))
                if key in selected:
                    fail("%s: units %s and %s select the same pins" % (type_name, selected[key], unit))
                selected[key] = unit
                symbols = record.setdefault("symbols", {})
                if use["name"] in symbols and symbols[use["name"]] != use["definition"]:
                    fail("%s: conflicting drawings named %s" % (type_name, use["name"]))
                symbols[use["name"]] = use["definition"]
            views_by_unit[unit] = _drawn_as(uses)
        if views_by_unit:
            record["units"] = views_by_unit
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
    for slot, make in fittings.items():
        if not _identifier(slot) or slot in _RESERVED or slot in parameters or slot in several or slot in circuits or slot in attributes or type(make) != "function":
            fail(type_name + ": invalid fitting parameter " + str(slot))
    # Every instance's part: the words from the root down, and the values
    # the type fixes.
    base_part = ({"kind": kinds[-1], "kinds": list(kinds)} | stated_part) if kinds else None
    inheritable = {"pf": "declaration", "name": type_name, "kinds": kinds, "lineage": tree["lineage"], "places": places,
            "fields": fields, "part": stated_part, "symbol": symbol, "units": units, "nets": nets, "purpose": purpose,
            "construction": construction, "foot": foot, "opens": opens, "landing": landing, "draw": draw,
            "model": model, "footprint": footprint, "shown": shown, "mount": mount, "used": used,
            "unread": sources.get("sourced", {}).get("unread", {})}
    # A footprint Zener makes from the instance's values needs the ones it
    # requires, whatever a generic leaves open.
    made_from_values = type(footprint) == "dict" and "generic" in footprint and not orderable
    # What an instance may state: its settings, and what a generic leaves
    # open; each required where an instance must state it. An error and
    # the listing read it whole, so it is made when one asks.
    def by_instance(key):
        field = attributes[key]
        return field["required"] and (field["sort"] == "setting" or made_from_values or field.get("asked", False))
    required_by_instance = [key for key in stateable if by_instance(key)]
    def stated_by_instance():
        return {key: attributes[key] | {"required": by_instance(key)} for key in stateable}

    def instantiate(name, pins = {}, ports = {}, jacks = {}, tag = None, purpose = purpose, describe = False, fitted = [], **values):
        # A child reads what it inherits.
        if describe == "declaration":
            return inheritable
        # A type can be described without being instantiated: the library
        # listing reads what it makes.
        if describe:
            return {"name": type_name, "type": record, "aspects": fixed | ({"part": base_part} if base_part != None else {}) |
                    ({"presentation": presentation} if presentation else {}) |
                    ({"footprint": _footprint_of(footprint, stated_part)} if footprint != None else {}),
                    # What a call takes, as `pf library show` lists it: each
                    # parameter, whether a call must give it.
                    "takes": [[key, field.get("required", False)] for key, field in
                              (parameters | several | circuits | stated_by_instance() | {slot: {} for slot in fittings}).items()]} | \
                   ({"made_by": made} if made else {})
        selected = {slot: values.pop(slot) for slot in fittings if slot in values}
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
        # A value the part states, or one part's, is no parameter; a name
        # no type in the tree declares is unknown.
        for key in values:
            if key in attributes and key not in stateable and key not in parameters and key not in several and \
               key not in circuits:
                fail(_not_stated(type_name, key, stated_part))
        unknown = [key for key in values if key not in attributes and key not in parameters and
                   key not in several and key not in circuits]
        if unknown:
            near = closest(unknown[0], list(attributes) + list(parameters) + list(several) + list(circuits))
            fail("%s: unknown parameter%s %s%s; it takes %s" % (type_name, "s" if len(unknown) > 1 else "",
                ", ".join(unknown), (", did you mean %s?" % near) if near != None and len(unknown) == 1 else "",
                _signature(parameters, several, circuits, stated_by_instance(), declared_ports)))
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
        missing += ["attribute " + key for key in required_by_instance if key not in values]
        if missing:
            fail("%s: missing required %s; it takes %s" % (type_name, ", ".join(missing),
                _signature(parameters, several, circuits, stated_by_instance(), declared_ports)))
        resolved = _resolve(type_name, {key: field for key, field in attributes.items() if field["sort"] == "setting"},
                            {key: value for key, value in values.items() if key in attributes and attributes[key]["sort"] == "setting"})
        given = _given(type_name, attributes,
                       {key: value for key, value in values.items() if key not in parameters and
                        key not in several and key not in circuits and attributes[key]["sort"] == "value"})
        own_part = _defaults(attributes, stated_part, given, orderable) | given
        # What the instance is, for its drawing and its footprint: its
        # part's values and its settings.
        view = stated_part | own_part | resolved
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
        if base_part != None:
            stated["part"] = base_part | own_part
        if footprint != None:
            stated["footprint"] = _footprint_of(footprint, view)
        drawn = presentation | ({"purpose": purpose.strip()} if purpose != None else {})
        if choices:
            value = view.get(symbol["attribute"])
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
        for slot, link in selected.items():
            if link != None:
                fitted.append(fittings[slot](link, view))
        for slot in fittings:
            if len([item for item in fitted if item["role"] == slot]) > 1:
                fail(type_name + ": more than one " + slot)
        if fitted:
            stated["pf.parts"] = fitted
        return Component(name, ports = connected,
            parameters = {parameter: field["physical"] for parameter, field in parameters.items() if parameter != field["physical"]} |
                         {parameter: field["physical"] for parameter, field in several.items()},
            nets = own, type = record,
            attributes = resolved | own_part | ({"tag": tag} if tag != None else {}),
            aspects = stated)

    return instantiate

# What a connection carries of its conductor's part, among its
# attributes, for the wire lists and the checks that read a conductor.
_CARRIED = ["gauge", "colour", "insulation", "stranding"]

def ConductorType(type_name, parent = None, domain = _NET, attributes = {}, settings = {}, part = None,
                  datasheet = None, doc = None):
    """Define a conductor or a pipe: one built span of a net, with two ends.

    Calling the result states one connection, built by a conductor for `Net`
    and by a pipe for `Line`, and makes no component: a conductor has no
    ports of its own. It is stated in a layout sheet, and names the two
    ports it joins, `HookupWire("W1", f1.p2, x1_p1.p1)`, which the
    schematic put on one net: a port, a parameter over ports one net goes
    on, or a termination stated on a port, `FERRULE_075(f1.p2)`; an end
    given none is free. It is a span of that net and joins nothing. Its
    settings are the connection's attributes, with its conductor's gauge,
    colour, insulation and stranding, and its designator is its name. A
    cable carries several conductors and is a part of its own:
    `CableType`.

    A conductor type stands in the tree as a component type does, under
    `CONDUCTOR` or `TUBE` of `@pf/generics.star` or a library's type under
    one, and its part is closed by the attributes it inherits. One that
    names no `mpn` is a generic: each connection states what it leaves
    open, a gauge and a colour, and the value lands in that connection's
    part.

    Args:
      type_name: the type's name, `library.Name`.
      parent: the type it is one of, `CONDUCTOR`.
      domain: `Net` for a conductor, `Line` for a pipe.
      attributes: name to `Attribute(...)`, values of the part it adds.
      settings: name to `Setting(...)`, what each connection sets, its
        `length`.
      part: its part's values, `Part(...)`.
      datasheet: an http(s) link to the manufacturer's page, or
        `Datasheet(...)`.
      doc: what the type is.

    Examples:

    ```python
    Wire = ConductorType("company.Wire", parent = CONDUCTOR, settings = {"length": Setting(mm)})
    w1 = Wire("W1", f1.p2, x1.p1, length = mm(250), gauge = mm2(0.75), colour = BK)
    w2 = Wire("W2", FERRULE_075(k1.a1), x1.p2)
    ```
    """
    made = made_by()
    if type(type_name) != "string" or not type_name.strip():
        fail("a conductor type needs a name")
    if domain not in [_NET, _LINE]:
        fail(type_name + ": domain must be Net or Line")
    tree = _tree(type_name, parent, None, attributes, settings, part)
    fields, stated_part, kinds = tree["fields"], tree["part"], tree["kinds"]
    orderable = "mpn" in stated_part
    stateable = _stateable(fields, stated_part, orderable)
    # What a connection states, as an error lists it: its settings, and
    # what a generic leaves open, each required where its type asks it.
    said = {key: field | {"required": field["required"] and (field["sort"] == "setting" or field.get("asked", False))}
            for key, field in fields.items() if key in stateable}
    sources = datasheet_fields(type_name, datasheet)
    for key in fields:
        if key in ["name", "net", "tag", "describe"]:
            fail(type_name + ": reserved conductor attribute " + key)
    text = clean(doc)
    if doc != None and text == None:
        fail(type_name + ": doc must not be empty")
    by = "pipe" if domain == _LINE else "conductor"
    record = {"name": type_name, "by": by, "domain": domain.domain}
    if fields:
        record["attributes"] = _schema(fields)
    if tree["inherited"] != None:
        record["parent"] = tree["inherited"]["name"]
    if kinds:
        record["lineage"] = tree["lineage"]
    record.update(sources)
    if text != None:
        record["doc"] = text
    base_part = ({"kind": kinds[-1], "kinds": list(kinds)} | stated_part) if kinds else None
    aspects = {"part": base_part} if base_part != None else {}
    inheritable = {"pf": "declaration", "name": type_name, "kinds": kinds, "lineage": tree["lineage"], "places": [],
            "fields": fields, "part": stated_part, "symbol": None, "nets": [], "purpose": None,
            "construction": [], "foot": None, "opens": [], "landing": {}, "draw": None,
            "model": None, "footprint": None, "shown": [], "mount": None,
            "unread": sources.get("sourced", {}).get("unread", {})}

    def instantiate(name, *ends, tag = None, describe = False, **values):
        if describe == "declaration":
            return inheritable
        # A type can be described without being stated: a wiring policy
        # carries the record and aspects of the conductors it will derive.
        if describe:
            return {"name": type_name, "type": record, "aspects": aspects,
                    "takes": [[key, field["required"]] for key, field in said.items()]} | ({"made_by": made} if made else {})
        layout_only("%s is a %s" % (name, by), ", between the ports it joins; a schematic passes the net it carries")
        for key in values:
            if key in fields and key not in stateable:
                fail(_not_stated(type_name, key, stated_part))
        unknown = [key for key in values if key not in fields]
        if unknown:
            near = closest(unknown[0], stateable)
            fail("%s: unknown parameter%s %s%s; it takes the two ports it joins, then %s" % (
                type_name, "s" if len(unknown) > 1 else "", ", ".join(unknown),
                (", did you mean %s?" % near) if near != None and len(unknown) == 1 else "",
                _signature({}, {}, {}, said, {}).replace("name, tag, purpose and fitted", "tag")))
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
        resolved = _resolve(type_name, {key: field for key, field in fields.items() if field["sort"] == "setting"},
                            {key: value for key, value in values.items() if fields[key]["sort"] == "setting"})
        given = _given(type_name, fields, {key: value for key, value in values.items() if fields[key]["sort"] == "value"})
        asked = [key for key, field in said.items() if field["sort"] == "value" and field["required"] and key not in values]
        if asked:
            fail("%s: missing required attribute %s; it takes the two ports it joins, then %s" % (
                type_name, ", ".join(asked), _signature({}, {}, {}, said, {}).replace("name, tag, purpose and fitted", "tag")))
        own_part = _defaults(fields, stated_part, given, orderable) | given
        stated = dict(aspects)
        if base_part != None:
            stated["part"] = base_part | own_part
        carried = {key: value for key, value in (stated_part | own_part).items() if key in _CARRIED}
        return Connection(name, a = a, b = b, by = by, domain = domain, type = record,
            attributes = carried | own_part | resolved | ({"tag": tag} if tag != None else {}), aspects = stated)

    return instantiate
