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

def ComponentType(type_name, pins, attributes = {}, part = None, datasheet = None,
                  symbol = None, doc = None, continuity = [], purpose = None, part_attributes = {},
                  representations = [], mating = None):
    attributes = _copy(attributes)
    part = _copy(part)
    continuity = _copy(continuity)
    part_attributes = _copy(part_attributes)
    if not type_name.strip():
        fail("component type needs a name")
    if datasheet != None and (type(datasheet) != "string" or not (datasheet.startswith("https://") or datasheet.startswith("http://"))):
        fail("datasheet must be an HTTP(S) URL")
    if not all([domain in [Net, Line] for domain in pins.values()]):
        fail("component pin declarations must be Net or Line")
    # Physical views belong to the type, beside its pins: every instance of a
    # part looks the same, and only where it sits belongs to an assembly.
    if type(representations) != "list":
        fail("representations must be a list of representation() values")
    for key in attributes:
        if key in ["name", "pins", "tag", "purpose", "datasheet", "part", "properties", "symbol", "segments"]:
            fail("reserved component attribute: " + key)
    schema = {key: {k: v for k, v in value.items() if k != "type"} | {"type": _type_name(value["type"])} for key, value in attributes.items()}
    if part_attributes and type(part) != "dict":
        fail("part_attributes requires a part dictionary")
    if not all([field in attributes for field in part_attributes.values()]):
        fail("part_attributes must reference declared attributes")
    for contact in continuity:
        if len(contact) not in [3, 4, 5] or contact[0] not in pins or contact[1] not in pins:
            fail("continuity must declare (pin, pin, kind)")
        if pins[contact[0]] != pins[contact[1]]:
            fail("continuity cannot cross domains")
        if len(contact) >= 4 and not all([field in attributes for field in contact[3].values()]):
            fail("segment properties must reference declared attributes")

    def instantiate(name, pins = {}, tag = None, purpose = purpose, **values):
        if type(pins) != "dict":
            fail(type_name + ": pins must be a dictionary")
        if purpose != None and type(purpose) != "string":
            fail(type_name + ": purpose must be a string")
        unknown = [key for key in values if key not in attributes]
        if unknown:
            fail(type_name + ": undeclared attribute " + unknown[0])
        unknown_pins = [key for key in pins if key not in declared_pins]
        if unknown_pins:
            fail(type_name + ": unknown pin " + unknown_pins[0])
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
        connected = {pin: pins.get(pin) if pins.get(pin) != None else domain(
            name.replace("%", "%25").replace(".", "%2E") + "." + pin.replace("%", "%25").replace(".", "%2E"))
            for pin, domain in declared_pins.items()}
        # A pin's domain is checked even when the type has no continuity segments.
        for pin, value in connected.items():
            expected = "electrical" if declared_pins[pin] == Net else "fluidic"
            if type(value) != "net" or value.domain != expected:
                fail(type_name + ": pin " + pin + " expects " + expected)
        selected_part = Part(**(part | {key: resolved[field] for key, field in part_attributes.items()})) if type(part) == "dict" else part
        return Component(name, pins = connected, part = selected_part, tag = tag, symbol = symbol,
            representations = representations, mating = mating,
            properties = {"component_type": type_name, "attributes": resolved, "attribute_schema": schema} |
                ({"datasheet": datasheet} if datasheet != None else {}) |
                ({"viewer": {"purpose": purpose}} if purpose != None else {}),
            segments = [segment(connected[c[0]], connected[c[1]], kind = c[2],
                **(({key: resolved[field] for key, field in c[3].items()} if len(c) >= 4 else {}) |
                    (c[4] if len(c) == 5 else {}))) for c in continuity],
            **({"doc": doc} if doc != None else {}))

    declared_pins = dict(pins)
    return instantiate
