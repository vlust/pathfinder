"""Generic helpers for authoring an assembly's physical layout.

A layout says where hardware sits, where the bundle divides, and which run of
harness carries what. It is a drawing of the harness, not a measurement of it:
placement coordinates order the sheet and nothing reads a length back out of
them. A route's real dimension is stated on the section that has it, and stays
a separate quantity from the cut length of any cable inside it.

A branch point is mechanical. The conductors leaving it are the conductors
that arrived, and none of them is joined to another; a conductor that actually
divides is a splice, which is a component with ports of its own.
"""

def place(at, rotation = 0, label = None):
    """Where one component sits on the sheet, and which way round it faces.

    `at` is a drawing coordinate. Rotating a drawing never renames a contact.
    """
    if type(at) not in ["list", "tuple"] or len(at) != 2:
        fail("a placement needs an (x, y) point")
    if type(rotation) not in ["int", "float"] or rotation < 0 or rotation >= 360:
        fail("a placement rotation is 0 up to 360 degrees")
    return {"at": at, "rotation": rotation} | ({"label": label} if label != None else {})

def branch(at, label = None):
    """A point where the bundle divides, drawn at `at`.

    This is a breakout, not a splice: it splits the harness, never a conductor.
    """
    if type(at) not in ["list", "tuple"] or len(at) != 2:
        fail("a branch point needs an (x, y) point")
    return {"at": at} | ({"label": label} if label != None else {})

def section(a, b, length = None, carries = [], label = None):
    """One run of bundled harness between two route points.

    `a` and `b` name a branch point or a placed component. `carries` names the
    cable and wire instances inside this run; their conductors come from those
    instances, so a route never invents a conductor of its own. `length` is the
    authored dimension of the run, and is absent when nobody has measured it —
    which the checks report rather than deriving a number from the drawing.
    """
    if type(a) != "string" or type(b) != "string" or not a.strip() or not b.strip():
        fail("a route section runs between two named route points")
    if a == b:
        fail("a route section starts and ends at " + a)
    if type(carries) != "list" or not all([type(name) == "string" and name.strip() for name in carries]):
        fail("carries must be a list of instance names")
    if length != None and (not hasattr(length, "unit") or length.unit != "mm" or length.value <= 0):
        fail("a route section length must be a positive mm value")
    return {"a": a, "b": b, "carries": carries} | \
           ({"length": length} if length != None else {}) | \
           ({"label": label} if label != None else {})
