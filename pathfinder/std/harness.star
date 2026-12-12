"""Physical cable definitions: conductors, twist groups, screens and drains.

A cable is a part of its own, bought, listed and routed as one thing, and
each of its conductors is a connection that names it. A product of one
conductor and no screen is no cable: each is only a connection. Pairs
describe construction, never continuity. A screen is a conductor of its
cable too, foil or braid around the others, with no colour of its own; its
drain lies against it for the whole length, so landing the drain is landing
the screen, and the cable has one screen end per side.
"""
load("@pf/components.star", "ConductorType", "Part", "Setting", "datasheet_fields", "declaration", "part_is",
     "part_of", "part_with")
load("@pf/generics.star", "CABLE", "CONDUCTOR", "MARKER", "SLEEVE")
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

def _single(type_name, conductor, parent, values, datasheet, doc):
    """One conductor and nothing else: a connection type under `CONDUCTOR`,
    its colour and gauge fixed by the product's part."""
    fixed = {key: conductor[key] for key in ["colour", "gauge", "insulation", "stranding"] if key in conductor}
    Constructor = ConductorType(type_name, parent = parent,
        settings = {"length": Setting(mm, doc = "the length it is cut to")},
        part = Part(**(values | fixed)), datasheet = datasheet, doc = doc)

    def instantiate(name, *ends, length = None, tag = None, describe = False, **given):
        if describe:
            return Constructor(name, describe = True)
        if given:
            fail("%s: unknown parameter%s %s; it takes its name and the two ports it joins, in that order, then length and tag" % (
                type_name, "s" if len(given) > 1 else "", ", ".join(sorted(given))))
        layout_only("%s is a conductor" % name, ", between the ports it joins; a schematic passes the net it carries")
        # A wire whose length the sheet does not state takes the one its
        # harness's route derives.
        if length == None:
            return Constructor(name, tag = tag, *ends)
        if not hasattr(length, "unit") or length.unit != "mm" or length.value <= 0:
            fail(type_name + ": length must be positive mm")
        return Constructor(name, length = length, tag = tag, *ends)

    return instantiate

def _end_name(id):
    """Whether `a` and `b` before a conductor's id make names a sheet can
    write, `w.a1`."""
    letters = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_0123456789"
    return type(id) == "string" and bool(id) and all([c in letters for c in id.elems()])

def _cable_part(what, part):
    """A cable's part: a cable type's or a record of one under `CABLE`, or
    a plain cable's."""
    if part == None:
        return part_with(CABLE)
    part = part_of(part, what + ": part")
    if not part_is(part, CABLE):
        fail("%s: part takes a cable's, one under CABLE of @pf/generics.star; got a %s" % (what, part["kind"]))
    return part

def cable(name, conductors, length, ends = {}, record = None, part = None, purpose = None, tag = None):
    """One cable: the part, and one connection per conductor, each naming
    the cable. The value it returns gives each conductor's two ends by side:
    `w.a1` is conductor 1's end on side A, `w.b1` its end on side B, and
    `w.a["1"]` the same end by the conductor's id.

    A cable is stated in a layout sheet. It cannot be turned round
    conductor by conductor, so every `a` end is at the same end of the
    jacket. A conductor neither of whose ends lands is spare: it is no
    connection, and the cable's part record lists it. A conductor is
    designated by the cable and its own id, `W1/3`.

    Args:
      name: the cable's name.
      conductors: conductor id to its record: `colour`, `gauge` and the rest
        of what `Conductor` gives, or a screen's `layers` and `drain`. An id
        is letters, digits and underscores.
      length: every conductor's cut length.
      ends: conductor id to the ports its two ends land on, `(a, b)`,
        either None where that end is free.
      record: the cable's type record, with a `name`.
      part: the cable's part record, as a cable type's under `CABLE`; a
        plain cable's when it is left out.
      purpose: what the cable is, shown under its name.
      tag: the cable's tag on drawings.

    Examples:

    ```python
    w1 = cable("W1", {"1": {"colour": "RD", "gauge": mm2(0.5)}}, mm(1200),
        ends = {"1": (x1.p, x2.p)})
    ```
    """
    layout_only("%s is a cable" % name, ", between the ports its conductors join; a schematic passes the nets they carry")
    for id in list(conductors) + list(ends):
        if id not in conductors:
            fail("%s: no {built} %s".format(built = _BUILT) % (name, id))
        if not _end_name(id):
            fail("%s: {built} id %r is letters, digits and underscores, so its ends are a%s and b%s".format(
                built = _BUILT) % (name, id, id, id))
    made = {}
    for id, spec in conductors.items():
        a, b = ends.get(id, (None, None))
        made[id] = Connection([name, id], a = a, b = b, by = "conductor", designator = name + "/" + id,
            type = record["name"] if record != None else None, cable = name,
            attributes = {key: value for key, value in spec.items() if key != "id"} |
                         ({"length": length} if length != None else {}))
    return Component(name, ports = {}, type = record, conductors = made,
        attributes = ({"length": length} if length != None else {}) | ({"tag": tag} if tag != None else {}),
        aspects = {"part": _cable_part(name, part)} |
                  {"presentation": {"kind": "cable"} | ({"purpose": purpose} if purpose != None else {})})

