"""How RACK-19 is built: its elevation written out unit by unit.

The parts and their nets are in rack.star. A rack's posts are fixed mount
points, so the sheet names the unit each thing takes from, counted from U1
at the bottom, and its part says how many it takes. Nothing else is a
position: what is on a rail is listed in order, what stands on the shelf in
stacks, and `pf-cabinet` derives every millimetre.

    front U20-U23  DIN panel: a duct on its first rail mount;
                   X0 | G1 | F1 | X1 on its second
    front U12      shelf: M2 on M1 on the stand H1, and M4 on M3
    rear  U22      Q0, the mains inlet
"""
load("@pf/colours.star", "BK", "BU", "GNYE", "RD", "WH")
load("@pf/layout.star", "Duct", "Gap", "LayoutPolicy", "Rail", "Row")
load("@pf/rack.star", "Elevation", "Stack", "U", "Unit")
load("@pf/wiring.star", "Star", "WiringPolicy")
load("@pf/generics.star", "TERMINAL_BLOCK")
load("@hardware/cables.star", "HookupWire")
load("@hardware/phoenix.star", "CD_40X60_CUS", "CLIPFIX_35")
load("//hardware.star", "DIN_PANEL_4U", "RACK_24U_600", "SHELF_1U")
load("//interfaces.star", "AcL", "AcN", "Dc0", "Dc24", "Pe")

# --- How this rack is built --------------------------------------------------------
# The bracket that closes a row, and the spacing on a rail. The panel's
# rails are its own, and its duct is the one the elevation states.
Layout = LayoutPolicy(end = CLIPFIX_35, gap = mm(10), margin = mm(30))

# Every wire is derived from the nets: each lands on the nearest free point
# the elevation gives, and stranded ends get a ferrule.
Wiring = WiringPolicy(
    conductor = HookupWire,
    default_gauge = mm2(0.75),
    colour = {Dc24: RD, Dc0: BU, Pe: GNYE, AcL: BK, AcN: BU},
    default_colour = WH,
    strategy = Star(hub = TERMINAL_BLOCK))

# --- Stated wires ----------------------------------------------------------------
# The fuse feeds the +24 V distribution with one heavier wire.
HookupWire("W1", f1.p2, x1_p1.p1, gauge = mm2(1.5), colour = RD)

# --- What the outside lands on -------------------------------------------------
# The mains cord, on Q0 at the rear.
bind(mains, q0)

# --- Where everything goes -----------------------------------------------------
# Each unit from the lowest unit it takes. The panel's first rail mount
# carries a duct, its second the parts, a row closed by end brackets where
# `ends` says; the supply needs none of its own. On the shelf, each stack
# from the bottom, the stacks from the left.
Elevation(RACK_24U_600,
    front = [
        Unit(U(20), DIN_PANEL_4U,
            Duct(CD_40X60_CUS),
            Rail(
                Row(x0_l, x0_n, x0_pe),
                Row(g1, ends = None),
                Row(f1),
                Row(x1_p1, x1_p2, x1_m1, x1_m2),
                potential = mains.PE,
            )),
        Unit(U(12), SHELF_1U, Stack(h1, m1, m2), Gap(mm(20)), Stack(m3, m4)),
    ],
    rear = [Unit(U(22), q0)])

Rack(name = "RACK-19", wiring = Wiring, layout = Layout)
