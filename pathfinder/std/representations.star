"""Generic helpers for building physical views of a component.

A view is drawing geometry plus one clickable area per contact. Geometry can
be mirrored, scaled, or redrawn; the contact names never move, because they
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

def _circle(cx, cy, r):
    return "M %s %s A %s %s 0 1 0 %s %s A %s %s 0 1 0 %s %s" % (
        _n(cx - r), _n(cy), _n(r), _n(r), _n(cx + r), _n(cy),
        _n(r), _n(r), _n(cx - r), _n(cy))

def _rect(x, y, w, h):
    return "M %s %s L %s %s L %s %s L %s %s Z" % (
        _n(x), _n(y), _n(x + w), _n(y), _n(x + w), _n(y + h), _n(x), _n(y + h))

def contact_grid(contacts, columns, pitch = 4.2, margin = 3.2, radius = 1.5):
    """Cavity centres for a rectangular grid, filled left to right, top down.

    Returns (width, height, [(contact, x, y)]) in millimetres. Numbering order
    is the caller's claim about the part, not something the grid can know.
    """
    if type(contacts) != "list" or not contacts:
        fail("a contact grid needs a list of contact names")
    if type(columns) != "int" or columns < 1:
        fail("a contact grid needs at least one column")
    rows = (len(contacts) + columns - 1) // columns
    width = 2 * margin + (columns - 1) * pitch
    height = 2 * margin + (rows - 1) * pitch
    centres = [(contact, margin + (i % columns) * pitch, margin + (i // columns) * pitch)
               for i, contact in enumerate(contacts)]
    return (width, height, centres)

def terminal_face(name, contacts, size, columns = 2, label = "Connection level",
                  radius = None, source = None, doc = None, prefix = ""):
    """The one face of a terminal block: the points a wire lands on, as numbered.

    A terminal has no mating face to mirror, so this is drawn as it is read.
    `contacts` is in reading order — left to right, top to bottom — because how
    a part numbers its points is the part's claim, not the grid's. `size` is
    the part's own outline; where the points sit inside it is authored, and the
    view says so.
    """
    if type(contacts) != "list" or not contacts:
        fail("a terminal face needs a list of terminal point names")
    if type(columns) != "int" or columns < 1:
        fail("a terminal face needs at least one column")
    if type(size) not in ["list", "tuple"] or len(size) != 2:
        fail("a terminal face needs the part's (width, height) outline")
    width, height = size[0], size[1]
    rows = (len(contacts) + columns - 1) // columns
    r = radius if radius != None else min(width / columns, height / rows) * 0.3
    placed = [(point, width * (i % columns + 0.5) / columns, height * (i // columns + 0.5) / rows)
              for i, point in enumerate(contacts)]
    return representation(
        "%s.connection" % name, kind = "wire-entry", label = label, units = "mm",
        size = (width, height),
        draw = [{"d": _rect(0, 0, width, height), "fill": "surface"}] +
               [_circle(x, y, r) for _, x, y in placed],
        regions = {point: {"contact": prefix + point, "label": point, "circle": (x, y, r)}
                   for point, x, y in placed},
        landmarks = {"first": {"label": "Terminal point %s" % contacts[0],
                               "at": (placed[0][1], placed[0][2])}},
        source = source or "points spread evenly inside the stated outline; not a manufacturer drawing",
        **({"doc": doc} if doc != None else {})
    )

def connector_faces(name, contacts, columns, pitch = 4.2, margin = 3.2, radius = 1.5,
                    keyed = True, source = None, doc = None,
                    mating_port = "", wire_port = ""):
    """One grid drawn twice: as its mating face, and as its wire-entry face.

    The two views are mirrored about the vertical axis because they are
    opposite sides of one part. Cavity 1 remains cavity 1 in both; only the
    shape that means it moves. Return them in that order.

    Where one cavity's contact spans two ports — a mating end and a crimp end —
    `mating_port` and `wire_port` prefix the port each face reaches. The region
    keeps the cavity's own name, because that is what is printed on the part.
    """
    width, height, centres = contact_grid(contacts, columns, pitch, margin, radius)
    faces = []
    for kind, label, prefix in [("mating-face", "Mating face", mating_port),
                                ("wire-entry", "Wire entry", wire_port)]:
        mirrored = kind == "wire-entry"
        placed = [(contact, width - x if mirrored else x, y) for contact, x, y in centres]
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
            regions = {cavity: {"contact": prefix + cavity, "label": cavity,
                                "circle": (x, y, radius)} for cavity, x, y in placed},
            landmarks = ({"key": {"label": "Polarising key", "at": (width / 2, 0.6)}} if keyed else {}) |
                        {"first": {"label": "Cavity %s" % contacts[0],
                                   "at": (placed[0][1], placed[0][2])}},
            source = source or ("authored %s mm pitch layout; not a manufacturer drawing" % _n(pitch)),
            **({"doc": doc} if doc != None else {})
        ))
    return faces
