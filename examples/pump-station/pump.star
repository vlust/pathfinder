"""Isolate the pressure transmitter at the pump discharge."""
load("@hardware/process.star", "IsolationValve")
load("@hardware/interfaces.star", "Loop420")

Monitor = Module("pressure.star")
tag = config(str)
length = config(mm)
reading = io(Loop420)
isolation = IsolationValve("HV-" + tag, a = Line("discharge"), b = Line("tap"))
pressure = Monitor("Pressure", tag = tag, length = length, tap = isolation.b, reading = reading)
