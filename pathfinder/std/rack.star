"""A 19-inch rack's mounting, in values: what is at which unit, and what
stands on, or is snapped onto, each.

A rack's posts are fixed mount points: EIA-310 units of 44.45 mm, counted
from U1 at the bottom, three holes in each, the holes 465.1 mm apart across
an opening of 450 mm. A sheet says which unit each thing takes from, never
a millimetre, and `pf-cabinet` derives the rest.

    load("@pf/layout.star", "Gap", "Rail", "Row")
    load("@pf/rack.star", "Duct", "Elevation", "Plate", "Stack", "U", "Unit")

    Elevation(RACK_24U_600,
        front = [
            Unit(U(20), DIN_PANEL_3U, Duct(CD_25X40), Rail(Row(x0_l, x0_n, x0_pe), Row(g1, ends = None))),
            Unit(U(12), SHELF_1U, Stack(m1, m2, m3), Gap(mm(20)), Stack(m4, m5, m6)),
        ],
        rear = [Unit(U(1), pdu)],
        left = Plate(Rail(Row(x9_1, x9_2))))

    Rack(name = "RACK-1", wiring = Wiring, layout = Layout)

A `Unit` is one thing on the posts, its height read from its part's
`units`: mounting hardware a library defines, a DIN-rail panel, a shelf, a
drawer, a blank; or one of the rack's components that mounts there, a 19"
supply. What it carries is a rack's equivalent of a cabinet's plate:

- `Rail(...)`s, and `Duct(...)`s, on a panel. A panel whose part states its
  `rails`, their centre lines from its top, has its rails where its maker
  put them: the sheet's rails and ducts fill them in order, a duct on its
  own rail mount. A panel that states none is a plate of its height and
  the opening's width, laid out as a cabinet's is, with the layout
  policy's ducts, and may hold parts screwed to it, `OnPlate(...)`.
- `Stack(...)`s, side by side from the left, on a shelf or in a drawer:
  parts standing on one another.

A rack's sides and its door are plates too, `Plate(Rail(...))`, the size the
rack's part states. Every part on a rail or screwed to a plate is placed,
and wired, exactly as in a cabinet.
"""

def _mm(value, label):
    if not hasattr(value, "unit") or value.unit != "mm" or value.value < 0:
        fail("%s must be a length such as mm(10)" % label)
    return {"value": value.value, "unit": "mm"}

def _whole(item):
    """Refuse a part of an assembly, which is placed with its assembly."""
    if type(item) == "hidden":
        fail(str(item))
    if type(item) == "exposed_part":
        fail("%s is placed with its assembly: an assembly is placed whole, so the layout sheet above it places the assembly and lands on what it exposes" % item)

def _hardware(value):
    return type(value) == "dict" and "kind" in value and "pf" not in value

def U(number):
    """A unit of a rack's posts, counted from U1 at the bottom.

    Args:
      number: which unit, 1 or more.

    Examples:

    ```python
    Unit(U(20), DIN_PANEL_3U, Rail(Row(x1, x2)))
    ```
    """
    if type(number) != "int" or number < 1:
        fail("U takes a unit of the rack, counted from U1 at the bottom; got %r" % (number,))
    return {"pf": "rack-u", "u": number}

def Duct(part):
    """A wiring duct on a rail mount of a rack's panel, the whole rail's
    length: one of the rails the panel's part states carries a duct
    instead of parts.

    Args:
      part: the duct, a library's part such as CD_40X60_CUS.

    Examples:

    ```python
    Unit(U(20), DIN_PANEL_3U, Duct(CD_25X40), Rail(Row(x1, x2)))
    ```
    """
    if not _hardware(part):
        fail("Duct takes a wiring duct's part from a library, such as CD_40X60_CUS")
    return {"pf": "rack-duct", "duct": part}

def Stack(*parts):
    """Parts standing on one another on a shelf or in a drawer, from the
    bottom.

    Args:
      *parts: the rack's components, or lists of them.

    Examples:

    ```python
    Stack(m1, m2, m3)
    ```
    """
    found = []
    for part in parts:
        for one in (part if type(part) in ["list", "tuple"] else [part]):
            _whole(one)
            if type(one) != "component":
                fail("Stack takes the rack's components, from the bottom; got " + type(one))
            found.append(one)
    if not found:
        fail("a Stack needs at least one part")
    return {"pf": "stack", "stack": found}

def _along(items):
    return [{"row": one["row"], "ends": one["ends"]} if one["pf"] == "row" else {"gap": one["gap"]}
            for one in items]

def _rail(item):
    return {"rail": _along(item["rail"])}

def _plate(items, what):
    """Rails, bands of the plate, ducts and gaps from the top, as the crate
    reads them."""
    entries = []
    for item in items:
        _whole(item)
        if type(item) == "dict" and item.get("pf") == "rail":
            entries.append(_rail(item))
        elif type(item) == "dict" and item.get("pf") == "on-plate":
            entries.append({"plate": _along(item["plate"])})
        elif type(item) == "dict" and item.get("pf") == "rack-duct":
            entries.append({"duct": item["duct"]})
        elif type(item) == "dict" and item.get("pf") == "gap":
            entries.append({"gap": item["gap"]})
        else:
            fail("%s takes Rail(...), OnPlate(...), Duct(...) and Gap(...); got %s" % (what, type(item)))
    return entries

def Plate(*items):
    """A rack's side or door as a mounting plate: its rails, and bands of
    parts screwed to it, from the top, with gaps between them, laid out as
    a cabinet's plate is. Its size is
    the rack part's: `depth` by `height` for a side, `width` by `height`
    for the door.

    Args:
      *items: `Rail`s and `OnPlate`s from the top, and `Gap`s between
        them.

    Examples:

    ```python
    Elevation(RACK_24U_600, front = [...], left = Plate(Rail(Row(x9_1, x9_2))))
    ```
    """
    rails = _plate(items, "Plate")
    if not [one for one in rails if "rail" in one or "plate" in one]:
        fail("a Plate needs at least one Rail or OnPlate")
    return {"pf": "rack-plate", "rails": rails}

