"""Diodes Incorporated discrete parts, as their datasheets state them."""
load("@pf/board.star", "Footprint", "KicadSymbol")
load("@pf/components.star", "ComponentType")
load("@pf/generics.star", "DIODE")

# Source: BAT54 /A /C /S datasheet, DS11005 Rev. 35 - 2, October 2026.
_BAT54 = "https://www.diodes.com/assets/Datasheets/ds11005.pdf"

"""BAT54S-7-F: two 30 V, 200 mA Schottky diodes in series, in SOT-23."""
BAT54S = ComponentType("diodes.BAT54S", parent = DIODE,
    pins = {"a1": "1", "k2": "2", "mid": "3"},
    part = Part(manufacturer = "Diodes Incorporated", mpn = "BAT54S-7-F",
        package = "SOT-23", datasheet = _BAT54),
    footprint = Footprint("@hardware/footprints/SOT-23.kicad_mod"),
    symbol = KicadSymbol("@hardware/symbols/BAT54S.kicad_sym"),
    datasheet = _BAT54,
    doc = """Two Schottky diodes in series, 30 V, 200 mA: a clamp to both rails.

    The series pair, page 1: the first diode's anode, the second's
    cathode, and the node between them, where the first's cathode meets the
    second's anode. The page draws the connection with no pin numbers; the
    numbers here are the SOT-23 package's own, 1 and 2 on the side with two
    leads and 3 opposite, the way the drawing places them. VRRM 30 V,
    IO 200 mA, VF 0.8 V at most, IR 2 µA at most (page 1).
    """)
