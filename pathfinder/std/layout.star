"""Layout by constraints: where a cabinet's parts go, stated as which rail
and in what order, never as a coordinate.

A sheet describes its panel with values. `pf-cabinet` builds exactly what is
described and derives only the millimetres: every position along a rail or
across the plate from the parts' datasheet widths, the spacing down the
plate from the tallest part on each rail or row, the ducts between them,
the end brackets and covers, and the plate size where none is stated. A
part the description leaves out is reported, and is not placed anywhere.

    load("@pf/layout.star", "Duct", "Gap", "LayoutPolicy", "OnPlate", "Panel", "Rail", "Row")

    Panel(
        Rail(Row(x0), Gap(mm(10)), Row(supply, ends = None), Row(coupler, inputs, outputs, endcap)),
        Rail(Row(relays), Gap(mm(15)), Row(strip)),
        OnPlate(Row(t1), Gap(mm(20)), Row(u1, u2)),
        plate = (mm(400), mm(520)))

    Panel(Rail(Row(x1)), Duct(DUCT_40X60), Rail(Row(x2)))

    Cabinet(name = "CAB-RL", layout = ControlLayout)

`Panel` lists from the top what runs across the plate: rails, and rows of
parts screwed to the plate itself. `Rail` lists one rail from the left, and
`OnPlate` one band of the plate from the left. A `Row` is parts standing
together; on a rail it is closed by the policy's end brackets at the ends
`ends` names (`BOTH`, `LEFT`, `RIGHT` or None) and by its series' end
cover where the library names one. A `Gap` inside a `Rail` or an `OnPlate`
is space along it; a `Gap` in the `Panel` is space between what is above
and what is below. The policy runs a duct above every rail and band and
below the last; a `Panel` that states a `Duct` has its ducts across the
plate where it states them instead. A layout file beside the sheet still
wins: it is what someone pinned, and the build checks it against the
`Panel`. `Enclosure` says what is on the door and the walls the same way,
and a door handle `Through` the switch it operates.
"""

load("@pf/components.star", "declaration", "part_is", "part_of")
load("@pf/generics.star", "DOOR_HANDLE", "ENCLOSURE", "HANDLE_SHAFT", "WIRING_DUCT")

def _mm(value, label):
    if not hasattr(value, "unit") or value.unit != "mm" or value.value < 0:
        fail("%s must be a length such as mm(10)" % label)
    return {"value": value.value, "unit": "mm"}

def _hardware(value, label):
    """The part record of mounting hardware a layout names: a library's
    type with no ports, a rail, a duct, a gland. A type with ports is
    placed by an instance of it, never by its type."""
    if type(value) == "function" and declaration(value, label)["places"]:
        fail("%s takes mounting hardware, a library's type with no ports; %s has ports, so an instance of it is placed" % (
            label, declaration(value)["name"]))
    return part_of(value, label)

def _part(value, label):
    if value == None:
        return None
    return _hardware(value, label)

def LayoutPolicy(rail = None, duct = None, end = None, gap = mm(10), clearance = mm(10),
                 margin = mm(30), spare = 0.0):
    """How a project's cabinets are laid out where their sheets do not say.

    A cabinet takes it as `Cabinet(layout = ...)`, and every cabinet inside it
    that states none of its own follows it.

    Args:
      rail: the part every rail is cut from.
      duct: the part that runs above every rail and band of the plate and
        below the last, where a `Panel` states no `Duct` of its own; and
        down each side, joining the top duct to the bottom one, wherever
        two or more run across the plate.
      end: the part that closes every row unless the row says otherwise.
      gap: the least space between two rows on one rail.
      clearance: the space between a part and a duct.
      margin: the space from the plate's edge to a rail's ends.
      spare: the share of every rail left free when the plate's size is not
        stated, so a cabinet is built with room to change; from 0 to below 1.

    Examples:

    ```python
    ControlLayout = LayoutPolicy(rail = RAIL_35, duct = DUCT_40X60,
        end = END_BRACKET_35, gap = mm(10))
    ```
    """
    if type(spare) not in ["int", "float"] or spare < 0 or spare >= 1:
        fail("spare is a share of the rail, from 0 up to but not including 1")
    return {
        "pf": "layout-policy",
        "rail": _part(rail, "rail"),
        "duct": _part(duct, "duct"),
        "end": _part(end, "end"),
        "gap": _mm(gap, "gap"),
        "clearance": _mm(clearance, "clearance"),
        "margin": _mm(margin, "margin"),
        "spare": spare,
    }

