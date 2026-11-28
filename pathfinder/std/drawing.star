"""Drawn geometry as data: schematic symbols and physical views.

Geometry is presentation only. It never implies continuity, flow or
behaviour, and the kernel stores it unread inside a `presentation` aspect or
a type record; the viewer is what reads path data, and what refuses any that
is not path commands and numbers. What is checked here is what an author can
get wrong in a sheet: a size, a fill, an anchor outside its own drawing.
"""
load("@pf/text.star", "clean")

"""The lenses a part or a module may have a symbol for: `default`, then
`overview` and one per domain of `domains.json`: `electrical`, `fluidic`
and `mechanical`.
"""
VIEWS = ["default", "overview", "electrical", "fluidic", "mechanical"]
_FILLS = ["none", "surface", "ink"]
_KINDS = {"schematic": "Schematic", "mating-face": "Mating face",
          "wire-entry": "Wire entry", "footprint": "Footprint"}
_NAME = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.-_"

def _number(value):
    return type(value) in ["int", "float"]

def _point(value, label):
    if type(value) not in ["list", "tuple"] or len(value) != 2 or not _number(value[0]) or not _number(value[1]):
        fail(label + " must be two numbers")
    return [value[0], value[1]]

def _name(name, what):
    if type(name) != "string" or not name or len(name) > 64 or not all([c in _NAME for c in name.elems()]):
        fail(what + " name must be 1 to 64 characters of letters, digits, '.', '-', or '_'")

def _size(size, what, unit = ""):
    width, height = _point(size, what + " size")
    for label, value in [("width", width), ("height", height)]:
        if value <= 0 or value > 2000:
            fail("%s %s must be 0 to 2000%s" % (what, label, unit))
    return width, height

def _strokes(draw, limit, parts = False):
    if type(draw) != "list" or not draw or len(draw) > limit:
        fail("draw needs 1 to %d paths" % limit)
    keys = ["d", "fill", "part"] if parts else ["d", "fill"]
    strokes = []
    for path in draw:
        if type(path) == "string":
            strokes.append({"d": path})
        elif type(path) == "dict" and type(path.get("d")) == "string" and all([key in keys for key in path]):
            fill = path.get("fill", "none")
            if fill not in _FILLS:
                fail("unknown fill %r; expected none, surface, or ink" % fill)
            stroke = {"d": path["d"]} | ({"fill": fill} if fill != "none" else {})
            if "part" in path:
                _name(path["part"], "part")
                stroke["part"] = path["part"]
            strokes.append(stroke)
        else:
            fail("draw takes path strings or {\"d\": ..., \"fill\": ...%s} dictionaries" % (", \"part\": ..." if parts else ""))
    return strokes

"""What a symbol may show of a running plant, by role: the roles a
simulation's screen fills (`pf-sim`'s `view.json`), and what each needs of
the drawing. A role is shown on a named part, at a point, or both."""
SHOWS = {
    "position": "a valve's travel, 0 shut to 1 open: its part painted open, shut or moving, the word at its point",
    "command": "what a drive is commanded: its part painted energised while it is",
    "on": "a lamp or a load: its part lit while it is on",
    "level": "a vessel's level, 0 to 1: a fill rising inside its part, in the rectangle `fill`",
    "pressure": "a pressure, written at its point",
    "temperature": "a temperature, written at its point",
    "reading": "the signal an instrument reports, with its unit, written at its point",
    "spool": "a directional valve's spool, -1 to 1: its part shifted `travel` along x at full travel, the next envelope under the ports, its value at its point",
    "stroke": "a cylinder's stroke over its full stroke: its part moved `travel` along x fully out, the part `stretch` names kept joined to it from its far end, the length at its point",
    "speed": "a rotating machine's speed: its part painted running while it turns, the speed written at its point",
    "flow": "a valve's flow: its part painted passing while it passes, the flow written at its point",
    "alarm": "a switch that reports a fault, a clogged element: its part painted in alarm while it is",
    "frequency": "a drive's output frequency, written at its point",
    "angle": "an angle, a joint's or a sensor's, written at its point",
    "force": "a force, written at its point",
}
_ANCHORS = ["start", "middle", "end"]

