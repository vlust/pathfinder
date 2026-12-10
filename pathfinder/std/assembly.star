"""What a module says about itself: the assembly it is built as, how a viewer
names and draws it, and the constraints it states.

Each of these is an aspect of the module being evaluated. The kernel stores
an aspect under its name and reads none of it; the crate that owns one does.
"""
load("@pf/drawing.star", "symbol_uses")
load("@pf/text.star", "clean")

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

def Board(layers = None):
    """This module is built as one printed circuit board.

    That is its `assembly` aspect, and `pf-board` builds it: `pf zen` writes
    the board as a Zener package beside the sheet, `<sheet>.pcb/`, and Diode's
    `pcb layout` makes the KiCad board in it, which a build reads back. Each
    part on the board states its footprint (`@pf/board.star`). The board's
    name in Zener and in KiCad is the sheet's file name; the sheet states
    only what `pcb` needs and cannot derive.

    Args:
      layers: how many copper layers it has, 2, 4, 6, 8 or 10: `pcb` takes
        its stackup and design rules from the count. `pf zen` asks for it;
        a sheet that is not laid out yet may leave it out.

    Examples:

    ```python
    Board(layers = 4)
    ```
    """
    layout_only("Board(...) says how the module is built")
    if layers != None and layers not in [2, 4, 6, 8, 10]:
        fail("a board has 2, 4, 6, 8 or 10 copper layers; got %r" % (layers,))
    _assembly("board", {"layers": layers} if layers != None else {})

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
    layout_only("Cabinet(...) says how the module is built")
    _assembly("cabinet", attrs)

def Rack(**attrs):
    """This module is built as one 19-inch rack.

    `pf-cabinet` lays it out from the `Elevation` its layout sheet states
    (`@pf/rack.star`): each unit at the unit of the posts it names, each
    panel's rails and each shelf's stacks, and its sides and door. A rail
    in a rack is a cabinet's rail, so its parts are placed, wired and
    tabled as in a cabinet.

    Args:
      **attrs: what the module's own sheet says about the unit, such as its
        `name`; `wiring = WiringPolicy(...)` and `layout = LayoutPolicy(...)`
        are the policies the assembly and every assembly inside it that states
        none of its own follow.

    Examples:

    ```python
    Rack(name = "RACK-1", wiring = ControlWiring, layout = RackLayout)
    ```
    """
    layout_only("Rack(...) says how the module is built")
    _assembly("rack", attrs)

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
    layout_only("Harness(...) says how the module is built")
    _assembly("harness", attrs)

def Strip(*parts, **attrs):
    """This module is built as one terminal strip: its blocks side by side
    on a rail, in this order.

    A cabinet's layout sheet places it whole, as one item of a row,
    `Row(x3)`, and `pf-cabinet` derives its width from its blocks' and
    closes it with its last block's end cover; the row's end brackets are
    the row's. Each block is named as a terminal of the strip on the plate
    and in the tables, `X3:1`. What of it the cabinet lands on is what its
    layout sheet exposes; what the sheet does not state, the cabinet's
    wiring policy derives.

    It returns its parts, so a strip whose every block is landed on from
    outside names them once: `expose(Strip(...))`.

    Args:
      *parts: its components, or strips inside it, from the left, or
        lists of them.
      **attrs: what the module's own sheet says about the unit, such as its
        `name`; `wiring = WiringPolicy(...)` is the policy it follows
        instead of its cabinet's.

    Examples:

    ```python
    expose(Strip(t1, t2, t3))
    ```

    Returns:
      Its parts, in its order.
    """
    layout_only("Strip(...) says how the module is built")
    found = []
    for part in parts:
        for one in (part if type(part) in ["list", "tuple"] else [part]):
            if type(one) not in ["component", "module_instance"]:
                fail("Strip takes this module's components and the strips inside it, from the left; got " + type(one))
            found.append(one)
    if not found:
        fail("a Strip needs at least one part")
    _assembly("strip", attrs | {"parts": found})
    return found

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
    layout_only("Skid(...) says how the module is built")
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
    layout_only("System(...) says how the module is built")
    _assembly("system", attrs)

