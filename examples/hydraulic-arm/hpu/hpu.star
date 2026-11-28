"""Hydraulic power unit HPU-1: the reservoir, the pump and its motor, the
pressure and return lines, and the valve manifold with the arm's two
proportional valves.

    TK-1 ── W-S ── P-1 ── W-P ── MB-1 ─┬─ RV-1 ── W-R ──┐
             M-1 ═ shaft                └─ CV-1 ── W-PL ── MF-1 P ── YV-1, YV-2 ── to the arm
    TK-1 ── W-F ── F-1 ── W-T ─────────────────────── MF-1 T ──┘      PT-1 and SAF-1 on MF-1's P gallery,
                                                       └── W-AT ── SAF-1 T     AC-1 on SAF-1

M-1, a 4 kW four-pole motor on the drive U1, turns the 8 cm³ gear pump P-1:
11.6 l/min at 1450 rpm before losses. The relief valve RV-1 on the pump
block is set to 140 bar and protects the pump and everything behind it;
the check valve CV-1 keeps the pressure line up while the pump slows. PT-1
reads the pressure the valves are supplied with, which the pressure loop
holds by the pump's speed. Every return passes the filter F-1, whose
clogging switch closes at 2 bar across its element.

Why an accumulator. The P gallery and its tube hold about 50 cm³ of oil;
at the oil's bulk modulus a pump turning at a tenth of its speed raises it
by hundreds of bar a second, faster than a loop sampled every 20 ms can
follow: without the accumulator the pressure loop cycled between 80 and
140 bar at idle. AC-1, 0.75 l precharged to 70 bar, holds about 4 cm³ per
bar at 100 bar, a thousand times the oil's own, and gives the valves oil
while the pump comes up to speed. Its precharge is 0.9 times the least
pressure it works at, 78 bar, as HYDAC asks; HYDAC asks for a safety block
between it and the system, SAF-1, whose relief is set at 150 bar and
returns to tank through the T gallery.

Why 140 bar and not the pump's 250: the AZPF's sheet states no efficiency,
and 3.5 kW of oil at 180 bar on a 4 kW motor needs an overall efficiency
of 0.87, which nothing here can claim; at 140 bar it is 2.7 kW. And below
SAF-1's 150 bar: the safety block's relief is the accumulator's own, type
tested, and must never be the one that limits the system. The arm needs
at most 76 bar (the arm's sheet), so the supply's setpoint is 100 bar and
the relief is a safety valve, never in the loop.

The gear pump's sheet asks for at least 500 rpm below 100 bar. A pressure
loop that holds a shut-in line with a fixed pump takes it below that at
idle, where nothing draws oil and the accumulator carries the valves'
leakage: the trade this power unit makes to keep the pump from dumping
its flow over the relief. A unit meant to idle at speed would take an
internal gear pump rated for it.

Lines: steel tube 12 x 1.5 on the unit, cut to the lengths below; the
suction and the filter's outlet are DN 12 hose, the hoses to the arm DN 10.
The P&ID's flow, reservoir round to reservoir, is stated beside this sheet,
hpu.flow.json.
"""
load("@hardware/rexroth.star", "AZPF_008", "DBDS6G1X_200", "R4WREE6_E16", "S8A05")
load("@hardware/siemens.star", "SIMOTICS_1LE1003_1BB22_2AA4")
load("@hardware/wika.star", "A10_250BAR")
load("@hardware/hydac.star", "RFM_ON_75_V_C_10_C1", "SAF10M12T150A", "SBO210_075E1")
load("@hardware/stauff.star", "HOS_2SN_12", "TUM_12X1_5")
load("@hardware/interfaces.star", "AnalogOut10V", "DigitalIn24V", "Loop420", "ThreePhase")
load("//lib/interfaces.star", "ArmLines", "MotorLeads", "ValveAtDevice")
load("//lib/parts.star", "PumpBlock", "Reservoir", "ValveManifold")

