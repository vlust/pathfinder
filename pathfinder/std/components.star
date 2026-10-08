"""Reusable leaf component types with closed pin and attribute declarations.

ComponentType returns a callable constructor. Definitions contain no hardware;
calling one creates exactly one physical Component with fresh unbound pins.
"""

def _type_name(ty):
    for constructor, name in [(str, "string"), (int, "int"), (float, "float"),
                              (bool, "bool"), (list, "list"), (dict, "dict"),
                              (mm, "mm"), (mm2, "mm2"), (awg, "AWG"), (bar, "bar"), (DN, "DN")]:
        if ty == constructor:
            return name
    fail("unsupported attribute type")

def _copy(value):
    if type(value) == "dict":
        return {key: _copy(item) for key, item in value.items()}
    if type(value) in ["list", "tuple"]:
        return [_copy(item) for item in value]
    return value

def _matches(ty, value):
    name = _type_name(ty)
    if name in ["mm", "mm2", "AWG", "bar", "DN"]:
        return hasattr(value, "unit") and hasattr(value, "value") and value.unit == name and type(value.value) in ["int", "float"]
    return type(value) == name

def Attribute(ty, default = None, required = False, allowed = None, doc = ""):
    if default != None and not _matches(ty, default):
        fail("attribute default does not match " + _type_name(ty))
    if required and default != None:
        fail("required attributes cannot have a default")
    if allowed != None and (type(allowed) != "list" or not all([_matches(ty, v) for v in allowed])):
        fail("allowed values must match the attribute type")
    if allowed != None and default != None and default not in allowed:
        fail("attribute default is not allowed")
    return {"type": ty, "default": default, "required": required, "allowed": allowed, "doc": doc}

# Python/Starlark keywords and constructor metadata cannot be pin parameters.
_RESERVED = ["name", "pins", "tag", "purpose", "datasheet", "part", "properties",
    "symbol", "segments", "representations", "mating", "pin_aliases"]
_KEYWORDS = ["and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global",
    "if", "import", "in", "is", "lambda", "load", "nonlocal", "not", "or", "pass",
    "raise", "return", "try", "while", "with", "yield", "True", "False", "None"]

def _identifier(name):
    letters = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_"
    return (type(name) == "string" and bool(name) and name[0] in letters and
        all([name[i] in letters + "0123456789" for i in range(1, len(name))]) and
        name not in _KEYWORDS)

def Pin(physical, domain, required = False, doc = ""):
    """A named constructor parameter bound to one physical pin marking.

    In ComponentType(pins = {"p": Pin("1", Net)}), p= and component.p refer
    to physical contact 1. Continuity, symbols, and reports still use "1".
    """
    if type(physical) != "string" or not physical.strip() or physical != physical.strip() or any([
        c in physical for c in ["/", ":", "#", "\n", "\r", "\t"]]):
        fail("Pin needs a nonempty physical marking without /, :, #, or control characters")
    if domain not in [Net, Line]:
        fail("Pin domain must be Net or Line")
    if type(required) != "bool" or type(doc) != "string":
        fail("Pin required must be bool and doc must be string")
    return {"physical": physical, "domain": domain, "required": required, "doc": doc}

def _link(role, a, b, kind, attributes, fixed):
    if type(a) != "string" or type(b) != "string" or a == b:
        fail("a link joins two different physical pins of the type, by name")
    if type(attributes) != "dict" or type(fixed) != "dict":
        fail("link attributes and fixed values must be dictionaries")
    return {"a": a, "b": b, "role": role, "kind": kind, "attributes": attributes, "fixed": fixed}

def Conductor(a, b, kind = "wire", attributes = {}, fixed = {}):
    """Material with a cross-section carrying the medium from pin a to pin b.

    `attributes` maps link attribute names to the type's declared attributes,
    so each instance's values land on the conductor: {"length": "length"}.
    `fixed` gives construction data every instance shares.
    """
    return _link("conductor", a, b, kind, attributes, fixed)

def Screen(a, b, kind = "shield", attributes = {}, fixed = {}):
    """A braid or foil enclosing other conductors, from pin a to pin b."""
    return _link("screen", a, b, kind, attributes, fixed)

def Contact(a, b, kind = "contact", attributes = {}, fixed = {}):
    """A zero-length path through the part: a contact, a terminal bar, a joint."""
    return _link("contact", a, b, kind, attributes, fixed)