"""The drawing a module opens on: its overview, its electrical schematic,
its fluidic one or its network. `Presentation(lens = ELECTRICAL)`."""
OVERVIEW = {"pf": "lens", "lens": "overview"}
"""The electrical schematic, as a lens; see `OVERVIEW`."""
ELECTRICAL = {"pf": "lens", "lens": "electrical"}
"""The fluidic schematic, as a lens; see `OVERVIEW`."""
FLUIDIC = {"pf": "lens", "lens": "fluidic"}
"""The network, its jacks and the links between them, as a lens; see
`OVERVIEW`."""
NETWORK = {"pf": "lens", "lens": "network"}

"""How a parent draws a module: closed, as a box, which is what a module is
unless it says otherwise. `Presentation(draw = BOX)`."""
BOX = {"pf": "draw", "draw": "box"}
"""Open, its children on the parent's sheet inside a frame; see `BOX`."""
FRAME = {"pf": "draw", "draw": "frame"}
"""As a connection; see `BOX`."""
CONNECTION = {"pf": "draw", "draw": "connection"}

def Presentation(kind = None, purpose = None, lens = None, draw = None, symbol = None):
    """How a viewer names and draws this module. It creates no ports, nets or
    parts; it is the module's `presentation` aspect, and a component type's
    `purpose` sets the same aspect on each instance.

    Args:
      kind: what the module is called, as a reader would name it.
      purpose: what this one is for; it may be computed from config.
      lens: the drawing it opens on: `OVERVIEW`, `ELECTRICAL`, `FLUIDIC` or
        `NETWORK`.
      draw: how a parent draws it: `BOX`, closed, which is what a module is
        unless it says otherwise; `FRAME`, open, its children standing on the
        parent's sheet inside a frame, for a module that is not an assembly;
        or `CONNECTION`. A set of crimped lead ends stays a place with
        `draw = BOX`.
      symbol: the symbol the module is drawn as, its anchors on its io.

    Examples:

    ```python
    Presentation(kind = "terminal strip", purpose = "field landing", lens = ELECTRICAL)
    ```
    """
    stated = {}
    for key, value in [("kind", kind), ("purpose", purpose)]:
        if value != None:
            if type(value) != "string" or not value.strip():
                fail("Presentation %s must not be empty" % key)
            stated[key] = value.strip()
    if lens != None:
        if type(lens) != "dict" or lens.get("pf") != "lens":
            fail("Presentation lens is OVERVIEW, ELECTRICAL, FLUIDIC or NETWORK; got " + type(lens))
        stated["lens"] = lens["lens"]
    if draw != None:
        if type(draw) != "dict" or draw.get("pf") != "draw":
            fail("Presentation draw is BOX, FRAME or CONNECTION; got " + type(draw))
        stated["draw"] = draw["draw"]
    if symbol != None:
        # A module's ports are its io, which the drawing resolves; an
        # anchor that reaches nothing falls back to a labelled box.
        stated["symbol"] = symbol_uses(symbol)
    if not stated:
        fail("Presentation needs kind, purpose, lens, draw, or symbol")
    aspect("presentation", stated)

