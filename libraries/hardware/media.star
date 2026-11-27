"""Fluids as a simulation needs them: each a liquid at its normal boiling
point and its vapour, the numbers rounded from NIST's fluid property tables
(webbook.nist.gov, saturation properties at 1.01325 bar).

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
