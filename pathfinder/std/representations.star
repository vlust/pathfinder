"""Generic helpers for building physical views of a component.

A view is drawing geometry plus one clickable area per port. Geometry can
be mirrored, scaled, or redrawn; the port names never move, because they
are the identity and the shapes are only where to click.

What these helpers generate is an authored layout in a stated pitch, not a
manufacturer drawing. A real product's own cavity layout takes precedence over
anything here, and a generated face says so in its `source`.
"""
load("@pf/drawing.star", "representation")

def _n(value):
    """Path data carries numbers, so a trailing .0 is noise rather than detail."""
    rounded = float(int(value * 100 + (0.5 if value >= 0 else -0.5))) / 100.0
    return str(int(rounded)) if rounded == float(int(rounded)) else str(rounded)

def _round(value):
    return float(_n(value))

def _circle(cx, cy, r):
    """A circle as two half arcs. The centre and the radius are rounded
    before the ends are placed, so the ends are a diameter apart: ends
    rounded on their own sit nearer than 2r, and two large arcs over that
    chord each pass a half circle and cross, a contact drawn as two rings."""
    cx, cy, r = _round(cx), _round(cy), _round(r)
    return "M %s %s A %s %s 0 1 0 %s %s A %s %s 0 1 0 %s %s" % (
        _n(cx - r), _n(cy), _n(r), _n(r), _n(cx + r), _n(cy),
        _n(r), _n(r), _n(cx - r), _n(cy))

def _rect(x, y, w, h):
    return "M %s %s L %s %s L %s %s L %s %s Z" % (
        _n(x), _n(y), _n(x + w), _n(y), _n(x + w), _n(y + h), _n(x), _n(y + h))

def _rounded(x, y, w, h, r):
    """A rectangle with its corners rounded by r."""
    return ("M %s %s L %s %s A %s %s 0 0 1 %s %s L %s %s A %s %s 0 0 1 %s %s " +
            "L %s %s A %s %s 0 0 1 %s %s L %s %s A %s %s 0 0 1 %s %s Z") % (
        _n(x + r), _n(y), _n(x + w - r), _n(y), _n(r), _n(r), _n(x + w), _n(y + r),
        _n(x + w), _n(y + h - r), _n(r), _n(r), _n(x + w - r), _n(y + h),
        _n(x + r), _n(y + h), _n(r), _n(r), _n(x), _n(y + h - r),
        _n(x), _n(y + r), _n(r), _n(r), _n(x + r), _n(y))

