"""A methalox vehicle and the station that fuels and charges it, joined by
an umbilical: one project a bench could build from its documents.

    STATION ── W-UMB-1 umbilical, and two hoses ── VEHICLE
      CAB-1 control cabinet        HEAVYCON at the station, D38999 at the vehicle
      SKID-1 fuelling skid
      W-FLD-1 field harness

The vehicle is mil spec, every connector a D38999; the station is
industrial, HEAVYCON on the cabinet's wall. Tanks only: no engine.
"""
load("@hardware/heavycon.star", "Heavycon", "HC_STA_B10_HLFD", "HC_B10_I_CT_M")
load("@hardware/d38999.star", "D38999", "PLUG", "SOCKETS", "KEY_N", "A_15_97")
load("@hardware/electrical.star", "MainsFeed")
load("//lib/interfaces.star", "Ac230", "Fill", "UmbilicalAtStation", "UmbilicalAtVehicle")

Vehicle = Module("vehicle/vehicle.star")
Station = Module("station/station.star")

mains = Ac230("mains")
MainsFeed("MAINS", tag = "MAINS", L = mains.L, N = mains.N, PE = mains.PE)

# The umbilical's mate at each end of it: the station's wall connector and
# the vehicle's plate.
at_station = UmbilicalAtStation("umbilical.station")
at_vehicle = UmbilicalAtVehicle("umbilical.vehicle")
# The umbilical's two hoses, skid to vehicle, by their line numbers; the
# hoses themselves are plant.layout.star.
fill = Fill(lox = Line("H-1"), ch4 = Line("H-2"))

station = Station(name = "STATION", mains = mains, umbilical = at_station, fill = fill)
vehicle = Vehicle(name = "VEHICLE", umbilical = at_vehicle, fill = fill)

# Each circuit inside, station end to vehicle end, named for the wire
# that carries it.
w1, w2, w3, w4, w5, w6 = [Net("W%d" % n) for n in range(1, 7)]

# --- Station end ---------------------------------------------------------------------------
x1 = Heavycon("X1", housing = HC_STA_B10_HLFD, insert = HC_B10_I_CT_M,
    face = at_station,
    back1 = w1, back2 = w2, back3 = w3, back4 = w4, back5 = w5, back6 = w6,
    back7 = NotConnected(), back8 = NotConnected(), back9 = NotConnected(), back10 = NotConnected(),
    backPE = NotConnected(), purpose = "to CAB-1 X11")

# --- Vehicle end ---------------------------------------------------------------------------
p1 = D38999("P1", style = PLUG, arrangement = A_15_97, contacts = SOCKETS, key = KEY_N,
    face = at_vehicle,
    backC = w1, backG = w2, backA = w3, backB = w4, backE = w5, backF = w6,
    backD = NotConnected(), backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(),
    backL = NotConnected(), backM = NotConnected(), purpose = "to the vehicle's umbilical plate")
