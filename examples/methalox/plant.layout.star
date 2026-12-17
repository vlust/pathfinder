"""How METHALOX is built: the umbilical's two hoses, from the skid's tees
to the vehicle's fill couplings."""
load("@hardware/process.star", "Tube")
load("@pf/power.star", "PowerStudy")

# Evaluate simultaneous operation at a 40 °C design ambient.
PowerStudy(ambient = degC(40))

Tube("H-1", station.fill.lox, vehicle.fill.lox, length = mm(8000), pn = bar(40), dn = DN(10))
Tube("H-2", station.fill.ch4, vehicle.fill.ch4, length = mm(8000), pn = bar(40), dn = DN(10))

System(name = "METHALOX")
