"""The one part of this example no library offers: a mains filter screwed
to the mounting plate.

It is generic, not a maker's product: its sizes and its clamps are typical
catalogue values for a single-phase chassis filter, so the example shows
what a part on the plate states without standing in for anyone's
datasheet. A project names the real filter it buys from a library.
"""
load("@pf/components.star", "ComponentType", "OnWall", "Pin")
load("@pf/generics.star", "POWER")
load("@pf/specs.star", "Form", "Landing", "UNLIMITED")
load("@pf/terminations.star", "Bare")
load("@hardware/ferrules.star", "FERRULES")

# Screw clamps for 0.5 to 4 mm², a fine-stranded end in a ferrule.
_CLAMP = Landing(
    gauge = [(mm2(0.5), mm2(4))],
    insulation = UNLIMITED,
    strip = (mm(8), mm(8)),
    forms = [Form(FERRULES, stranding = "fine", gauge = [(mm2(0.5), mm2(4))]),
             Form(Bare, stranding = "solid")])

MainsFilter = ComponentType("example.MainsFilter", parent = POWER,
    pins = {"line_l": Pin("L", doc = "line side, from the mains"),
            "line_n": Pin("N", doc = "line side, from the mains"),
            "load_l": Pin("L'", doc = "load side, to what it supplies"),
            "load_n": Pin("N'", doc = "load side, to what it supplies"),
            "pe": Pin("PE", doc = "protective earth, and the filter's case")},
    part = Part(designation = "single-phase mains filter, 6 A, 250 V AC",
        width = mm(105), height = mm(58), depth = mm(45)),
    mount = OnWall(),
    landing = {"line_l": _CLAMP, "line_n": _CLAMP, "load_l": _CLAMP, "load_n": _CLAMP, "pe": _CLAMP},
    doc = """A single-phase EMC filter for the control supply, screwed flat to
    the plate by its flange: mains in on L and N, filtered out on L' and N'.
    105 mm wide, 58 mm tall, 45 mm deep.

    Line and load are separate nodes, as a fuse's sides are: what the
    filter passes is not a net.""")
