"""Drawn geometry as data: schematic symbols and physical views.

Geometry is presentation only. It never implies continuity, flow or
behaviour, and the kernel stores it unread inside a `presentation` aspect or
a type record; the viewer is what reads path data, and what refuses any that
is not path commands and numbers. What is checked here is what an author can
get wrong in a sheet: a size, a fill, an anchor outside its own drawing.
"""
load("@pf/text.star", "clean")

"""The lenses a part or a module may have a symbol for: `default`, then
`overview`, `electrical`, `fluidic` and `network`.
"""
VIEWS = ["default", "overview", "electrical", "fluidic", "network"]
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

def _colour(value):
    return type(value) == "string" and len(value) == 7 and value[0] == "#" and all([c in "0123456789abcdef" for c in value[1:].elems()])

def _strokes(draw, limit):
    if type(draw) != "list" or not draw or len(draw) > limit:
        fail("draw needs 1 to %d paths" % limit)
    strokes = []
    for path in draw:
        if type(path) == "string":
            strokes.append({"d": path})
        elif type(path) == "dict" and type(path.get("d")) == "string" and all([key in ["d", "fill"] for key in path]):
            fill = path.get("fill", "none")
            if fill not in _FILLS and not _colour(fill):
                fail("unknown fill %r; expected none, surface, ink, or a colour #rrggbb" % fill)
            strokes.append({"d": path["d"]} | ({"fill": fill} if fill != "none" else {}))
        else:
            fail("draw takes path strings or {\"d\": ..., \"fill\": ...} dictionaries")
    return strokes

_TEXT_KEYS = ["text", "at", "size", "align", "valign", "angle", "kind", "bars"]

def _words(text, width, height):
    """The words a symbol carries, checked: a string at a point inside the
    drawing, a size, and how it stands there."""
    if text == None:
        return []
    if type(text) != "list" or len(text) > 256:
        fail("text must be a list of at most 256 words")
    words = []
    for one in text:
        if type(one) != "dict" or any([key not in _TEXT_KEYS for key in one]):
            fail("each text is a dictionary of " + ", ".join(_TEXT_KEYS))
        said = one.get("text")
        if type(said) != "string" or not said or len(said) > 64:
            fail("a text's text is 1 to 64 characters")
        x, y = _point(one.get("at"), "text " + said)
        if x < 0 or y < 0 or x > width or y > height:
            fail("text %s lies outside the symbol's own %s by %s area" % (said, width, height))
        size = one.get("size", 10)
        if not _number(size) or size <= 0 or size > 100:
            fail("text %s: size is a number from 0 to 100" % said)
        word = {"text": said, "at": [x, y], "size": size,
                "align": one.get("align", "middle"), "valign": one.get("valign", "middle"),
                "angle": one.get("angle", 0), "kind": one.get("kind", "text")}
        if word["align"] not in ["start", "middle", "end"] or word["valign"] not in ["top", "middle", "bottom"]:
            fail("text %s: align is start, middle or end and valign top, middle or bottom" % said)
        if word["angle"] not in [0, 90] or word["kind"] not in ["name", "number", "text"]:
            fail("text %s: angle is 0 or 90, and kind name, number or text" % said)
        bars = one.get("bars", [])
        if type(bars) != "list" or not all([type(b) in ["list", "tuple"] and len(b) == 2 and
                                            type(b[0]) == "int" and type(b[1]) == "int" and 0 <= b[0] and b[0] <= b[1] and b[1] <= len(said)
                                            for b in bars]):
            fail("text %s: bars are ranges of its characters, [from, to]" % said)
        if bars:
            word["bars"] = [[b[0], b[1]] for b in bars]
        words.append(word)
    return words

def symbol(name, size, draw, anchors, doc = None, cables = None, text = None, labels = True, kicad = None):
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

    Args:
      name: the symbol's id, `library.name`.
      size: its `(width, height)` in its own units.
      draw: path data strings, or `{"d": ..., "fill": "none" | "surface" | "ink"}`,
        at most 256; a fill may be a colour of its own, `#rrggbb`, such as
        an LED's light.
      anchors: anchor name to `(x, y)` on the border, at most 256.
      doc: what it depicts.
      cables: cable anchor name to `(x, y)` on the border, at most 8.
      text: words the drawing carries, at most 256, each
        `{"text": ..., "at": (x, y), "size": ..., "align": "start" | "middle" | "end",
        "valign": "top" | "middle" | "bottom", "angle": 0 | 90}`, with `kind`
        `name`, `number` or `text`, and `bars`, the character ranges drawn
        with a bar over them: a pin's name and number where the drawing
        places them.
      labels: whether a viewer writes each anchor's port beside it; a
        drawing that names its own pins, or whose shape says which is
        which, does not want it.
      kicad: the KiCad symbol it was read from, `{"file": ..., "name": ...}`,
        which `pf zen` gives the part on the board; `KicadSymbol` of
        `@pf/board.star` states it.

    Examples:

    ```python
    Valve = symbol("pf.valve", size = (40, 20), draw = ["M 0 0 L 40 20 L 40 0 L 0 20 Z"],
        anchors = {"a": (0, 10), "b": (40, 10)})
    ```
    """
    _name(name, "symbol")
    width, height = _size(size, "symbol")
    if type(anchors) != "dict" or len(anchors) > 256:
        fail("anchors must be a dictionary of at most 256 points")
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
    definition = {"id": name, "width": width, "height": height,
                  "draw": _strokes(draw, 256), "anchors": points}
    if landings:
        definition["cables"] = landings
    words = _words(text, width, height)
    if words:
        definition["text"] = words
    if labels not in [True, False]:
        fail("labels is True or False")
    if not labels:
        definition["labels"] = False
    if kicad != None:
        if type(kicad) != "dict" or type(kicad.get("file")) != "string" or type(kicad.get("name")) != "string":
            fail("kicad is the file and the symbol a drawing was read from, {\"file\": ..., \"name\": ...}")
        definition["kicad"] = {"file": kicad["file"], "name": kicad["name"]}
    said = clean(doc)
    if doc != None and said == None:
        fail("symbol doc must not be empty")
    if said != None:
        definition["doc"] = said

    def use(**bound):
        for anchor, port in bound.items():
            if anchor not in points:
                fail("%s has no anchor %r; it declares %s" % (name, anchor, ", ".join(sorted(points))))
            if type(port) != "string":
                fail("anchor %r must be bound to a port name" % anchor)
        return {"name": name, "anchors": bound, "definition": definition}

    return use

def symbol_by(attribute, choices):
    """A part drawn after one of its values: a rectifier is a diode, and a
    Schottky diode where its technology is `SCHOTTKY`. A type takes it as
    its `symbol`, and each instance is drawn as the choice its value is.

    Args:
      attribute: the type's attribute whose value chooses, a choice.
      choices: `(value, symbol)` pairs; the first is drawn where the
        instance has no value for the attribute.

    Examples:

    ```python
    symbol = symbol_by("technology", [(PN, Diode), (SCHOTTKY, SchottkyDiode)])
    ```
    """
    if type(attribute) != "string" or not attribute:
        fail("symbol_by takes the attribute that chooses, by its name")
    if type(choices) != "list" or not choices or not all([type(c) == "tuple" and len(c) == 2 for c in choices]):
        fail("symbol_by takes (value, symbol) pairs")
    return {"pf": "symbol-by", "attribute": attribute, "choices": [(value, symbol_uses(drawn)) for value, drawn in choices]}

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