def CableType(type_name, conductors, pairs = {}, screens = {}, jacket = "", parent = None, part = None, datasheet = None,
              doc = None, diameter = None, moulded = False):
    """Define a cable product: its conductors, how they are twisted and
    screened.

    The result is a constructor, called in a layout sheet, taking `name`,
    `length` and `tag`, and for each end of a conductor that lands, its port
    by the end's name: `a1 = x1.p1, b1 = x5.p1`, both on one net of the
    schematic, or a termination stated on the port. A cable of several
    conductors is a part of its own, whose value gives the ends of its
    conductors by side: `w.a1` to `w.a4` on side A, `w.b1` to `w.b4` on
    side B, to finish a free end, `FERRULE_05(w.b1)`, or to expose it. Each
    side is a value too, `w.a`, that gives an end by the conductor's id as
    this type states it, `w.a[number]`, for a sheet whose number comes from
    its configuration; a sheet that knows the conductor writes `w.a1`. A
    product of one conductor and no screen is no cable: it is a conductor
    type. Pair membership joins nothing. A drain lies
    against its screen, so the cable has one screen end per side, `w.aS` and
    `w.bS`, and landing the drain is landing it.

    Args:
      type_name: the product's name, `library.Name`.
      conductors: conductor id to `Conductor(...)`; an id is letters, digits
        and underscores.
      pairs: pair name to its two conductor ids.
      screens: screen id to `{"encloses": [...], "layers": ["foil", "braid"],
        "drain": id, "drain_gauge": awg(24)}`.
      jacket: the jacket material.
      parent: the type it is one of: `CABLE` of `@pf/generics.star` when
        it is left out, or a library's type under it; for a product of one
        conductor, which is a conductor, `CONDUCTOR` or one under it.
      part: its part's values, `Part(manufacturer = ..., mpn = ...)`,
        closed by its parent's attributes as a component type's are.
      datasheet: an http(s) link to the product's page, or `Datasheet(...)`.
      doc: what the product is.
      diameter: its outside diameter, `mm(...)`, as its datasheet states
        it: what a harness section and a gland are sized by.
      moulded: it is bought made, a cordset with a moulded connector at an
        end: on the bill once, by its stated length, and never on a cut list.

    Examples:

    ```python
    Belden9842 = CableType("hardware.Belden9842",
        conductors = {"1": Conductor("WHBU", awg(24)), "2": Conductor("BUWH", awg(24))},
        pairs = {"P1": ["1", "2"]})
    w1 = Belden9842("W1", length = mm(2500), a1 = x1.p1, b1 = x5.p1, a2 = x2.p1, b2 = x5.p2)
    ```
    """
    made = made_by()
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
    if diameter != None and (not hasattr(diameter, "unit") or diameter.unit != "mm" or diameter.value <= 0):
        fail(type_name + ": diameter is the cable's outside diameter, a positive mm(...)")
    if type(moulded) != "bool":
        fail(type_name + ": moulded is True for a cordset bought made, else False")
    spec = {"conductors": conductors, "pairs": pairs, "screens": screens, "jacket": jacket}
    sources = datasheet_fields(type_name, datasheet)
    if part != None and (type(part) != "dict" or part.get("pf") != "part"):
        fail(type_name + ": part takes Part(...), the cable's values")
    values = part["values"] if part != None else {}
    if len(records) == 1 and not screens:
        return _single(type_name, list(conductors.values())[0], parent if parent != None else CONDUCTOR,
                       values | {"spec": spec}, datasheet, doc)
    parent = parent if parent != None else CABLE
    if "cable" not in declaration(parent, type_name + ": parent")["kinds"]:
        fail("%s: a cable's parent is CABLE of @pf/generics.star or a type under it" % type_name)
    stated = part_with(parent, type = type_name, spec = spec,
        **(values | ({"diameter": diameter} if diameter != None else {}) | ({"moulded": True} if moulded else {}) |
           ({"datasheet": sources["datasheet"]} if sources else {}) |
           ({"doc": clean(doc)} if clean(doc) != None else {})))

    if not all([_end_name(id) for id in records]):
        fail("cable {built} ids are letters, digits and underscores, so each end is a sheet's name".format(built = _BUILT))
    # The function it was made by goes with its record: a build names a
    # type the same function makes that serves where this one does not, a
    # longer lead.
    record = {"name": type_name, "by": "conductor", "parent": declaration(parent)["name"],
              "lineage": declaration(parent)["lineage"] + [type_name]} | \
             ({"doc": clean(doc)} if clean(doc) != None else {}) | sources | ({"made_by": made} if made else {})

    def instantiate(name, length = None, tag = None, describe = False, **given):
        # A type can be described without being instantiated: the library
        # listing reads what it makes.
        if describe:
            return {"name": type_name, "makes": "cable", "aspects": {"part": stated}, "type": record} | \
                   ({"made_by": made} if made else {})
        layout_only("%s is a cable" % name, ", between the ports its conductors join; a schematic passes the nets they carry")
        if length != None and (not hasattr(length, "unit") or length.unit != "mm" or length.value <= 0):
            fail(type_name + ": length must be positive mm, or left out for the harness to derive")
        # Each end is given the port it lands on.
        ends = {}
        unknown = [key for key in given if key[:1] not in ["a", "b"] or key[1:] not in records]
        if unknown:
            fail("%s: unknown parameter%s %s; it takes each conductor's end by side, %s on side A and %s on side B; and length and tag" % (
                type_name, "s" if len(unknown) > 1 else "", ", ".join(unknown),
                ", ".join(["a" + id for id in records]), ", ".join(["b" + id for id in records])))
        for key, value in given.items():
            id = key[1:]
            a, b = ends.get(id, (None, None))
            ends[id] = (value, b) if key[0] == "a" else (a, value)
        n = len(conductors)
        return cable(name, records, length, ends = ends, record = record, part = stated, tag = tag,
            purpose = ("%d conductor%s" % (n, "" if n == 1 else "s")) + (", screened" if screens else "") +
                      (", %s jacket" % jacket if jacket else ""))

    return instantiate