def Gap(length):
    """Space kept as written: along a rail inside a `Rail`, between two rails
    inside a `Panel`, between two rows of a `Face`, and between two parts
    of a face's `Row`. It stands in place of the policy's gap there.

    Args:
      length: the space, in mm.

    Examples:

    ```python
    Rail(Row(x0), Gap(mm(10)), Row(supply))
    Face(Row(x10, Gap(mm(24)), x11))
    ```
    """
    return {"pf": "gap", "gap": _mm(length, "Gap")}

def Duct(part):
    """A wiring duct across the plate, in its place in the `Panel`'s order
    as a rail is. A `Panel` that states one has its ducts where it states
    them, and the layout policy's are not laid; the policy's duct still runs
    down each side wherever two or more run across. On a rack's panel with
    fixed rail mounts, a duct fills one of them, the whole rail's length.

    `pf-cabinet` derives where it runs: the policy's clearance from the
    parts above and below it, the plate's width across.

    Args:
      part: the duct, a library's part that states its width, such as
        DUCT_40X60.

    Examples:

    ```python
    Panel(Rail(Row(x1, x2)), Duct(DUCT_40X60), Rail(Row(x3, x4)))
    Unit(U(20), DIN_PANEL_3U, Duct(CD_25X40), Rail(Row(x1, x2)))
    ```
    """
    part = _hardware(part, "Duct")
    if not part_is(part, WIRING_DUCT):
        fail("Duct takes a wiring duct's type from a library, one under WIRING_DUCT of @pf/generics.star; got a %s" % part["kind"])
    if "width" not in part:
        fail("Duct takes a part that states its width; %s states none" % part.get("designation", part["kind"]))
    return {"pf": "duct", "duct": part}

"""A row closed by end brackets at both ends."""
BOTH = {"pf": "ends", "ends": "both"}
# A row's ends when its sheet states none: both on a rail, and nothing on
# the plate, where a row takes no brackets.
_UNSTATED = {"pf": "ends", "ends": "both", "unstated": True}
"""A row closed by an end bracket at its left end only."""
LEFT = {"pf": "ends", "ends": "left"}
"""A row closed by an end bracket at its right end only."""
RIGHT = {"pf": "ends", "ends": "right"}

def _whole(item):
    """Refuse a part of an assembly, which a layout sheet above it reaches
    to land on and never places: the assembly is placed whole. What it does
    not expose is the error that says so."""
    if type(item) == "hidden":
        fail(str(item))
    if type(item) == "exposed_part":
        fail("%s is placed with its assembly: an assembly is placed whole, so the layout sheet above it places the assembly and lands on what it exposes" % item)

def _parts(items, into):
    for item in items:
        _whole(item)
        if type(item) in ["list", "tuple"]:
            _parts(item, into)
        elif type(item) == "dict" and item.get("pf") == "gap":
            # Space along a face's row; a rail's and a band's rows are
            # spaced by the Gaps between them.
            into.append({"gap": item["gap"]})
        elif type(item) == "dict" and item.get("pf") == "gland":
            into.append({"part": item["part"], "cable": item["cable"]})
        elif type(item) == "dict" and item.get("pf") == "through":
            fail("a door handle placed Through(...) its switch stands where the shaft meets the door, in the Face itself, not in a Row")
        elif type(item) in ["component", "module_instance"]:
            into.append(item)
        elif type(item) == "function" or (type(item) == "dict" and "kinds" in item):
            # Mounting hardware with no connectivity, a gland: placed on a
            # face, billed with the assembly, never an instance.
            into.append({"part": _hardware(item, "Row")})
        else:
            fail("Row takes components, modules, a library's part such as a gland, or lists of them; got " + type(item))
    return into

