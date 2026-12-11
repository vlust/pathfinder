"""Ethernet: the faces a jack and a cord's plug have, the speeds a jack
runs, the categories a cord is made to, and the cord type itself.

A network is a domain of its own. A part's network ports are its jacks,
`Jack(...)` in its type's `jacks`; a schematic puts two of them on one
link, `Link()`; and the layout sheet states the cord plugged into both,
a type of a library made here with `CordType`:

    lan = Link("LAN")
    a1 = CONTROLLER("A1", x001 = lan, ...)
    a2 = SWITCH("A2", p1 = lan, ...)

    PATCH("W20", a1.x001, a2.p1)

A link is one cord between two jacks, never the eight conductors inside
it, and a schematic draws it as one line. A cord's plug mates a jack of its
own face and no other; a jack takes one cord; a link joins two jacks; a cord
is made to a category that carries the speed both its jacks run: each is
an error at the sheet line. A part whose jacks are joined straight
through, a wall feedthrough, has one of its own nets over them, as a
terminal has.

A cord is bought made, in the lengths its maker sells. A sheet states the
length it takes, or in a cabinet leaves it to the layout: the crate
measures the run and takes the shortest length sold that covers it. A
stated length wins.
"""
load("@pf/text.star", "clean")
load("@pf/components.star", "datasheet_fields", "declaration", "part_with")
load("@pf/generics.star", "CABLE_ASSEMBLY")

_LINK = net("network")

def _face(name, family, key, standard):
    return {"pf": "network-face", "name": name, "family": family, "key": key, "standard": standard}

"""An 8P8C modular jack or plug, IEC 60603-7: RJ45, as everyone calls it."""
RJ45 = _face("RJ45", "8P8C", None, "IEC 60603-7")
"""An M12 D-coded face, IEC 61076-2-101: 4 pins, 100 Mbit/s Ethernet in
the field."""
M12_D = _face("M12 D-coded", "M12", "D", "IEC 61076-2-101")
"""An M12 X-coded face, IEC 61076-2-109: 8 pins, Gigabit Ethernet in the
field."""
M12_X = _face("M12 X-coded", "M12", "X", "IEC 61076-2-109")
"""An M8 D-coded face, IEC 61076-2-114: 4 pins, 100 Mbit/s Ethernet."""
M8_D = _face("M8 D-coded", "M8", "D", "IEC 61076-2-114")
"""An M8 A-coded 4-pin face, IEC 61076-2-104, as Beckhoff's EtherCAT Box
runs EtherCAT on: the coding a sensor's M8 has, made a network face by the
jack that says so."""
M8_A = _face("M8 A-coded", "M8", "A", "IEC 61076-2-104")

def _speed(name, mbit):
    return {"pf": "ethernet", "name": name, "mbit": mbit}

"""10BASE-T, 10 Mbit/s."""
ETHERNET_10 = _speed("10BASE-T", 10)
"""100BASE-TX, Fast Ethernet: 10/100 Mbit/s, as EtherCAT and PROFINET run."""
FAST_ETHERNET = _speed("100BASE-TX", 100)
"""1000BASE-T, Gigabit Ethernet: 10/100/1000 Mbit/s."""
GIGABIT = _speed("1000BASE-T", 1000)
"""2.5GBASE-T, IEEE 802.3bz: 100/1000/2500 Mbit/s, as a recent PC's port runs."""
TWO_AND_A_HALF_GIGABIT = _speed("2.5GBASE-T", 2500)
"""10GBASE-T, 10 Gigabit Ethernet."""
TEN_GIGABIT = _speed("10GBASE-T", 10000)

def _category(name, mbit, note):
    return {"pf": "cable-category", "name": name, "mbit": mbit, "note": note}

# What each category carries over a cord, IEEE 802.3 against ISO/IEC 11801
# and TIA-568: 1000BASE-T was made for Category 5, which ISO/IEC 11801
# names what TIA calls 5e; 2.5GBASE-T runs on Category 5e (IEEE 802.3bz);
# 10GBASE-T needs Category 6A for 100 m and runs on Category 6 to 55 m,
# longer than any cord in a cabinet.
"""Category 5, ISO/IEC 11801 class D: up to 2.5GBASE-T."""
CAT5 = _category("Cat.5", 2500, "ISO/IEC 11801 class D")
"""Category 5e, TIA-568: up to 2.5GBASE-T."""
CAT5E = _category("Cat.5e", 2500, "TIA-568, ISO/IEC 11801 class D")
"""Category 6, class E: 1000BASE-T, and 10GBASE-T to 55 m."""
CAT6 = _category("Cat.6", 10000, "class E; 10GBASE-T to 55 m")
"""Category 6A, class EA: up to 10GBASE-T."""
CAT6A = _category("Cat.6A", 10000, "class EA")
"""Category 7, class F: up to 10GBASE-T."""
CAT7 = _category("Cat.7", 10000, "class F")

def _of(value, pf, what, example):
    if type(value) != "dict" or value.get("pf") != pf:
        fail("%s is %s; got %s" % (what, example, type(value)))
    return {k: v for k, v in value.items() if k != "pf" and v != None}

def _mm(value):
    return hasattr(value, "unit") and value.unit == "mm" and type(value.value) in ["int", "float"] and value.value > 0

def _shown(length):
    return ("%s m" % (length.value / 1000.0)) if length.value >= 1000 else ("%s mm" % length.value)