def ComponentType(type_name, pins, attributes = {}, part = None, datasheet = None,
                  symbol = None, doc = None, links = [], purpose = None, part_attributes = {},
                  representations = [], mating = None):
    attributes = _copy(attributes)
    part = _copy(part)
    links = _copy(links)
    part_attributes = _copy(part_attributes)
    if not type_name.strip():
        fail("component type needs a name")
    if datasheet != None and (type(datasheet) != "string" or not (datasheet.startswith("https://") or datasheet.startswith("http://"))):
        fail("datasheet must be an HTTP(S) URL")
    if type(pins) != "dict":
        fail("component pin declarations must be a dictionary")
    declared_pins = {}
    parameters = {}
    for parameter, declaration in pins.items():
        explicit = type(declaration) == "dict"
        field = Pin(**declaration) if explicit else Pin(parameter, declaration)
        physical = field["physical"]
        if physical in declared_pins:
            fail(type_name + ": duplicate physical pin " + physical)
        declared_pins[physical] = field["domain"]
        if explicit:
            if not _identifier(parameter) or parameter in _RESERVED or parameter in attributes:
                fail(type_name + ": invalid or conflicting pin parameter " + str(parameter))
            parameters[parameter] = field
        elif _identifier(parameter) and parameter not in _RESERVED and parameter not in attributes:
            parameters[parameter] = field
    for parameter, field in parameters.items():
        if parameter in declared_pins and field["physical"] != parameter:
            fail(type_name + ": pin parameter shadows physical pin " + parameter)
    # Physical views belong to the type, beside its pins: every instance of a
    # part looks the same, and only where it sits belongs to an assembly.
    if type(representations) != "list":
        fail("representations must be a list of representation() values")
    for key in attributes:
        if key in _RESERVED:
            fail("reserved component attribute: " + key)
    schema = {key: {k: v for k, v in value.items() if k != "type"} | {"type": _type_name(value["type"])} for key, value in attributes.items()}
    if part_attributes and type(part) != "dict":
        fail("part_attributes requires a part dictionary")
    if not all([field in attributes for field in part_attributes.values()]):
        fail("part_attributes must reference declared attributes")
    for declared in links:
        if type(declared) != "dict" or declared.get("role") not in ["conductor", "screen", "contact"]:
            fail(type_name + ": links must be Conductor(), Screen(), or Contact() declarations")
        if declared["a"] not in declared_pins or declared["b"] not in declared_pins:
            fail(type_name + ": link names a pin the type does not declare")
        if declared_pins[declared["a"]] != declared_pins[declared["b"]]:
            fail(type_name + ": a link cannot cross domains")
        if not all([field in attributes for field in declared["attributes"].values()]):
            fail(type_name + ": link attributes must reference declared attributes")

    def instantiate(name, pins = {}, tag = None, purpose = purpose, **values):
        if type(pins) != "dict":
            fail(type_name + ": pins must be a dictionary")
        if purpose != None and type(purpose) != "string":
            fail(type_name + ": purpose must be a string")
        unknown = [key for key in values if key not in attributes and key not in parameters]
        if unknown:
            fail(type_name + ": unknown parameter " + unknown[0] + "; expected " +
                ", ".join(sorted(list(parameters) + list(attributes))))
        unknown_pins = [key for key in pins if key not in declared_pins]
        if unknown_pins:
            fail(type_name + ": unknown pin " + unknown_pins[0])
        supplied = dict(pins)
        for parameter, field in parameters.items():
            physical = field["physical"]
            if parameter in values:
                if physical in supplied:
                    fail(type_name + ": pin " + physical + " supplied through both pins and " + parameter)
                if values[parameter] == None:
                    fail(type_name + ": pin parameter " + parameter + " cannot be None")
                supplied[physical] = values[parameter]
            if field["required"] and supplied.get(physical) == None:
                fail(type_name + ": missing required pin " + parameter + " (physical " + physical + ")")
        resolved = {}
        for key, field in attributes.items():
            if key not in values and field["required"]:
                fail(type_name + ": missing required attribute " + key)
            value = values.get(key, field["default"])
            if value == None:
                if key in values or field["required"]:
                    fail(type_name + ": attribute " + key + " cannot be None")
            elif not _matches(field["type"], value):
                fail(type_name + ": attribute " + key + " expects " + _type_name(field["type"]))
            if value != None and field["allowed"] != None and value not in field["allowed"]:
                fail(type_name + ": attribute " + key + " is not allowed")
            if value != None:
                resolved[key] = value
        # An unconnected pin still has a potential, named after the component and
        # the pin. Net() and Line() are given the parts rather than a joined
        # string: joining is where a dot in a name has to be kept apart from the
        # dot that separates the parts, and that is Pathfinder's business.
        connected = {pin: supplied.get(pin) if supplied.get(pin) != None else domain([name, pin])
            for pin, domain in declared_pins.items()}
        # A pin's domain is checked even when the type declares no links. A
        # port given for a pin connects at that port's net.
        for pin, value in connected.items():
            expected = "electrical" if declared_pins[pin] == Net else "fluidic"
            if type(value) not in ["net", "port"] or value.domain != expected:
                fail(type_name + ": pin " + pin + " expects " + expected)
        selected_part = Part(**(part | {key: resolved[field] for key, field in part_attributes.items()})) if type(part) == "dict" else part
        return Component(name, pins = connected,
            pin_aliases = {parameter: field["physical"] for parameter, field in parameters.items() if parameter != field["physical"]},
            part = selected_part, tag = tag, symbol = symbol,
            representations = representations, mating = mating,
            properties = {"component_type": type_name, "attributes": resolved, "attribute_schema": schema} |
                ({"datasheet": datasheet} if datasheet != None else {}) |
                ({"viewer": {"purpose": purpose}} if purpose != None else {}),
            links = [link(l["a"], l["b"], role = l["role"], kind = l["kind"],
                **({key: resolved[field] for key, field in l["attributes"].items() if field in resolved} |
                   l["fixed"])) for l in links],
            **({"doc": doc} if doc != None else {}))

    return instantiate
