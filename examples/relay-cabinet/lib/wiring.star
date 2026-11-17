"""How this project wires a cabinet its sheets do not wire: one policy, stated
once. Red supply, blue return, green-yellow earth, black and blue mains, white
signal. A convention of this project's, not a norm."""
load("@pf/wiring.star", "Star", "WiringPolicy")
load("@hardware/cables.star", "HookupWire")
load("@hardware/ferrules.star", "FERRULES")

ControlWiring = WiringPolicy(
    conductor = HookupWire,
    gauge = mm2(0.75),
    colour = {"dc24v": "RD", "dc0v": "BU", "pe": "GNYE", "ac-l": "BK", "ac-n": "BU"},
    default_colour = "WH",
    strategy = Star(hub = "terminal-block"),
    ends = "ferrule-if-stranded",
    catalogue = FERRULES)
