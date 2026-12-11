"""How this project wires a cabinet its sheets do not wire.

One policy for the project, stated once: every cabinet that names it, and
every assembly inside one that states none of its own, is wired by it. The
colours are this project's convention (red supply, blue return, white
signal), not a norm; a project following EN 60204-1 writes other words here
and every cabinet follows.
"""
load("//lib/interfaces.star", "Dc0", "Dc24", "Pe")
load("@pf/colours.star", "BU", "GNYE", "RD", "WH")
load("@pf/wiring.star", "Star", "WiringPolicy")
load("@pf/generics.star", "TERMINAL_BLOCK")
load("@hardware/cables.star", "HookupWire")

ControlWiring = WiringPolicy(
    conductor = HookupWire,
    default_gauge = mm2(0.5),
    colour = {Dc24: RD, Dc0: BU, Pe: GNYE},
    default_colour = WH,
    # A net that reaches several groups of points is wired as a star
    # from the terminal block with the most free points.
    strategy = Star(hub = TERMINAL_BLOCK))
