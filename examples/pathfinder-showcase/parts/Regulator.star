"""Dome-loaded pressure regulator. Reduces to a fixed outlet pressure.

Its two ports are *different* nodes with different pressure classes; the
fluidic domain rule "ports on one node agree on PN" is exactly what keeps
a PN250 supply node from silently reaching PN40 equipment downstream.
"""

load("@pf/quantities.star", "bar", "DN")

inlet  = io("inlet", Line)
outlet = io("outlet", Line)
setpoint = config("outlet_pressure", bar)
tag    = config("tag", str)

Component(
    name = "PR",
    tag  = tag,
    part = Part(mpn = "LR-1/4-D-MINI", manufacturer = "Festo"),
    ports = {
        "inlet":  fitting(inlet,  thread = "G1/4", dn = DN(6), pn = bar(250)),
        "outlet": fitting(outlet, thread = "G1/4", dn = DN(6), pn = bar(40)),
    },
    properties = {"outlet_pressure": setpoint},
    sim = {"fluidic": regulator(p_out = setpoint)},
)
