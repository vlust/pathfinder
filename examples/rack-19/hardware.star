"""The rack, its mounting hardware and the two rack devices of this example.

None of them is a maker's product: each is generic, its sizes the EIA-310
ones and typical catalogue values, so the example shows what a rack's
parts state without standing in for anyone's datasheet. A project names
the real parts it buys from a library.
"""
load("@pf/components.star", "ComponentType", "Made", "Pin", "Solid")
load("@pf/generics.star", "ENCLOSURE", "MOUNTING", "POWER", "RACK_PANEL", "TEST_INSTRUMENT")
load("@pf/components.star", "part_with")
load("@pf/specs.star", "Form", "Landing", "UNLIMITED")
load("@pf/terminations.star", "Bare")
load("@hardware/ferrules.star", "FERRULES")

# --- Mounting hardware -------------------------------------------------------------
# None of these has connectivity of its own, so none is an instance: the
# rack's elevation names each, places it, and bills it to the rack.

# A floor-standing rack: 24 U of posts, 500 mm between the front and rear
# posts inside a 600 mm deep frame.
RACK_24U_600 = part_with(ENCLOSURE, designation = "19-inch rack, 24 U, 600 x 600 mm",
    units = 24, width = mm(600), height = mm(1200), depth = mm(600), mounting_depth = mm(500))

# A 4 U panel with two DIN-rail mounts its maker fixes, 22 mm and 110 mm
# below its top edge. Its face is 130 mm behind the posts, so a supply
# 125 mm deep stands behind them, and it reaches 140 mm back.
DIN_PANEL_4U = part_with(RACK_PANEL, designation = "19-inch DIN-rail panel, 4 U, two rail mounts",
    units = 4, depth = mm(140), setback = mm(130), rails = [mm(22), mm(110)])

# A cantilever shelf, fixed to the front posts.
SHELF_1U = part_with(RACK_PANEL, designation = "19-inch cantilever shelf, 1 U, 350 mm deep",
    units = 1, depth = mm(350), usable_width = mm(440))

# --- Printed parts -----------------------------------------------------------------
# Made here, not bought: each states the OpenSCAD source it is made from and
# the model made from it, so the bill lists it under what is made and a
# check says when the model is older than its source. Each model is in mm,
# x across, y from the front to the back, z up; its origin is the back of
# its bottom left edge, where a part's frame has it.

# A stand for a stack of scopes on the shelf, the lowest held in its rim.
SCOPE_STAND = ComponentType("example.SCOPE_STAND", parent = MOUNTING, kind = "printed-stand", part = Part(designation = "scope stand, 150 x 100 mm",
    width = mm(150), height = mm(10), depth = mm(100),
    solid = Solid("mechanical/scope-stand.stl", right = (1, 0, 0), up = (0, 0, 1),
        origin = (mm(0), mm(100), mm(0))),
    made = Made("mechanical/scope-stand.scad", process = "3D print, PETG, 0.2 mm layers")))

# A guard under a scope's front that stands out in front of its sockets.
BNC_GUARD = ComponentType("example.BNC_GUARD", parent = MOUNTING, kind = "printed-guard", part = Part(designation = "BNC guard, 142 mm",
    width = mm(142), height = mm(12), depth = mm(15),
    solid = Solid("mechanical/bnc-guard.stl", right = (1, 0, 0), up = (0, 0, 1),
        origin = (mm(0), mm(15), mm(0))),
    made = Made("mechanical/bnc-guard.scad", process = "3D print, PETG, 0.2 mm layers")))

# --- Rack devices ------------------------------------------------------------------

_CLAMP = Landing(
    gauge = [(mm2(0.5), mm2(2.5))],
    insulation = UNLIMITED,
    strip = (mm(8), mm(8)),
    forms = [Form(FERRULES, stranding = "fine", gauge = [(mm2(0.5), mm2(2.5))]),
             Form(Bare, stranding = "solid")])

MainsDistribution1U = ComponentType("example.MainsDistribution1U", parent = POWER,
    pins = {"L": Pin("L", doc = "line"), "N": Pin("N", doc = "neutral"), "PE": Pin("PE", doc = "protective earth")},
    part = Part(designation = "19-inch mains distribution, 1 U",
        units = 1, width = mm(482.6), height = mm(43.66), depth = mm(150)),
    landing = {"L": _CLAMP, "N": _CLAMP, "PE": _CLAMP},
    doc = """Where mains enters a rack: one inlet, and screw clamps behind it
    that the rack's wiring lands on. 1 U, 150 mm deep.""")

UsbScope = ComponentType("example.UsbScope", parent = TEST_INSTRUMENT,
    pins = {"a": Pin("A", optional = True, doc = "channel A, BNC centre"),
            "b": Pin("B", optional = True, doc = "channel B, BNC centre")},
    part = Part(designation = "USB oscilloscope, 2 channels",
        width = mm(142), height = mm(18.8), depth = mm(92)),
    doc = """A two-channel oscilloscope powered and read over USB, that stands
    on a shelf. 142 mm wide, 18.8 mm tall, 92 mm deep.""")