def Function(name, *parts, doc = None):
    """One job this module's parts do together, named and explained: the
    24 V supply, a loop's landing, the operator's door. It creates no ports,
    nets or parts, and changes nothing that is built; it is how a reader is
    shown the sheet. Every part stays written out where it is made.

    A schematic draws a function as a frame with its parts inside and its
    doc at the top. No wire crosses the frame: one that leaves it ends at an
    interruption point on the inside, which names the net and the functions
    it continues in, as a circuit diagram breaks a wire between two pages.

    A function is not a module. A module is a job you would fit again as a
    whole, and it hides its parts behind its io; a function is a job on this
    sheet, and only frames them. A part is in one function at most.

    Args:
      name: what the job is called, short: it is the frame's title and what
        an interruption point elsewhere says.
      *parts: this module's parts that do it, components or modules.
      doc: what the job is and how it is done, for the reader of the frame.

    Examples:

    ```python
    Function("24 V supply", g1, f1, x3_p1, x3_m1,
        doc = "G1 makes 24 V DC from the mains; F1 fuses it, X3 distributes it.")
    ```
    """
    if type(name) != "string" or not name.strip() or len(name) > 48:
        fail("a Function needs a name of 1 to 48 characters")
    found = []
    for part in parts:
        for one in (part if type(part) in ["list", "tuple"] else [part]):
            if type(one) not in ["component", "module_instance"]:
                fail("Function %s takes this module's components and modules; got %s" % (name, type(one)))
            if one in found:
                fail("Function %s names %s twice" % (name, one))
            found.append(one)
    if not found:
        fail("Function %s needs at least one part" % name)
    text = clean(doc)
    if doc != None and text == None:
        fail("Function %s: doc must not be empty" % name)
    aspect("functions", {"name": name.strip(), "parts": found} | ({"doc": text} if text != None else {}), append = True)

def Bond(circuit, earth, via):
    """Bond a circuit to earth at one point, through one part: a PELV
    circuit's 0 V to PE, a transformer's earthed secondary N to PE.

    The two nets stay two nets, each with its class, so each is sized and
    coloured as its class says; what the design records is that `circuit`
    is bonded to `earth` at `via`. A schematic draws the bond as the part
    it is made through, between the two.

    `via` has a pin on each net and opens between them (its type's
    `opens`), a disconnect terminal block, so an insulation test can lift
    the bond. The `bond` check says so where it does not, and where one
    circuit is bonded at more than one point.

    Args:
      circuit: the net that is bonded, `zero_v`.
      earth: the net it is bonded to, `pe`.
      via: the part the bond is made through, with a pin on each.

    Examples:

    ```python
    x9 = TopJobS_2002_1671("X9", p1 = zero_v, p2 = pe, purpose = "0 V to PE, opened for the insulation test")
    Bond(zero_v, pe, via = x9)
    ```
    """
    for one, role in [(circuit, "circuit"), (earth, "earth")]:
        if type(one) != "net":
            fail("Bond takes the %s as a net, a value such as %s; got %s" % (
                role, "zero_v" if role == "circuit" else "pe", type(one)))
        if one.domain != "electrical":
            fail("Bond bonds electrical nets, and %s is a %s net" % (one.id, one.domain))
    if circuit == earth:
        fail("Bond bonds two nets; %s is given as both" % circuit.id)
    if type(via) != "component":
        fail("Bond is made through a part, via = x9, a disconnect terminal block; got %s" % type(via))
    reached = []
    for name in dir(via):
        port = getattr(via, name)
        if type(port) in ["port", "parameter"] and port.net in [circuit, earth] and port.net not in reached:
            reached.append(port.net)
    missing = [one.id for one in [circuit, earth] if one not in reached]
    if missing:
        fail("Bond: %s has no pin on %s; the part a bond is made through has a pin on each net" % (
            via, " or ".join(missing)))
    aspect("pf.bonds", {"circuit": circuit, "earth": earth, "via": via}, append = True)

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

    Mounting hardware a layout names, a rail, a duct, an end bracket, a
    rack's panel, is a part record and no component type, and states its
    maker's model as a field, `solid = Solid(...)`, in the same frame a
    component type's does (`@pf/components.star`). A layout draws it as that
    model seen from the front and a rack's 3D view stands it there; a rail
    or a duct, bought by length, is its model cut to its length, or
    stretched where the model is shorter.

    Args:
      **fields: the part's identity and data: `kind`, `manufacturer`, `mpn`,
        `designation`, dimensions.

    Examples:

    ```python
    Part(kind = "terminal", manufacturer = "Phoenix Port", mpn = "3209510", width = mm(5.2))
    ```
    """
    return fields
