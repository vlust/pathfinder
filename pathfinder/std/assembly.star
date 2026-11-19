"""What a module says about itself: the assembly it is built as, how a viewer
names and draws it, and the constraints it states.

Each of these is an aspect of the module being evaluated. The kernel stores
an aspect under its name and reads none of it; the crate that owns one does.
"""
load("@pf/drawing.star", "symbol_uses")

def _assembly(kind, attrs):
    # A wiring policy is the assembly's, and every assembly inside it that
    # states none of its own follows it; it is an aspect of its own.
    attrs = dict(attrs)
    wiring = attrs.pop("wiring", None)
    if wiring != None:
        if type(wiring) != "dict" or wiring.get("pf") != "wiring-policy":
            fail("wiring takes a WiringPolicy(...)")
        aspect("wiring", {key: value for key, value in wiring.items() if key != "pf"})
    # So is how it is laid out where its sheet does not say: layout.star.
    layout = attrs.pop("layout", None)
    if layout != None:
        if type(layout) != "dict" or layout.get("pf") != "layout-policy":
            fail("layout takes a LayoutPolicy(...)")
        aspect("layout", {key: value for key, value in layout.items() if key != "pf" and value != None})
    aspect("assembly", {"kind": kind} | attrs)

def Board(**attrs):
    """This module is built as one printed circuit board.

    That is its `assembly` aspect: the kind decides which crate builds it and
    where its parts are counted. No crate lays out a board yet.

    Args:
      **attrs: what the module's own sheet says about the unit, such as its
        `name`; `wiring = WiringPolicy(...)` and `layout = LayoutPolicy(...)`
        are the policies the assembly and every assembly inside it that states
        none of its own follow.

    Examples:

    ```python
    Board(name = "PCB-1")
    ```
    """
    _assembly("board", attrs)

def Cabinet(**attrs):
    """This module is built as one cabinet or enclosure.

    `pf-cabinet` lays it out: from the `Panel` its sheet states, or from a
    measured `.layout.json` beside the sheet.

    Args:
      **attrs: what the module's own sheet says about the unit, such as its
        `name`; `wiring = WiringPolicy(...)` and `layout = LayoutPolicy(...)`
        are the policies the assembly and every assembly inside it that states
        none of its own follow.

    Examples:

    ```python
    Cabinet(name = "CAB-1", wiring = ControlWiring, layout = ControlLayout)
    ```
    """
    _assembly("cabinet", attrs)

def Harness(**attrs):
    """This module is built as one harness.

    `pf-harness` routes it on the `.formboard.json` beside its sheet.

    Args:
      **attrs: what the module's own sheet says about the unit, such as its
        `name`; `wiring = WiringPolicy(...)` and `layout = LayoutPolicy(...)`
        are the policies the assembly and every assembly inside it that states
        none of its own follow.

    Examples:

    ```python
    Harness(name = "W-FIELD-1")
    ```
    """
    _assembly("harness", attrs)

def Skid(**attrs):
    """This module is built as one skid or stand. No crate builds a skid yet.

    Args:
      **attrs: what the module's own sheet says about the unit, such as its
        `name`; `wiring = WiringPolicy(...)` and `layout = LayoutPolicy(...)`
        are the policies the assembly and every assembly inside it that states
        none of its own follow.

    Examples:

    ```python
    Skid(name = "FRAME-1")
    ```
    """
    _assembly("skid", attrs)

def System(**attrs):
    """This module is the top level: the assemblies and the field parts, and
    what joins them to each other.

    It is built as nothing in one piece, so no assembly crate takes it.

    Args:
      **attrs: what the module's own sheet says about the unit, such as its
        `name`; `wiring = WiringPolicy(...)` and `layout = LayoutPolicy(...)`
        are the policies the assembly and every assembly inside it that states
        none of its own follow.

    Examples:

    ```python
    System(name = "STAND-1")
    ```
    """
    _assembly("system", attrs)