motor = io(MotorLeads)
yv1 = io(ValveAtDevice)
yv2 = io(ValveAtDevice)
pt1 = io(Loop420)
f1 = io(DigitalIn24V)
arm = io(ArmLines)

Presentation(kind = "hydraulic power unit")

# --- Lines -------------------------------------------------------------------------
w_s = HOS_2SN_12("W-S", length = mm(800))
w_p = TUM_12X1_5("W-P", length = mm(300))
w_r = TUM_12X1_5("W-R", length = mm(400))
w_pl = TUM_12X1_5("W-PL", length = mm(700))
w_t = TUM_12X1_5("W-T", length = mm(900))
w_f = HOS_2SN_12("W-F", length = mm(500))
w_at = TUM_12X1_5("W-AT", length = mm(250))

# --- Reservoir, pump and motor -----------------------------------------------------------
tk1 = Reservoir("TK-1", tag = "TK-1", suction = w_s, ret = w_f, volume_l = 60, fill_l = 45, surface = 0.2,
    purpose = "60 l reservoir")
coupling = Fixing("coupling")
p1 = AZPF_008("P-1", tag = "P-1", S = w_s, P = w_p, shaft = coupling, purpose = "gear pump, 8 cm³")
m1 = SIMOTICS_1LE1003_1BB22_2AA4("M-1", tag = "M-1", shaft = coupling,
    winding = ThreePhase(u = motor.u, v = motor.v, w = motor.w), PE = motor.pe, purpose = "pump motor, 4 kW")

# --- Pump block, relief and check ---------------------------------------------------------
mb1 = PumpBlock("MB-1", pump = w_p, purpose = "pump block")
rv1 = DBDS6G1X_200("RV-1", tag = "RV-1", P = mb1.relief, T = w_r, setting = bar(140),
    purpose = "pressure relief, 140 bar")
cv1 = S8A05("CV-1", tag = "CV-1", inlet = mb1.out, outlet = w_pl, purpose = "check valve")

# --- Valve manifold ---------------------------------------------------------------------
mf1 = ValveManifold("MF-1", P = w_pl, T = w_t, TR = w_r, TA = w_at,
    A1 = arm.c1_a, B1 = arm.c1_b, A2 = arm.c2_a, B2 = arm.c2_b, purpose = "valve manifold")
# The accumulator on its safety block, on the P gallery: what the pressure
# loop holds the pressure in.
saf1 = SAF10M12T150A("SAF-1", P = mf1.MA, T = w_at, purpose = "accumulator safety block, 150 bar")
ac1 = SBO210_075E1("AC-1", tag = "AC-1", port = saf1.A, precharge = bar(70), purpose = "accumulator, 0.75 l")
pt1_sensor = A10_250BAR("PT-1", tag = "PT-1", process = mf1.MP, loop = pt1, purpose = "supply pressure")
# Station 1 drives the boom cylinder C-1, station 2 the stick cylinder C-2;
# a positive command opens P to A, which extends each cylinder.
yv1_valve = R4WREE6_E16("YV-1", tag = "YV-1", P = mf1.p1, T = mf1.t1, A = mf1.a1, B = mf1.b1,
    supply = yv1.supply, zero = yv1.zero, command = AnalogOut10V(out = yv1.cmd_p, ret = yv1.cmd_n), pe = yv1.pe,
    purpose = "boom valve")
yv2_valve = R4WREE6_E16("YV-2", tag = "YV-2", P = mf1.p2, T = mf1.t2, A = mf1.a2, B = mf1.b2,
    supply = yv2.supply, zero = yv2.zero, command = AnalogOut10V(out = yv2.cmd_p, ret = yv2.cmd_n), pe = yv2.pe,
    purpose = "stick valve")

# --- Return filter ------------------------------------------------------------------------
f1_filter = RFM_ON_75_V_C_10_C1("F-1", tag = "F-1", inlet = w_t, outlet = w_f, clogged = f1,
    purpose = "return filter, 10 µm")

Skid(name = "HPU-1")
