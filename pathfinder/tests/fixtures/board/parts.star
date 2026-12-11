"""The board fixture's own part: one with a footprint file of its own."""
load("@pf/components.star", "ComponentType")
load("@pf/generics.star", "IC")
load("@pf/board.star", "Footprint")

"""A serial flash in a wide SOIC-8, as a board library states a part that
no Zener generic makes."""
Flash = ComponentType("fixture.Flash", parent = IC,
    pins = {"cs": "1", "do": "2", "wp": "3", "gnd": "4", "di": "5", "clk": "6", "hold": "7", "vcc": "8"},
    part = Part(manufacturer = "Fixture", mpn = "FX-25Q"),
    footprint = Footprint("footprints/SOIC-8_7.5x5.85mm_P1.27mm.kicad_mod"),
    doc = "A serial flash, eight pins.")
