"""Routing overlay for STAND-1, written back from CAD.

This is the file that answers "where does Pathfinder stop and CAD start"
(pathfinder.md §9). Pathfinder emitted the harness: contacts, cable specs,
segregation constraints, and *estimated* lengths marked `geometry(...)`.
The harness was routed in 3D CAD against those constraints, and what came
back is only what is a function of position: lengths, branch points, clamp
positions. It is an overlay by instance path, the same mechanism as the
as-built file, applied first (see pathfinder.toml, [overlays]).

Nothing in here is authored by a person. The exporter in the CAD tool wrote
it, and it is checked in next to the design so the diff shows what routing
changed. When a solver replaces the routing step it writes this same file.
"""

load("@pf/quantities.star", "mm")

base = Design("//plant.star")

amend(base, {
    # Routed lengths replace the estimates. The Cable module marked these
    # as geometry, so a value here is expected; a routed length missing for
    # any geometry(...) attribute is a warning at export.
    "W-FIELD-1":        {"length": mm(18400)},
    "W-FIELD-1/W1":     {"branch_at": mm(17900)},       # RTD pair leaves the trunk early at the JB
    "W101":             {"length": mm(2650)},
    "W102":             {"length": mm(2100)},
    "W104":             {"length": mm(3250)},
    "PB-201/W":         {"length": mm(2050)},

    # Tubes are segments too; their routed lengths are geometry as well.
    "L-001":            {"length": mm(1620)},
    "L-006":            {"length": mm(3400)},

    # Panel layout wrote back the rail positions it chose within the
    # design's rail assignment. Order on R2 is the EtherCAT chain order and
    # was a constraint, not a choice.
    "CAB-1":            {"rail_positions": File("./CAB-1.panel.json")},
    "W-FIELD-1":        {"clamps": [mm(400), mm(6000), mm(12000), mm(17500)]},
})
