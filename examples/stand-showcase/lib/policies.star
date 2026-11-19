"""How this project's cabinets are built where their sheets do not say."""
load("//lib/interfaces.star", "Dc0", "Dc24", "Pe")
load("@pf/colours.star", "BU", "GNYE", "RD", "WH")
load("@pf/layout.star", "LayoutPolicy")
load("@pf/wiring.star", "Star", "TERMINAL_BLOCKS", "WiringPolicy")
load("@hardware/cables.star", "HookupWire")
load("@hardware/phoenix.star", "CD_40X60_CUS", "CLIPFIX_35", "NS_35_7_5_PERF")

# What every rail is cut from, the duct above every rail, the bracket that
# closes a row, and the spacing between things on the plate.
Layout = LayoutPolicy(
    rail = NS_35_7_5_PERF,
    duct = CD_40X60_CUS,
    end = CLIPFIX_35,
    gap = mm(10),
    clearance = mm(10),
    margin = mm(30))

# Wires inside a cabinet are derived from its nets: each lands on the
# nearest free point the layout gives, takes the colour of its net's
# class, and a stranded end gets a ferrule.
Wiring = WiringPolicy(
    conductor = HookupWire,
    gauge = mm2(0.5),
    colour = {Dc24: RD, Dc0: BU, Pe: GNYE},
    default_colour = WH,
    strategy = Star(hub = TERMINAL_BLOCKS))
