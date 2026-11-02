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
    aspect("assembly", {"kind": kind} | attrs)

def Board(**attrs):
    """This module is built as one printed circuit board."""
    _assembly("board", attrs)

def Cabinet(**attrs):
    """This module is built as one cabinet or enclosure."""
    _assembly("cabinet", attrs)

def Harness(**attrs):
    """This module is built as one harness."""
    _assembly("harness", attrs)

def Skid(**attrs):
    """This module is built as one skid or stand."""
    _assembly("skid", attrs)

def Conductor(a, b):
    """This module is one conductor: one circuit between its io `a` and `b`.

    A wire with a ferrule at each end is a module, and is still one line in
    a drawing and one row in a connection table. Pass the module's two io,
    `Conductor(a = A, b = B)`: its only two, each a single net, joined
    through what the module contains. A cable carries several circuits and
    is not one.
    """
    for end in [a, b]:
        if type(end) != "net":
            fail("Conductor takes the module's two io, each one net: Conductor(a = A, b = B); got a " + type(end))
    aspect("conductor", {"a": a, "b": b})

_LENSES = ["overview", "electrical", "fluidic"]

def Presentation(kind = None, purpose = None, lens = None, draw = None, symbol = None):
    """How a viewer names and draws this module: what it is called (`kind`),
    what it is for, the drawing it opens on (`lens`), its symbol, and `draw`,
    which overrides whether a parent draws it as a `box` or a `connection`.
    """
    stated = {}
    for key, value in [("kind", kind), ("purpose", purpose), ("lens", lens), ("draw", draw)]:
        if value != None:
            if type(value) != "string" or not value.strip():
                fail("Presentation %s must not be empty" % key)
            stated[key] = value.strip()
    if "draw" in stated and stated["draw"] not in ["box", "connection"]:
        fail("unknown Presentation draw %r; expected box or connection" % draw)
    if "lens" in stated and stated["lens"] not in _LENSES:
        fail("unknown Presentation lens %r; expected %s" % (lens, ", ".join(_LENSES)))
    if symbol != None:
        # A module's contacts are its io, which the drawing resolves; an
        # anchor that reaches nothing falls back to a labelled box.
        stated["symbol"] = symbol_uses(symbol)
    if not stated:
        fail("Presentation needs kind, purpose, lens, draw, or symbol")
    aspect("presentation", stated)

_SUBJECTS = ["component", "module_instance", "port", "net"]

def require(check, at, **params):
    """State a requirement on this module: a named check, what it is about
    (components, modules, ports, port groups, or nets), and its parameters.
    A check engine verifies it; a check nobody implements is reported
    insufficient rather than passed.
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
            fail("require at= takes components, modules, ports, port groups, or nets; got " + type(item))
    if not subjects:
        fail("require needs at least one subject")
    aspect("requirements", {"check": check.strip(), "at": subjects} |
           ({"params": params} if params else {}), append = True)

def Part(**fields):
    """Purchased-part identity: the `part` aspect of a component, as data."""
    return fields
