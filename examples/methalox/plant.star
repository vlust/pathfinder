"""A methalox vehicle and the station that fuels and charges it, joined by
an umbilical: one project a bench could build from its documents.

    STATION ── W-UMB-1 umbilical, and two hoses ── VEHICLE
      CAB-1 control cabinet        HEAVYCON at the station, D38999 at the vehicle
      SKID-1 fuelling skid
      W-FLD-1 field harness

The vehicle is mil spec, every connector a D38999; the station is
industrial, HEAVYCON on the cabinet's wall. Tanks only: no engine.
"""
load("@hardware/electrical.star", "MainsFeed")
load("@hardware/process.star", "Tube")
load("//lib/interfaces.star", "Ac230", "Fill", "UmbilicalAtStation", "UmbilicalAtVehicle")

Vehicle = Module("vehicle/vehicle.star")
Station = Module("station/station.star")
UmbilicalHarness = Module("umbilical.star")

mains = Ac230("mains")
MainsFeed("MAINS", tag = "MAINS", L = mains.L, N = mains.N, PE = mains.PE)

# The umbilical's mate at each end of it: the station's wall connector and
# the vehicle's plate.
at_station = UmbilicalAtStation("umbilical.station")
at_vehicle = UmbilicalAtVehicle("umbilical.vehicle")
# The umbilical's two hoses, skid to vehicle.
h1 = Tube("H-1", length = mm(8000), pn = bar(40), dn = DN(10))
h2 = Tube("H-2", length = mm(8000), pn = bar(40), dn = DN(10))

Station(name = "STATION", mains = mains, umbilical = at_station, fill = Fill(lox = h1, ch4 = h2))
UmbilicalHarness(name = "W-UMB-1", station = at_station, vehicle = at_vehicle)
Vehicle(name = "VEHICLE", umbilical = at_vehicle, fill = Fill(lox = h1, ch4 = h2))

System(name = "METHALOX")
