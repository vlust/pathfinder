"""Configured connectors: a housing, an insert and its contacts, each chosen
by value, made into one connector.

A connector family is library data in three kinds of record. An `Insert`
is the mating face: its cavities, by the designation moulded on it, each
with the size of contact it takes and where it sits, and what each cavity
takes behind it, a `Landing`. A `Housing` is the shell around it: its
style, whether it is the plug or the receptacle side, and the insert sizes
it takes. A contact is a termination type (`Crimp`), brought by the insert's
landing where the connector comes with its contacts, or named in its forms
where a sheet's builder buys them.

A library function puts them together for a sheet:

    x10 = Rectangular("X10", housing = B10_BASE, insert = B10_F,
        face1 = field.valve_out, back1 = valve.out, ...)

and `configured` here makes the one component: two ports per cavity,
`face.<cavity>` that mates and `back.<cavity>` where a conductor lands,
joined by the contact; a sheet reaches them as `face1` and `back1`, or
`faceA` and `backA`, by the cavity's designation. A housing that carries a
screen across the mate has a `shell` port on the face and a `screen` port
behind, joined by the shell's metal: a screen landed on `screen` reaches
the other connector's shell through the mate, and no drain lead is needed.

What crosses a mate is the face itself, so the interface two modules
share there lists its cavities: a field is a cavity's designation, `A`, or
`pin1` for cavity 1, as a name cannot start with a digit. Both connectors
of the mate take one instance of it whole, and what each cavity carries is
said where something lands behind it:

    TankAtBox = interface(A = Net, B = Net, C = Net, D = Net)
    j1 = D38999("J1", ..., face = lox, backA = board.p_p, ...)   # the box's receptacle
    p1 = D38999("P1", ..., face = lox, backA = w1.c1, ...)       # the harness's plug

A housing and an insert that do not fit stop the build at the sheet line.
A cavity whose back port is given `NotConnected()` is spare: it takes the
contact its insert brings and the insert's sealing plug, and both are on
the connector's bill as fitted there.
"""
load("@pf/components.star", "ComponentType", "Part", "Pin", "part_of")
load("@pf/generics.star", "CABLE_ASSEMBLY", "CONNECTOR")
load("@pf/specs.star", "Mating", "face_id")
load("@pf/representations.star", "insert_faces", "connector_faces")

def _id(cavity):
    letters = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
    return type(cavity) == "string" and bool(cavity) and all([c in letters for c in cavity.elems()])

def Cavity(id, size = None, x = None, y = None):
    """One cavity of an insert, as its standard or its manufacturer states it.

    Args:
      id: the designation moulded on the insert, `A` or `1`: letters and
        digits, so the sheet's parameters are `faceA` and `backA`.
      size: the size of contact it takes, as the standard names it, `22D`;
        left out for an insert of one contact size.
      x: where its centre sits across the face, as `mm(...)`, the
        insert's centre at zero; left out where no page states it.
      y: where its centre sits up the face, as `mm(...)`.

    Examples:

    ```python
    Cavity("A", size = "20", x = mm(1.65), y = mm(5.94))
    ```
    """
    if not _id(id):
        fail("a cavity's designation is letters and digits, so a sheet can name it; got %r" % (id,))
    if (x == None) != (y == None):
        fail("cavity %s: a position is x and y, or neither" % id)
    for value in [x, y]:
        if value != None and (not hasattr(value, "unit") or value.unit != "mm"):
            fail("cavity %s: a position is in mm, as mm(...)" % id)
    if size != None and (type(size) != "string" or not size):
        fail("cavity %s: a contact size is the standard's name for it, such as \"22D\"" % id)
    return {"pf": "cavity", "id": id, "size": size,
            "x": x.value if x != None else None, "y": y.value if y != None else None}

