"""The nets and interfaces the methalox project's sheets share.

A circuit has a net at each end of the harness that carries it: the
avionics reads a tank's pressure on its own side, the transmitter drives it
on its own, and the harness's conductors make the two one node. So each
device has its own instance of a circuit, and each receptacle of the
avionics box its own interface.

Where two sheets meet at a connector, what they share is the connector's
face, so that interface lists its cavities: a field is a cavity, `A`, or
`pin1` for cavity 1. Both connectors of the mate take it whole, and what a
cavity carries is said where something lands behind it. An interface with
fields named for what they carry is the circuits inside one sheet, behind
the wall.
"""
load("@hardware/interfaces.star", "DigitalIn24V", "DigitalOut24V", "Loop420", "Rtd2Wire")

"""The station's 24 V DC control supply."""
Dc24 = net(Net, netclass = "dc24v")
"""Its 0 V."""
Dc0 = net(Net, netclass = "dc0v")
"""Protective earth."""
Pe = net(Net, netclass = "pe")
"""Mains line."""
AcL = net(Net, netclass = "ac-l")
"""Mains neutral."""
AcN = net(Net, netclass = "ac-n")
"""The vehicle's 28 V bus, battery positive behind the contactor."""
Bus28 = net(Net, netclass = "dc28v")
"""The vehicle's bus return."""
Bus0 = net(Net, netclass = "dc0v-vehicle")

"""The five cores from CAB-1 to the skid's power socket, in pin order."""
SkidPower = interface(gndp = Dc0, gnds = Dc0, fe = Pe, us = Dc24, up = Dc24)

"""Single-phase mains."""
Ac230 = interface(L = AcL, N = AcN, PE = Pe)

"""The mate of one tank's receptacle on the avionics box, a D38999 13-98,
with the harness's plug. A and B are the pressure loop, supply and return;
C and D the RTD; E the fill valve's coil and F the vent valve's; G their
common return, which a splice in the harness makes one. H, J and K are
spare."""
TankAtBox = interface(A = Net, B = Net, C = Net, D = Net, E = Net, F = Net, G = Net)
"""One tank's circuits inside the avionics box, between the back of its
receptacle and the flight computer."""
TankAtBoard = interface(p_p = Net, p_n = Net, t_p = Net, t_n = Net, fill_out = Net, vent_out = Net, valve_ret = Net)

"""The mate of the avionics box's power receptacle, a D38999 13-98. A and
B are the bus and its return; C and D the contactor coil the avionics
drives, and its return; E and F the RS-485 link to the station, A and B,
and G its screen."""
PowerAtBox = interface(A = Bus28, B = Bus0, C = Net, D = Net, E = Net, F = Net, G = Net)
"""The same circuits inside the avionics box, as the flight computer has
them."""
PowerAtBoard = interface(bus_p = Bus28, bus_n = Bus0, coil_out = Net, coil_ret = Net,
    data_a = Net, data_b = Net, data_screen = Net)

"""The mate of the battery box's receptacle, a D38999 15-97. A and B are
the contactor's coil and its return; D and E the bus and its return, on
size 20 cavities; L and M the charge current and its return, on size 16."""
BatteryAtBox = interface(A = Net, B = Net, D = Bus28, E = Bus0, L = Net, M = Net)

"""The mate of the umbilical at the station's wall, a HEAVYCON B10. 1 and 2
are the charge current and its return; 3 and 4 the RS-485 link, A and B; 5
and 6 the loop the station reads to know the umbilical is mated, its feed
and its signal."""
UmbilicalAtStation = interface(pin1 = Net, pin2 = Net, pin3 = Net, pin4 = Net, pin5 = Net, pin6 = Net)
"""The mate of the umbilical at the vehicle's plate, a D38999 15-97. A and
B are the RS-485 link; C and G the charge current and its return, on size
16 cavities; E and F the present loop's feed and signal."""
UmbilicalAtVehicle = interface(A = Net, B = Net, C = Net, E = Net, F = Net, G = Net)
"""The umbilical's circuits inside the cabinet, behind its wall connector:
charge current, the RS-485 link, and the present loop."""
Umbilical = interface(charge_p = Net, charge_n = Net, data_a = Net, data_b = Net,
    present_feed = Net, present_sig = Net)

"""The mate of the skid's field harness at the cabinet's wall, a HEAVYCON
B10. 1 and 2 are PT-301's loop, supply and return; 3 and 4 PT-302's."""
SkidAtCabinet = interface(pin1 = Net, pin2 = Net, pin3 = Net, pin4 = Net)

"""The umbilical's fluid side: one fill line per propellant."""
Fill = interface(lox = Line, ch4 = Line)