def Unit(at, item, *contents):
    """One thing on a rack's posts, from the unit `at` up, as many units as
    its part's `units` says, and what it carries.

    Args:
      at: the lowest unit it takes, `U(n)`.
      item: mounting hardware, a library's part that states `units` (a
        DIN-rail panel, a shelf, a drawer, a blank), or one of the rack's
        components whose part states `units`. A panel may state `setback`,
        how far behind its posts its face is, and `rails`, its rail mounts.
      *contents: on a panel, `Rail(...)`s and `Duct(...)`s from the top,
        and between rails on a panel with no fixed rails, `Gap(...)`s; on a
        shelf or in a drawer, `Stack(...)`s from the left with `Gap(...)`s
        between them.

    Examples:

    ```python
    Unit(U(20), DIN_PANEL_3U, Duct(CD_25X40), Rail(Row(x0_l, x0_n)))
    Unit(U(12), SHELF_1U, Stack(m1, m2, m3), Gap(mm(20)), Stack(m4, m5, m6))
    Unit(U(1), pdu)
    ```
    """
    if type(at) != "dict" or at.get("pf") != "rack-u":
        fail("Unit is at a unit of the rack, U(n); got " + type(at))
    _whole(item)
    if _hardware(item):
        if "units" not in item:
            fail("%s goes in a rack and its part states no units" % item.get("designation", item["kind"]))
        unit = {"at": at["u"], "part": item}
    elif type(item) == "component":
        unit = {"at": at["u"], "instance": item}
    else:
        fail("Unit takes mounting hardware from a library or one of the rack's components; got " + type(item))
    kinds = [one.get("pf") if type(one) == "dict" else type(one) for one in contents]
    if "stack" in kinds:
        stacks = []
        for one in contents:
            if type(one) == "dict" and one.get("pf") == "stack":
                stacks.append({"stack": one["stack"]})
            elif type(one) == "dict" and one.get("pf") == "gap":
                stacks.append({"gap": one["gap"]})
            else:
                fail("a Unit that holds Stack(...)s takes Stack(...)s and Gap(...)s; got %s" % (one.get("pf") if type(one) == "dict" else type(one)))
        unit["stacks"] = stacks
    elif contents:
        rails = _plate(contents, "a Unit")
        if not [one for one in rails if "rail" in one or "duct" in one or "plate" in one]:
            fail("a Unit's panel needs at least one Rail or Duct")
        unit["rails"] = rails
    return {"pf": "rack-unit"} | unit

def _subjects(unit, into):
    if "instance" in unit:
        into.append(unit["instance"])
    for one in unit.get("rails", []):
        for item in one.get("rail", []) + one.get("plate", []):
            into.extend(item.get("row", []))
    for one in unit.get("stacks", []):
        into.extend(one.get("stack", []))
    return into

def _units(side, name):
    if side == None:
        return []
    if type(side) not in ["list", "tuple"]:
        fail("Elevation %s takes a list of Unit(...)s" % name)
    units = []
    for one in side:
        if type(one) != "dict" or one.get("pf") != "rack-unit":
            fail("Elevation %s takes Unit(...)s; got %s" % (name, type(one)))
        units.append({key: value for key, value in one.items() if key != "pf"})
    return units

def Elevation(part, front = None, rear = None, left = None, right = None, door = None):
    """This rack's elevation: what is at which unit on its front and rear
    posts, and what is on its sides and its door.

    It is stated as the rack's `rack` requirement, which `pf-cabinet` answers:
    every unit within the rack's height and clear of the others, front and
    rear clear of each other in depth, what stands on a shelf within it,
    every rail and plate as a cabinet's is, and every part of the rack
    placed somewhere.

    Args:
      part: the rack, a library's part that states its `units`, and its
        `depth` between the front and rear posts (or `mounting_depth`
        where that differs), `width` and `height` for its door and sides.
      front: `Unit(...)`s on the front posts.
      rear: `Unit(...)`s on the rear posts, seen from the rear.
      left: `Plate(...)` on the left side, seen from outside.
      right: `Plate(...)` on the right side, seen from outside.
      door: `Plate(...)` on the door's inside.

    Examples:

    ```python
    Elevation(RACK_24U_600,
        front = [Unit(U(20), DIN_PANEL_3U, Rail(Row(x1, x2))), Unit(U(12), SHELF_1U, Stack(m1, m2))],
        rear = [Unit(U(1), pdu)])
    ```
    """
    layout_only("Elevation(...) says how the rack is built")
    if not _hardware(part) or "units" not in part:
        fail("Elevation takes the rack's part from a library, one that states its units")
    params = {"part": part}
    subjects = []
    for name, side in [("front", front), ("rear", rear)]:
        units = _units(side, name)
        if units:
            params[name] = units
            for unit in units:
                _subjects(unit, subjects)
    for name, plate in [("left", left), ("right", right), ("door", door)]:
        if plate == None:
            continue
        if type(plate) != "dict" or plate.get("pf") != "rack-plate":
            fail("Elevation %s takes Plate(...); got %s" % (name, type(plate)))
        params[name] = {"rails": plate["rails"]}
        _subjects(plate, subjects)
    if "front" not in params and "rear" not in params:
        fail("an Elevation puts at least one Unit on the front or the rear")
    if not subjects:
        fail("an Elevation places at least one of the rack's parts")
    require("rack", at = subjects, **params)