def Row(*parts, ends = _UNSTATED):
    """Parts that stand together, in this order: on one rail, or side by
    side on the plate or on a face of the enclosure.

    On a face, a `Gap` in the row is the space there as written, in place
    of the policy's gap between two parts, or after the margin at the
    row's start: so a column of connectors lines up with the one above it.

    Args:
      *parts: components or modules, or lists of them; on a face, `Gap`s
        between them.
      ends: on a rail, which ends the policy's end brackets close: `BOTH`,
        the default, `LEFT`, `RIGHT`, or None. A row on the plate takes no
        brackets, and states none.

    Examples:

    ```python
    Row(coupler, inputs, outputs, endcap)
    Row(supply, ends = None)
    Row(x10, Gap(mm(24)), x11)
    ```
    """
    if ends != None and (type(ends) != "dict" or ends.get("pf") != "ends"):
        fail("ends is BOTH, LEFT, RIGHT or None; got " + type(ends))
    found = _parts(parts, [])
    if not [one for one in found if type(one) != "dict" or "gap" not in one]:
        fail("a Row needs at least one part")
    row = {"pf": "row", "row": found, "ends": ends["ends"] if ends != None else "none"}
    if ends == _UNSTATED:
        row["unstated"] = True
    return row

def Gland(part, cable):
    """A cable gland on a face of the enclosure and the cable that passes
    it, in a face's `Row` as a part is.

    `pf-cabinet` holds the cable's outside `diameter`, as its part states
    it, against the range the gland clamps, its part's `cable = (least,
    most)`, and says by how much one is outside the other; a cable said to
    pass two glands is a finding. The gland is on the cabinet's bill with
    the cable it takes.

    Args:
      part: the gland, a library's part that states the range it clamps.
      cable: the cable that passes it, as the layout sheet makes it.

    Examples:

    ```python
    w5 = OLFLEX_CLASSIC_110_CY_4G1_5("W5", a1 = u1.u, ...)
    Enclosure(a1, bottom = Face(Row(Gland(SZ_2843_200, w5), Gland(SKINTOP_ST_M12, w10))))
    ```
    """
    part = _hardware(part, "Gland")
    _whole(cable)
    if type(cable) not in ["cable", "component"]:
        fail("Gland takes the cable that passes it, a cable the layout sheet states, w5 = ...(\"W5\", ...); got " + type(cable))
    return {"pf": "gland", "part": part, "cable": cable}

def Face(*items):
    """One face of an enclosure: rows of parts from its top, each row from
    its left as seen from outside, and gaps between rows. `pf-cabinet`
    derives every millimetre from the parts' stated sizes and the policy's
    margin and gap, and reports a row or a face that does not fit, and two
    parts on it that overlap.

    A door handle that turns a switch on the plate is no row's: it is
    placed `Through(switch, handle)`, where the switch's shaft meets the
    door, and the rows stand round it.

    A part on a face that states how far it reaches into the enclosure,
    `behind`, from the face's inside, is held against what stands on the
    plate beneath it with the door closed.

    Args:
      *items: `Row(...)`s and `Gap(...)`s, and on the door `Through(...)`;
        a row may hold a library's part that is mounting hardware, and a
        gland with the cable it takes, `Gland(...)`.

    Examples:

    ```python
    Face(Row(start_button, ready_lamp))
    Face(Row(x10, x11), Gap(mm(20)), Row(GLAND_M20))
    Face(Through(q0, HANDLE), Row(s1, h1))
    ```
    """
    rows = []
    for item in items:
        _whole(item)
        if type(item) == "dict" and item.get("pf") in ["row", "gap", "through"]:
            rows.append(item)
        elif type(item) in ["component", "module_instance", "list", "tuple"]:
            rows.append(Row(item))
        else:
            fail("Face takes Row(...), Gap(...) and Through(...); got " + type(item))
    if not [one for one in rows if one["pf"] in ["row", "through"]]:
        fail("a Face needs at least one row")
    return {"pf": "face", "rows": rows}

