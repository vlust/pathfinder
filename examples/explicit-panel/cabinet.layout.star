"""How CAB-EX is built: its layout written out part by part.

The parts and their nets are in cabinet.star, and every name it binds is
in scope here. The `Panel` at the end lists every part: which rail it is
on, or that it is screwed to the plate itself, in what order, with which
gaps. No coordinate is written anywhere. `pf-cabinet` derives every
millimetre: each part's position along its rail, or across the plate, from
the datasheet widths of the parts before it, the spacing down the plate
from the tallest part on each rail and on the plate, a duct above every
rail and the filter and below the last, and the end brackets each row asks
for. Rail 1 is at PE, and says so: the feet of X0.PE and X0.PE2 join it,
so the two blocks are one place for the PE conductors to land.

    Plate   Z1
    Rail 1  X0.L X0.N X0.PE X0.PE2 | G1 | F1 | K1 K2 K3 K4
    Rail 2  X1.P1 X1.P2 X1.P3 | X1.M1 X1.M2 X1.M3 X1.B
    Rail 3  X2.1 X2.2 X2.3 X2.4
"""
load("@pf/colours.star", "BK", "BU", "GNYE", "RD", "WH")
load("@pf/layout.star", "Gap", "LayoutPolicy", "Panel", "RIGHT", "Rail", "Row")
load("@pf/wiring.star", "Star", "Wired", "WiringPolicy")
load("@pf/generics.star", "TERMINAL_BLOCK")
load("@hardware/cables.star", "HookupWire")
load("@hardware/phoenix.star", "CD_40X60_CUS", "CLIPFIX_35", "NS_35_7_5_PERF")
load("//interfaces.star", "AcL", "AcN", "Dc0", "Dc24", "Pe")

# --- How this cabinet is built -------------------------------------------------
# What every rail is cut from, the duct above every rail, the bracket that
# closes a row, and the spacing between things on the plate.
Layout = LayoutPolicy(
    rail = NS_35_7_5_PERF,
    duct = CD_40X60_CUS,
    end = CLIPFIX_35,
    gap = mm(10),
    clearance = mm(10),
    margin = mm(30))

# The other wires are derived from the nets, as in relay-cabinet: each
# lands on the nearest free point the layout gives, and stranded ends get a
# ferrule. Mains and earth are 1.5 mm2 by their class, for the 10 A breaker
# that feeds the cabinet; the control side is 0.75 mm2.
Wiring = WiringPolicy(
    conductor = HookupWire,
    gauge = {AcL: mm2(1.5), AcN: mm2(1.5), Pe: mm2(1.5)},
    default_gauge = mm2(0.75),
    colour = {Dc24: RD, Dc0: BU, Pe: GNYE, AcL: BK, AcN: BU},
    default_colour = WH,
    strategy = Star(hub = TERMINAL_BLOCK))

# --- Nets wired heavier than their class ---------------------------------------
# G1's 5 A reaches the fuse unfused: the wire the policy derives there is
# 1.5 mm2, where the rest of +24 V is 0.75 mm2.
Wired(psu_p, gauge = mm2(1.5))

# --- Stated wires ----------------------------------------------------------------
# The fuse feeds the +24 V distribution with one heavier wire, to the first
# block; the policy derives every other wire on +24V-F around it.
w1 = HookupWire("W1", f1.p2, x1_p1.p1, gauge = mm2(1.5), colour = RD)

# --- What the outside lands on -------------------------------------------------
# Mains lands on X0, the field switches on X2; nothing else of this cabinet
# is reached from the plant.
bind(mains, L = x0_l.p1, N = x0_n.p1, PE = x0_pe.p1)
bind(in1, feed = x2_1.p1, sig = x2_2.p1)
bind(in2, feed = x2_3.p1, sig = x2_4.p1)

# --- Where everything goes -----------------------------------------------------
# From the top: the mains filter, screwed to the plate above the mains
# strip it is fed from, then the rails; on each rail, rows from the left. A
# row is parts that stand together, closed by an end bracket at the ends
# `ends` names. The supply needs no brackets of its own; the bus block
# takes one only on its right, because the fuse's bracket already holds
# its left.
Panel(
    z1,
    Rail(
        Row(x0_l, x0_n, x0_pe, x0_pe2),
        Gap(mm(10)),
        Row(g1, ends = None),
        Gap(mm(10)),
        Row(f1),
        Gap(mm(15)),
        Row(k1, k2, k3, k4, ends = RIGHT),
        potential = mains.PE,
    ),
    Rail(
        Row(x1_p1, x1_p2, x1_p3),
        Gap(mm(15)),
        Row(x1_m1, x1_m2, x1_m3, x1_b),
    ),
    Rail(
        Row(x2_1, x2_2, x2_3, x2_4),
    ),
    plate = (mm(400), mm(600)))

Cabinet(name = "CAB-EX", wiring = Wiring, layout = Layout)
