"""Bound physical pad identities, without imported board geometry."""
load("@pf/components.star", "ComponentType")
load("@pf/drawing.star", "representation")
face = representation("placement.pads", kind = "wire-entry", label = "Pad contacts",
    size = (12, 8), draw = ["M 0 0 L 12 0 L 12 8 L 0 8 Z"],
    regions = {"1": {"rect": (1, 2, 3, 4)}, "2": {"rect": (8, 2, 3, 4)}},
    source = "Illustrative pad contact face; no board tracks or layers")
Pads = ComponentType("placement.Pads", pins = {"1": Net, "2": Net}, representations = [face])
Pads("P1", pins = {"1": Net("signal"), "2": Net("return")})
Board()