def Through(switch, handle, shaft = None):
    """A door handle that turns a switch on the plate through the door, and
    the shaft between them: in the door's `Face`.

    `pf-cabinet` derives the rest from the parts' `Shaft(...)`s: the
    handle stands on the door where the switch's shaft meets it with the
    door closed; the shaft runs from the switch towards the door; and it
    is the shortest of the handle's `shafts` that is long enough for the
    door's distance and not too long for it, by the handle's overlap. A
    shaft stated here is held against that range instead. Handle and
    shaft are on the cabinet's bill, in its 3D view and on its door.

    Args:
      switch: the switch on the plate, a component whose part states its
        `shaft`.
      handle: the handle, a library's part with a `shaft`, and the shafts
        it takes as `shafts`.
      shaft: the shaft, one of a library's parts with a `length`, where the
        sheet chooses it.

    Examples:

    ```python
    Enclosure(ENCLOSURE_600X600X210, door = Face(Through(q0, HANDLE), Row(s1, h1)))
    Through(q0, HANDLE, shaft = SHAFT_200)
    ```
    """
    _whole(switch)
    if type(switch) != "component":
        fail("Through takes the switch the handle turns, a component on the plate; got " + type(switch))
    handle = _hardware(handle, "Through's handle")
    if not part_is(handle, DOOR_HANDLE):
        fail("Through takes the handle, a library's type under DOOR_HANDLE of @pf/generics.star that states shaft = Shaft(...); got a " +
             handle["kind"])
    if type(handle.get("shaft")) != "dict" or handle["shaft"].get("pf") != "shaft":
        fail("%s states no shaft = Shaft(...): where a shaft enters it is not known" % handle.get("designation", handle.get("mpn", handle["kind"])))
    through = {"switch": switch, "handle": handle}
    if shaft != None:
        shaft = _hardware(shaft, "Through's shaft")
        if not part_is(shaft, HANDLE_SHAFT) or "length" not in shaft:
            fail("Through's shaft is a library's type under HANDLE_SHAFT that states its length, such as SHAFT_160; got a " + shaft["kind"])
        through["shaft"] = shaft
    return {"pf": "through", "through": through}

_FACES = ["door", "back", "left", "right", "top", "bottom"]

def Enclosure(part, door = None, back = None, left = None, right = None, top = None, bottom = None):
    """This cabinet's enclosure, and what is on each of its faces, in
    values: `door`, the wall opposite the mounting plate's `back`, `left`
    and `right` as seen from the front, `top`, and `bottom`, where a gland
    plate is. The mounting plate is the `Panel`.

    The enclosure is one of the cabinet's components where its type has
    pins, the earth studs of its body, door and plates, which the
    schematic puts on PE; or a library's part, where it has none, a
    plastic box.

    `pf-cabinet` places each face's rows as `Face` describes them, from the
    enclosure part's width, height and depth, reports what does not fit, and
    estimates the length of a wire from the plate to a part on a face. A
    handle `Through(...)` its switch stands where the switch's shaft meets
    the door, on the shortest of the handle's shafts the door's distance
    allows; and with the door closed, what reaches `behind` it is checked
    against what stands out of the plate beneath.

    Args:
      part: the enclosure, a component or a library's part, whose part
        states `width`, `height` and `depth`.
      door: `Face(...)` on the door.
      back: on the back wall, behind the plate.
      left: on the left wall, seen from the front.
      right: on the right wall.
      top: on the top.
      bottom: on the bottom, a gland plate.

    Examples:

    ```python
    Enclosure(ENCLOSURE_600X600X210, door = Face(Through(q0, HANDLE), Row(s1, h1)),
        bottom = Face(Row(x10, Gap(mm(24)), x11)))
    Enclosure(a1, door = Face(Row(s1, h1)))
    ```
    """
    layout_only("Enclosure(...) says how the cabinet is built")
    _whole(part)
    if type(part) == "function" and declaration(part, "Enclosure")["places"]:
        fail(("Enclosure takes the cabinet's enclosure made in the schematic, where its earth studs are put " +
              "on PE, a1 = ENCLOSURE_600X600X210(\"A1\", body = pe, door = pe, ...), and here Enclosure(a1, ...); " +
              "it is given the component type"))
    if type(part) != "component":
        part = _hardware(part, "Enclosure")
        if not part_is(part, ENCLOSURE):
            fail("Enclosure takes the cabinet's enclosure, a component such as a1, or an enclosure's type from a library, one under ENCLOSURE of @pf/generics.star; got a " + part["kind"])
    faces = {}
    subjects = []
    for name, face in [("door", door), ("back", back), ("left", left), ("right", right), ("top", top),
                       ("bottom", bottom)]:
        if face == None:
            continue
        if type(face) != "dict" or face.get("pf") != "face":
            fail("Enclosure %s takes Face(...); got %s" % (name, type(face)))
        entries = []
        for one in face["rows"]:
            if one["pf"] == "row":
                entries.append({"row": one["row"]})
                subjects.extend([p for p in one["row"] if type(p) != "dict"])
            elif one["pf"] == "gap":
                entries.append({"gap": one["gap"]})
            elif name != "door":
                fail("a handle Through(...) a switch stands on the door; the %s is a wall" % name)
            else:
                entries.append({"through": one["through"]})
                subjects.append(one["through"]["switch"])
        faces[name] = entries
    if type(part) == "component":
        require("enclosure", at = [part] + subjects, instance = part, faces = faces)
        return
    if not faces:
        fail("an Enclosure states what is on at least one face")
    if not subjects:
        fail("an Enclosure places at least one of the cabinet's parts on a face")
    require("enclosure", at = subjects, part = part, faces = faces)