def _shows(shows, parts, width, height):
    if type(shows) != "dict" or len(shows) > len(SHOWS):
        fail("shows must be a dictionary of role to where it is shown")
    out = {}
    for role, spec in shows.items():
        if role not in SHOWS:
            fail("unknown role %r; a symbol shows %s" % (role, ", ".join(sorted(SHOWS))))
        if type(spec) != "dict" or not spec or any([key not in ["part", "at", "anchor", "fill", "travel", "stretch"] for key in spec]):
            fail("shows[%r] is a dictionary of part, at, anchor, fill, travel and stretch" % role)
        one = {}
        if "part" in spec:
            if spec["part"] not in parts:
                fail("shows[%r] names part %r, which no path of the drawing is; its parts are %s" %
                     (role, spec["part"], ", ".join(sorted(parts)) or "none"))
            one["part"] = spec["part"]
        if "at" in spec:
            x, y = _point(spec["at"], "shows[%r] at" % role)
            if x < 0 or y < 0 or x > width or y > height:
                fail("shows[%r] at lies outside the symbol's own %s by %s area" % (role, width, height))
            one["at"] = [x, y]
            anchor = spec.get("anchor", "middle")
            if anchor not in _ANCHORS:
                fail("shows[%r] anchor must be start, middle or end" % role)
            one["anchor"] = anchor
        elif "anchor" in spec:
            fail("shows[%r] has an anchor and no point" % role)
        if "fill" in spec:
            if role != "level" or "part" not in spec:
                fail("only a level has a fill, inside the part it names")
            box = spec["fill"]
            if type(box) not in ["list", "tuple"] or len(box) != 4 or not all([_number(v) for v in box]):
                fail("shows[%r] fill is (x, y, width, height)" % role)
            x, y, w, h = box
            if w <= 0 or h <= 0 or x < 0 or y < 0 or x + w > width or y + h > height:
                fail("shows[%r] fill must be a positive rectangle inside the symbol" % role)
            one["fill"] = [x, y, w, h]
        elif role == "level":
            fail("a level needs a fill rectangle to rise in")
        if "travel" in spec:
            if role not in ["spool", "stroke"] or "part" not in spec:
                fail("only a spool or a stroke has a travel, for the part it moves")
            if not _number(spec["travel"]) or spec["travel"] == 0 or abs(spec["travel"]) > width:
                fail("shows[%r] travel is a distance along x, not zero, within the symbol's width" % role)
            one["travel"] = spec["travel"]
        elif role in ["spool", "stroke"]:
            fail("a %s needs the travel its part moves" % role)
        if "stretch" in spec:
            if role != "stroke":
                fail("only a stroke stretches a part")
            if spec["stretch"] not in parts:
                fail("shows[%r] stretches part %r, which no path of the drawing is" % (role, spec["stretch"]))
            one["stretch"] = spec["stretch"]
        if role in ["position", "command", "on", "alarm", "spool", "stroke"] and "part" not in one:
            fail("shows[%r] needs the part it paints" % role)
        if role in ["speed", "flow"] and "part" not in one and "at" not in one:
            fail("shows[%r] needs the part it paints or the point it is written at" % role)
        if role in ["pressure", "temperature", "reading", "frequency", "angle", "force"] and "at" not in one:
            fail("shows[%r] needs the point it is written at" % role)
        out[role] = one
    return out

