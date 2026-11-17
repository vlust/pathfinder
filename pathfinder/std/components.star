"""Reusable leaf component types with closed pin and attribute declarations.

ComponentType returns a callable constructor. Definitions contain no hardware;
calling one creates exactly one physical Component. A type is written once to
the design's types table, whatever number of instances reference it.
"""
load("@pf/drawing.star", "symbol_uses")
load("@pf/text.star", "clean")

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
    """Declare one attribute of a component type: its type, and what an
    instance may or must give.

    A type's attributes are closed: an instance call with a name the type does
    not declare is an error, and so is a value of the wrong type, a missing
    required one, or one outside `allowed`. Lists and dicts are accepted, their
    contents unchecked. Passing None explicitly is refused.

    Args:
      ty: `str`, `int`, `float`, `bool`, `list`, `dict`, or a quantity
        constructor (`mm`, `mm2`, `awg`, `bar`, `DN`).
      default: the value an instance has when it gives none.
      required: an instance has to give one; it cannot also have a default.
      allowed: the only values it may take.
      doc: what the attribute means, shown with the type.

    Examples:

    ```python
    attributes = {"rating": Attribute(int, required = True),
                  "finish": Attribute(str, default = "tin", allowed = ["tin", "silver"])}
    ```
    """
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
_RESERVED = ["name", "pins", "nets", "tag", "purpose", "datasheet", "part", "attributes",
    "aspects", "symbol", "representations", "mating", "model", "device", "conductor",
    "pin_aliases", "type", "accessories"]
_KEYWORDS = ["and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global",
    "if", "import", "in", "is", "lambda", "load", "nonlocal", "not", "or", "pass",
    "raise", "return", "try", "while", "with", "yield", "True", "False", "None"]

def _identifier(name):
    letters = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_"
    return (type(name) == "string" and bool(name) and name[0] in letters and
        all([name[i] in letters + "0123456789" for i in range(1, len(name))]) and
        name not in _KEYWORDS)

def Pin(physical, domain, required = False, optional = False, doc = ""):
    """A named constructor parameter bound to one physical pin marking.

    In `ComponentType(pins = {"p": Pin("1", Net)})`, `p =` and `component.p`
    refer to physical contact 1, and so does `component["1"]`. Nets, symbols,
    the design and every report keep the marking "1"; the parameter is only how
    a sheet reaches it. `"well": Line` is shorthand when the two are the same.

    Args:
      physical: the marking on the part, without `/`, `:`, `#` or whitespace.
      domain: `Net` or `Line`.
      required: an instance has to connect it when it is made.
      optional: it may be left open without anyone having forgotten it, a spare
        supply point.
      doc: what the pin is for.

    Examples:

    ```python
    pins = {"p": Pin("1", Net), "n": Pin("2", Net), "supply": Pin("Up", Net, optional = True)}
    ```
    """
    if type(physical) != "string" or not physical.strip() or physical != physical.strip() or any([
        c in physical for c in ["/", ":", "#", "\n", "\r", "\t"]]):
        fail("Pin needs a nonempty physical marking without /, :, #, or control characters")
    if domain not in [Net, Line]:
        fail("Pin domain must be Net or Line")
    if type(required) != "bool" or type(optional) != "bool" or type(doc) != "string":
        fail("Pin required and optional must be bool and doc must be string")
    if required and optional:
        fail("a pin cannot be both required and optional")
    return {"physical": physical, "domain": domain, "required": required, "optional": optional, "doc": doc}

def _own_nets(type_name, nets, declared_pins):
    """A type's own nets: each the physical pins one junction inside the part
    joins, always. A bare list is named after its first pin. A relay's
    contact or a valve's seat joins only in a state, and the design knows no
    state, so it is no net."""
    checked = []
    joined = {}
    for net in nets:
        record = {"ports": net} if type(net) == "list" else net
        if type(record) != "dict" or type(record.get("ports")) != "list" or any([key not in ["ports", "name"] for key in record]):
            fail(type_name + ": a net is a list of pin names, or a record with ports and a name")
        ports = record["ports"]
        if len(ports) < 2:
            fail(type_name + ": a net joins at least two pins")
        for pin in ports:
            if pin not in declared_pins:
                fail(type_name + ": a net names pin %r, which the type does not declare" % pin)
            if declared_pins[pin] != declared_pins[ports[0]]:
                fail(type_name + ": a net cannot cross domains")
            if pin in joined:
                fail(type_name + ": pin %r is on two nets; one junction is one net" % pin)
            joined[pin] = True
        checked.append(net)
    return checked