_LENSES = ["overview", "electrical", "fluidic"]

def Presentation(kind = None, purpose = None, lens = None, draw = None, symbol = None):
    """How a viewer names and draws this module. It creates no ports, nets or
    parts; it is the module's `presentation` aspect, and a component type's
    `purpose` sets the same aspect on each instance.

    Args:
      kind: what the module is called, as a reader would name it.
      purpose: what this one is for; it may be computed from config.
      lens: the drawing it opens on: `overview`, `electrical` or `fluidic`.
      draw: how a parent draws it: `box`, closed, which is what a module is
        unless it says otherwise; `frame`, open, its children standing on the
        parent's sheet inside a frame, for a module that is not an assembly;
        or `connection`. A set of crimped lead ends stays a place with
        `draw = "box"`.
      symbol: the symbol the module is drawn as, its anchors on its io.

    Examples:

    ```python
    Presentation(kind = "terminal strip", purpose = "field landing", lens = "electrical")
    ```
    """
    stated = {}
    for key, value in [("kind", kind), ("purpose", purpose), ("lens", lens), ("draw", draw)]:
        if value != None:
            if type(value) != "string" or not value.strip():
                fail("Presentation %s must not be empty" % key)
            stated[key] = value.strip()
    if "draw" in stated and stated["draw"] not in ["box", "frame", "connection"]:
        fail("unknown Presentation draw %r; expected box, frame or connection" % draw)
    if "lens" in stated and stated["lens"] not in _LENSES:
        fail("unknown Presentation lens %r; expected %s" % (lens, ", ".join(_LENSES)))
    if symbol != None:
        # A module's ports are its io, which the drawing resolves; an
        # anchor that reaches nothing falls back to a labelled box.
        stated["symbol"] = symbol_uses(symbol)
    if not stated:
        fail("Presentation needs kind, purpose, lens, draw, or symbol")
    aspect("presentation", stated)

_SUBJECTS = ["component", "module_instance", "port", "net", "conductor", "cable"]

def require(check, at, **params):
    """State a requirement on this module: a named check, what it is about,
    and its parameters.

    The crate that owns the subject verifies it: `pf-checks` for `connected`,
    `isolated` and `max-length`, `pf-cabinet` for a cabinet's `panel`. A check
    nobody verifies is reported insufficient rather than passed.

    Args:
      check: the check's name.
      at: what it is about: components, modules, ports, port groups, nets,
        conductors or cables, or a list of them.
      **params: the check's parameters, such as `limit = mm(500)`.

    Examples:

    ```python
    require("isolated", at = [supply.p, supply.n])
    require("max-length", at = [w1], limit = mm(500))
    ```
    """
    if type(check) != "string" or not check.strip():
        fail("require needs a check name")
    subjects = []
    pending = [at]
    for _ in range(10000):
        if not pending:
            break
        item = pending.pop(0)
        if type(item) == "list":
            pending = item + pending
        elif type(item) == "port_group":
            subjects.extend([item[key] for key in dir(item)])
        elif type(item) in _SUBJECTS:
            subjects.append(item)
        else:
            fail("require at= takes components, modules, ports, port groups, nets, conductors or cables; got " + type(item))
    if not subjects:
        fail("require needs at least one subject")
    aspect("requirements", {"check": check.strip(), "at": subjects} |
           ({"params": params} if params else {}), append = True)

def Part(**fields):
    """Purchased-part identity, as data: the `part` aspect of a component.

    Only an instance with a part is counted on a bill of materials, once, and
    the whole record is the grouping key. A part states its dimensions as the
    datasheet gives them: `width` along a rail, `height` on the panel, `depth`
    off it.

    Args:
      **fields: the part's identity and data: `kind`, `manufacturer`, `mpn`,
        `designation`, dimensions.

    Examples:

    ```python
    Part(kind = "terminal", manufacturer = "Phoenix Port", mpn = "3209510", width = mm(5.2))
    ```
    """
    return fields