def symbol(name, size, draw, anchors, doc = None, cables = None, shows = None):
    """Define a drawn symbol for a schematic.

    Paths are path data in the symbol's own coordinate space, and an anchor
    says where a connection reaches the drawing, on its border. A cable
    anchor says where a cable lands on the drawing, on its border too: one
    per electrical face of the part it draws, such as a valve's coil plug or
    a transmitter's connector. The interconnect drawing ends a cable there,
    and on the symbol's outline where it states none. The result is
    used by calling it, which is also where anchors are bound to ports:
    `Valve()` reaches the ports that carry its anchors' own names, and
    `Valve(a = "inlet")` says anchor `a` reaches port `inlet`. Where a symbol is
    wanted, the definition itself stands for `Valve()`.

    A path may name the part of the drawing it is, `{"d": ..., "part":
    "body"}`, and `shows` says where a running plant's state is drawn on it,
    by the roles in `SHOWS`: a valve's position on its body, a vessel's level
    as a fill inside its outline, a reading at a point. A drawing says
    nothing of state; a screen that has one paints it there, and a page
    with none draws the symbol as it is.

    Args:
      name: the symbol's id, `library.name`.
      size: its `(width, height)` in its own units.
      draw: path data strings, or `{"d": ..., "fill": "none" | "surface" | "ink"}`,
        at most 64.
      anchors: anchor name to `(x, y)` on the border, at most 64.
      doc: what it depicts.
      cables: cable anchor name to `(x, y)` on the border, at most 8.
      shows: role to `{"part": ..., "at": (x, y), "anchor": "start" | "middle" | "end",
        "fill": (x, y, width, height)}`, what each role needs as `SHOWS` says.

    Examples:

    ```python
    Valve = symbol("pf.valve", size = (40, 20),
        draw = [{"d": "M 0 0 L 40 20 L 40 0 L 0 20 Z", "part": "body"}],
        anchors = {"a": (0, 10), "b": (40, 10)},
        shows = {"position": {"part": "body", "at": (20, 20)}})
    ```
    """
    _name(name, "symbol")
    width, height = _size(size, "symbol")
    if type(anchors) != "dict" or len(anchors) > 64:
        fail("anchors must be a dictionary of at most 64 points")
    points = {}
    for anchor, at in anchors.items():
        if type(anchor) != "string" or not anchor:
            fail("symbol anchor names must not be empty")
        x, y = _point(at, "anchor " + anchor)
        if x < 0 or y < 0 or x > width or y > height:
            fail("anchor %s lies outside the symbol's own %s by %s area" % (anchor, width, height))
        points[anchor] = [x, y]
    if cables != None and (type(cables) != "dict" or len(cables) > 8):
        fail("cables must be a dictionary of at most 8 points")
    landings = {}
    for anchor, at in (cables or {}).items():
        if type(anchor) != "string" or not anchor:
            fail("cable anchor names must not be empty")
        x, y = _point(at, "cable anchor " + anchor)
        if x not in [0, width] and y not in [0, height]:
            fail("cable anchor %s must lie on the symbol's border" % anchor)
        if x < 0 or y < 0 or x > width or y > height:
            fail("cable anchor %s lies outside the symbol's own %s by %s area" % (anchor, width, height))
        landings[anchor] = [x, y]
    strokes = _strokes(draw, 64, parts = True)
    definition = {"id": name, "width": width, "height": height,
                  "draw": strokes, "anchors": points}
    if landings:
        definition["cables"] = landings
    if shows != None:
        definition["shows"] = _shows(shows, [s["part"] for s in strokes if "part" in s], width, height)
    text = clean(doc)
    if doc != None and text == None:
        fail("symbol doc must not be empty")
    if text != None:
        definition["doc"] = text

    def use(**bound):
        for anchor, port in bound.items():
            if anchor not in points:
                fail("%s has no anchor %r; it declares %s" % (name, anchor, ", ".join(sorted(points))))
            if type(port) != "string":
                fail("anchor %r must be bound to a port name" % anchor)
        return {"name": name, "anchors": bound, "definition": definition}

    return use

def symbol_uses(value, ports = None):
    """How a part or a module is drawn: one symbol, or one per lens.

    Returns each view's use. With `ports`, a bound anchor has to reach one
    of them, so a mistyped port is an error in the sheet and not a silent
    fallback in the viewer.

    Args:
      value: a symbol, a bound symbol `Valve(a = "inlet")`, or a dict of lens
        (`default`, `overview`, `electrical`, `fluidic`) to one.
      ports: the ports an anchor may name.

    Examples:

    ```python
    uses = symbol_uses({"fluidic": Valve, "electrical": Coil})
    ```
    """
    def one(item):
        used = item() if type(item) == "function" else item
        if type(used) != "dict" or "definition" not in used:
            fail("symbol must be a symbol() value, or a dictionary of them")
        if ports != None:
            for anchor, port in used["anchors"].items():
                if port not in ports:
                    fail("%s binds anchor %s to %r, which is not one of this component's ports" % (used["name"], anchor, port))
        return used

    if type(value) != "dict" or "definition" in value:
        return {"default": one(value)}
    if not value:
        fail("symbol needs at least one drawing")
    for view in value:
        if view not in VIEWS:
            fail("unknown symbol view %r; expected %s" % (view, ", ".join(VIEWS)))
    return {view: one(item) for view, item in value.items()}

