"""2/2-way solenoid valve, normally closed, 24 VDC coil. Bürkert 6013.

Spans two domains and declares the behaviour that relates them. Continuity
through a component is never assumed (pathfinder.md §2): without the
`passage` line the fluid ports a and b would be two unrelated nodes forever.
"""

load("//lib/interfaces.star", "DigitalOut24V")
load("@pf/behaviour.star", "passage", "energised")
load("@pf/quantities.star", "W", "bar", "DN", "ms")

coil = io("coil", DigitalOut24V)   # electrical
a    = io("a", Line)               # fluidic, inlet
b    = io("b", Line)               # fluidic, outlet
tag  = config("tag", str)

Component(
    name = "FV",
    tag  = tag,
    part = Part(mpn = "6013-A-2,0-FKM-MS-G1/4-24VDC", manufacturer = "Bürkert"),
    pins = {"1": coil.out, "2": coil.ret},
    ports = {
        "a": fitting(a, thread = "G1/4", dn = DN(2), pn = bar(16)),
        "b": fitting(b, thread = "G1/4", dn = DN(2), pn = bar(16)),
    },
    ratings = {"coil": W(8), "response": ms(20)},
    behaviours = [passage(a, b, when = energised(coil))],
    # What a channel that reaches `coil` is doing: commanding this valve.
    actuates = [actuator(via = coil, role = "cmd")],
    sim = {
        "electrical": spice("L_coil", model = "coil_24v_8w.lib"),
        "fluidic":    orifice(cv = 0.12, when = energised(coil)),
    },
)