def Rail(*items, potential = None):
    """One rail's contents from the left: rows and gaps. A part on its own is
    a row of one.

    A rail is metal. A part whose type has a `foot`, a PE terminal block,
    joins it, so the rail joins the feet of every such part on it: one
    place, which a conductor to any of their clamps reaches. That holds
    only on a rail that states its `potential`; a foot on a rail that
    states none is a `rail` finding that says what to write, and so is a
    foot on another net than the rail's, and a rail at a potential that no
    foot on it bonds.

    Args:
      *items: `Row`s, `Gap`s, parts or lists of parts.
      potential: the net the rail is at, `pe`, as a value: the net of the
        clamps whose feet stand on it.

    Examples:

    ```python
    Rail(Row(relays), Gap(mm(15)), Row(strip))
    Rail(Row(x0_l, x0_n, x0_pe), potential = pe)
    ```
    """
    contents = []
    for item in items:
        _whole(item)
        if type(item) in ["component", "module_instance", "list", "tuple"]:
            contents.append(Row(item))
        elif type(item) == "dict" and item.get("pf") in ["row", "gap"]:
            if item["pf"] == "row":
                _no_gap(item, "on a rail")
            contents.append(item)
        else:
            fail("Rail takes Row(...), Gap(...) or parts; got " + type(item))
    if not [one for one in contents if one["pf"] == "row"]:
        fail("a Rail needs at least one row")
    if potential != None and (type(potential) != "net" or potential.domain != "electrical"):
        fail("a Rail's potential is the electrical net it is at, a value such as pe; got %s" % type(potential))
    return {"pf": "rail", "rail": contents} | ({"potential": potential} if potential != None else {})

