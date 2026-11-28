"""Lumberg Automation (Belden) field-attachable M12 connectors, as Belden's
product pages and Lumberg's catalogue sheet state them. Read 28 Nov 2026.

Why these: a harness built from wire ends at a device's M12 receptacle in
a connector a harness maker assembles on the wire, with screw terminals,
rather than in a moulded cordset. The RKC is the plain straight female of
Lumberg's range; Phoenix's SACC field-attachable connectors were not
readable (403 to automated readers).

- Belden's pages for RKC 4/9 and RKC 5/9: female, straight, A-coded, screw
  terminals, at most 0.75 mm², a PG9 gland for cables of 6 to 8 mm, 4 A.
- Lumberg's catalogue sheet (as Farnell hosts it, page 305): "Connectable
  conductor 3-5 poles max. 0.75 mm2", and the cable range of the /9 types
  as 4.0 to 8.0 mm. The two sources disagree on the smallest cable; this
  library records Belden's, the narrower.

Not stated: the smallest conductor the screw terminals take, the strip
length. The landing states the largest only, from zero.
"""
load("@pf/components.star", "ComponentType")
load("@pf/specs.star", "Form", "Landing", "UNLIMITED")
load("@pf/terminations.star", "Bare")
load("@hardware/m12.star", "m12_face")

_CATALOGUE = "https://www.farnell.com/datasheets/1732885.pdf"

def _page(slug):
    return "https://www.belden.com/products/connectors/industrial-connectors/sensor-actuator-connectors/" + slug

def _rkc(positions, mpn, url, rating):
    face = m12_face("A", positions, "female", "plug")
    cavities = face["cavities"]
    # The AWG sizes within "at most 0.75 mm²" are stated beside it, our
    # arithmetic, as the generic ring lug does: 19 AWG (0.65 mm²) and finer.
    point = Landing(gauge = [(mm2(0), mm2(0.75)), (awg(40), awg(19))], insulation = UNLIMITED,
        forms = [Form(Bare, stranding = "solid"), Form(Bare, stranding = "stranded"), Form(Bare, stranding = "fine")],
        source = url + "; " + _CATALOGUE + " page 305: screw terminals, at most 0.75 mm²; no smallest size stated")
    return ComponentType("lumberg.RKC_%d_9" % positions,
        pins = face["pins"] | {"back" + c: "back." + c for c in cavities},
        nets = [{"name": c, "ports": ["face." + c, "back." + c]} for c in cavities],
        mating = face["mating"],
        landing = {"back" + c: point for c in cavities},
        part = Part(kind = "connector", manufacturer = "Lumberg Automation", mpn = mpn,
            designation = "RKC %d/9" % positions, family = "M12 A-coded", contacts = "%d, female" % positions,
            termination = "screw", conductor = "at most 0.75 mm2", gland = "PG9", cable = (mm(6), mm(8)),
            rating = rating, datasheet = url),
        datasheet = url,
        doc = """Field-attachable M12 A-coded female connector, straight, %d contacts, screw terminals.

        It takes conductors up to 0.75 mm² on screw terminals and a cable of 6
        to 8 mm in its PG9 gland. Each contact passes straight from the face
        to its terminal at the back. %s.
        """ % (positions, rating))

"""RKC 4/9: M12 A-coded female, 4 contacts, screw terminals, PG9."""
RKC_4_9 = _rkc(4, "RKC 4/9", _page("rkc-4-9"), "4 A, 230 V AC/DC")
"""RKC 5/9: M12 A-coded female, 5 contacts, screw terminals, PG9."""
RKC_5_9 = _rkc(5, "RKC 5/9", _page("rkc-5-9"), "4 A, 50 V AC / 60 V DC")
