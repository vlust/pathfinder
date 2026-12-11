"""How the station's cabinets are built where their sheets do not say."""
load("@pf/layout.star", "LayoutPolicy")
load("@pf/wiring.star", "Star", "WiringPolicy")
load("@pf/generics.star", "TERMINAL_BLOCK")
load("@pf/colours.star", "BK", "BU", "GNYE", "RD", "WH")
load("@hardware/cables.star", "HookupWire")
load("@hardware/phoenix.star", "CD_40X60_CUS", "CLIPFIX_35", "NS_35_7_5_PERF")
load("//lib/interfaces.star", "AcL", "AcN", "Dc0", "Dc24", "Pe")

# What every rail is cut from, the duct above every rail, the bracket that
# closes a row, and the spacing between things on the plate.
Layout = LayoutPolicy(
    rail = NS_35_7_5_PERF,
    duct = CD_40X60_CUS,
    end = CLIPFIX_35,
    gap = mm(10),
    clearance = mm(10),
    margin = mm(30))

# A wire takes the colour of its net's class; a stranded end gets a ferrule.
Wiring = WiringPolicy(
    conductor = HookupWire,
    default_gauge = mm2(0.75),
    colour = {Dc24: RD, Dc0: BU, Pe: GNYE, AcL: BK, AcN: BU},
    default_colour = WH,
    strategy = Star(hub = TERMINAL_BLOCK))
