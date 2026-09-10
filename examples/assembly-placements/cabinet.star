"""Positions on a drawing, not manufacturing dimensions or inferred wiring routes."""
load("@hardware/electrical.star", "TestConnector4")
load("@pf/routing.star", "place")

BoardModule = Module("board.star")
complete_layout = config("complete_layout", bool, default = False)
x = TestConnector4("X1")
face = representation("placement.valve", kind = "wire-entry", label = "Valve contacts",
    size = (24, 18),
    draw = [{"d": "M 0 0 L 24 0 L 24 18 L 0 18 Z", "fill": "surface"}],
    regions = {"coil": {"contact": "E", "circle": (6, 9, 3)},
               "flow": {"contact": "F", "circle": (18, 9, 3)}},
    source = "Illustrative contact positions; no selected product")
Component("V1", pins = {"E": x.p1, "F": Line("flow")}, representations = [face])
Component("FRAME", pins = {}, part = Part(kind = "mounting-frame"))
Component("UNPLACED", pins = {"1": x.p2})
BoardModule(name = "PCB-1")
Cabinet()
Layout(placements = {
    "X1": place((-180, 0), rotation = 90),
    "V1": place((80, 0)),
    "FRAME": place((-180, 210)),
    "PCB-1": place((80, 210)),
} | ({"UNPLACED": place((80, 420))} if complete_layout else {}),
    source = "Authored placement proof; drawing coordinates only")
