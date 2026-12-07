"""Each net of Wire.star is one conductor, from X1 to X2."""

load("@pf/components.star", "Attribute", "ConductorType")
load("@pf/quantities.star", "mm", "mm2")

Wire = ConductorType("fixture.Wire", attributes = {"gauge": Attribute(mm2), "length": Attribute(mm)},
    part = Part(kind = "conductor"))

Wire("W1.1", source["1"], sink["1"], gauge = mm2(0.5), length = mm(2500))
Wire("W1.2", source["2"], sink["2"], gauge = mm2(0.5), length = mm(2500))