def representation(name, kind, size, draw, label = None, units = "mm",
                   regions = {}, landmarks = {}, source = None, doc = None):
    """Define a physical view of a component type: what one face of the real
    part looks like, in mm, with a clickable area per port.

    Geometry is presentation; the port names are the identity. A face drawn
    to the body's own proportions is drawn in place on a measured panel.

    Args:
      name: the view's id, `library.name`.
      kind: `schematic`, `mating-face`, `wire-entry` or `footprint`.
      size: `(width, height)` in mm.
      draw: path data strings or `{"d": ..., "fill": ...}` records.
      label: the view's title, 1 to 64 characters; the kind's name by default.
      units: `mm`, the only unit.
      regions: region id to `{"circle": (cx, cy, r)}` or `{"rect": (x, y, w, h)}`,
        with the `port` it is (its id by default) and a `label`.
      landmarks: id to `{"label": ..., "at": (x, y)}`, a mark that is no port.
      source: where the geometry came from: a drawing, or "illustrative".
      doc: what the view shows.

    Examples:

    ```python
    face = representation("demo.face", kind = "mating-face", size = (12, 8),
        draw = ["M 0 0 L 12 0 L 12 8 L 0 8 Z"], regions = {"1": {"circle": (3, 4, 1)}},
        source = "Illustrative")
    ```
    """
    _name(name, "representation")
    if kind not in _KINDS:
        fail("unknown view kind %r; expected %s" % (kind, ", ".join(_KINDS)))
    label = label if label != None else _KINDS[kind]
    if type(label) != "string" or not label.strip() or len(label) > 64:
        fail("a view needs a label of 1 to 64 characters")
    # A drawing with no stated unit cannot be measured against a port
    # specified in one, so the unit is required rather than guessed.
    if units != "mm":
        fail("unsupported view units %r; only \"mm\" is supported" % units)
    width, height = _size(size, "view", " mm")

    def inside(x, y):
        return x >= 0 and y >= 0 and x <= width and y <= height

    if type(regions) != "dict" or len(regions) > 256:
        fail("regions must be a dictionary of at most 256 entries keyed by region ID")
    declared = []
    for id, spec in regions.items():
        if type(spec) != "dict":
            fail("region %s must be a dictionary" % id)
        for key in spec:
            if key not in ["port", "label", "circle", "rect"]:
                fail("region %s: undeclared field %r" % (id, key))
        # A region's port defaults to its own ID, so the common case of one
        # area per port needs saying only once.
        port = spec.get("port", id)
        if type(port) != "string" or not port or not id:
            fail("region %s: a port region needs an ID and a port" % id)
        region = {"id": id, "port": port}
        circle, rect = spec.get("circle"), spec.get("rect")
        if (circle == None) == (rect == None):
            fail("region %s needs exactly one of circle or rect" % id)
        fits = False
        if circle != None:
            if type(circle) not in ["list", "tuple"] or len(circle) != 3 or not all([_number(v) for v in circle]):
                fail("region %s: circle is (cx, cy, r)" % id)
            cx, cy, r = circle
            fits = r > 0 and inside(cx - r, cy - r) and inside(cx + r, cy + r)
            region = region | {"shape": "circle", "cx": cx, "cy": cy, "r": r}
        else:
            if type(rect) not in ["list", "tuple"] or len(rect) != 4 or not all([_number(v) for v in rect]):
                fail("region %s: rect is (x, y, width, height)" % id)
            x, y, w, h = rect
            fits = w > 0 and h > 0 and inside(x, y) and inside(x + w, y + h)
            region = region | {"shape": "rect", "x": x, "y": y, "width": w, "height": h}
        # A region reaching past the drawing is a region nobody can click.
        if not fits:
            fail("port region %s must be a positive shape inside the view's own %s by %s mm area" % (id, width, height))
        if "label" in spec:
            if type(spec["label"]) != "string":
                fail("region %s: label must be a string" % id)
            region["label"] = spec["label"]
        declared.append(region)
    if type(landmarks) != "dict" or len(landmarks) > 32:
        fail("landmarks must be a dictionary of at most 32 entries keyed by landmark ID")
    named = []
    for id, spec in landmarks.items():
        if type(spec) != "dict" or any([key not in ["label", "at"] for key in spec]):
            fail("landmark %s is a dictionary of label and at" % id)
        if type(spec.get("label")) != "string" or not spec["label"].strip() or not id:
            fail("landmark %s needs a label" % id)
        if "at" not in spec:
            fail("landmark %s needs a point" % id)
        x, y = _point(spec["at"], "landmark " + id)
        if not inside(x, y):
            fail("landmark %s lies outside the view" % id)
        named.append({"id": id, "label": spec["label"], "at": [x, y]})
    view = {"id": name, "kind": kind, "label": label, "units": units,
            "width": width, "height": height, "draw": _strokes(draw, 256)}
    if named:
        view["landmarks"] = named
    if declared:
        view["regions"] = declared
    if source != None:
        view["source"] = source
    text = clean(doc)
    if doc != None and text == None:
        fail("representation doc must not be empty")
    if text != None:
        view["doc"] = text
    return view
