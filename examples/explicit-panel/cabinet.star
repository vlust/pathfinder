"""A small control cabinet: what it is made of and how its parts connect.

Every part is one named component on its nets. How the cabinet is built,
where each part goes and which wires are stated rather than derived, is
written beside this sheet, in cabinet.layout.star.
"""
load("@hardware/beckhoff.star", "EK1100", "EL1008", "EL2008", "EL9011")
load("@hardware/phoenix.star", "FBS_2_5", "PT_2_5", "PT_2_5_BU", "PT_2_5_PE", "PT_4_HESI",
     "QUINT4_PS_1AC_24DC_5")
load("@hardware/wago.star", "TopJobS_2002_1671")
load("//hardware.star", "MainsFilter")
load("//interfaces.star", "AcL", "AcN", "Ac230", "Dc0", "Dc24")
load("@hardware/interfaces.star", "DigitalIn24V")

mains = io(Ac230)
in1 = io(DigitalIn24V)
in2 = io(DigitalIn24V)

# --- Nets ----------------------------------------------------------------------
psu_p = Dc24("+24V")
fused = Dc24("+24V-F")
zero_v = Dc0("0V")
pc_24v = Net("PC24")
pc_0v = Net("PC0")
pc_pe = Net("PC-PE")
filtered_l = AcL("L-F")
filtered_n = AcN("N-F")

# --- On the plate: mains filter ---------------------------------------------------
# Mains passes through the filter before it reaches the supply.
z1 = MainsFilter("Z1", line_l = mains.L, line_n = mains.N, load_l = filtered_l, load_n = filtered_n,
    pe = mains.PE, purpose = "control supply mains filter")

# --- Rail 1: mains in, supply, fuse, EtherCAT block ------------------------------
x0_l = PT_2_5("X0.L", p1 = mains.L, purpose = "mains L")
x0_n = PT_2_5_BU("X0.N", p1 = mains.N, purpose = "mains N")
x0_pe = PT_2_5_PE("X0.PE", p = mains.PE, purpose = "protective earth")
x0_pe2 = PT_2_5_PE("X0.PE2", p = mains.PE, purpose = "protective earth")
g1 = QUINT4_PS_1AC_24DC_5("G1", L = filtered_l, N = filtered_n, PE = mains.PE, p = psu_p, n = zero_v,
    purpose = "24 V DC control supply")
f1 = PT_4_HESI("F1", p1 = psu_p, p2 = fused, purpose = "24 V DC control circuit fuse")
k1 = EK1100("K1", us_p = fused, up_p = fused, us_n = zero_v, up_n = zero_v,
    pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pc_pe)
k2 = EL1008("K2", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pc_pe)
k3 = EL2008("K3", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pc_pe)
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

# 0 V is bonded to PE at one point, a disconnect block beside the 0 V
# rail: the control circuit is PELV, and an insulation test opens the
# link. 0 V and PE stay two nets, each wired in its own colour.
x1_b = TopJobS_2002_1671("X1.B", p1 = zero_v, p2 = mains.PE, purpose = "0 V to PE bond")
Bond(zero_v, mains.PE, via = x1_b)

# --- Rail 3: field strip ---------------------------------------------------------
# Each switch is fed from +24 V on one block and returns into its input on
# the next.
x2_1 = PT_2_5("X2.1", p1 = in1.feed, p2 = fused, purpose = "switch 1 feed")
x2_2 = PT_2_5("X2.2", p1 = in1.sig, p2 = k2.in1, purpose = "switch 1 signal")
x2_3 = PT_2_5("X2.3", p1 = in2.feed, p2 = fused, purpose = "switch 2 feed")
x2_4 = PT_2_5("X2.4", p1 = in2.sig, p2 = k2.in2, purpose = "switch 2 signal")
