"""The nets and interfaces the methalox project's sheets share.

A circuit has a net at each end of the harness that carries it: the
avionics reads a tank's pressure on its own side, the transmitter drives it
on its own, and the harness's conductors make the two one node. So each
device has its own instance of a circuit, and each receptacle of the
avionics box its own interface.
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

"""Single-phase mains."""
Ac230 = interface(L = AcL, N = AcN, PE = Pe)

"""One tank's circuits where the avionics box meets them, on one
receptacle: pressure loop, RTD, the fill and vent valve coils, and their
common return, which a splice in the harness makes one."""
TankAtBox = interface(p_p = Net, p_n = Net, t_p = Net, t_n = Net, fill_out = Net, vent_out = Net, valve_ret = Net)

"""What the avionics box's power receptacle carries: the bus, the
contactor coil the avionics drives, and the RS-485 link to the station
with its screen."""
PowerAtBox = interface(bus_p = Bus28, bus_n = Bus0, coil_out = Net, coil_ret = Net,
    data_a = Net, data_b = Net, data_screen = Net)

"""What the battery box's receptacle carries."""
BatteryAtBox = interface(bus_p = Bus28, bus_n = Bus0, charge_p = Net, charge_n = Net, coil_out = Net, coil_ret = Net)

"""The umbilical's electrical side: charge current, the RS-485 link, and the
loop the station reads to know the umbilical is mated."""
Umbilical = interface(charge_p = Net, charge_n = Net, data_a = Net, data_b = Net,
    present_feed = Net, present_sig = Net)

"""The umbilical's fluid side: one fill line per propellant."""
Fill = interface(lox = Line, ch4 = Line)