def ComponentType(type_name, pins, attributes = {}, part = None, datasheet = None,
                  symbol = None, doc = None, nets = [], purpose = None, part_attributes = {},
                  representations = [], mating = None, model = None, device = None, draw = None,
                  conductor = None, aspects = {}, separates = False, construction = [],
                  landing = {}, accessories = {}):
    """Define a component type: a library record and the constructor that makes
    one component of it.

    Calling the result makes exactly one component: its `name` first, a net or
    port for each pin parameter, and a value for each attribute, with `tag` and
    `purpose` beside them. An omitted pin gets a net of its own, reachable
    through the returned handle. The record is written once to the design's
    `types`, whatever number of instances use it: pins, own nets, attribute
    schema, datasheet, documentation and drawings.

    Args:
      type_name: the type's name, `library.Name`.
      pins: constructor parameter to a domain (`Net`, `Line`) or a `Pin`.
      attributes: name to `Attribute(...)`.
      part: the `part` aspect every instance carries, as `Part(...)`.
      datasheet: an http(s) link to the manufacturer's page.
      symbol: how a schematic draws it: one `symbol`, or one per lens.
      doc: what the type is; every instance shares it.
      nets: the part's own junctions, each the physical pins one joins, always;
        a relay contact or a valve seat joins only in a state, and is no net.
      purpose: the `presentation` purpose every instance carries.
      part_attributes: part field to attribute name, so an instance's value
        reaches the part and the bill groups it apart.
      representations: physical views, made with `representation`.
      mating: the `mating` aspect, as `Mating(...)` from specs.star.
      model: the `model` aspect: what a simulation puts in its place.
      device: the `device` aspect: channels and how they are read.
      draw: `box` or `connection`, overriding how a parent draws an instance.
      conductor: the two pins a conductor runs between; `ConductorType` states
        it together with the pins and the net.
      aspects: a library's own aspects, under namespaced keys.
      separates: the part's own net joins two different potentials, a fuse.
      construction: the pins joined by mounting rather than by a wire: power
        contacts between bus terminals, the foot that clips a block to a rail.
      landing: what each pin a wire lands on takes, `Landing(...)` by pin
        parameter or marking.
      accessories: parts the family needs beside it with no connectivity of
        their own, by role: `{"end-cover": D_ST_2_5}`.

    Examples:

    ```python
    Terminal = ComponentType("company.Terminal",
        pins = {"a": Pin("1", Net), "b": Pin("2", Net)}, nets = [["1", "2"]],
        attributes = {"rating": Attribute(int, required = True)},
        part = Part(kind = "terminal", width = mm(5.2)), doc = "A through-terminal.")
    x = Terminal("X1", a = supply, rating = 24)
    ```
    """
    attributes = _copy(attributes)
    part = _copy(part)
    part_attributes = _copy(part_attributes)
    if type(type_name) != "string" or not type_name.strip():
        fail("component type needs a name")
    if datasheet != None and (type(datasheet) != "string" or not (datasheet.startswith("https://") or datasheet.startswith("http://"))):
        fail("datasheet must be an HTTP(S) URL")
    if type(pins) != "dict":
        fail("component pin declarations must be a dictionary")
    declared_pins = {}
    declared = {}
    parameters = {}
    for parameter, declaration in pins.items():
        explicit = type(declaration) == "dict"
        field = Pin(**declaration) if explicit else Pin(parameter, declaration)
        physical = field["physical"]
        if physical in declared_pins:
            fail(type_name + ": duplicate physical pin " + physical)
        declared_pins[physical] = field["domain"]
        declared[physical] = field
        if explicit:
            if not _identifier(parameter) or parameter in _RESERVED or parameter in attributes:
                fail(type_name + ": invalid or conflicting pin parameter " + str(parameter))
            parameters[parameter] = field
        elif _identifier(parameter) and parameter not in _RESERVED and parameter not in attributes:
            parameters[parameter] = field
    for parameter, field in parameters.items():
        if parameter in declared_pins and field["physical"] != parameter:
            fail(type_name + ": pin parameter shadows physical pin " + parameter)
    for key in attributes:
        if key in _RESERVED:
            fail("reserved component attribute: " + key)
    schema = {key: {k: v for k, v in value.items() if k != "type"} | {"type": _type_name(value["type"])} for key, value in attributes.items()}
    if part_attributes and type(part) != "dict":
        fail("part_attributes requires a part dictionary")
    if not all([field in attributes for field in part_attributes.values()]):
        fail("part_attributes must reference declared attributes")
    own = _own_nets(type_name, nets, declared_pins)
    # Drawings belong to the type, beside its pins: every instance of a part
    # looks the same, and only where it sits belongs to an assembly. An
    # anchor or a region names a contact, so it is checked against the pins.
    used = symbol_uses(symbol, declared_pins) if symbol != None else {}
    if type(representations) != "list":
        fail("representations must be a list of representation() values")
    views = {}
    for view in representations:
        if type(view) != "dict" or "id" not in view:
            fail("representations must contain representation() values")
        if view["id"] in views:
            fail("%s is attached to this component twice" % view["id"])
        for region in view.get("regions", []):
            if region["contact"] not in declared_pins:
                fail("%s binds pin region %s to %r, which is not one of this component's pins" % (view["id"], region["id"], region["contact"]))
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
        "pins": {physical: {"domain": field["domain"].domain} |
                     ({"parameter": named[physical]} if named.get(physical, physical) != physical else {}) |
                     ({"required": True} if field["required"] else {}) |
                     ({"optional": True} if field["optional"] else {}) |
                     ({"doc": field["doc"]} if field["doc"] else {})
                 for physical, field in declared.items()},
        # The pins in the order the type declares them, which the map above,
        # keyed by name, does not keep.
        "pin_order": list(declared),
    }
    if own:
        record["nets"] = own
    if type(separates) != "bool":
        fail(type_name + ": separates must be True or False")
    if separates:
        if not own:
            fail(type_name + ": a part that separates two potentials needs a net of its own joining them")
        record["separates"] = True
    if type(construction) != "list" or [pin for pin in construction if pin not in declared]:
        fail(type_name + ": construction must list physical pins of the type")
    if construction:
        record["construction"] = list(construction)
    if type(landing) != "dict":
        fail(type_name + ": landing must map pins to Landing(...)")
    physical_of = {parameter: field["physical"] for parameter, field in parameters.items()}
    landed = {}
    for pin, spec in landing.items():
        physical = physical_of.get(pin, pin)
        if physical not in declared:
            fail(type_name + ": landing names pin " + pin + ", which the type does not have")
        if type(spec) != "dict" or "conductors" not in spec:
            fail(type_name + ": landing for pin " + pin + " must be Landing(...)")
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
    if datasheet != None:
        record["datasheet"] = datasheet
    if text != None:
        record["doc"] = text
    if used:
        record["symbols"] = {use["name"]: use["definition"] for use in used.values()}
    if views:
        record["representations"] = views
    if draw not in [None, "box", "connection"]:
        fail(type_name + ": draw must be box or connection")
    presentation = {"draw": draw} if draw != None else {}
    if used:
        presentation["symbol"] = {view: {"name": use["name"]} | ({"anchors": use["anchors"]} if use["anchors"] else {})
                                  for view, use in used.items()}
    if views:
        presentation["representations"] = list(views)
    fixed = {}
    for key, value in [("mating", mating), ("model", model), ("device", device), ("conductor", conductor)]:
        if value != None:
            fixed[key] = _copy(value)
    fixed = fixed | _copy(aspects)

    def instantiate(name, pins = {}, tag = None, purpose = purpose, describe = False, **values):
        # A type can be described without being instantiated: a wiring
        # policy carries the record and aspects of the wire it will make.
        if describe:
            return {"type": record, "aspects": fixed | ({"part": part} if type(part) == "dict" else {}) |
                    ({"presentation": presentation} if presentation else {})}
        if type(pins) != "dict":
            fail(type_name + ": pins must be a dictionary")
        if purpose != None and (type(purpose) != "string" or not purpose.strip()):
            fail(type_name + ": purpose must be a nonempty string")
        if tag != None and type(tag) != "string":
            fail(type_name + ": tag must be a string")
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
        # A pin given nothing is handed its domain, and gets a net of its own
        # named after the component and the pin. A pin marked NotConnected()
        # gets the same net, and the record that nobody forgot it.
        connected = {}
        for pin, domain in declared_pins.items():
            value = supplied.get(pin)
            if value == None:
                connected[pin] = domain
            elif type(value) == "not_connected":
                connected[pin] = NotConnected(domain)
            elif type(value) not in ["net", "port"] or value.domain != domain.domain:
                fail(type_name + ": pin " + pin + " expects " + domain.domain)
            else:
                connected[pin] = value
        stated = dict(fixed)
        if type(part) == "dict":
            stated["part"] = part | {key: resolved[field] for key, field in part_attributes.items() if field in resolved}
        shown = presentation | ({"purpose": purpose.strip()} if purpose != None else {})
        if shown:
            stated["presentation"] = shown
        return Component(name, pins = connected,
            pin_aliases = {parameter: field["physical"] for parameter, field in parameters.items() if parameter != field["physical"]},
            nets = own, type = record,
            attributes = resolved | ({"tag": tag} if tag != None else {}),
            aspects = stated)

    return instantiate

def ConductorType(type_name, domain = Net, **described):
    """Define a conductor: one circuit between two ends, `a` and `b`.

    A hook-up wire, a core, a screen, a tube. Its two ends are in different
    places, which is what makes it a line in a drawing and a row in a
    connection table, where a two-point terminal is a box. The pins, the net
    that joins them and the statement that this is a conductor are declared
    together here, so the three cannot disagree. A cable carries several
    circuits and is not a conductor; it is a module of them.

    Args:
      type_name: the type's name, `library.Name`.
      domain: `Net` for a wire, `Line` for a tube.
      **described: everything else `ComponentType` takes: attributes, part,
        datasheet, doc. Not pins, nets or conductor: those are the two ends.

    Examples:

    ```python
    Wire = ConductorType("company.Wire", attributes = {"length": Attribute(mm)},
        part = Part(kind = "wire"))
    Wire("W1", a = x.b, b = load, length = mm(250))
    ```
    """
    for key in ["pins", "nets", "conductor"]:
        if key in described:
            fail(type_name + ": a conductor's %s are its two ends, a and b; they are not stated" % key)
    return ComponentType(type_name, pins = {"a": domain, "b": domain}, nets = [["a", "b"]],
        conductor = {"a": "a", "b": "b"}, **described)
