"""The fixture arm's own parts: its pedestal and links, its reservoir, and
the plain conductor and field terminal it is wired with. Geometry and
masses are stage 1's hand-written arm (`tests/arm.rs`), so the two can be
compared; they are a test's, not a design's. The cylinders' eye-to-eye
lengths are not: they are RE 17332's for the parts typed (C-1 400 mm stroke,
950 mm retracted), longer than `arm.rs` assumes, so this arm starts at a
shorter stroke than that one.
"""
load("@pf/components.star", "Attribute", "ComponentType", "ConductorType")
load("@pf/specs.star", "Landing")
load("@hardware/mechanics.star", "link_type", "pedestal_type")
load("@hardware/hydraulics.star", "reservoir_type")
load("@hardware/media.star", "HLP46")

"""The pedestal: J1 1.2 m up, the boom cylinder's clevis low in front."""
Pedestal = pedestal_type("fixture.Pedestal", {"j1": (mm(0), mm(1200)), "c1": (mm(350), mm(400))})
"""The boom, in its own frame from J1."""
Boom = link_type("fixture.Boom", {"j1": (mm(0), mm(0)), "j2": (mm(2000), mm(0)),
                                  "c1": (mm(800), mm(-200)), "c2": (mm(500), mm(250))})
"""The stick, in its own frame from J2: the cylinder's lever behind J2."""
Stick = link_type("fixture.Stick", {"j2": (mm(0), mm(0)), "c2": (mm(-300), mm(50)), "tip": (mm(1500), mm(0))})
"""The power unit's reservoir, of hydraulic oil."""
Reservoir = reservoir_type("fixture.Reservoir", HLP46)

_POINT = Landing(source = "a fixture's terminal point")
"""A plain copper conductor."""
Wire = ConductorType("fixture.Wire", attributes = {"length": Attribute(mm, required = True),
    "gauge": Attribute(mm2, default = mm2(0.5))})
"""A field terminal: the cabinet's conductor lands on a, the field device is on b."""
Terminal = ComponentType("fixture.Terminal", pins = {"a": "1", "b": "2"}, nets = [["1", "2"]],
    landing = {"a": _POINT})
