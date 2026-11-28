"""Shared logical signal interfaces; physical pin allocations belong to the
types and sheets that use them.

A field device's type takes its circuit in one argument through these, as
`coil = Pins(DigitalOut24V, out = "A1", ret = "A2")`, and an interface is
told apart by where it is declared: a sheet loads these to pass one.
"""
"""A two-wire RTD: its two leads."""
Rtd2Wire = interface(p = Net, n = Net)
"""A two-wire 4-20 mA loop: supply and return."""
Loop420 = interface(p = Net, n = Net)
"""A 24 V DC output driving a load: the switched output and its return."""
DigitalOut24V = interface(out = Net, ret = Net)
"""A 24 V DC input read through a contact: the feed and the signal back."""
DigitalIn24V = interface(feed = Net, sig = Net)
"""A ±10 V or 0-10 V analog signal driven into a load: the output and its
reference. An analog output channel speaks it, and a command input takes it
(a proportional valve's command, a drive's speed reference)."""
AnalogOut10V = interface(out = Net, ret = Net)
"""A three-wire 4-20 mA sensor: its +24 V supply, its 0 V, and the signal
current it sources into an input, which returns through the 0 V."""
Sensor420 = interface(supply = Net, zero = Net, signal = Net)
"""Three-phase power: the three line conductors, U, V and W. A drive's motor
terminals put it out (`Feed`) and a motor's winding takes it (`Fed`); the
compile traces it phase by phase along the wiring and never simulates the
waveform."""
ThreePhase = interface(u = Net, v = Net, w = Net)