def Insert(family, name, gender, cavities, landing, size = None, arrangement = None, part = None,
           datasheet = None, spare = None, doc = None, outline = None, positions = None):
    """An insert: the mating face of a connector family, and what lands
    behind each cavity.

    Args:
      family: the family it mates within, as its maker names it.
      name: the insert's designation, which the type is named after.
      gender: `male` (pin contacts) or `female` (socket contacts).
      cavities: its cavities, `Cavity(...)`, in the order the face reads.
      landing: what lands behind a cavity: one `Landing(...)` for every
        cavity, or a dict from a contact size to its landing.
      size: the insert size a housing takes, `B10`.
      arrangement: the cavity layout, which two inserts must share to mate,
        `11-35`.
      part: its type, one with no ports under `CONTACT_INSERT`, where it is
        bought on its own; a connector made of it is a child of it. A
        connector whose part number covers the whole states none.
      datasheet: the page its figures came from.
      spare: what goes in a cavity left spare, beside its contact: a part's
        type, or a dict from a contact size to one, a sealing plug.
      doc: what it is.
      outline: a rectangular insert's face, `(mm(...), mm(...))` across and
        up, which its cavities' positions are centred in.
      positions: where the cavities' positions came from, where it is not
        the datasheet's dimensioned drawing.

    Examples:

    ```python
    B10_F = Insert("acme.B", "B10-F", "female",
        cavities = [Cavity(str(n)) for n in range(1, 11)] + [Cavity("PE")],
        landing = SCREW, size = "B10", part = B10_F_INSERT)
    ```
    """
    if gender not in ["male", "female"]:
        fail("an insert is male or female; got %r" % (gender,))
    if type(cavities) != "list" or not cavities or not all([type(c) == "dict" and c.get("pf") == "cavity" for c in cavities]):
        fail("an insert's cavities are a list of Cavity(...)")
    ids = [c["id"] for c in cavities]
    if len(ids) != len({i: True for i in ids}):
        fail("%s names a cavity twice" % name)
    sizes = {c["size"]: True for c in cavities}
    if type(landing) == "dict" and "conductors" in landing:
        landings = {size: landing for size in sizes}
    elif type(landing) == "dict":
        landings = landing
        missing = [s for s in sizes if s not in landings]
        if missing:
            fail("%s: no landing for contact size %s" % (name, ", ".join([str(s) for s in missing])))
    else:
        fail("an insert's landing is one Landing(...) or a dict from a contact size to one")
    spares = {}
    if spare != None:
        spares = spare if type(spare) == "dict" and "kind" not in spare else {s: spare for s in sizes}
        spares = {size: part_of(one, "%s: spare" % name) for size, one in spares.items()}
    if outline != None and (type(outline) not in ["list", "tuple"] or len(outline) != 2 or
                            not all([hasattr(v, "unit") and v.unit == "mm" for v in outline])):
        fail("%s: an insert's outline is (mm(...), mm(...))" % name)
    return {"pf": "insert", "family": family, "name": name, "gender": gender, "cavities": cavities,
            "landing": landings, "size": size, "arrangement": arrangement, "part": part,
            "datasheet": datasheet, "spare": spares, "doc": doc,
            "outline": (outline[0].value, outline[1].value) if outline != None else None,
            "positions": positions}

def Housing(family, name, role, takes, style = None, part = None, datasheet = None, shell = False, screen = None,
            solid = None, doc = None):
    """A housing: the shell an insert sits in, the plug or the receptacle
    side of a mate.

    Args:
      family: the family it mates within.
      name: its designation.
      role: `plug` or `receptacle`; a plug mates a receptacle.
      takes: the insert sizes it takes, `["B10"]`.
      style: how it is fitted, as its maker says: `sleeve housing`, `panel
        mounting base`, `wall mounting flange`.
      part: its type, one with no ports under `CONNECTOR_HOUSING`, where it
        is bought on its own.
      datasheet: its page.
      shell: its metal shell meets the mating connector's shell: the
        connector has a `shell` port on its face, which mates.
      screen: where a screen is terminated on it behind, a backshell's
        band: the `Landing` of the screen there. The connector then has a
        `screen` port, joined to its shell, so a screen reaches the mating
        shell.
      solid: its maker's 3D model, `Solid(...)`, in the frame of a part on a
        wall: its origin the bottom left corner of its outline, its `front`,
        as seen from outside, on the wall's outside, z out of the wall. A
        connector is seen as its housing, the insert inside it, so its type
        takes the housing's solid.
      doc: what it is.

    Examples:

    ```python
    B10_BASE = Housing("acme.B", "B10-BASE", "receptacle",
        takes = ["B10"], style = "panel mounting base", part = B10_BASE_HOUSING)
    ```
    """
    if role not in ["plug", "receptacle"]:
        fail("a housing is the plug or the receptacle side; got %r" % (role,))
    if type(takes) != "list" or not takes:
        fail("a housing takes a list of insert sizes")
    if screen != None and (type(screen) != "dict" or "conductors" not in screen):
        fail("a housing's screen is the Landing a screen is terminated on behind it")
    if screen != None and not shell:
        fail("a housing that terminates a screen has a shell for it to reach")
    if solid != None and (type(solid) != "dict" or solid.get("pf") != "solid"):
        fail("a housing's solid is its model, Solid(...); got %s" % type(solid))
    return {"pf": "housing", "family": family, "name": name, "role": role, "takes": takes, "style": style,
            "part": part, "datasheet": datasheet, "shell": shell, "screen": screen, "solid": solid, "doc": doc}

