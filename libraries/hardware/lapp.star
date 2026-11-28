"""Lapp cables, as Lapp's product pages and data sheets state them. Read
28 Nov 2026.

Why this one: the motor cable from the drive to the motor is screened, four
cores of 1.5 mm² for a 4 kW motor at 7.9 A, and the screen is what keeps a
converter's switching off the sensor cables. ÖLFLEX CLASSIC 110 CY is a
mainstream screened control cable whose page states its cores. Lapp's
converter cable, ÖLFLEX SERVO 2XSLCY-JB (1133600, 10.9 mm, 600/1000 V), is
the better electrical choice, but its page gives its core colours only as
"according to HD 308 S2", not which core is which, so a harness could not
say where each one lands; it is not typed.
"""
load("@pf/harness.star", "CableType", "Conductor")

_CY = "https://products.lappgroup.com/artno=1135304PDF"

"""ÖLFLEX CLASSIC 110 CY 4G1.5, 1135304: four cores of 1.5 mm², three black
numbered 1 to 3 and green-yellow, tinned copper braid, 9.6 mm."""
OLFLEX_CLASSIC_110_CY_4G1_5 = CableType("lapp.OLFLEX_CLASSIC_110_CY_4G1_5",
    conductors = {"1": Conductor("BK", mm2(1.5), stranding = "fine"),
                  "2": Conductor("BK", mm2(1.5), stranding = "fine"),
                  "3": Conductor("BK", mm2(1.5), stranding = "fine"),
                  "PE": Conductor("GNYE", mm2(1.5), stranding = "fine")},
    screens = {"S": {"encloses": ["1", "2", "3", "PE"], "layers": ["braid"]}},
    jacket = "PVC", diameter = mm(9.6),
    part = {"manufacturer": "Lapp", "mpn": "1135304", "designation": "ÖLFLEX CLASSIC 110 CY 4G1,5",
            "voltage": "300/500 V", "screen": "tinned copper braid, 85 %",
            "bend_radius": "20 x OD flexing, 6 x OD fixed", "cores": "black with white numbers, DIN EN 50334"},
    datasheet = _CY,
    doc = """Screened control cable, 4 x 1.5 mm² with green-yellow, 300/500 V, 9.6 mm.

    Class 5 fine-stranded copper, the three phase cores black with white
    numbers 1, 2 and 3 to DIN EN 50334, the fourth green-yellow; a tinned
    copper braid at 85 % under a clear PVC sheath. Bent no tighter than 6
    times its diameter fixed, 20 times flexing. The page does not call it a
    converter cable; the drive's manual allows a screened motor cable up to
    150 m.
    """)

_SKINTOP = "https://www.lapp.com/en/at/skintop-ms-sc-m/skintop-ms-sc-m/p/53112630"

"""SKINTOP MS-SC-M 20x1.5, 53112630: EMC cable gland, M20, 7 to 13 mm, with
a contact spring on the cable's braid."""
SKINTOP_MS_SC_M20 = Part(kind = "cable-gland", manufacturer = "Lapp", mpn = "53112630",
    designation = "SKINTOP MS-SC-M 20x1,5", thread = "M20 x 1.5", cable = (mm(7), mm(13)),
    screen = "integrated contact spring on the copper braid", material = "nickel-plated brass",
    protection = "IP68 (10 bar, 30 min), IP69", spanner = mm(24),
    # The front is drawn as the spanner size across flats: the page states no
    # size across corners.
    front = (mm(24), mm(24)), datasheet = _SKINTOP)
