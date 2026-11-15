"""Shared logical signal interfaces; physical pin allocations belong to the sheets that use them."""
Rtd2Wire = interface(p = Net, n = Net)
Loop420 = interface(p = Net, n = Net)
DigitalOut24V = interface(out = Net, ret = Net)