def _faced(name, insert, cavities, given):
    """The per-cavity values of a connector whose `face` is given whole, as
    though each field of the interface were passed to its cavity alone."""
    if "face" not in given:
        return given
    given = dict(given)
    face = given.pop("face")
    if type(face) != "bundle":
        fail("%s: face takes one instance of the interface its mate carries, whose fields are the cavities, such as lox; got %s" % (
            name, "the interface, not an instance of it" if type(face) == "interface" else "a " + type(face)))
    for field in face.fields:
        # `pin1` is cavity 1: a field's name cannot start with a digit.
        numbered = field[len("pin"):] if field.startswith("pin") else ""
        if field in cavities:
            cavity = field
        elif numbered in cavities and numbered[0].isdigit():
            cavity = numbered
        else:
            fail("%s: face is given an interface with a field %s, and insert %s has cavities %s; a field of a mate's interface is a cavity, A, or pin1 for cavity 1" % (
                name, field, insert["name"], ", ".join(cavities)))
        if "face" + cavity in given:
            fail("%s: cavity %s is given through both face and face%s; a cavity is given once" % (name, cavity, cavity))
        value = getattr(face, field)
        if type(value) == "bundle":
            fail("%s: face is given an interface whose field %s is an interface itself; a cavity carries one net" % (
                name, field))
        given["face" + cavity] = value
    return given

def _check(value, kind, what):
    if type(value) != "dict" or value.get("pf") != kind:
        fail("%s takes %s, such as a library's %s; got %s" % (what, "an " + kind if kind[0] in "aeiou" else "a " + kind,
             kind, type(value)))

def configured(name, housing, insert, key = None, type_name = None, parent = None, part = None, parts = [],
               purpose = None, tag = None, **given):
    """Make one connector from a housing and an insert, chosen by value.

    A library's connector function calls this with what its sheet chose
    and the part number it derives; a sheet calls that function.

    Args:
      name: the connector's name.
      housing: its `Housing(...)`.
      insert: its `Insert(...)`.
      key: its keying, where the family has several; two connectors mate
        only with the same.
      type_name: the type it is, `library.Name`; by default the family, the
        housing and the insert.
      parent: the connector's type, which it is a child of; by default
        the insert's, else `CONNECTOR` of `@pf/generics.star`.
      part: the values of the connector's part, `Part(mpn = ...)`, where
        the family derives its part number.
      parts: parts bought with it and fitted to it, `{"role": ..., "part":
        ...}`, each part a type or a part record: a housing bought apart, a
        backshell.
      purpose: what this one is for.
      tag: its tag on drawings.
      **given: a value per cavity, `face1 = ...`, `back1 = ...`, and
        `shell` and `screen` where the housing carries a screen; or the
        face whole, `face = lox`, one instance of the interface the mate
        carries, whose fields are cavities.

    Examples:

    ```python
    x10 = configured("X10", housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F,
        face1 = field.c1, back1 = valve.out)
    ```
    """
    _check(housing, "housing", "housing")
    _check(insert, "insert", "insert")
    if housing["family"] != insert["family"]:
        fail("%s: housing %s is of %s and insert %s of %s; a connector is of one family" % (
            name, housing["name"], housing["family"], insert["name"], insert["family"]))
    if insert["size"] != None and insert["size"] not in housing["takes"]:
        fail("%s: housing %s takes inserts %s, and insert %s is %s; they do not fit" % (
            name, housing["name"], ", ".join(housing["takes"]), insert["name"], insert["size"]))
    cavities = [c["id"] for c in insert["cavities"]]
    given = _faced(name, insert, cavities, given)
    pins = {}
    for c in cavities:
        pins["face" + c] = "face." + c
        pins["back" + c] = "back." + c
    nets = [{"name": c, "ports": ["face." + c, "back." + c]} for c in cavities]
    face = ["face." + c for c in cavities]
    if housing["shell"]:
        pins["shell"] = Pin("shell", optional = True, doc = "the shell, which meets the mating shell")
        face.append("shell")
    if housing["screen"]:
        pins["screen"] = Pin("screen", optional = True, doc = "the backshell, where a screen lands")
        nets.append({"name": "shell", "ports": ["shell", "screen"]})
    role = housing["role"]
    opposite = "receptacle" if role == "plug" else "plug"
    landing = {"back" + c["id"]: insert["landing"][c["size"]] for c in insert["cavities"]}
    if housing["screen"]:
        landing["screen"] = housing["screen"]
    title = type_name or "%s.%s+%s%s" % (insert["family"], housing["name"], insert["name"],
                                          ("/" + key) if key != None else "")
    positions = [c for c in insert["cavities"] if c["x"] != None]
    if len(positions) == len(cavities):
        views = insert_faces(title, [(c["id"], c["x"], c["y"]) for c in insert["cavities"]],
            mating_port = "face.", wire_port = "back.",
            source = insert["positions"] or insert["datasheet"], outline = insert["outline"])
    else:
        views = connector_faces(title, cavities, min(len(cavities), 4), keyed = False,
            mating_port = "face.", wire_port = "back.",
            source = "Grid in cavity order; the page states no cavity positions")
    parent = parent if parent != None else (insert["part"] if insert["part"] != None else CONNECTOR)
    Type = ComponentType(title, parent = parent, part = part, pins = pins, nets = nets,
        datasheet = insert["datasheet"] or housing["datasheet"],
        representations = views,
        mating = Mating(face = face, family = insert["family"], role = role, key = key,
            shell = housing["name"], cavities = cavities + (["shell"] if housing["shell"] else []),
            mates_with = [face_id(insert["family"], opposite, key)],
            correspondence = {c: c for c in cavities + (["shell"] if housing["shell"] else [])},
            gender = insert["gender"], arrangement = insert["arrangement"] or insert["name"],
            source = insert["datasheet"]),
        landing = landing,
        solid = housing.get("solid"),
        doc = "\n\n".join([d for d in [insert["doc"], housing["doc"]] if d]) or None)
    # A spare cavity takes its contact and a sealing plug, fitted at the
    # factory or the bench: the bill says which goes where.
    fitted = [one | {"part": part_of(one["part"], "%s: parts" % name)} for one in parts]
    for c in insert["cavities"]:
        value = given.get("back" + c["id"])
        if type(value) != "not_connected":
            continue
        contact = insert["landing"][c["size"]].get("contact")
        for role_name, spare in [("spare contact", contact["parts"][0] if contact and contact["parts"] else None),
                                 ("sealing plug", insert["spare"].get(c["size"]))]:
            if spare != None:
                fitted.append({"role": role_name, "at": "back." + c["id"], "part": spare})
    return Type(name, purpose = purpose, tag = tag, fitted = fitted, **given)

