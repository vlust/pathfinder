"""Terminations: how a conductor's end is finished, said where the end is
passed into a port.

A termination is a type the library defines once and a sheet applies by
calling it with the end it goes on. It is an attribute of that end at the
port it is passed to, not a component: nothing else can connect to a
ferrule, and a termination adds no instance, port or net. A splice, which
something can connect to, stays a part with a port.

    load("@hardware/ferrules.star", "FERRULE_075", "TWIN_FERRULE_05")

    x2 = MSTB4("X2", back1 = FERRULE_075(w2.a1))
    k1 = EK1100("K1", us_p = TWIN_FERRULE_05(w1, w2))
    x1 = TopJobS("X1", p1 = Bare(w1.b1))

Most ends need none: a conductor passed alone gets what its port's type
states, the connector's own contact or the first of the forms the port takes,
`Form(FERRULES, ...)`. A sheet states a termination where the port cannot
know it, or to choose differently, and the port refuses one it does not take.

A termination is one net, as every value passed into a port is: the ends it
goes on are made one net, and two conductors on two different nets a sheet
stated are an error. Applied to a net instead of ends, `back1 =
FERRULE_05(valve.out)`, it puts the port on the net and says that whatever
conductor a crate derives to the port ends in it.

Every type below is `Termination(form, ...)` with its form filled in:
`bare`, `ferrule`, `twin-ferrule`, `crimp`, `lug`. A landing names these
types as values, in its forms or as the contact a connector brings.
"""
load("@pf/assembly.star", "Part")

def _size(size, label):
    if not hasattr(size, "unit") or size.unit not in ["mm2", "AWG"]:
        fail(label + " is the conductor size it is for, mm2(...) or awg(...)")
    return size

def Ferrule(size, length, **part):
    """A ferrule type: one end, of the conductor size it is for.

    Args:
      size: the conductor cross-section it is for, `mm2(0.5)`.
      length: its sleeve length, the one a clamp's strip length asks for.
      **part: what else its part record says: `standard`, `insulated`, `mpn`.

    Examples:

    ```python
    FERRULE_05 = Ferrule(size = mm2(0.5), length = mm(8), standard = "DIN 46228-4")
    x2 = MSTB4("X2", back1 = FERRULE_05(w2.a1))
    ```
    """
    _size(size, "a ferrule's size")
    return Termination("ferrule", gauge = [size], parts = [Part(kind = "ferrule",
        gauge = size, length = length, spec = "%s %s" % (size.value, size.unit), **part)])

def TwinFerrule(size, length, **part):
    """A twin ferrule type: two ends of one size in one sleeve. It is applied
    to two ends, `TWIN_FERRULE_05(w1, w2)`, which are then one net.

    Args:
      size: the cross-section of each of the two conductors, `mm2(0.5)`.
      length: its sleeve length.
      **part: what else its part record says.

    Examples:

    ```python
    TWIN_FERRULE_05 = TwinFerrule(size = mm2(0.5), length = mm(8))
    k1 = EK1100("K1", us_p = TWIN_FERRULE_05(w1, w2))
    ```
    """
    _size(size, "a twin ferrule's size")
    return Termination("twin-ferrule", takes = 2, gauge = [size], parts = [Part(kind = "twin-ferrule",
        gauge = size, length = length, spec = "2 x %s %s" % (size.value, size.unit), **part)])

def Crimp(*parts, gauge = []):
    """A crimp contact type, and its seal or whatever is crimped with it,
    on one end.

    Args:
      *parts: the contact and what is crimped with it, each a `Part(...)`.
      gauge: the conductor sizes the contact is for, each a size or a
        `(from, to)` range in one unit.

    Examples:

    ```python
    CONTACT_M8 = Crimp(Part(kind = "contact", mpn = "1-1"), gauge = [(awg(26), awg(22))])
    x1 = Housing("X1", c1 = CONTACT_M8(w1.a1))
    ```
    """
    return Termination("crimp", parts = list(parts), gauge = gauge)

def Lug(part, gauge = []):
    """A ring or fork lug type, on one end.

    Args:
      part: the lug, a `Part(...)`.
      gauge: the conductor sizes it is for, each a size or a `(from, to)`
        range in one unit.

    Examples:

    ```python
    RING_LUG_M5 = Lug(Part(kind = "ring-lug", spec = "M5"), gauge = [(mm2(0.1), mm2(0.5))])
    stud = EarthStud("PE1", PE = RING_LUG_M5(w1.aS))
    ```
    """
    return Termination("lug", parts = [part], gauge = gauge)

"""Nothing on the end, on purpose: stripped and landed as it is, as a solid
conductor goes into a push-in clamp. `Bare(w1.a1)`.
"""
Bare = Termination("bare", doc = "Nothing on the end, on purpose: stripped and landed as it is.")

"""Two conductors under one clamp, each stripped and landed as it is: what a
terminal rated for two conductors takes, as a motor starter protector's
line terminal takes the feed from the main switch and the next branch's,
`L1 = TwoBare(w104, w107)`. The two ends are one net. A port takes it only
where its landing states two conductors."""
TwoBare = Termination("bare", takes = 2, doc = "Two conductors under one clamp, each stripped and landed as it is.")
