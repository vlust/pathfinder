"""A whole hydraulic arm in one sheet, for the compile's tests: the
mechanism, the power unit, the drive and the I/O, wired with plain
conductors from the terminals' points to field terminals, the field side
by nets. No cabinet, harness or connector detail: that is the example's.

Configured to break on purpose: `loose` leaves the stick cylinder's rod
eye fixed to nothing, `open_phase` leaves the motor cable's W unlanded.
"""
load("@hardware/beckhoff.star", "EK1100", "EL1008", "EL2008", "EL3054", "EL4134")
load("@hardware/rexroth.star", "AZPF_008", "CSH1_50_28", "CSH1_63_36", "DBDS6G1X_200", "R4WREE6_E16", "S8A05")
load("@hardware/siemens.star", "G120C_6SL3210_1KE18_8UF1", "SIMOTICS_1LE1003_1BB22_2AA4")
load("@hardware/turck.star", "RI360P0_QR24M0_ELIU5X2_H1151")
load("@hardware/wika.star", "A10_250BAR")
load("@hardware/hydac.star", "RFM_ON_75_V_C_10_C1")
load("@hardware/stauff.star", "HOS_2SN_10", "HOS_2SN_12", "TUM_12X1_5")
load("@hardware/phoenix.star", "QUINT4_PS_3AC_24DC_5")
load("@hardware/hydraulics.star", "Manifold4")
load("@hardware/mechanics.star", "Payload", "Pivot")
load("parts.star", "Boom", "Pedestal", "Reservoir", "Stick", "Terminal", "Wire")

loose = config("loose", bool, default = False)
open_phase = config("open_phase", bool, default = False)

# The cabinet's 24 V and 0 V, which the field devices' supplies are on.
P24 = Net()
M0 = Net()

# --- The mechanism ----------------------------------------------------------------
base_j1 = Fixing()
base_c1 = Fixing()
boom_j1 = Fixing()
boom_j2 = Fixing()
boom_c1 = Fixing()
boom_c2 = Fixing()
stick_j2 = Fixing()
stick_c2 = Fixing()
stick_tip = Fixing()
loose_eye = Fixing()

Pedestal("BASE", j1 = base_j1, c1 = base_c1)
Boom("BOOM", j1 = boom_j1, j2 = boom_j2, c1 = boom_c1, c2 = boom_c2, mass = 60.0, inertia = 20.0, cm_x = mm(1000))
Stick("STICK", j2 = stick_j2, c2 = stick_c2, tip = stick_tip, mass = 35.0, inertia = 6.6, cm_x = mm(600))
Pivot("J1", a = base_j1, b = boom_j1, angle = deg(30))
Pivot("J2", a = boom_j2, b = stick_j2, angle = deg(-90))
Payload("LOAD", eye = stick_tip, mass = 100.0)
zt3 = RI360P0_QR24M0_ELIU5X2_H1151("ZT-3", tag = "ZT-3", housing = base_j1, shaft = boom_j1,
    supply = P24, zero = M0)

# --- The power unit ----------------------------------------------------------------
suction = HOS_2SN_12("W-S", length = mm(1000))
pump_line = TUM_12X1_5("W-P", length = mm(500))
pressure_line = TUM_12X1_5("W-PL", length = mm(800))
return_line = TUM_12X1_5("W-T", length = mm(800))
filter_line = HOS_2SN_12("W-F", length = mm(500))
Reservoir("TK-1", tag = "TK-1", suction = suction, ret = filter_line, volume_l = 60, fill_l = 45, surface = 0.2)
coupling = Fixing()
AZPF_008("P-1", tag = "P-1", S = suction, P = pump_line, shaft = coupling)
pump_block = Manifold4("MB-1", p1 = pump_line)
S8A05("CV-1", tag = "CV-1", inlet = pump_block.p2, outlet = pressure_line)
t_gallery = Manifold4("MT-1", p1 = return_line)
DBDS6G1X_200("RV-1", tag = "RV-1", P = pump_block.p3, T = t_gallery.p4, setting = bar(160))
pt1 = A10_250BAR("PT-1", tag = "PT-1", process = pump_block.p4, p = P24)
f1 = RFM_ON_75_V_C_10_C1("F-1", tag = "F-1", inlet = return_line, outlet = filter_line, common = P24)
p_gallery = Manifold4("MP-1", p1 = pressure_line)

h1a = HOS_2SN_10("W-1A", length = mm(2000))
h1b = HOS_2SN_10("W-1B", length = mm(2000))
h2a = HOS_2SN_10("W-2A", length = mm(3000))
h2b = HOS_2SN_10("W-2B", length = mm(3000))
yv1 = R4WREE6_E16("YV-1", tag = "YV-1", P = p_gallery.p2, T = t_gallery.p2, A = h1a, B = h1b,
    supply = P24, zero = M0, command_n = M0)