def cordset(type_name, ends, wires, length, part, parent = None, doc = None, symbol = None):
    """A cordset: a cable bought made, with a moulded connector at each end,
    as one part. Each end is a mating face; each wire joins a pin of one end
    to a pin of the other, as the part's own net. It is one line on the
    bill, at its stated length, and never on a cut list: nobody cuts it.

    Args:
      type_name: the type's name.
      ends: the two faces, each with its own port prefix: `a.` and `b.`, as
        a family's face helper makes them (`m12_face(..., prefix = "a.")`).
      wires: a pin of end a to the pin of end b its wire runs to.
      length: its stated length, `mm(...)`.
      part: its part's values, `Part(manufacturer = ..., mpn = ...)`.
      parent: the type it is one of: `CABLE_ASSEMBLY` of
        `@pf/generics.star` when it is left out, or a library's under it.
      doc: what it is.
      symbol: how a circuit diagram draws it. Each end's own drawings, where
        its face helper makes them, are the cordset's physical views.

    Examples:

    ```python
    CORD = cordset("acme.CORD", ends = [m12_face("A", 5, "male", "plug", prefix = "a."),
        m12_face("A", 5, "female", "plug", prefix = "b.")], wires = {"1": "1"}, length = mm(1500),
        part = Part(mpn = "CORD-M12-1.5"))
    ```
    """
    if type(ends) != "list" or len(ends) != 2:
        fail("%s: a cordset has two ends" % type_name)
    if not hasattr(length, "unit") or length.unit != "mm" or length.value <= 0:
        fail("%s: a cordset states its length, a positive mm(...)" % type_name)
    a, b = ends
    pa, pb = a["mating"]["face"], b["mating"]["face"]
    prefix = lambda ports: ports[0][:ports[0].index(".") + 1]
    nets = []
    for x, y in wires.items():
        if prefix(pa) + x not in pa or prefix(pb) + y not in pb:
            fail("%s: wire %s to %s names a pin neither end has" % (type_name, x, y))
        nets.append({"name": "%s-%s" % (x, y), "ports": [prefix(pa) + x, prefix(pb) + y]})
    faces = [{"ports": f["mating"]["face"]} | {k: v for k, v in f["mating"].items() if k != "face"} for f in ends]
    return ComponentType(type_name, pins = a["pins"] | b["pins"], nets = nets,
        mating = {"faces": faces}, symbol = symbol,
        representations = a.get("representations", []) + b.get("representations", []),
        parent = parent if parent != None else CABLE_ASSEMBLY,
        part = Part(**(_values(type_name, part) | {"length": length, "moulded": True})),
        datasheet = _values(type_name, part).get("datasheet"), doc = doc)

def _values(type_name, part):
    if type(part) != "dict" or part.get("pf") != "part":
        fail("%s: part takes Part(...), the cordset's values" % type_name)
    return part["values"]
