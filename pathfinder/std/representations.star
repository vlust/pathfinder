"""Generic helpers for building physical views of a component.

A view is drawing geometry plus one clickable area per contact. Geometry can
be mirrored, scaled, or redrawn; the contact names never move, because they
are the identity and the shapes are only where to click.

What these helpers generate is an authored layout in a stated pitch, not a
manufacturer drawing. A real product's own cavity layout takes precedence over
anything here, and a generated face says so in its `source`.
"""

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

def connector_faces(name, contacts, columns, pitch = 4.2, margin = 3.2, radius = 1.5,
                    keyed = True, source = None, doc = None):
    """One grid drawn twice: as its mating face, and as its wire-entry face.

    The two views are mirrored about the vertical axis because they are
    opposite sides of one part. Contact 1 remains contact 1 in both; only the
    shape that means it moves. Return them in that order.
    """
    width, height, centres = contact_grid(contacts, columns, pitch, margin, radius)
    faces = []
    for kind, label in [("mating-face", "Mating face"), ("wire-entry", "Wire entry")]:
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
            regions = {contact: {"circle": (x, y, radius)} for contact, x, y in placed},
            landmarks = ({"key": {"label": "Polarising key", "at": (width / 2, 0.6)}} if keyed else {}) |
                        {"first": {"label": "Contact %s" % contacts[0],
                                   "at": (placed[0][1], placed[0][2])}},
            source = source or ("authored %s mm pitch layout; not a manufacturer drawing" % _n(pitch)),
            **({"doc": doc} if doc != None else {})
        ))
    return faces
