"""STAUFF hydraulic hose and tube, as STAUFF's catalogues state them: the
conductors of a hydraulic line.

Why these: a hydraulic line is built of steel tube where it is fixed and
hose where it moves, across the arm's joints. A line's type has to carry
what a hose is chosen and checked by: its bore, its working pressure and
its bend radius. STAUFF publishes all three per size. Read 28 Nov 2026.
The bore and the working pressure are attributes too, defaulting to the
catalogue's, so a simulation reads a line's bore from it as it reads a
tube's DN.

- Hose to EN 853 2SN / SAE 100R2AT, two steel braids, -40 to +100 °C:
  STAUFF Hose brochure 01/2022, page 57; the same values in Semperit's
  2026 catalogue, page 12.
- Tube to EN 10305-4, E235+N, zinc plated: STAUFF catalogue 2.4, type TUM.
  Working pressure "calculated for straight tube according to AS4041 for
  dynamic stress"; bends may thin the wall and lower it, and no allowance
  is made for corrosion. HANSA-FLEX gives 297 bar dynamic for 12 x 1.5,
  calculated to DIN 2413 with a safety factor of 1.5.
"""
load("@pf/components.star", "Attribute", "ConductorType")

_HOSE = "https://cdn-assets.stauff.com/pdfcatalogs/en/STAUFF-Brochure-STAUFF-Hose-English.pdf"
_TUBE = "https://html-assets.stauff.com/htmlcatalog/2.4/8/"

def _hose(dn, code, item, bore, od, wp, burst, bend):
    return ConductorType("stauff." + code, domain = Line,
        attributes = {"length": Attribute(mm, required = True, doc = "the hose's length between its fittings"),
                      "bore": Attribute(mm, default = mm(bore), doc = "inside diameter, the catalogue's"),
                      "pn": Attribute(bar, default = bar(wp), doc = "working pressure, the catalogue's")},
        part = Part(kind = "hydraulic-hose", manufacturer = "STAUFF", mpn = item, designation = code,
            standard = "EN 853 2SN / SAE 100R2AT", dn = DN(dn), bore = mm(bore), outside = mm(od),
            working_pressure = bar(wp), burst_pressure = bar(burst), bend_radius = mm(bend),
            temperature = "-40 to +100 °C, 120 °C intermittent", datasheet = _HOSE),
        part_attributes = {"length": "length"},
        datasheet = _HOSE,
        doc = """Hydraulic hose, EN 853 2SN, DN %d: bore %s mm, %s mm outside, %d bar working, bent no tighter than %d mm.

        Two steel braids. Burst at %d bar, four times its working pressure.
        Its fittings are not part of it.
        """ % (dn, bore, od, wp, bend, burst))

"""EN 853 2SN hose, DN 8: bore 8.3 mm, 350 bar, bend radius 115 mm."""
HOS_2SN_08 = _hose(8, "HOS-2SN-08-A-STM", "2020000176", 8.3, 16.0, 350, 1400, 115)
"""EN 853 2SN hose, DN 10: bore 9.9 mm, 330 bar, bend radius 130 mm."""
HOS_2SN_10 = _hose(10, "HOS-2SN-10-A-STM", "2020000208", 9.9, 18.4, 330, 1320, 130)
"""EN 853 2SN hose, DN 12: bore 13.0 mm, 275 bar, bend radius 180 mm."""
HOS_2SN_12 = _hose(12, "HOS-2SN-12-A-STM", "2020000246", 13.0, 21.3, 275, 1100, 180)

"""Precision steel tube 12 x 1.5, EN 10305-4, E235+N, zinc plated: bore 9
mm, 352 bar working."""
TUM_12X1_5 = ConductorType("stauff.TUM-12x1.5", domain = Line,
    attributes = {"length": Attribute(mm, required = True, doc = "the tube's cut length"),
                  "bore": Attribute(mm, default = mm(9), doc = "inside diameter, 12 less two 1.5 mm walls"),
                  "pn": Attribute(bar, default = bar(352), doc = "working pressure straight, the catalogue's")},
    part = Part(kind = "hydraulic-tube", manufacturer = "STAUFF", mpn = "2030033114",
        designation = "TUM-12x1.5-L6-W66/01-S01", standard = "EN 10305-4", material = "E235+N",
        outside = mm(12), wall = mm(1.5), bore = mm(9), working_pressure = bar(352), burst_pressure = bar(1120),
        datasheet = _TUBE),
    part_attributes = {"length": "length"},
    datasheet = _TUBE,
    doc = """Precision steel tube 12 x 1.5 mm, EN 10305-4, E235+N, zinc plated: 352 bar working, straight.

    The working pressure is STAUFF's for a straight tube under dynamic
    stress below 120 °C; a bend lowers it. Bore 9 mm.
    """)