def CordType(type_name, ends, category, shielded, sold, part, parent = None, datasheet = None, doc = None):
    """Define a cord: a network cable bought made, with a plug moulded or
    fitted on each end, sold in the lengths its maker lists, each its own
    order number.

    Calling the result states one cord in a layout sheet, between the two
    jacks it plugs into, `PATCH("W20", a1.x001, a2.p1)`, which the
    schematic put on one link. Its end a is the first plug, end b the
    second. Its length is one it is sold in: stated, `length = mm(2000)`,
    or, in a cabinet, the shortest that covers the run the layout gives.
    The bill lists it by the order number of its length.

    Args:
      type_name: the type's name, `library.Name`.
      ends: the face of each plug, end a's first: `(RJ45, RJ45)`, or
        `(M12_D, RJ45)` for a cord from a field socket to a switch.
      category: the category it is made to, `CAT5E`, `CAT6A`.
      shielded: it carries a screen from shell to shell.
      sold: each length it is sold in with its order number,
        `[(mm(500), "P-05"), (mm(1000), "P-10")]`.
      part: what every length shares, `Part(manufacturer = ..., ...)`,
        closed by its parent's attributes; each length adds its order
        number and its length.
      parent: the type it is one of: `CABLE_ASSEMBLY` of
        `@pf/generics.star` when it is left out, or a library's under it.
      datasheet: the maker's page the lengths were read from, a link or
        `Datasheet(...)`.
      doc: what it is.

    Examples:

    ```python
    PATCH = CordType("acme.PATCH", ends = (RJ45, RJ45), category = CAT6A, shielded = True,
        sold = [(mm(500), "P-05"), (mm(1000), "P-10")],
        part = Part(manufacturer = "Acme"))
    PATCH("W20", a1.x001, a2.p1, length = mm(1000))
    ```
    """
    made = made_by()
    if type(type_name) != "string" or not type_name.strip():
        fail("a cord type needs a name")
    if type(ends) not in ["list", "tuple"] or len(ends) != 2:
        fail("%s: a cord has two plugs, ends = (RJ45, RJ45)" % type_name)
    faces = [_of(end, "network-face", "%s: each end" % type_name, "a network face, such as RJ45 or M12_D") for end in ends]
    grade = _of(category, "cable-category", "%s: category" % type_name, "a category, such as CAT5E or CAT6A")
    if type(shielded) != "bool":
        fail("%s: a cord is shielded or not, True or False" % type_name)
    if type(part) != "dict" or part.get("pf") != "part":
        fail("%s: part is what every length shares, Part(manufacturer = ..., ...)" % type_name)
    parent = parent if parent != None else CABLE_ASSEMBLY
    values = part["values"]
    part = part_with(parent, **values)
    if type(sold) != "list" or not sold:
        fail("%s: sold lists each length it is sold in with its order number, [(mm(500), \"...\")]" % type_name)
    lengths = []
    for entry in sold:
        if type(entry) not in ["list", "tuple"] or len(entry) != 2 or not _mm(entry[0]) or type(entry[1]) != "string" or not entry[1].strip():
            fail("%s: a length sold is a length and its order number, (mm(500), \"...\"); got %r" % (type_name, entry))
        lengths.append(entry)
    lengths = sorted(lengths, key = lambda entry: entry[0].value)
    for i in range(1, len(lengths)):
        if lengths[i][0].value == lengths[i - 1][0].value:
            fail("%s: %s is sold twice" % (type_name, _shown(lengths[i][0])))
    text = clean(doc)
    if doc != None and text == None:
        fail(type_name + ": doc must not be empty")
    record = {"name": type_name, "by": "cord", "domain": "network", "parent": declaration(parent)["name"],
              "lineage": declaration(parent)["lineage"] + [type_name],
              "attributes": {"length": {"type": mm.kind, "default": None, "required": False, "allowed": None,
                                        "doc": "a length it is sold in; in a cabinet the layout's, rounded up"}},
              "cord": {"ends": faces, "category": grade, "shielded": shielded,
                       "sold": [{"length": {"value": length.value, "unit": "mm"},
                                 "part": part_with(parent, **(values | {"mpn": mpn, "length": length}))}
                                for length, mpn in lengths]}}
    record.update(datasheet_fields(type_name, datasheet))
    if text != None:
        record["doc"] = text

    def instantiate(name, *ends, length = None, tag = None, describe = False):
        if describe:
            return {"name": type_name, "type": record, "aspects": {"part": part}} | ({"made_by": made} if made else {})
        layout_only("%s is a cord" % name, ", between the jacks it plugs into; a schematic passes the link it builds")
        if len(ends) != 2:
            fail("%s: %s plugs into two jacks, its end a's and its end b's; it is given %d" % (type_name, name, len(ends)))
        if tag != None and type(tag) != "string":
            fail(type_name + ": tag must be a string")
        attributes = {}
        if length != None:
            if not _mm(length):
                fail("%s: %s's length is a length, mm(...)" % (type_name, name))
            if length.value not in [l.value for l, _ in lengths]:
                fail("%s: %s is sold in %s; %s is not one of them" % (
                    type_name, name, ", ".join([_shown(l) for l, _ in lengths]), _shown(length)))
            attributes["length"] = length
        if tag != None:
            attributes["tag"] = tag
        return Connection(name, a = ends[0], b = ends[1], by = "cord", domain = _LINK, type = record,
            attributes = attributes, aspects = {"part": part})

    return instantiate
