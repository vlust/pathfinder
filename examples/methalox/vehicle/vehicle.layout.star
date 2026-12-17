"""How the vehicle is built: each line's tube, and what the station
reaches of it: the fill couplings and the harness's umbilical plate."""
load("@hardware/process.star", "Tube")

# --- Lines -----------------------------------------------------------------------------
Tube("L-101", qd101.vehicle, fv101_valve.a, length = mm(600), pn = bar(40), dn = DN(10))
Tube("L-102", tk101.N1, fv101_valve.b, length = mm(300), pn = bar(40), dn = DN(10))
Tube("L-103", tk101.N4, vv102_valve.a, length = mm(200), pn = bar(40))
Tube("L-104", vv102_valve.b, lox_vent.port, length = mm(400), pn = bar(40))
Tube("L-201", qd201.vehicle, fv201_valve.a, length = mm(900), pn = bar(40), dn = DN(10))
Tube("L-202", tk201.N1, fv201_valve.b, length = mm(300), pn = bar(40), dn = DN(10))
Tube("L-203", tk201.N4, vv202_valve.a, length = mm(200), pn = bar(40))
Tube("L-204", vv202_valve.b, lch4_vent.port, length = mm(400), pn = bar(40))

Place(oxygen.pressure.sensor, oxygen.temperature.sensor,
      fuel.pressure.sensor, fuel.temperature.sensor)
bind(fill, lox = qd101.umbilical, ch4 = qd201.umbilical)
bind(umbilical, harness.umbilical)
System(name = "VEHICLE")
