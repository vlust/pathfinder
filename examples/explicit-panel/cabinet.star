"""A small control cabinet whose layout is written out part by part.

Every part is one named component, and the `Panel` at the end lists every
one of them by name: which rail it is on, in what order, with which gaps.
No coordinate is written anywhere. `pf-cabinet` derives every millimetre:
each part's position along its rail from the datasheet widths of the parts
before it, the spacing of the rails from the tallest part on each, a duct
above every rail and below the last, and the end brackets each row asks for.

    Rail 1  X0.L X0.N X0.PE | G1 | F1 | K1 K2 K3 K4
    Rail 2  X1.P1 X1.P2 X1.P3 | X1.M1 X1.M2 X1.M3
    Rail 3  X2.1 X2.2 X2.3 X2.4
"""
load("@pf/layout.star", "Gap", "LayoutPolicy", "Panel", "Rail", "Row")
load("@pf/wiring.star", "Star", "WiringPolicy")
load("@hardware/cables.star", "HookupWire")
load("@hardware/ferrules.star", "FERRULES")
load("@hardware/beckhoff.star", "EK1100", "EL1008", "EL2008", "EL9011")
load("@hardware/phoenix.star", "CD_40X60_CUS", "CLIPFIX_35", "FBS_2_5", "NS_35_7_5_PERF",
     "PT_2_5", "PT_2_5_BU", "PT_2_5_PE", "PT_4_HESI", "QUINT4_PS_1AC_24DC_5")
load("//interfaces.star", "Ac230", "Dc0", "Dc24", "DigitalIn24V", "Pe")

mains = io("mains", Ac230)
in1 = io("in1", DigitalIn24V)
in2 = io("in2", DigitalIn24V)

# --- Nets ----------------------------------------------------------------------
psu_p = Dc24("+24V")
fused = Dc24("+24V-F")
zero_v = Dc0("0V")
pe_rail = Pe("PE-RAIL")
pc_24v = Net("PC24")
pc_0v = Net("PC0")

# --- Rail 1: mains in, supply, fuse, EtherCAT block ------------------------------
x0_l = PT_2_5("X0.L", p1 = mains.L, purpose = "mains L")
x0_n = PT_2_5_BU("X0.N", p1 = mains.N, purpose = "mains N")
x0_pe = PT_2_5_PE("X0.PE", p1 = mains.PE, rail = pe_rail, purpose = "protective earth")
g1 = QUINT4_PS_1AC_24DC_5("G1", L = mains.L, N = mains.N, PE = mains.PE, p = psu_p, n = zero_v,
    purpose = "24 V DC control supply")
f1 = PT_4_HESI("F1", p1 = psu_p, p2 = fused, purpose = "24 V DC control circuit fuse")
k1 = EK1100("K1", us_p = fused, up_p = fused, us_n = zero_v, up_n = zero_v,
    pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
k2 = EL1008("K2", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
k3 = EL2008("K3", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
k4 = EL9011("K4")

# --- Rail 2: 24 V distribution ---------------------------------------------------
# Three gray blocks are the +24 V rail and three blue ones the 0 V rail. A
# two-way bridge between each neighbouring pair commons them; it sits in the
# blocks' bridge slots, so it is placed with them and never listed on a rail.
# A bridge is metal, not a statement: the sheet puts each block on its net,
# both clamps at once, and a conductor lands on whichever is free.
x1_p1 = PT_2_5("X1.P1", p = fused, purpose = "+24 V distribution")
x1_p2 = PT_2_5("X1.P2", p = fused, purpose = "+24 V distribution")
x1_p3 = PT_2_5("X1.P3", p = fused, purpose = "+24 V distribution")
x1_m1 = PT_2_5_BU("X1.M1", p = zero_v, purpose = "0 V distribution")
x1_m2 = PT_2_5_BU("X1.M2", p = zero_v, purpose = "0 V distribution")
x1_m3 = PT_2_5_BU("X1.M3", p = zero_v, purpose = "0 V distribution")
FBS_2_5("X1.BP1", p1 = x1_p1.bridge, p2 = x1_p2.bridge)
FBS_2_5("X1.BP2", p1 = x1_p2.bridge, p2 = x1_p3.bridge)
FBS_2_5("X1.BM1", p1 = x1_m1.bridge, p2 = x1_m2.bridge)
FBS_2_5("X1.BM2", p1 = x1_m2.bridge, p2 = x1_m3.bridge)

# --- Rail 3: field strip ---------------------------------------------------------
# Each switch is fed from +24 V on one block and returns into its input on
# the next.
x2_1 = PT_2_5("X2.1", p1 = in1.feed, p2 = fused, purpose = "switch 1 feed")
x2_2 = PT_2_5("X2.2", p1 = in1.sig, p2 = k2.in1, purpose = "switch 1 signal")
x2_3 = PT_2_5("X2.3", p1 = in2.feed, p2 = fused, purpose = "switch 2 feed")
x2_4 = PT_2_5("X2.4", p1 = in2.sig, p2 = k2.in2, purpose = "switch 2 signal")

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

# The wires are derived from the nets above, as in relay-cabinet: each
# lands on the nearest free point the layout gives, and stranded ends get a
# ferrule.
Wiring = WiringPolicy(
    conductor = HookupWire,
    gauge = mm2(0.75),
    colour = {"dc24v": "RD", "dc0v": "BU", "pe": "GNYE", "ac-l": "BK", "ac-n": "BU"},
    default_colour = "WH",
    strategy = Star(hub = "terminal-block"),
    ends = "ferrule-if-stranded",
    catalogue = FERRULES)

# --- Where everything goes -----------------------------------------------------
# Rails from the top; on each rail, rows from the left. A row is parts that
# stand together, closed by an end bracket at the ends `ends` names. The
# supply needs no brackets of its own; the bus block takes one only on its
# right, because the fuse's bracket already holds its left.
Panel(
    Rail(
        Row(x0_l, x0_n, x0_pe),
        Gap(mm(10)),
        Row(g1, ends = None),
        Gap(mm(10)),
        Row(f1),
        Gap(mm(15)),
        Row(k1, k2, k3, k4, ends = "right"),
    ),
    Rail(
        Row(x1_p1, x1_p2, x1_p3),
        Gap(mm(15)),
        Row(x1_m1, x1_m2, x1_m3),
    ),
    Rail(
        Row(x2_1, x2_2, x2_3, x2_4),
    ),
    plate = (mm(400), mm(480)))

Cabinet(name = "CAB-EX", wiring = Wiring, layout = Layout)
