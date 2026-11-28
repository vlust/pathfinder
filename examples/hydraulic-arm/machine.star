"""The machine: the power unit and the arm on one base frame, the hoses
between them, and the harnesses from the pedestal's bulkhead to every
device. Mil spec on the machine: the trunk from the cabinet plugs into two
D38999 receptacles on the pedestal, and the boom's harness comes off at a
third on the boom; each device is reached in its own maker's connector.

    HPU-1 ── W-1A, W-1B ── C-1          bulkhead J1, J2 ── W-MH1 ── devices
          ── W-2A, W-2B ── C-2                              └─ P3 ═ J3 ── W-BH1 ── C-2, PT-21

The hoses are EN 853 2SN DN 10, run along the pedestal and the boom and
across J1 and J2 with their bend radius, 130 mm.
"""
load("@hardware/stauff.star", "HOS_2SN_10")
load("@hardware/interfaces.star", "DigitalIn24V", "Loop420", "Sensor420")
load("//lib/interfaces.star", "ArmLines", "Boom", "MeasuringAtDevice", "MotorLeads", "Sensors", "ValveAtDevice",
     "Valves")

PowerUnit = Module("hpu/hpu.star")
Arm = Module("arm/arm.star")
MachineHarness = Module("harness/machine.star")
BoomHarness = Module("harness/boom.star")

motor = io(MotorLeads)
valves = io(Valves)
sensors = io(Sensors)

Presentation(kind = "machine")

# --- Circuits ------------------------------------------------------------------------
# At each device, as its own connector has them.
yv1 = ValveAtDevice("YV-1")
yv2 = ValveAtDevice("YV-2")
zt1 = MeasuringAtDevice("ZT-1")
zt2 = MeasuringAtDevice("ZT-2")
zt3 = Sensor420("ZT-3")
pt1 = Loop420("PT-1")
pt11 = Loop420("PT-11")
pt21 = Loop420("PT-21")
f1 = DigitalIn24V("F-1")
# Where the machine harness meets the boom's, at J3 on the boom.
boom = Boom("boom")

# --- The hoses from the valve manifold to the cylinders ----------------------------------
h1a = HOS_2SN_10("W-1A", length = mm(3000))
h1b = HOS_2SN_10("W-1B", length = mm(3000))
h2a = HOS_2SN_10("W-2A", length = mm(4500))
h2b = HOS_2SN_10("W-2B", length = mm(4500))

PowerUnit(name = "HPU-1", motor = motor, yv1 = yv1, yv2 = yv2, pt1 = pt1, f1 = f1,
    arm = ArmLines(c1_a = h1a, c1_b = h1b, c2_a = h2a, c2_b = h2b))
Arm(name = "ARM-1", lines = ArmLines(c1_a = h1a, c1_b = h1b, c2_a = h2a, c2_b = h2b),
    zt1 = zt1, zt2 = zt2, zt3 = zt3, pt11 = pt11, pt21 = pt21)
MachineHarness(name = "W-MH1", valves = valves, sensors = sensors, boom = boom,
    yv1 = yv1, yv2 = yv2, zt1 = zt1, zt3 = zt3, pt1 = pt1, pt11 = pt11, f1 = f1)
BoomHarness(name = "W-BH1", boom = boom, zt2 = zt2, pt21 = pt21)

System(name = "MACHINE")
