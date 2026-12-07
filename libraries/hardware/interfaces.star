"""Shared logical signal interfaces; physical pin allocations belong to the
types and sheets that use them.

A field part's type states its signal through these, as
`coil = Signal(DigitalOut24V, out = "A1", ret = "A2")`, and a device's type
its channels, `ch1 = Channel(Loop420, p = "2", n = "1")`. An interface is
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
