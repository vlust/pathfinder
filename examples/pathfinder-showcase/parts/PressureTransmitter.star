"""Pressure transmitter, 4-20 mA two-wire, 0-60 bar. WIKA A-10.

The asymmetry from pathfinder.md §7 in one file: this is *not* a device. It
has no channels and no address. The card that reads the loop has the channel;
this component only says how to turn milliamps into bar.
"""

load("//lib/interfaces.star", "Loop420")
load("@pf/quantities.star", "pressure", "current", "bar", "mA")

loop    = io("loop", Loop420)     # electrical
process = io("process", Line)     # fluidic
tag     = config("tag", str)

Component(
    name = "PT",
    tag  = tag,
    part = Part(mpn = "A-10-60BAR-4-20", manufacturer = "WIKA"),
    pins = {"1": loop.p, "2": loop.n},
    ports = {"process": fitting(process, thread = "G1/4", pn = bar(120))},
    measures = [measure(via = loop, quantity = pressure, role = "pressure",
                        # composed with the card's encoding in the mapping:
                        # i16 -> 4-20 mA -> 0-60 bar
                        scale = linear(current, mA(4, 20), pressure, bar(0, 60)))],
)
