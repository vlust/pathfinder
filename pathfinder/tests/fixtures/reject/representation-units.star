# A drawing with no unit we can measure cannot be compared against a contact
# specified in one, so an unknown unit is refused rather than assumed.
face = representation("reject.inches", kind = "footprint", size = (10, 10), units = "in",
    draw = ["M 0 0 L 10 0 L 10 10 L 0 10 Z"])
Component("X1", pins = {"1": Net()}, representations = [face])