def Breakout(name):
    """A breakout of a harness: a named point where its bundle divides and
    no conductor does. It is a value a `Section` ends at, and is no part.

    Args:
      name: what the board calls it, `B1`.

    Examples:

    ```python
    b1 = Breakout("B1")
    Section(p1, b1, mm(800))
    ```
    """
    if type(name) != "string" or not name.strip():
        fail("a breakout needs a name, such as \"B1\"")
    return {"pf": "breakout", "name": name.strip()}

def _section_end(value, label):
    if type(value) in ["component", "cable_side", "conductor"]:
        return value
    if type(value) == "dict" and value.get("pf") == "breakout":
        return {"breakout": value["name"]}
    fail("%s of a Section is a connector, a splice, a cable's side (w1.b), a lead (w2) or a Breakout; got %s" % (label, type(value)))

def Section(a, b, length, cover = None, name = None, label = None, allowance = None, carries = []):
    """One section of a harness: the bundle between two points of it, as
    long as it is. A harness states its breakouts and sections flat, one
    line each, so one change is one line; `pf-harness` derives which
    conductors run in each section, its diameter, every cut length and the
    layout drawing. A splice in a branch is two sections meeting at it.
    The first section starts the diagram. A .formboard.json file beside
    the sheet can pin individual points without changing any lengths.

    Args:
      a: where it starts: a connector, a splice, a cable's side, a lead
        (a conductor whose other end lands outside the harness: the section
        ends where it leaves) or a `Breakout`.
      b: where it ends.
      length: how long it is, `mm(...)`.
      cover: the sleeving over it, a library's part; it is cut to the
        section's length and is on the harness's bill.
      name: stable section identifier, e.g. "TRUNK". Defaults to S1, S2, ...
        in declaration order. Names must be unique.
      label: description for the section inspector.
      allowance: extra conductor or cable length, mm(...), for a service
        loop or slack in this section. Added once per traversal to the
        required cut, leaving the span and sleeving unchanged.
      carries: cables and loose conductors explicitly routed here. If you
        list a carrier, list it on every section of its intended path.
        Other carriers still take the shortest path.

    Examples:

    ```python
    b1 = Breakout("B1")
    Section(p1, b1, mm(800))
    Section(b1, p2, mm(300), cover = BRAID_12, name = "LEG", allowance = mm(20))
    ```
    """
    layout_only("Section(...) says how the harness is built")
    if not hasattr(length, "unit") or length.unit != "mm" or length.value <= 0:
        fail("a Section's length is a positive mm(...)")
    options = {}
    if name != None:
        if type(name) != "string" or not name.strip() or "+" in name or "#" in name:
            fail("a Section name needs text without + or #")
        options["name"] = name.strip()
    if label != None:
        if type(label) != "string" or not label.strip():
            fail("a Section label needs text")
        options["label"] = label.strip()
    if cover != None:
        sleeve = part_of(cover, "a Section's cover")
        if not part_is(sleeve, SLEEVE):
            fail("a Section's cover takes a sleeve under SLEEVE of @pf/generics.star")
        options["cover"] = sleeve
    if allowance != None:
        if not hasattr(allowance, "unit") or allowance.unit != "mm" or allowance.value < 0:
            fail("a Section's allowance is a non-negative mm(...)")
        options["allowance"] = {"value": allowance.value, "unit": "mm"}
    if carries:
        if type(carries) not in ["list", "tuple"] or any([type(c) not in ["cable", "conductor"] for c in carries]):
            fail("a Section carries a list of cables or loose conductors")
        options["carries"] = list(carries)
    aspect("pf.sections", {"a": _section_end(a, "end a"), "b": _section_end(b, "end b"),
        "length": {"value": length.value, "unit": "mm"}} | options,
        append = True)

def Labels(conductor = None, cable = None):
    """Which marker parts a harness uses and where they go, said once: one
    on each end of a conductor where it lands on a connector or a splice,
    and one on each end of a cable. Every label's text is derived from
    designators, the conductor's and the part and cavity it lands on, or the
    cable's: it follows the identity of what it is on, and is never stated
    per wire.

    Args:
      conductor: the marker for each conductor end at a connector.
      cable: the marker for each end of a cable's jacket.

    Examples:

    ```python
    Labels(conductor = MARKER_S, cable = MARKER_M)
    ```
    """
    layout_only("Labels(...) says how the harness is built")
    markers = {}
    for label, part in [("conductor", conductor), ("cable", cable)]:
        if part != None:
            markers[label] = part_of(part, "Labels " + label)
            if not part_is(markers[label], MARKER):
                fail("Labels %s takes a marker's type, one under MARKER of @pf/generics.star; got a %s" % (label, markers[label]["kind"]))
    if not markers:
        fail("Labels names a marker for conductor ends, for cable ends, or both")
    aspect("pf.labels", markers)
