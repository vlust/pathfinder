"""Hirschmann (Belden) valve and switch connectors to DIN EN 175301-803, as
Belden's technical data sheets state them. Read 28 Nov 2026.

Why this one: Hydac's clogging indicator takes "Female connector to DIN EN
175301-803" (E 7.050.15) and names no product. The GDM 3011 is the
mainstream form A cable socket with all three of the indicator's contacts
and earth, screw terminals, PG11.
"""
load("@pf/components.star", "ComponentType")
load("@pf/specs.star", "Form", "Landing", "Mating", "UNLIMITED", "face_id")
load("@pf/terminations.star", "Bare")
load("@hardware/hydac.star", "EN175301_803")

_GDM3011 = "https://catalog.belden.com/techdata/EN/GDM3011Jgrey_techdata.pdf"
_TERMINALS = ["1", "2", "3", "PE"]

# The technical data: form A, 18 mm, female, 90°, 3+PE, screw terminals,
# 0.25 to 1.5 mm², contact screw 40 to 50 Ncm, PG11 for cables of 6 to 9
# mm, IP65, 250 V 16 A; the drawing numbers the contacts 1, 2, 3 and earth.
# No strip length stated.
# The AWG sizes within 0.25 to 1.5 mm², our arithmetic: 23 (0.26 mm²) to
# 16 (1.31 mm²).
_POINT = Landing(gauge = [(mm2(0.25), mm2(1.5)), (awg(23), awg(16))], insulation = UNLIMITED,
    forms = [Form(Bare, stranding = "solid"), Form(Bare, stranding = "stranded"), Form(Bare, stranding = "fine")],
    source = _GDM3011)

"""GDM 3011 J grey, 932109106: DIN EN 175301-803 form A cable socket, 3+PE,
screw terminals, PG11."""
GDM_3011_J = ComponentType("hirschmann.GDM_3011_J",
    pins = {"face" + t: "face." + t for t in _TERMINALS} | {"back" + t: "back." + t for t in _TERMINALS},
    nets = [{"name": t, "ports": ["face." + t, "back." + t]} for t in _TERMINALS],
    mating = Mating(face = ["face." + t for t in _TERMINALS], family = EN175301_803, role = "plug",
        cavities = _TERMINALS, mates_with = [face_id(EN175301_803, "receptacle")],
        correspondence = {t: t for t in _TERMINALS}, gender = "female", arrangement = "2+PE (3 terminals)",
        source = _GDM3011),
    landing = {"back" + t: _POINT for t in _TERMINALS},
    part = Part(kind = "connector", manufacturer = "Hirschmann (Belden)", mpn = "932109106",
        designation = "GDM 3011 J grey", family = EN175301_803, termination = "screw",
        conductor = "0.25 to 1.5 mm2", gland = "PG11", cable = (mm(6), mm(9)), rating = "250 V, 16 A, IP65",
        datasheet = _GDM3011),
    datasheet = _GDM3011,
    doc = """Cable socket to DIN EN 175301-803 form A, 3+PE, screw terminals, PG11 for 6 to 9 mm cable.

    The mate of a clogging indicator's or a valve's form A plug. Contacts 1,
    2 and 3 and earth, each straight through to its screw terminal, 0.25 to
    1.5 mm².
    """)
