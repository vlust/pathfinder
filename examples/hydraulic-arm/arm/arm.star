"""Arm ARM-1: a boom and a stick on a pedestal, each moved by a cylinder,
with a payload at the stick's tip.

    BASE ─J1─ BOOM ─J2─ STICK ─ LOAD
     └─ C-1 ─┘ └── C-2 ──┘
    ZT-3 on J1; ZT-1, ZT-2 the measuring systems inside C-1 and C-2;
    PT-11 on C-1's cap side, PT-21 on C-2's rod side, each on a tee at the port

The geometry is the project's parts' (`lib/parts.star`): J1 1500 mm up,
the boom 2200 mm to J2, the stick 1600 mm to the tip. C-1 is a CSH1 63/36
with 400 mm stroke between the pedestal's clevis and the boom's lower
bracket; C-2 a CSH1 50/28 with 300 mm between the boom's upper clevis and
the lever behind J2. Each cylinder's eye-to-eye length retracted is RE
17332's XO + CH + stroke: 480 + 70 + 400 = 950 mm for C-1, 430 + 60 + 300
= 790 mm for C-2.

The sheet draws the arm at J1 10° and J2 -90°: the boom a little above
level, the stick hanging. Every pose is derived from that and the strokes.

What the geometry gives, by hand (the script that checks it is the
numbers below, with the virtual work of gravity on the two cylinders, the
cylinders' own weight left out as the simulation leaves it out):

    C-1 stroke    0  100   200   300   400 mm
    J1        -11.1 -0.9   9.6  20.7  32.7 °
    C-2 stroke    0  100   200   300 mm
    J2        -55.1 -79.8 -106.2 -143.5 °

Neither cylinder passes a dead centre: over its stroke C-1's line stays
460 to 563 mm from J1, C-2's 110 to 234 mm from J2 (least with the stick
folded fully in, at the end of C-2's stroke).

The load, 100 kg at the tip, with the boom 55 kg and the stick 30 kg:
at the drawn pose C-1 pushes 6860 N, 22.0 bar on its 31.17 cm² cap side,
and C-2 pulls 1410 N, 10.5 bar on its 13.47 cm² annulus. Over every pose
the strokes reach, C-1 holds at most 32 bar (boom up, stick out) and C-2
at most 76 bar (boom down, stick folded in, its lever shortest), on its
cap side. Both are under the 100 bar the pressure loop holds and well
under the relief's 140 bar; the cylinders are rated 250 bar.

The masses and inertias are the design's estimates for welded box
sections, not weighed: the boom 2.2 m of 120 x 80 x 5 mm tube with its
brackets, 55 kg; the stick 1.6 m of 100 x 60 x 4 mm, 30 kg; each inertia
m L² / 12 about its centre. The pivots' friction is the library's assumed
damping. Each tee is a generic DN 10 fitting, its product not selected.
"""
load("@hardware/rexroth.star", "CSH1_50_28", "CSH1_63_36")
load("@hardware/turck.star", "RI360P0_QR24M0_ELIU5X2_H1151")
load("@hardware/wika.star", "A10_250BAR")
load("@hardware/process.star", "Tee")
load("@hardware/mechanics.star", "Payload", "Pivot")
load("@hardware/interfaces.star", "Loop420", "Sensor420")
load("//lib/interfaces.star", "ArmLines", "MeasuringAtDevice")
load("//lib/parts.star", "Boom", "BoomBracket", "BulkheadPlate", "Pedestal", "Stick")

lines = io(ArmLines)
zt1 = io(MeasuringAtDevice)
zt2 = io(MeasuringAtDevice)
zt3 = io(Sensor420)
pt11 = io(Loop420)
pt21 = io(Loop420)

Presentation(kind = "arm")

# --- The fixings: each is one rigid joint between the parts bolted on it -----------
base_j1 = Fixing("BASE.j1")
base_c1 = Fixing("BASE.c1")
boom_j1 = Fixing("BOOM.j1")
boom_j2 = Fixing("BOOM.j2")
boom_c1 = Fixing("BOOM.c1")
boom_c2 = Fixing("BOOM.c2")
stick_j2 = Fixing("STICK.j2")
stick_c2 = Fixing("STICK.c2")
stick_tip = Fixing("STICK.tip")

# --- The mechanism ------------------------------------------------------------------
base = Pedestal("BASE", j1 = base_j1, c1 = base_c1, purpose = "pedestal")
boom = Boom("BOOM", j1 = boom_j1, j2 = boom_j2, c1 = boom_c1, c2 = boom_c2,
    mass = 55.0, inertia = 22.2, cm_x = mm(1100), purpose = "boom")
stick = Stick("STICK", j2 = stick_j2, c2 = stick_c2, tip = stick_tip,
    mass = 30.0, inertia = 6.4, cm_x = mm(800), purpose = "stick")
j1 = Pivot("J1", a = base_j1, b = boom_j1, angle = deg(10), purpose = "boom pivot")
j2 = Pivot("J2", a = boom_j2, b = stick_j2, angle = deg(-90), purpose = "stick pivot")
load_mass = Payload("LOAD", eye = stick_tip, mass = 100.0, purpose = "payload")

# --- The boom cylinder and its pressure -----------------------------------------------
# The hose from the manifold lands on the tee; the tee's run is the
# cylinder's cap port, its branch PT-11.
t11 = Tee("T-11", p1 = lines.c1_a, pn = bar(400), dn = DN(10))
c1 = CSH1_63_36("C-1", tag = "ZT-1", cap = base_c1, rod = boom_c1, A = t11.p2, B = lines.c1_b, stroke = mm(400),
    sensor = Sensor420(supply = zt1.supply, zero = zt1.zero, signal = zt1.signal), dc_ground = zt1.ground,
    purpose = "boom cylinder")
pt11_sensor = A10_250BAR("PT-11", tag = "PT-11", process = t11.p3, loop = pt11, purpose = "boom cylinder, cap side")

# --- The stick cylinder and its pressure ----------------------------------------------
# PT-21 is on the rod side: the hanging stick pulls on C-2 in most poses.
t21 = Tee("T-21", p1 = lines.c2_b, pn = bar(400), dn = DN(10))
c2 = CSH1_50_28("C-2", tag = "ZT-2", cap = boom_c2, rod = stick_c2, A = lines.c2_a, B = t21.p2, stroke = mm(300),
    sensor = Sensor420(supply = zt2.supply, zero = zt2.zero, signal = zt2.signal), dc_ground = zt2.ground,
    purpose = "stick cylinder")
pt21_sensor = A10_250BAR("PT-21", tag = "PT-21", process = t21.p3, loop = pt21, purpose = "stick cylinder, rod side")

# --- The boom's angle ------------------------------------------------------------------
# Taught at -15°, below the boom's lowest, -11.1°, so the whole range reads
# 4 to 48° and never wraps through 360.
zt3_sensor = RI360P0_QR24M0_ELIU5X2_H1151("ZT-3", tag = "ZT-3", housing = base_j1, shaft = boom_j1,
    sensor = zt3, taught_zero = deg(-15), purpose = "boom angle")

# --- Where the harnesses meet the arm ---------------------------------------------------
BulkheadPlate("BP-1", purpose = "the trunk's receptacles, on the pedestal")
BoomBracket("BB-1", purpose = "the boom harness's receptacle, on the boom")

Skid(name = "ARM-1")
