"""One cabinet whose panel layout is written out part by part, fed from mains,
with two position switches on its field strip.

This is the reference for how a cabinet sheet is written: every part a named
component, no loops, and its layout stated as values, rail by rail. The
other examples explore; this one is the style to follow.

Open CAB-EX and choose Layout: everything there was derived from the `Panel`
in cabinet.layout.star, which names every part and no coordinate. This
sheet says what the plant is; plant.layout.star says it is one system.
"""
load("//interfaces.star", "Ac230")
load("@hardware/interfaces.star", "DigitalIn24V")
load("@hardware/electrical.star", "MainsFeed")
load("@hardware/process.star", "LimitSwitch")

CabinetModule = Module("cabinet.star")

mains = Ac230("mains")
MainsFeed("MAINS", tag = "MAINS", L = mains.L, N = mains.N, PE = mains.PE)

switch1 = DigitalIn24V("switch1")
switch2 = DigitalIn24V("switch2")
LimitSwitch("ZS-1", tag = "ZS-1", contact = switch1)
LimitSwitch("ZS-2", tag = "ZS-2", contact = switch2)

CabinetModule(name = "CAB-EX", mains = mains, in1 = switch1, in2 = switch2)
