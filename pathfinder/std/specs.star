"""Authoring helpers for the `mating` aspect: a connector's face and what its
manufacturer states about it.

These record what a manufacturer states, in the units it states it. Nothing
here is inferred: two housings are a pair as products because a record says
they mate and says how their cavities correspond, never because they have the
same number of contacts or opposite genders. A contact accepts a wire because
its accepted sizes say so, never because two numbers in different unit
systems happen to be close.

Which two connectors are a pair as wired is not stated at all. It is derived:
two faces whose pins sit on the same nets are mated. Which wire sits in which
cavity is derived the same way, from the contact's own net: its mating end is
on the face, and what shares a net with its other end is the wire.

What is absent is absent. An empty accepted-size list means nobody has said,
which a check reports as insufficient information rather than as a pass.
"""

_ROLES = ["plug", "receptacle"]
_CONTACT_ROLES = ["pin", "socket"]
_GENDERS = ["male", "female"]

def _size(value, label):
    if not hasattr(value, "unit") or not hasattr(value, "value"):
        fail(label + " must be a quantity such as awg(20) or mm2(0.5)")
    return {"value": value.value, "unit": value.unit}

def ContactSpec(role, accepts = [], insulation = None, source = None):
    """One contact's accepted wire, as its manufacturer states it.

    `accepts` lists conductor sizes verbatim, in the manufacturer's own unit.
    `insulation` is the (smallest, largest) insulation diameter the contact
    will close over: a separate limit from conductor size, because a wire can
    be the right gauge and still be too thickly insulated to fit.

    How the wire is terminated (crimp, screw, push-in) is not recorded: it is
    a property of the part that its datasheet covers, and no check reads it.
    """
    if role not in _CONTACT_ROLES:
        fail("contact role must be one of: " + ", ".join(_CONTACT_ROLES))
    if type(accepts) != "list":
        fail("accepts must be a list of conductor sizes")
    spec = {"role": role, "accepts": [_size(size, "accepted size") for size in accepts]}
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

def Mating(face, family = None, role = None, key = None, shell = None, cavities = [],
           mates_with = [], correspondence = {}, contacts = {}, gender = None,
           pinout = {}, source = None):
    """One mating face of a connector, as the `mating` aspect records it.

    `face` lists the pins that meet the other connector. `cavities` names the
    housing's cavities, one per face pin and in the same order. `mates_with`
    names face identities, "family/role/key", this housing is stated to mate;
    `correspondence` maps this housing's cavity to the cavity it meets there.
    A check requires both ways, because a pairing only one side agrees with
    is not a pairing. `contacts` gives the contact installed in a cavity;
    leaving a cavity out says nobody specified it.
    """
    if type(face) != "list" or not face or not all([type(pin) == "string" and pin for pin in face]):
        fail("a mating face needs the list of pins that mate")
    if len(face) != len({pin: True for pin in face}):
        fail("a pin is on the mating face twice")
    if family != None and (type(family) != "string" or not family.strip()):
        fail("a mating family is a nonempty name")
    if role != None and role not in _ROLES:
        fail("housing role must be one of: " + ", ".join(_ROLES))
    if gender != None and gender not in _GENDERS:
        fail("connector gender must be male or female")
    if type(cavities) != "list" or not all([type(cavity) == "string" and cavity.strip() for cavity in cavities]):
        fail("cavity designations must be nonempty strings")
    if len(cavities) != len({cavity: True for cavity in cavities}):
        fail("duplicate cavity in the layout")
    if cavities and len(cavities) != len(face):
        fail("a face has one cavity per pin, in the same order")
    if type(mates_with) != "list" or not all([type(id) == "string" for id in mates_with]):
        fail("mates_with must be a list of face identities")
    for cavity in correspondence:
        if cavity not in cavities:
            fail("correspondence names cavity " + cavity + ", which this housing does not have")
    for cavity in contacts:
        if cavity not in cavities:
            fail("a contact is installed in cavity " + cavity + ", which this housing does not have")
    stated = {"face": face}
    for name, value in [("family", family), ("role", role), ("key", key), ("shell", shell),
                        ("gender", gender), ("source", source)]:
        if value != None:
            stated[name] = value
    for name, value in [("cavities", cavities), ("mates_with", mates_with),
                        ("correspondence", correspondence), ("contacts", contacts), ("pinout", pinout)]:
        if value:
            stated[name] = value
    return stated

def face_id(family, role, key = None):
    """The name a compatible housing has to use in its `mates_with`."""
    if role not in _ROLES:
        fail("housing role must be one of: " + ", ".join(_ROLES))
    return "%s/%s/%s" % (family, role, key if key != None else "-")
