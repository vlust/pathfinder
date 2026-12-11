"""Terminations: how a conductor's end is finished, stated in a layout
sheet on the port the end lands on.

A termination is a type the library defines once and a layout sheet applies
by calling it with the port it is on. It is an attribute of the end that
lands there, not a component: nothing else can connect to a ferrule, and a
termination adds no instance, port or net. A splice, which something can
connect to, stays a part with a port.

    load("@hardware/ferrules.star", "FERRULE_075", "TWIN_FERRULE_05")

    Wire("W2", FERRULE_075(x2.back1), k1.in1)
    us = TWIN_FERRULE_05(k1.us_p)
    Wire("W3", us, x1.p2)
    Wire("W4", us, x3.p2)
    Wire("W5", Bare(x1.p1), k2.in1)

Most ends need none: a conductor that names a port alone gets what the
port's type states, the connector's own contact or the first of the forms
the port takes, `Form(FERRULES, ...)`. A layout sheet states a termination
where the port cannot know it, or to choose differently, and the port
refuses one it does not take.

Given as a conductor's end, a termination finishes that end; a twin ferrule
is given as the end of each conductor it takes. Stated on its own,
`FERRULE_05(x2.back1)`, it says that whatever conductor a crate derives to
the port ends in it. On a lead's free end, `FERRULE_05(w1.b)`, it finishes
the lead where it is built.

Every type below is `Termination(form, ...)` with its form filled in:
`bare`, `ferrule`, `twin-ferrule`, `crimp`, `lug`. A landing names these
types as values, in its forms or as the contact a connector brings.
"""
load("@pf/components.star", "part_of", "part_with")
load("@pf/generics.star", "FERRULE", "LUG")

def _size(size, label):
    if not hasattr(size, "unit") or size.unit not in ["mm2", "AWG"]:
        fail(label + " is the conductor size it is for, mm2(...) or awg(...)")
    return size

def Ferrule(size, length, **part):
    """A ferrule type: one end, of the conductor size it is for.

    Args:
      size: the conductor cross-section it is for, `mm2(0.5)`.
      length: its sleeve length, the one a clamp's strip length asks for.
      **part: what else its part record says, each an attribute `FERRULE`
        of `@pf/generics.star` declares: `standard`, `insulated`, `mpn`.

    Examples:

    ```python
    FERRULE_05 = Ferrule(size = mm2(0.5), length = mm(8), standard = "DIN 46228-4")
    Wire("W2", FERRULE_05(x2.back1), k1.in1)
    ```
    """
    _size(size, "a ferrule's size")
    return Termination("ferrule", gauge = [size], parts = [part_with(FERRULE,
        gauge = size, length = length, spec = "%s %s" % (size.value, size.unit), **part)])

def TwinFerrule(size, length, **part):
    """A twin ferrule type: two ends of one size in one sleeve. It is stated
    on the port they land on, and given as the end of each conductor.

    Args:
      size: the cross-section of each of the two conductors, `mm2(0.5)`.
      length: its sleeve length.
      **part: what else its part record says.

    Examples:

    ```python
    TWIN_FERRULE_05 = TwinFerrule(size = mm2(0.5), length = mm(8))
    us = TWIN_FERRULE_05(k1.us_p)
    Wire("W1", us, x1.p2)
    Wire("W2", us, x3.p2)
    ```
    """
    _size(size, "a twin ferrule's size")
    return Termination("twin-ferrule", takes = 2, gauge = [size], parts = [part_with(FERRULE,
        conductors = 2, gauge = size, length = length, spec = "2 x %s %s" % (size.value, size.unit), **part)])

def Crimp(*parts, gauge = []):
    """A crimp contact type, and its seal or whatever is crimped with it,
    on one end.

    Args:
      *parts: the contact and what is crimped with it, each a library's
        type with no ports under `CONTACT` or `SEALING_PLUG`, or a record
        `part_with(...)` makes.
      gauge: the conductor sizes the contact is for, each a size or a
        `(from, to)` range in one unit.

    Examples:

    ```python
    CONTACT_M8 = Crimp(part_with(CONTACT, mpn = "1-1"), gauge = [(awg(26), awg(22))])
    Wire("W1", CONTACT_M8(x1.c1), k1.in1)
    ```
    """
    return Termination("crimp", parts = [part_of(one, "Crimp") for one in parts], gauge = gauge)

def Lug(part, gauge = []):
    """A ring or fork lug type, on one end.

    Args:
      part: the lug, a library's type with no ports under `LUG`, or a
        record `part_with(...)` makes.
      gauge: the conductor sizes it is for, each a size or a `(from, to)`
        range in one unit.

    Examples:

    ```python
    RING_LUG_M5 = Lug(part_with(LUG, shape = "ring", stud = "M5"), gauge = [(mm2(0.1), mm2(0.5))])
    Wire("W-PE", RING_LUG_M5(stud.PE), x1.pe)
    ```
    """
    return Termination("lug", parts = [part_of(part, "Lug")], gauge = gauge)

def RingLug(stud, gauge, **part):
    """A ring lug type for a stud or screw: the thread it goes on, and the
    conductor sizes it is crimped on. With no maker's part number it is
    any lug of that size, for a landing that takes whichever the workshop
    has; a maker's lug is the same with its part named in `**part`.

    Args:
      stud: the stud or screw it goes on, by its thread's diameter:
        `mm(5)` for M5.
      gauge: the conductor sizes it is for, a `(from, to)` range in one
        unit, or one size.
      **part: what else its part record says: `manufacturer`, `mpn`,
        `standard`, `insulation`.

    Examples:

    ```python
    RING_LUG_M5_1 = RingLug(stud = mm(5), gauge = (mm2(0.5), mm2(1)))
    KLAUKE_6205 = RingLug(stud = mm(5), gauge = (mm2(0.5), mm2(1)), manufacturer = "Klauke", mpn = "6205")
    Wire("W-PE", RING_LUG_M5_1(a1.body), x1_pe.p1)
    ```
    """
    if not hasattr(stud, "unit") or stud.unit != "mm":
        fail("a ring lug's stud is the thread it goes on, mm(5) for M5; got %s" % repr(stud))
    sizes = gauge if type(gauge) == "tuple" else (gauge,)
    for size in sizes:
        _size(size, "a ring lug's gauge")
    if len(sizes) not in [1, 2] or (len(sizes) == 2 and sizes[0].unit != sizes[1].unit):
        fail("a ring lug's gauge is one size or a (from, to) range in one unit, such as (mm2(0.5), mm2(1))")
    number = int(stud.value) if stud.value == int(stud.value) else stud.value
    thread = "M%s" % number
    span = "%s mm2" % sizes[0].value if len(sizes) == 1 else "%s to %s %s" % (sizes[0].value, sizes[1].value, sizes[0].unit)
    return Lug(part_with(LUG, **({"shape": "ring", "stud": thread, "spec": "%s, %s" % (thread, span)} | part)),
               gauge = [gauge])

"""Nothing on the end, on purpose: stripped and landed as it is, as a solid
conductor goes into a push-in clamp. `Bare(x1.p1)`.
"""
Bare = Termination("bare", doc = "Nothing on the end, on purpose: stripped and landed as it is.")
