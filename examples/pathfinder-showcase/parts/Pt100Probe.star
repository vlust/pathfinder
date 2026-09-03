"""Pt100 immersion probe, 2-wire, in a G1/2 thermowell. WIKA TR10-B.

One component, two domains: the RTD pair is electrical, the well is fluidic.
Not a device: it has no firmware. Its software presence comes from whatever
card its RTD pair reaches.
"""

load("//lib/interfaces.star", "Rtd2Wire")
load("@pf/quantities.star", "temperature", "celsius", "DN", "bar")

rtd  = io("rtd", Rtd2Wire)      # electrical
well = io("well", Line)         # fluidic: the volume the tip sits in
tag  = config("tag", str)

Component(
    name = "TT",
    tag  = tag,
    part = Part(mpn = "TR10-B-IICZ", manufacturer = "WIKA"),
    pins = {"1": rtd.p, "2": rtd.n},
    ports = {"tip": fitting(well, thread = "G1/2", pn = bar(100))},
    # The fact the telemetry mapping needs: a channel that reaches `rtd` is
    # measuring this quantity, and the signal gets role "temperature".
    measures = [measure(via = rtd, quantity = temperature, role = "temperature",
                        range = celsius(-200, 600))],
    sim = {"electrical": spice("Pt100", model = "pt100_2w.lib")},
)
