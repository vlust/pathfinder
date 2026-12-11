"""How this project wires a cabinet its sheets do not wire: one policy, stated
once. Red supply, blue return, green-yellow earth, black and blue mains, white
signal. A convention of this project's, not a norm."""
load("//lib/interfaces.star", "AcL", "AcN", "Dc0", "Dc24", "Pe")
load("@pf/colours.star", "BK", "BU", "GNYE", "RD", "WH")
load("@pf/wiring.star", "Star", "WiringPolicy")
load("@pf/generics.star", "TERMINAL_BLOCK")
load("@hardware/cables.star", "HookupWire")

ControlWiring = WiringPolicy(
    conductor = HookupWire,
    default_gauge = mm2(0.75),
    colour = {Dc24: RD, Dc0: BU, Pe: GNYE, AcL: BK, AcN: BU},
    default_colour = WH,
    strategy = Star(hub = TERMINAL_BLOCK))
