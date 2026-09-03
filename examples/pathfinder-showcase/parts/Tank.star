"""Pressure vessel with named nozzles.

The tank *is* a node: every nozzle is the same connected volume, so the
continuity between nozzles is unconditional. Instruments mount directly on
nozzles, which is why `tk.N2` can be handed to a transmitter with no tube in
between.
"""

load("@pf/quantities.star", "l", "bar", "DN")

nozzles = config("nozzles", list, default = ["N1", "N2", "N3", "N4"])
volume  = config("volume", l)
pn      = config("pn", bar)
tag     = config("tag", str)

ports = {n: io(n, Line) for n in nozzles}

Component(
    name = "TK",
    tag  = tag,
    part = Part(kind = "vessel", spec = {"volume": volume, "pn": pn, "material": "1.4571"}),
    ports = {n: fitting(ports[n], thread = "G1/2", pn = pn) for n in nozzles},
    segments = [segment(ports[nozzles[0]], ports[n], kind = "vessel") for n in nozzles[1:]],
    sim = {"fluidic": volume_node(volume = volume)},
)
