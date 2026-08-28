"""Reusable functions which create physical topology."""

load("//:catalog.star", "Cable", "Relay24V")
load("@pathfinder//core:graph.star", "connect", "subsystem")
load("@pathfinder//types:units.star", "mm2")

def battery_switching_circuit(name, battery, output, route):
    relay = Relay24V(refdes = route.allocate_refdes("K"))
    field_cable = Cable(
        id = route.allocate_cable_id("W"),
        conductors = 2,
        gauge = mm2(0.75),
    )

    connect(output, relay.coil)
    connect(relay.contact, field_cable.end_a)
    connect(field_cable.end_b, battery.switching)

    # Both components stay visible in the graph, BOM, drawings, and trace views.
    return subsystem(name = name, components = [relay, field_cable])
