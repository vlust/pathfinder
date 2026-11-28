"""How the cabinet is built where its sheet does not say."""
load("@pf/layout.star", "LayoutPolicy")
load("@pf/wiring.star", "Star", "TERMINAL_BLOCKS", "WiringPolicy")
load("@pf/colours.star", "BK", "BU", "GNYE", "OG", "RD", "WH")
load("@hardware/cables.star", "HookupWire")
load("@hardware/phoenix.star", "CD_40X60_CUS", "CLIPFIX_35", "NS_35_7_5_PERF")
load("//lib/interfaces.star", "AcL", "Dc0", "Dc24", "Dc24Stop", "Pe")

# What every rail is cut from, the duct above every rail, the bracket that
# closes a row, and the spacing between things on the plate.
Layout = LayoutPolicy(
    rail = NS_35_7_5_PERF,
    duct = CD_40X60_CUS,
    end = CLIPFIX_35,
    gap = mm(10),
    clearance = mm(10),
    margin = mm(30))

# The control wiring: a wire takes the colour of its net's class, the 24 V
# behind the emergency stop orange; a stranded end gets a ferrule. Its one
# gauge, 0.75 mm², is a control wire's: the mains, the drive's and the
# supply's power wiring is larger and stated on the cabinet's sheet.
Wiring = WiringPolicy(
    conductor = HookupWire,
    gauge = mm2(0.75),
    colour = {Dc24: RD, Dc24Stop: OG, Dc0: BU, Pe: GNYE, AcL: BK},
    default_colour = WH,
    strategy = Star(hub = TERMINAL_BLOCKS))
