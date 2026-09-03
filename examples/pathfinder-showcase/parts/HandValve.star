"""Manual ball valve. A conditional passage whose condition is a person."""

load("@pf/behaviour.star", "passage", "manual")
load("@pf/quantities.star", "bar", "DN")

a   = io("a", Line)
b   = io("b", Line)
tag = config("tag", str)

Component(
    name = "HV",
    tag  = tag,
    part = Part(mpn = "SS-43GS6", manufacturer = "Swagelok"),
    ports = {
        "a": fitting(a, thread = "G1/4", dn = DN(6), pn = bar(250)),
        "b": fitting(b, thread = "G1/4", dn = DN(6), pn = bar(250)),
    },
    behaviours = [passage(a, b, when = manual("open"))],
)
