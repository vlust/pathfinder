"""Bound physical pad identities, without imported board geometry."""
load("@pf/routing.star", "place")
placed = config("placed", bool, default = False)
face = representation("placement.pads", kind = "wire-entry", label = "Pad contacts",
    size = (12, 8), draw = ["M 0 0 L 12 0 L 12 8 L 0 8 Z"],
    regions = {"1": {"rect": (1, 2, 3, 4)}, "2": {"rect": (8, 2, 3, 4)}},
    source = "Illustrative pad contact face; no board tracks or layers")
Component("P1", pins = {"1": Net("signal"), "2": Net("return")}, representations = [face])
endpoint("pads", kind = "pads", contacts = {"1": "P1:1", "2": "P1:2"})
Board()
def layout():
    if placed:
        Layout(placements = {"P1": place((0, 0), rotation = 180)},
            source = "Authored component placement only; no imported board geometry")

layout()
