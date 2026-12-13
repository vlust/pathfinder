"""How METHALOX is built: the umbilical's two hoses, from the skid's tees
to the vehicle's fill couplings."""
load("@hardware/process.star", "Tube")
load("@pf/power.star", "PowerStudy")

# Evaluate simultaneous operation at a 40 °C design ambient.
PowerStudy(ambient = degC(40))

Tube("H-1", station.skid.t301.p2, vehicle.qd101.umbilical, length = mm(8000), pn = bar(40), dn = DN(10))
Tube("H-2", station.skid.t302.p2, vehicle.qd201.umbilical, length = mm(8000), pn = bar(40), dn = DN(10))

System(name = "METHALOX")
