"""Positions on a drawing, not manufacturing dimensions or inferred wiring routes.

Where the hardware sits is cabinet.layout.json, a file of its own beside this
sheet: it names these instances by path and can never create a connection.
"""
load("@hardware/electrical.star", "TestConnector4")
load("@pf/components.star", "ComponentType")
load("@pf/drawing.star", "representation")

BoardModule = Module("board.star")
x = TestConnector4("X1")
face = representation("placement.valve", kind = "wire-entry", label = "Valve contacts",
    size = (24, 18),
    draw = [{"d": "M 0 0 L 24 0 L 24 18 L 0 18 Z", "fill": "surface"}],
    regions = {"coil": {"contact": "E", "circle": (6, 9, 3)},
               "flow": {"contact": "F", "circle": (18, 9, 3)}},
    source = "Illustrative contact positions; no selected product")
Valve = ComponentType("placement.Valve", pins = {"E": Net, "F": Line}, representations = [face])
Valve("V1", E = x.p1, F = Line("flow"))
Component("FRAME", aspects = {"part": Part(kind = "mounting-frame")})
Component("UNPLACED", pins = {"1": x.p2})
BoardModule(name = "PCB-1")
Cabinet()
