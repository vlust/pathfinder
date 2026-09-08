# A region reaching past the drawing is a region nobody can click, so the
# geometry is refused rather than quietly clipped by the viewer.
face = representation("reject.wide", kind = "wire-entry", size = (10, 10),
    draw = ["M 0 0 L 10 0 L 10 10 L 0 10 Z"],
    regions = {"1": {"circle": (9, 5, 2)}})
Component("X1", pins = {"1": Net()}, representations = [face])
