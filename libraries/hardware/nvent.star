"""nVent HOFFMAN (Eldon) enclosures, as nVent's product sheets state them.
Read 28 Nov 2026.

Why this one: a cabinet with a SINAMICS G120C in it must be deeper than the
drive, 226 mm. The 210 mm deep enclosures typed so far are not; nVent's
MAS0806030R5 is the 600 x 800 x 300 mm wall enclosure whose single-page
sheet states its mounting plate. Rittal's AX range has no exact 600 x 800
x 300 (AX 1058.000 is 250 mm deep).
"""
_MAS = "https://www.nvent.com/sites/default/files/acquiadam/assets/MAS0806030R5%20ENGLISH.pdf"

# The sheet: usable mounting plate h 770 x w 550 mm, 282 mm deep from it,
# 2 mm galvanized steel.
MAS_MP_0806 = Part(kind = "mounting-plate", manufacturer = "nVent HOFFMAN",
    designation = "mounting plate of MAS0806030R5", width = mm(550), height = mm(770), thickness = mm(2),
    material = "galvanized steel", depth_behind_door = mm(282), datasheet = _MAS)

# The sheet: H 800 x W 600 x D 300 mm, 1.5 mm mild steel body, 2 mm door,
# IP 66, Type 4 and 12, IK 10, RAL 7035; two double-bit 3 mm locks, hinges
# left or right, 130°; gland plate opening 510 x 96 mm; delivered with its
# door, mounting plate, gland plates, key and earthing.
MAS0806030R5 = Part(kind = "enclosure", manufacturer = "nVent HOFFMAN", mpn = "MAS0806030R5",
    designation = "MAS0806030R5", material = "mild steel, RAL 7035", protection = "IP66, Type 4, 12, IK10",
    width = mm(600), height = mm(800), depth = mm(300), door = "hinged left or right, 2 x double-bit 3 mm locks",
    gland_plate = "opening 510 x 96 mm", mounting_panel = MAS_MP_0806, datasheet = _MAS)