def port_grid(ports, columns, pitch = 4.2, margin = 3.2):
    """Cavity centres for a rectangular grid, filled left to right, top down.

    Returns `(width, height, [(port, x, y)])` in millimetres. Numbering order
    is the caller's claim about the part, not something the grid can know. The
    caller draws each cavity at a centre, with its own radius.

    Args:
      ports: the port names, in the order they fill the grid.
      columns: how many across.
      pitch: the distance between two centres, in mm.
      margin: the distance from the outline to the outer centres, in mm.

    Examples:

    ```python
    width, height, centres = port_grid(["1", "2", "3", "4"], 2)
    ```
    """
    if type(ports) != "list" or not ports:
        fail("a port grid needs a list of port names")
    if type(columns) != "int" or columns < 1:
        fail("a port grid needs at least one column")
    rows = (len(ports) + columns - 1) // columns
    width = 2 * margin + (columns - 1) * pitch
    height = 2 * margin + (rows - 1) * pitch
    centres = [(port, margin + (i % columns) * pitch, margin + (i // columns) * pitch)
               for i, port in enumerate(ports)]
    return (width, height, centres)

def terminal_face(name, ports, size, columns = 2, label = "Connection level",
                  radius = None, source = None, doc = None, prefix = "", span = None,
                  bridge = None, leds = 0, fuse = None, at = None):
    """The one face of a terminal block or a terminal: the points a wire lands
    on, as numbered, each drawn as its clamp: the round opening the
    conductor enters and the rectangular release above it.

    A terminal has no mating face to mirror, so this is drawn as it is read.
    How a part numbers its points is the part's claim, not the grid's. `size`
    is the part's own outline. Where the points sit inside it is measured
    when `at` gives it, off the maker's drawing or model, so each point
    stands on its opening where the model is drawn; else they are spread over
    a grid, and the view says so.

    Args:
      name: the view's id, `library.name`.
      ports: the point names in reading order, left to right, top to bottom.
      size: the part's outline, `(width, height)` in mm.
      columns: how many points across.
      label: the view's title.
      radius: each opening's half width in mm; a share of the cell by default.
      source: where the outline came from.
      doc: what the view shows.
      prefix: a prefix to the port each region reaches, when a point's name is
        not its port's.
      span: the share of the height the points take, `(top, bottom)`, from
        0 at the top to 1 at the bottom: a terminal's LEDs sit above them.
        The whole height by default; not with `at`.
      at: each point's opening, `{point: (x, y)}` in mm from the outline's
        top left, y down: its centre, measured; `(x, y, r)` where its size
        is not `radius`. Every point has one. The release is not drawn then,
        its place being unmeasured.
      bridge: where a block's bridge or jumper slot is, as a share of the
        height, drawn across the block.
      leds: how many status LEDs the front shows above the points.
      fuse: where a fuse terminal's carrier is, `(top, bottom)` as shares of
        the height, drawn with the cartridge it holds.

    Examples:

    ```python
    face = terminal_face("acme.inputs8.face", [str(i) for i in range(1, 9)], (12, 100),
        span = (0.3, 0.95), leds = 8, source = "the maker's documentation: terminal points 1 to 8")
    block = terminal_face("demo.block", ["1", "2"], (5.2, 48.6), columns = 1, radius = 2.4,
        at = {"1": (2.75, 5.7), "2": (2.75, 42.9)}, source = "the maker's model: each opening's centre")
    ```
    """
    if type(ports) != "list" or not ports:
        fail("a terminal face needs a list of terminal point names")
    if type(columns) != "int" or columns < 1:
        fail("a terminal face needs at least one column")
    if type(size) not in ["list", "tuple"] or len(size) != 2:
        fail("a terminal face needs the part's (width, height) outline")
    width, height = size[0], size[1]
    if at != None:
        if span != None:
            fail("a terminal face takes its points from `at` or spreads them over `span`, not both")
        if type(at) != "dict":
            fail("a terminal face's `at` is a dict, {point: (x, y)} in mm; got %s" % type(at))
        for point in ports:
            if point not in at:
                fail("a terminal face's `at` gives no place for point %s" % point)
        for point in at:
            if point not in ports:
                fail("a terminal face's `at` places %s, which is not one of its points %s" % (point, ports))
            xy = at[point]
            if type(xy) not in ["list", "tuple"] or len(xy) not in [2, 3] or \
               not (0 <= xy[0] and xy[0] <= width and 0 <= xy[1] and xy[1] <= height):
                fail("a terminal face's point %s is placed at %s, outside its %s x %s mm outline" %
                     (point, xy, width, height))
    span = span if span != None else (0.0, 1.0)
    top, bottom = span[0] * height, span[1] * height
    rows = (len(ports) + columns - 1) // columns
    cell_w, cell_h = width / columns, (bottom - top) / rows
    sizes = {}
    if at != None:
        placed = [(point, at[point][0], at[point][1]) for point in ports]
        sizes = {point: at[point][2] for point in ports if len(at[point]) == 3}
        # How near the nearest two points are, across or down, which an
        # opening's default size keeps apart.
        near = width
        for i, one in enumerate(placed):
            for other in placed[i + 1:]:
                near = min(near, max(abs(one[1] - other[1]), abs(one[2] - other[2])))
        top = min([y for _, _, y in placed]) - near
    elif fuse != None:
        # A fuse terminal's two points stand at its ends, outside the carrier.
        if len(ports) != 2 or columns != 1:
            fail("a fuse terminal's face has two points, one above the carrier and one below")
        placed = [(ports[0], width / 2, top + (fuse[0] * height - top) * 0.62),
                  (ports[1], width / 2, fuse[1] * height + (bottom - fuse[1] * height) * 0.62)]
        cell_h = min(fuse[0] * height - top, bottom - fuse[1] * height)
    else:
        placed = [(point, cell_w * (i % columns + 0.5), top + cell_h * (i // columns + 0.62))
                  for i, point in enumerate(ports)]
    r = radius if radius != None else (near * 0.35 if at != None else min(cell_w * 0.3, cell_h * 0.16))
    size = lambda point: sizes.get(point, r)
    draw = [{"d": _rect(0, 0, width, height), "fill": "surface"}]
    # Each clamp: the round opening its conductor enters, and, where the
    # points are spread rather than measured, the release above it, which a
    # screwdriver pushes.
    for point, x, y in placed:
        draw.append(_circle(x, y, size(point)))
        if at == None:
            draw.append(_rect(x - r * 0.75, y - r - cell_h * 0.34, 1.5 * r, cell_h * 0.24))
    if bridge != None:
        draw.append(_rect(width * 0.18, bridge * height - 0.6, width * 0.64, 1.2))
    if fuse != None:
        # The carrier, and the 5 x 20 cartridge in it, lengthways.
        f0, f1 = fuse[0] * height, fuse[1] * height
        draw.append({"d": _rect(width * 0.06, f0, width * 0.88, f1 - f0), "fill": "surface"})
        cartridge = min(20.0, (f1 - f0) * 0.8)
        draw.append(_rounded(width / 2 - min(2.5, width * 0.4), (f0 + f1) / 2 - cartridge / 2,
                             2 * min(2.5, width * 0.4), cartridge, min(1.0, width * 0.15)))
    for n in range(leds):
        column, row = n % 2, n // 2
        draw.append(_circle(width * (0.3 + 0.4 * column), height * 0.05 + row * min(3.0, top / 6),
                            min(0.9, width * 0.06)))
    return representation(
        "%s.connection" % name, kind = "wire-entry", label = label, units = "mm",
        size = (width, height),
        draw = draw,
        regions = {point: {"port": prefix + point, "label": point, "circle": (x, y, size(point))}
                   for point, x, y in placed},
        landmarks = {"first": {"label": "Terminal point %s" % ports[0],
                               "at": (placed[0][1], placed[0][2])}},
        source = source or ("clamps where `at` puts them" if at != None else
                            "clamps spread evenly inside the stated outline; not a manufacturer drawing"),
        **({"doc": doc} if doc != None else {})
    )

def connector_faces(name, ports, columns, pitch = 4.2, margin = 3.2, radius = 1.5,
                    keyed = True, source = None, doc = None,
                    mating_port = "", wire_port = ""):
    """One grid drawn twice: as its mating face, and as its wire-entry face.

    The two views are mirrored about the vertical axis because they are
    opposite sides of one part. Cavity 1 remains cavity 1 in both; only the
    shape that means it moves. Returns them in that order. The region keeps
    the cavity's own name, because that is what is printed on the part.

    Args:
      name: the views' id prefix, `library.name`.
      ports: the cavity names, in the order they fill the grid.
      columns: how many across.
      pitch: the distance between two centres, in mm.
      margin: the distance from the outline to the outer centres, in mm.
      radius: each cavity's radius, in mm.
      keyed: whether the outline is drawn with a key.
      source: where the geometry came from.
      doc: what the views show.
      mating_port: a prefix to the port the mating face reaches, `face.`, where
        one cavity's port spans two ports.
      wire_port: a prefix to the port the wire-entry face reaches, `back.`.

    Examples:

    ```python
    mating, entry = connector_faces("demo.x4", ["1", "2", "3", "4"], 2,
        source = "Illustrative grid", mating_port = "face.", wire_port = "back.")
    ```
    """
    width, height, centres = port_grid(ports, columns, pitch, margin)
    faces = []
    for kind, label, prefix in [("mating-face", "Mating face", mating_port),
                                ("wire-entry", "Wire entry", wire_port)]:
        mirrored = kind == "wire-entry"
        placed = [(port, width - x if mirrored else x, y) for port, x, y in centres]
        # The key sits on the same physical edge in both views; it is the
        # feature you orient the part by, so it must not flip with the drawing.
        key = [_rect(width / 2 - 1.6, 0, 3.2, 1.2)] if keyed else []
        faces.append(representation(
            "%s.%s" % (name, kind), kind = kind, label = label, units = "mm",
            size = (width, height),
            draw = [{"d": _rect(0, 0, width, height), "fill": "surface"}] + key +
                   [_circle(x, y, radius) for _, x, y in placed],
            # The cavity's own designation is what is printed on the part, so
            # that is what the region shows — not the port name behind it.
            regions = {cavity: {"port": prefix + cavity, "label": cavity,
                                "circle": (x, y, radius)} for cavity, x, y in placed},
            landmarks = ({"key": {"label": "Polarising key", "at": (width / 2, 0.6)}} if keyed else {}) |
                        {"first": {"label": "Cavity %s" % ports[0],
                                   "at": (placed[0][1], placed[0][2])}},
            source = source or ("authored %s mm pitch layout; not a manufacturer drawing" % _n(pitch)),
            **({"doc": doc} if doc != None else {})
        ))
    return faces

def _sqrt(value):
    """A square root, to a hundredth of a micron: Starlark has none."""
    if value <= 0:
        return 0.0
    root = value if value > 1 else 1.0
    for _ in range(60):
        root = (root + value / root) / 2
    return root

def insert_faces(name, cavities, mating_port = "", wire_port = "", source = None, doc = None,
                 outline = None):
    """An insert drawn twice, as its mating face and as its wire entry, with
    every cavity where its standard or its maker puts it.

    The positions are from the insert's centre, x across and y up, looking at
    the mating face; the wire entry is the same part from behind, so it is
    mirrored. A circular insert's outline is a circle around the cavities with
    a margin, not the shell's own dimension, which the drawing does not claim;
    a rectangular insert states its outline.

    A face is named by which face it is, Mating face or Wire entry, and by
    nothing else: what the part is, its shell size and its arrangement, is in
    its part record, where a reader looks for it.

    Args:
      name: the views' id prefix, `library.name`.
      cavities: each cavity as `(designation, x, y)`, in mm.
      mating_port: a prefix to the port the mating face reaches, `face.`.
      wire_port: a prefix to the port the wire-entry face reaches, `back.`.
      source: where the positions came from.
      doc: what the views show.
      outline: a rectangular insert's face, `(width, height)` in mm, centred
        on the positions' zero.

    Examples:

    ```python
    mating, entry = insert_faces("d38999.9-35", [("1", 1.14, 1.98), ("6", 0, 0)],
        mating_port = "face.", wire_port = "back.", source = "MIL-STD-1560C")
    ```
    """
    if type(cavities) != "list" or not cavities:
        fail("an insert face needs its cavities, (designation, x, y)")
    reach = _sqrt(max([(x * x + y * y) for _, x, y in cavities]))
    radius = 0.6
    if len(cavities) > 1:
        nearest = _sqrt(min([(a[1] - b[1]) * (a[1] - b[1]) + (a[2] - b[2]) * (a[2] - b[2])
                             for i, a in enumerate(cavities) for b in cavities[i + 1:]]))
        radius = max(0.3, min(1.6, nearest * 0.38))
    if outline != None:
        width, height = outline[0], outline[1]
        centre = (width / 2, height / 2)
        corner = min(width, height) * 0.15
        shape = _rounded(0, 0, width, height, corner)
    else:
        outer = reach + radius + 2.0
        width, height = 2 * outer, 2 * outer
        centre = (outer, outer)
        shape = _circle(outer, outer, outer)
    faces = []
    for kind, title, prefix in [("mating-face", "Mating face", mating_port),
                                ("wire-entry", "Wire entry", wire_port)]:
        mirrored = kind == "wire-entry"
        # Up is up on the page: y grows downward in a drawing.
        placed = [(c, centre[0] + (-x if mirrored else x), centre[1] - y) for c, x, y in cavities]
        faces.append(representation(
            "%s.%s" % (name, kind), kind = kind,
            label = title, units = "mm",
            size = (width, height),
            draw = [{"d": shape, "fill": "surface"}] +
                   [_circle(x, y, radius) for _, x, y in placed],
            regions = {c: {"port": prefix + c, "label": c, "circle": (x, y, radius)} for c, x, y in placed},
            landmarks = {"first": {"label": "Cavity %s" % cavities[0][0], "at": (placed[0][1], placed[0][2])}},
            source = source or "positions as stated; outline drawn around them",
            **({"doc": doc} if doc != None else {})
        ))
    return faces

def _hole(cx, cy, r):
    """A circle wound the other way from `_circle`: a hole in a filled shape."""
    cx, cy, r = _round(cx), _round(cy), _round(r)
    return "M %s %s A %s %s 0 1 1 %s %s A %s %s 0 1 1 %s %s Z" % (
        _n(cx - r), _n(cy), _n(r), _n(r), _n(cx + r), _n(cy),
        _n(r), _n(r), _n(cx - r), _n(cy))

def circular_contacts(contacts, centre, gender, rim = None, key = None, contact = 0.5, region = 1.0,
                      prefix = ""):
    """One circular connector's face, placed on a larger view: its rim, its
    key, and each contact where the face has it, with a region per contact.

    A view of one connector is `circular_face`; a device that carries
    several on one front, an I/O box, places each with this and draws them
    in one `representation`.

    Args:
      contacts: each contact as `(designation, x, y)` in mm from the face's
        centre, x across and y up, looking at the mating face.
      centre: where the face's centre is on the view, `(x, y)` in mm, y down
        as the view's is.
      gender: `male`, a pin drawn as a filled ring, or `female`, a socket
        drawn open; the ring keeps its centre clear for the contact's number.
      rim: the face's outer diameter in mm, drawn as a circle; none by default.
      key: the direction of the face's key from its centre, `(x, y)` with y
        up, drawn as a notch in the rim; none by default.
      contact: a contact's drawn radius in mm.
      region: a contact's clickable radius in mm.
      prefix: what each contact's port is called before its designation,
        `face.`; a region's id is that port.

    Examples:

    ```python
    art = circular_contacts([("1", 1.77, 1.77), ("2", -1.77, 1.77)], (7, 7), "male", rim = 12,
        key = (0, 1), prefix = "face.")
    ```
    """
    if gender not in ["male", "female"]:
        fail("a circular face is male or female; got %r" % (gender,))
    if type(contacts) != "list" or not contacts:
        fail("a circular face needs its contacts, (designation, x, y)")
    cx, cy = centre[0], centre[1]
    draw = []
    if rim != None:
        draw.append({"d": _circle(cx, cy, rim / 2.0), "fill": "surface"})
    if key != None:
        # The key sits on the rim, a tenth of its diameter deep.
        depth = rim / 10.0 if rim != None else contact * 2.4
        reach = (rim / 2.0 if rim != None else _sqrt(max([x * x + y * y for _, x, y in contacts])) + 2 * contact) - depth / 2
        kx, ky = cx + key[0] * reach, cy - key[1] * reach
        draw.append({"d": _rect(kx - depth / 2, ky - depth / 2, depth, depth), "fill": "ink"})
    if gender == "male":
        # The hole is wound against the ring, so the fill leaves it open.
        hole = contact * 0.7
        draw.append({"d": " ".join([_circle(cx + x, cy - y, contact) + " " + _hole(cx + x, cy - y, hole)
                                    for _, x, y in contacts]), "fill": "ink"})
    else:
        draw.append(" ".join([_circle(cx + x, cy - y, contact) for _, x, y in contacts]))
    regions = {prefix + c: {"port": prefix + c, "label": c, "circle": (cx + x, cy - y, region)}
               for c, x, y in contacts}
    return {"draw": draw, "regions": regions}

def circular_face(name, contacts, gender, rim, key = None, prefix = "face.",
                  contact = 0.5, region = 1.0, source = None, doc = None):
    """The mating face of one circular connector, M12 or 7/8" and their
    like: the rim, the key and every contact where its standard or its maker
    puts it, a pin drawn filled and a socket open. It is named Mating face:
    its size, coding and pin count are what the part is, not which face.

    Args:
      name: the view's id, `library.name`.
      contacts: each contact as `(designation, x, y)` in mm from the centre,
        x across and y up, looking at this face.
      gender: `male` or `female`.
      rim: the face's outer diameter in mm.
      key: the key's direction from the centre, `(x, y)` with y up.
      prefix: what each contact's port is called before its designation.
      contact: a contact's drawn radius in mm.
      region: a contact's clickable radius in mm.
      source: where the positions came from.
      doc: what the view shows.

    Examples:

    ```python
    face = circular_face("m12.a4.male", [("1", 1.77, 1.77), ("2", -1.77, 1.77),
        ("3", -1.77, -1.77), ("4", 1.77, -1.77)], "male", 12, key = (0, 1), source = "IEC 61076-2-101")
    ```
    """
    art = circular_contacts(contacts, (rim / 2.0, rim / 2.0), gender, rim = rim, key = key,
                            contact = contact, region = region, prefix = prefix)
    return representation(name, kind = "mating-face",
        label = "Mating face", units = "mm", size = (rim, rim),
        draw = art["draw"], regions = art["regions"],
        landmarks = {"key": {"label": "Key", "at": (rim / 2.0 + key[0] * (rim / 2.0 - contact * 1.2),
                                                    rim / 2.0 - key[1] * (rim / 2.0 - contact * 1.2))}}
                    if key != None else {},
        source = source or "positions as stated; rim at the stated diameter",
        **({"doc": doc} if doc != None else {})
    )