def OnPlate(*items):
    """One band across the mounting plate, from the left, of parts screwed to
    the plate itself rather than snapped onto a rail: a control
    transformer, a frequency inverter, whatever mounts `OnWall()`. It takes
    its place in the `Panel`'s order as a rail does.

    `pf-cabinet` derives every millimetre: each part starts where the one
    before it ends, rows keep the policy's gap between them, and the band
    stands as far below what is above it as its tallest part needs, every
    part centred on one line across it. A part that does not fit the plate,
    or stands where a rail or a duct is, is a `panel-fit` finding.

    Args:
      *items: `Row`s and `Gap`s, from the left. A part on its own is a row
        of one.

    Examples:

    ```python
    Panel(Rail(Row(q1, k1)), OnPlate(Row(t1), Gap(mm(20)), Row(u1, u2)))
    ```
    """
    contents = []
    for item in items:
        _whole(item)
        if type(item) in ["component", "module_instance", "list", "tuple"]:
            contents.append(Row(item))
        elif type(item) == "dict" and item.get("pf") == "row":
            if not item.get("unstated"):
                fail("a Row on the plate takes no end brackets, so it states no ends; they close a row on a Rail")
            _no_gap(item, "on the plate")
            contents.append(item)
        elif type(item) == "dict" and item.get("pf") == "gap":
            contents.append(item)
        else:
            fail("OnPlate takes Row(...), Gap(...) or parts; got " + type(item))
    if not [one for one in contents if one["pf"] == "row"]:
        fail("an OnPlate needs at least one row")
    return {"pf": "on-plate", "plate": contents}

def _no_gap(row, where):
    if [one for one in row["row"] if type(one) == "dict" and "gap" in one]:
        fail("a Gap %s stands between its Rows: %s" % (where, "Rail(Row(...), Gap(mm(10)), Row(...))" if where == "on a rail" else "OnPlate(Row(...), Gap(mm(10)), Row(...))"))

def _along(items):
    """A rail's or a band's contents as the crate reads them."""
    return [{"row": one["row"], "ends": one["ends"]} if one["pf"] == "row" else {"gap": one["gap"]}
            for one in items]

def Panel(*items, plate = None):
    """This cabinet's mounting plate: what runs across it from the top, rails
    and bands of parts screwed to the plate, with gaps between them, and its
    size if it is fixed.

    It is stated as the cabinet's `panel` requirement, which `pf-cabinet`
    answers: every part the panel leaves out is reported as unplaced.
    Stated in a sheet that is not a cabinet, nothing verifies it. A measured
    layout file beside the sheet still wins, and is checked against it.

    Args:
      *items: from the top, `Rail`s, `OnPlate`s, `Duct`s, and `Gap`s
        between them. A part on its own is a band of the plate holding
        only it.
      plate: the plate's `(width, height)`, when it is fixed.

    Examples:

    ```python
    Panel(
        Rail(Row(x0), Gap(mm(10)), Row(coupler, inputs, outputs)),
        Rail(Row(relays), Gap(mm(15)), Row(strip)),
        t1,
        plate = (mm(400), mm(520)))
    ```
    """
    layout_only("Panel(...) says how the cabinet is built")
    rails = []
    subjects = []
    for item in items:
        _whole(item)
        if type(item) in ["component", "module_instance"]:
            item = OnPlate(item)
        kind = item.get("pf") if type(item) == "dict" else None
        if kind in ["rail", "on-plate"]:
            along = item["rail"] if kind == "rail" else item["plate"]
            rails.append(({"rail": _along(along)} | ({"potential": item["potential"]} if "potential" in item else {}))
                         if kind == "rail" else {"plate": _along(along)})
            for one in along:
                if one["pf"] == "row":
                    if [p for p in one["row"] if type(p) == "dict"]:
                        fail("a Panel's rows hold the cabinet's parts; a gland goes on an Enclosure's Face")
                    subjects.extend(one["row"])
        elif kind == "gap":
            rails.append({"gap": item["gap"]})
        elif kind == "duct":
            rails.append({"duct": item["duct"]})
        elif kind == "row":
            fail("a Row in a Panel stands on a Rail(...), or on the plate in an OnPlate(...)")
        else:
            fail("Panel takes Rail(...), OnPlate(...), Duct(...), parts and Gap(...); got " + type(item))
    if not subjects:
        fail("a Panel needs at least one rail or part on the plate")
    params = {"rails": rails}
    if plate != None:
        if type(plate) not in ["list", "tuple"] or len(plate) != 2:
            fail("plate is (width, height), such as (mm(400), mm(520))")
        params["plate"] = {"width": _mm(plate[0], "plate width"), "height": _mm(plate[1], "plate height")}
    require("panel", at = subjects, **params)
