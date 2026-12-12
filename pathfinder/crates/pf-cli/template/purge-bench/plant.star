"""A purge bench: nitrogen from a bottle, through a regulator and a hand
valve, is let into a vent line by a solenoid valve while a push button is
held, and a lamp shows the valve is driven.

This is the starting point `pf new` writes. Change it, and the workspace
shows the change against the last commit, drawn and in the sheets.
"""
load("@parts/bench.star", "Battery", "GasBottle", "HandValve", "Lamp", "PressureRegulator",
     "PushButton", "SolenoidValve", "Vent")

# --- The gas line --------------------------------------------------------------
supply = Line("supply")
regulated = Line("regulated")
isolated = Line("isolated")
purge = Line("purge")

n2 = GasBottle("N2", pressure = bar(200), port = supply)
pr1 = PressureRegulator("PR1", outlet_pressure = bar(4), inlet = supply, outlet = regulated)
hv1 = HandValve("HV1", a = regulated, b = isolated)
vent = Vent("VENT", port = purge)

# --- The control circuit -------------------------------------------------------
plus = Net("+24V")
drive = Net("DRIVE")
zero = Net("0V")

b1 = Battery("B1", voltage = V(24), p = plus, n = zero)
s1 = PushButton("S1", a = plus, b = drive)
sv1 = SolenoidValve("SV1", a = isolated, b = purge, A1 = drive, A2 = zero)
h1 = Lamp("H1", a = drive, b = zero)
