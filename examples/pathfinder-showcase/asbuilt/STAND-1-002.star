"""As-built overlay for stand unit 002.

The base design is not re-run with different arguments and not forked. It
is amended by instance path with the deltas reality imposed and the
per-unit facts the design cannot know. Everything not named is inherited.
The diff of this file is the work order (vision.md, "Monorepo / git").

Evaluating this file yields a second graph with the same signals and the
same telemetry mapping, plus serials, calibrations and true lengths on the
instances that have them. The observability layer reads *this* one.
"""

load("//lib/interfaces.star", "Rtd2Wire")
load("//lib/wiring.star", "wire")
load("@pf/quantities.star", "mm", "mm2", "bar")
Pt100Probe = Module("//parts/Pt100Probe.star")
Cable      = Module("//lib/Cable.star")

base = Design("//plant.star")   # with geometry/STAND-1.star already applied (pathfinder.toml)

amend(base, {
    # Routed the long way round the frame (the geometry overlay said 18 400);
    # shop swapped the loop cable for stock.
    "W-FIELD-1":        {"length": mm(21500)},
    "W-FIELD-1/W2":     {"gauge": mm2(0.75)},
    "PB-201/W":         {"length": mm(2800)},

    # Per-unit facts. Calibration attaches to the component, and the mapping
    # picks it up as one more term in the encoding chain for PT-101.pressure.
    "PT-101":           {"serial": "WK-2026-118842", "calibration": File("./cal/PT-101.json")},
    "TT-101":           {"serial": "WK-2026-091733", "calibration": File("./cal/TT-101.json")},
    "CAB-1/A_RTD":      {"serial": "0001234567"},
    "CAB-1/VDB-1":      {"serial": "VDB-B-0042", "firmware": "vdb-1.3.0+g8f2c1a"},
    "TK-100":           {"serial": "TK-2026-07", "test_pressure": bar(60), "tested": "2026-08-14"},
})

# Adding is also an amendment. A field-added spare probe on the free RTD
# channel is four things reality did, and all four are recorded: the probe,
# its cable to JB-1's spare terminals, a fifth cable in the harness on the
# spare contacts, and a cabinet wire from X1:9-10 to A_RTD channel 1.
# Afterwards `TT-102.temperature` exists on ec:2/ch1 like any other signal,
# and the regenerated W-FIELD-1 test expects contacts 9-10 closed.
add(base, "TT-102",        Pt100Probe(tag = "TT-102", well = base["TK-100"].N2))
add(base, "W105",          Cable(ITF = Rtd2Wire, A = base["TT-102"].rtd, B = base["JB-1"].spare[0],
                                 length = mm(2200)))                # as-built length, so not an estimate
add(base, "W-FIELD-1/W5",  Cable(ITF = Rtd2Wire,
                                 A = Rtd2Wire(p = base["W-FIELD-1/X1"].back.c9, n = base["W-FIELD-1/X1"].back.c10),
                                 B = Rtd2Wire(p = base["W-FIELD-1/X2"].back.c9, n = base["W-FIELD-1/X2"].back.c10),
                                 length = mm(21500)))
add(base, "CAB-1/W_SPARE", wire(base["CAB-1/A_RTD"].inputs[1], Rtd2Wire(p = base["CAB-1/X1"].a[8], n = base["CAB-1/X1"].a[9])))

# Caveat, stated where it bites: values *derived* from what was amended
# (a wire list generated from W2's gauge, say) re-evaluate; values that a
# pattern computed from the original and froze do not. pathfinder.md Q8.
