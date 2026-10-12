# A view may show a subset of a component's contacts, but never a contact the
# component does not have: the drawing would offer a pin nobody can reach.
load("@pf/components.star", "ComponentType")
load("@pf/drawing.star", "representation")
face = representation("reject.face", kind = "mating-face", size = (10, 10),
    draw = ["M 0 0 L 10 0 L 10 10 L 0 10 Z"],
    regions = {"1": {"circle": (3, 5, 2)}, "9": {"circle": (7, 5, 2)}})
X = ComponentType("reject.X", pins = {"1": Net, "2": Net}, representations = [face])