yv2 = R4WREE6_E16("YV-2", tag = "YV-2", P = p_gallery.p3, T = t_gallery.p3, A = h2a, B = h2b,
    supply = P24, zero = M0, command_n = M0)
c1 = CSH1_63_36("C-1", tag = "ZT-1", A = h1a, B = h1b, cap = base_c1, rod = boom_c1,
    supply = P24, zero = M0, dc_ground = M0, stroke = mm(550), retracted = mm(800))
c2 = CSH1_50_28("C-2", tag = "ZT-2", A = h2a, B = h2b, cap = boom_c2, rod = loose_eye if loose else stick_c2,
    supply = P24, zero = M0, dc_ground = M0, stroke = mm(550), retracted = mm(1250))
pt11 = A10_250BAR("PT-11", tag = "PT-11", process = c1.A, p = P24)
pt21 = A10_250BAR("PT-21", tag = "PT-21", process = c2.A, p = P24)

# --- The cabinet: supply, coupler and terminals, drive -----------------------------
# Each signal leaves a terminal's point on a conductor to a field terminal,
# the field device on the terminal's other side. The 3-wire sensors' and
# transmitters' supplies are the 24 V the EL3054's supply points are on.
w_zt1 = Wire("W-ZT1", length = mm(15000))
w_zt2 = Wire("W-ZT2", length = mm(15000))
w_zt3 = Wire("W-ZT3", length = mm(12000))
w_pt1 = Wire("W-PT1", length = mm(4000))
w_pt11 = Wire("W-PT11", length = mm(15000))
w_pt21 = Wire("W-PT21", length = mm(15000))
w_yv1 = Wire("W-YV1", length = mm(6000))
w_yv2 = Wire("W-YV2", length = mm(6000))
w_ref = Wire("W-REF", length = mm(500))
w_run = Wire("W-RUN", length = mm(500))
w_ready = Wire("W-RDY", length = mm(500))
w_f1 = Wire("W-F1", length = mm(5000))
Terminal("X-ZT1", a = w_zt1, b = c1.position)
Terminal("X-ZT2", a = w_zt2, b = c2.position)
Terminal("X-ZT3", a = w_zt3, b = zt3.current)
Terminal("X-PT1", a = w_pt1, b = pt1.n)
Terminal("X-PT11", a = w_pt11, b = pt11.n)
Terminal("X-PT21", a = w_pt21, b = pt21.n)
Terminal("X-YV1", a = w_yv1, b = yv1.command_p)
Terminal("X-YV2", a = w_yv2, b = yv2.command_p)
Terminal("X-F1", a = w_f1, b = f1.no)
# The motor cable: U2, V2, W2 to U1, V1, W1, a conductor each.
w_u = Wire("W-U", length = mm(10000), gauge = mm2(1.5))
w_v = Wire("W-V", length = mm(10000), gauge = mm2(1.5))
w_w = Wire("W-W", length = mm(10000), gauge = mm2(1.5))

QUINT4_PS_3AC_24DC_5("G1", p1 = P24, n1 = M0)
EK1100("A1", us_p = P24, us_n = M0, up_p = P24, up_n = M0, pc_24v = P24, pc_0v = M0)
EL3054("K3", in1 = w_zt1, in2 = w_zt2, in3 = w_zt3, in4 = w_pt1, pc_24v = P24, pc_0v = M0)
EL3054("K4", in1 = w_pt11, in2 = w_pt21, pc_24v = P24, pc_0v = M0)
# The EL4134 is isolated from the field supply; its ground is bonded to
# the cabinet's 0 V here, which the valves' and the drive's command
# references are on.
EL4134("K5", out1 = w_yv1, out2 = w_yv2, out3 = w_ref, gnd1 = M0)
EL2008("K6", out1 = w_run, pc_24v = P24, pc_0v = M0)
EL1008("K7", in1 = w_ready, in2 = w_f1, pc_24v = P24, pc_0v = M0)
G120C_6SL3210_1KE18_8UF1("U1", tag = "U1", t3 = w_ref, t4 = M0, t5 = w_run, t69 = M0,
    t20 = P24, t19 = w_ready, U2 = w_u, V2 = w_v, W2 = w_w, ramp_up = 2.0, ramp_down = 2.0)
SIMOTICS_1LE1003_1BB22_2AA4("M-1", tag = "M-1", shaft = coupling, U1 = w_u, V1 = w_v,
    W1 = NotConnected(Net) if open_phase else w_w)
