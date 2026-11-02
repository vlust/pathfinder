"""How this project wires a cabinet its sheets do not wire.

One policy for the project, stated once: every cabinet that names it, and
every assembly inside one that states none of its own, is wired by it. The
colours are this project's convention (red supply, blue return, white
signal), not a norm; a project following EN 60204-1 writes other words here
and every cabinet follows.
"""
load("@pf/wiring.star", "Star", "WiringPolicy")
load("@hardware/cables.star", "HookupWire")
load("@hardware/ferrules.star", "FERRULES")

ControlWiring = WiringPolicy(
    wire = HookupWire,
    gauge = mm2(0.5),
    colour = {"dc24v": "RD", "dc0v": "BU", "pe": "GNYE"},
    default_colour = "WH",
    # A potential that reaches several groups of points is wired as a star
    # from the terminal block with the most free points.
    strategy = Star(hub = "terminal-block"),
    # A stranded end takes a ferrule from the generic DIN 46228 range; a
    # solid one goes in bare where the clamp allows it.
    ends = "ferrule-if-stranded",
    catalogue = FERRULES)
