"""A 19-inch test rack: mains in at the rear, a 24 V supply and its
distribution on a DIN-rail panel at the front, and four USB oscilloscopes
on a shelf.

Mains comes into Q0 at the rear and crosses to X0 on the panel; G1 makes
24 V from it, F1 fuses it, and X1 shares it out. The scopes are read over
USB and connect to nothing here; two stand on a printed stand, H1, and
one has a printed guard fitted under its sockets. How the rack is built is
rack.layout.star.
"""
load("@pf/components.star", "Fitted", "Mechanical")
load("@hardware/phoenix.star", "PT_2_5", "PT_2_5_BU", "PT_2_5_PE", "PT_4_HESI", "QUINT4_PS_1AC_24DC_5")
load("//hardware.star", "BNC_GUARD", "MainsDistribution1U", "SCOPE_STAND", "UsbScope")
load("//interfaces.star", "Ac230", "Dc0", "Dc24", "Pe")

mains = io(Ac230)

# --- Nets ----------------------------------------------------------------------
psu_p = Dc24("+24V")
fused = Dc24("+24V-F")
zero_v = Dc0("0V")
pe_rail = Pe("PE-RAIL")

# --- Mains in --------------------------------------------------------------------
q0 = MainsDistribution1U("Q0", L = mains.L, N = mains.N, PE = mains.PE, purpose = "mains in, at the rear")
x0_l = PT_2_5("X0.L", p = mains.L, purpose = "mains L")
x0_n = PT_2_5_BU("X0.N", p = mains.N, purpose = "mains N")
x0_pe = PT_2_5_PE("X0.PE", p = mains.PE, rail = pe_rail, purpose = "protective earth")

# --- 24 V supply and distribution ------------------------------------------------------
g1 = QUINT4_PS_1AC_24DC_5("G1", L = mains.L, N = mains.N, PE = mains.PE, p = psu_p, n = zero_v,
    purpose = "24 V DC supply")
f1 = PT_4_HESI("F1", p1 = psu_p, p2 = fused, purpose = "24 V DC fuse")
x1_p1 = PT_2_5("X1.P1", p = fused, purpose = "+24 V distribution")
x1_p2 = PT_2_5("X1.P2", p = fused, purpose = "+24 V distribution")
x1_m1 = PT_2_5_BU("X1.M1", p = zero_v, purpose = "0 V distribution")
x1_m2 = PT_2_5_BU("X1.M2", p = zero_v, purpose = "0 V distribution")

# --- The scopes on the shelf ------------------------------------------------------------
# The guard stands out of M1's front: its frame's origin is the back of
# M1's bottom left edge, and M1 is 92 mm deep.
m1 = UsbScope("M1", purpose = "scope 1",
    fitted = [Fitted(BNC_GUARD, role = "BNC guard", offset = (mm(0), mm(0), mm(92)))])
m2 = UsbScope("M2", purpose = "scope 2")
m3 = UsbScope("M3", purpose = "scope 3")
m4 = UsbScope("M4", purpose = "scope 4")
h1 = Mechanical("H1", part = SCOPE_STAND, purpose = "stand under M1 and M2")

Function("Mains in", q0, x0_l, x0_n, x0_pe,
    doc = "Mains enters Q0 at the rear and crosses to X0 on the panel.")
Function("24 V supply", g1, f1, x1_p1, x1_p2, x1_m1, x1_m2,
    doc = "G1 makes 24 V from the mains on X0; F1 fuses it, X1 shares it out.")
Function("Scopes", m1, m2, m3, m4, h1,
    doc = "Four USB oscilloscopes on the shelf, read by the PC over USB.")
