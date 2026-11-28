"""Fluids as a simulation needs them. The cryogens are each a liquid at its
normal boiling point and its vapour, the numbers rounded from NIST's fluid
property tables (webbook.nist.gov, saturation properties at 1.01325 bar).
A hydraulic oil is a liquid at its working temperature: its density, bulk
modulus and viscosity.

A supply's type states the medium it puts on its line; every part on that
line reads it from there.
"""
load("@pf/sim.star", "Medium")

"""Liquid oxygen at its normal boiling point."""
LOX = Medium("liquid oxygen", rho = 1141, R_gas = 259.8, T_boil = 90.19, h_vap = 213e3,
    source = "NIST saturation properties of oxygen at 1.01325 bar, rounded")
"""Liquid methane at its normal boiling point."""
LCH4 = Medium("liquid methane", rho = 422, R_gas = 518.3, T_boil = 111.67, h_vap = 510e3,
    source = "NIST saturation properties of methane at 1.01325 bar, rounded")

"""Mineral hydraulic oil, ISO VG 46, at 40 °C: the grade hydraulics data
sheets state their curves in (Rexroth's RE 29061 measures with HLP46 at
40 °C). Its viscosity is the grade's definition: ISO 3448 makes VG 46 a
kinematic viscosity of 46 mm²/s at 40 °C (41.4 to 50.6), which at 870
kg/m³ is 0.040 Pa s. The density and the bulk modulus are typical of a
mineral HLP oil and assumed: no product's data sheet was read, and a
machine's oil states its own. The bulk modulus is the oil's, free of air;
entrained air softens it at low pressure, which the cylinder models, and a
hose's wall softens it further, which nothing here models."""
HLP46 = Medium("hydraulic oil ISO VG 46 at 40 °C", rho = 870, K = 1.4e9, mu = 0.040,
    source = "ISO 3448 VG 46: 46 mm²/s at 40 °C; density 870 kg/m³ and bulk modulus 1.4 GPa typical of mineral HLP oil, assumed")
