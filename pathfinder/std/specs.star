"""Typed specification blocks for connector housings and their contacts.

These record what a manufacturer states, in the units it states it. Nothing
here is inferred: two housings mate because a record says they do and says how
their cavities correspond, never because they have the same number of contacts
or opposite genders. A contact accepts a wire because its accepted sizes say
so, never because two numbers in different unit systems happen to be close.

What is absent is absent. An empty accepted-size list means nobody has said,
which the checks report as insufficient information rather than as a pass.
"""

_ROLES = ["plug", "receptacle"]
_CONTACT_ROLES = ["pin", "socket"]
_TERMINATIONS = ["crimp", "solder", "idc", "screw"]

def _size(value, label):
    if not hasattr(value, "unit") or not hasattr(value, "value"):
        fail(label + " must be a quantity such as awg(20) or mm2(0.5)")
    return {"value": value.value, "unit": value.unit}

def ContactSpec(role, termination, accepts = [], insulation = None, source = None):
    """One contact's accepted wire, as its manufacturer states it.

    `accepts` lists conductor sizes verbatim, in the manufacturer's own unit.
    `insulation` is the (smallest, largest) insulation diameter the contact
    will close over — a separate limit from conductor size, because a wire can
    be the right gauge and still be too thickly insulated to fit.
    """
    if role not in _CONTACT_ROLES:
        fail("contact role must be one of: " + ", ".join(_CONTACT_ROLES))
    if termination not in _TERMINATIONS:
        fail("termination must be one of: " + ", ".join(_TERMINATIONS))
    if type(accepts) != "list":
        fail("accepts must be a list of conductor sizes")
    spec = {"role": role, "termination": termination,
            "accepts": [_size(size, "accepted size") for size in accepts]}
    if insulation != None:
        if type(insulation) not in ["list", "tuple"] or len(insulation) != 2:
            fail("insulation must be a (smallest, largest) pair of diameters")
        low = _size(insulation[0], "insulation diameter")
        high = _size(insulation[1], "insulation diameter")
        if low["unit"] != high["unit"] or low["value"] > high["value"]:
            fail("insulation range must be two diameters in one unit, smallest first")
        spec["insulation"] = [low, high]
    if source != None:
        spec["source"] = source
    return spec

def MatingInterface(family, role, cavities, key = None, shell = None, mates_with = [],
                    correspondence = {}, contacts = {}, terminations = {}, source = None):
    """What one connector housing offers to the housing it mates with.

    `mates_with` names interface IDs — "family/role/key" — that this housing is
    stated to mate with. `correspondence` maps this housing's cavity to the
    cavity it meets in that housing; the checks require it both ways, because
    a pairing only one side agrees with is not a pairing.

    A cavity is a hole in a housing and a port is an electrical connection.
    `terminations` is the only record joining the two: it names, per cavity,
    the port whose wire is crimped into that cavity's contact. Leaving a cavity
    out says nobody recorded it, and the checks report that rather than guess.
    """
    if type(family) != "string" or not family.strip():
        fail("a mating interface needs a family name")
    if role not in _ROLES:
        fail("housing role must be one of: " + ", ".join(_ROLES))
    if type(cavities) != "list" or not cavities:
        fail("a mating interface needs its cavity list")
    if len(cavities) != len({cavity: True for cavity in cavities}):
        fail("duplicate cavity in the layout")
    if not all([type(cavity) == "string" and cavity.strip() for cavity in cavities]):
        fail("cavity designations must be nonempty strings")
    if type(mates_with) != "list" or not all([type(id) == "string" for id in mates_with]):
        fail("mates_with must be a list of interface IDs")
    for cavity in correspondence:
        if cavity not in cavities:
            fail("correspondence names cavity " + cavity + ", which this housing does not have")
    for cavity in contacts:
        if cavity not in cavities:
            fail("a contact is installed in cavity " + cavity + ", which this housing does not have")
    for cavity in terminations:
        if cavity not in cavities:
            fail("a termination names cavity " + cavity + ", which this housing does not have")
        if type(terminations[cavity]) != "string" or not terminations[cavity].strip():
            fail("a termination must name the port whose wire is crimped into the cavity")
    spec = {"family": family, "role": role, "cavities": cavities, "mates_with": mates_with,
            "correspondence": correspondence, "contacts": contacts, "terminations": terminations}
    if key != None:
        spec["key"] = key
    if shell != None:
        spec["shell"] = shell
    if source != None:
        spec["source"] = source
    return spec

def interface_id(family, role, key = None):
    """The name a compatible housing has to use in its `mates_with`."""
    if role not in _ROLES:
        fail("housing role must be one of: " + ", ".join(_ROLES))
    return "%s/%s/%s" % (family, role, key if key != None else "-")
