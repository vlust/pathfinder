"""Control cabinet CAB-1: the machine's power and control.

A 600 x 800 x 300 mm steel wall enclosure, deep enough for the drive (226
mm). On the mounting plate, the three-phase strip and the power circuit:
the main switch Q0 isolates the cabinet; Q1, a motor starter protector, is
the drive's branch protection, as its manual names it; F2 protects the 24 V
supply G1, as its data sheet asks; F1 the 24 V control circuit. Then the
drive U1, the EtherCAT block and the terminal strips the two wall
receptacles are wired from. On the door the emergency stop and the
hydraulics lamp; on the bottom the trunk's two D38999 receptacles, the
mains gland and the motor cable's EMC gland.

    Rail 1  X0.L1 X0.L2 X0.L3 X0.PE X0.PE2 | F2 | G1 | F1 | Q1     door: Q0 S1 H1
    Rail 2  U1 | K1 K2 K3 K4 K5 K6 K7 K8 K9
    Rail 3  X1.P1 … X1.S3 | X2.1 … X2.12 | XM.PE
    Rail 4  X3.1 … X3.28

What the emergency stop does. S1's contact is in series with the 24 V that
supplies the two valves' amplifiers and the EtherCAT outputs' power
segment (K7 feeds K8). Pressed, it opens: both valves lose their supply and
their springs centre the spools, which closes every port (spool E), so the
cylinders are shut in and the arm stops where it is; the run output to the
drive loses its power, so DI 0 falls and the drive ramps the pump down
(OFF1, on its p1121 ramp). K2 reads the switched 24 V on input 3, so the
controller sees the stop and disables its loops. This is not a safety
function: no safety relay watches the contact, no channel is redundant, the
drive's STO is not used and nothing is rated to a performance level of EN
ISO 13849-1. A stop that is one needs a safety relay and the drive's
safe torque off: a later design step.

The drive's parameterisation this cabinet assumes, which a commissioning
engineer sets: the analog default setting (p0015 = 12, ON/OFF1 on DI 0, the
speed setpoint on AI 0); AI 0 as 0 to 10 V (p0756 = 0, its switch at U);
p1082 = 1500 rpm, so 10 V is 50 Hz on the four-pole motor; ramps p1120 =
p1121 = 0.3 s, as `ramp_up` and `ramp_down` on U1 say, short enough for the pressure loop to follow the valves; and DO 0 reporting
"ready for operation", p0730 = r0052.01, so its relay 19-20 closes when the
drive is ready. In its factory setting DO 0 reports a fault (the manual's
figure 4-26), and K2 would read the opposite of what this sheet says.

And the direction. U2, V2 and W2 land on the motor's U1, V1 and W1, which
turns M-1 clockwise seen on its shaft end at a positive setpoint (its
catalogue). Coupled face to face, that turns P-1 counter-clockwise seen
on the pump's own shaft end, and P-1 is a clockwise pump (the AZPF's
"R"): turned that way it would not pump. So the drive's output phase
sequence is reversed in its parameters (p1821, the SINAMICS G120 family's
direction reversal, not read from the G120C's own manual here), not by
swapping two leads, which the trace of the wiring would report as a phase
order fault. No library here states a shaft's direction as a value, so
no check catches this: the commissioning list is where it lives.

The EL4134's outputs are isolated from the field supply: it is powered
from the E-bus and has no power contacts. Beckhoff's analog manual says an
isolated terminal's reference "must be accessible from outside of the
device on at least one point". Every command here is differential (the
valves' D against E, the drive's AI 0+ against AI 0-), so each output's
own GND point is its command's reference conductor, and GND 8 is bonded to
the cabinet's 0 V at one point, so the outputs sit at a defined potential
to the valves' supply.

The control wires are derived by the project's wiring policy; the power
wiring, 2.5 and 1.5 mm², is stated, since the policy's one gauge is a
control wire's.
"""
load("@pf/layout.star", "Enclosure", "Face", "Gap", "Panel", "RIGHT", "Rail", "Row")
load("@pf/colours.star", "BK", "GNYE")
load("@hardware/beckhoff.star", "EK1100", "EL1008", "EL2008", "EL3054", "EL4134", "EL9011", "EL9100", "EL9184")
load("@hardware/phoenix.star", "FBS_2_5", "G_INS_M20", "PHT22_PL_GN", "PT_2_5", "PT_2_5_BU", "PT_2_5_PE", "PT_4",
     "PT_4_PE", "QUINT4_PS_3AC_24DC_5")
load("@hardware/siemens.star", "G120C_6SL3210_1KE18_8UF1", "S3RV2011_4AA10", "S3SU1100_1HB20_1CG0", "S5SY6102_7",
     "S5SY6306_7")
load("@hardware/eaton.star", "P1_25_EA_SVB")
load("@hardware/d38999.star", "A_15_19", "A_15_35", "D38999", "KEY_A", "KEY_N", "PINS", "WALL_MOUNT")
load("@hardware/lapp.star", "SKINTOP_MS_SC_M20")
load("@hardware/nvent.star", "MAS0806030R5")
load("@hardware/cables.star", "STRANDED", "hookup_wire")
load("@hardware/milspec.star", "M22759_16_20_2", "M22759_16_20_5", "M22759_16_20_6", "M22759_16_20_8",
    "M22759_16_20_9", "M22759_16_22_2", "M22759_16_22_5", "M22759_16_22_6", "M22759_16_22_8", "M22759_16_22_9")
load("@pf/terminations.star", "TwoBare")
load("//lib/interfaces.star", "Ac400", "AcL", "Dc0", "Dc24", "Dc24Stop", "MotorLeads", "Pe", "Sensors", "Valves")
load("//lib/policies.star", "Layout", "Wiring")

mains = io(Ac400)
motor = io(MotorLeads)
valves = io(Valves)
sensors = io(Sensors)

Presentation(kind = "control cabinet", lens = ELECTRICAL)

# --- Nets ----------------------------------------------------------------------
psu_p = Dc24("+24V")
fused = Dc24("+24V-F")
stop = Dc24Stop("+24V-ES")
zero_v = Dc0("0V")
pe_rail = Pe("PE-RAIL")
# The power contacts of the EtherCAT block: the coupler's segment, and the
# outputs' segment K7 starts, fed from behind the emergency stop.
pc_24v = Net("PC24")
pc_0v = Net("PC0")
pc_stop = Net("PC24-ES")
pc_stop_0v = Net("PC0-ES")
# The analog outputs' signals and their references.
yv1_cmd = Net("YV-1.cmd")
yv2_cmd = Net("YV-2.cmd")
u1_ref = Net("U1.ref")
yv1_ref = Net("YV-1.ref")
yv2_ref = Net("YV-2.ref")
u1_ref_ret = Net("U1.ref-")
# The drive's run command and its ready relay, the lamp.
u1_run = Net("U1.run")
u1_ready = Net("U1.ready")
u1_ready_feed = Net("U1.ready-feed")
lamp = Net("H1")

# --- The power wiring ---------------------------------------------------------------
# Stated, since the policy's gauge is a control wire's: 2.5 mm² stranded
# from the strip through the main switch to the drive, landed bare in the
# screw terminals that take "solid or stranded"; 1.5 mm² stranded from Q1's
# line terminals, which take two conductors each, to the supply's breaker;
# 1.5 mm² fine-stranded, ferruled, from there to the supply. The earths
# green-yellow.
power = hookup_wire(BK, gauge = mm2(2.5), stranding = STRANDED)
branch = hookup_wire(BK, gauge = mm2(1.5), stranding = STRANDED)
supply = hookup_wire(BK, gauge = mm2(1.5))
earth = hookup_wire(GNYE, gauge = mm2(2.5), stranding = STRANDED)
supply_earth = hookup_wire(GNYE, gauge = mm2(1.5))
w101 = power("W101")
w102 = power("W102")
w103 = power("W103")
w104 = power("W104")
w105 = power("W105")
w106 = power("W106")
w107 = branch("W107")
w108 = branch("W108")
w109 = branch("W109")
w110 = power("W110")
w111 = power("W111")
w112 = power("W112")
w113 = supply("W113")
w114 = supply("W114")
w115 = supply("W115")
w116 = earth("W116")
w117 = supply_earth("W117")

# --- Behind the wall receptacles ----------------------------------------------------
# Each contact's conductor from a receptacle's back to its strip block: M22759/16
# wire, 20 AWG behind J10's size 20 contacts and 22 AWG behind J11's 22D, which
# the policy's 0.75 mm² does not fit. Red a supply, blue a 0 V, grey a signal
# ground or a command's reference, white a signal, green a screen or an earth.
w201 = M22759_16_20_2("W201")
w202 = M22759_16_20_6("W202")
w203 = M22759_16_20_9("W203")
w204 = M22759_16_20_8("W204")
w205 = M22759_16_20_5("W205")
w206 = M22759_16_20_5("W206")
w207 = M22759_16_20_2("W207")
w208 = M22759_16_20_6("W208")
w209 = M22759_16_20_9("W209")
w210 = M22759_16_20_8("W210")
w211 = M22759_16_20_5("W211")
w212 = M22759_16_20_5("W212")
w231 = M22759_16_22_2("W231")
w232 = M22759_16_22_6("W232")
w233 = M22759_16_22_9("W233")
w234 = M22759_16_22_8("W234")
w235 = M22759_16_22_5("W235")
w236 = M22759_16_22_5("W236")
w237 = M22759_16_22_2("W237")
w238 = M22759_16_22_6("W238")
w239 = M22759_16_22_9("W239")
w240 = M22759_16_22_8("W240")
w241 = M22759_16_22_5("W241")
w242 = M22759_16_22_5("W242")
w243 = M22759_16_22_2("W243")
w244 = M22759_16_22_6("W244")
w245 = M22759_16_22_9("W245")
w246 = M22759_16_22_5("W246")
w247 = M22759_16_22_2("W247")
w248 = M22759_16_22_9("W248")
w249 = M22759_16_22_5("W249")
w250 = M22759_16_22_2("W250")
w251 = M22759_16_22_9("W251")
w252 = M22759_16_22_5("W252")
w253 = M22759_16_22_2("W253")
w254 = M22759_16_22_9("W254")
w255 = M22759_16_22_5("W255")
w256 = M22759_16_22_2("W256")
w257 = M22759_16_22_9("W257")
w258 = M22759_16_22_5("W258")

# --- Rail 1: mains strip, breakers, the 24 V supply ------------------------------------
# The mains cable lands on point 1 of each block; point 2 leaves for the
# main switch on the door, Q0.
x0_l1 = PT_4("X0.L1", p1 = mains.L1, p2 = w101, purpose = "mains L1")
x0_l2 = PT_4("X0.L2", p1 = mains.L2, p2 = w102, purpose = "mains L2")
x0_l3 = PT_4("X0.L3", p1 = mains.L3, p2 = w103, purpose = "mains L3")
x0_pe = PT_4_PE("X0.PE", p1 = mains.PE, p2 = w116, rail = pe_rail, purpose = "protective earth, mains and drive")
x0_pe2 = PT_4_PE("X0.PE2", p1 = w117, rail = pe_rail, purpose = "protective earth, 24 V supply")
# Q0's load side feeds the drive's protector Q1; the supply's breaker F2 is
# fed from Q1's line terminals, the second conductor under each clamp, so
# Q1 tripping leaves the 24 V up.
q0 = P1_25_EA_SVB("Q0", L1 = w101, L2 = w102, L3 = w103, T1 = w104, T2 = w105, T3 = w106,
    purpose = "main switch, lockable off")
q1 = S3RV2011_4AA10("Q1", L1 = TwoBare(w104, w107), L2 = TwoBare(w105, w108), L3 = TwoBare(w106, w109),
    T1 = w110, T2 = w111, T3 = w112, setting = 12.0,
    purpose = "drive branch protection, set to the drive's 11.4 A input")
f2 = S5SY6306_7("F2", L1 = w107, L2 = w108, L3 = w109, T1 = w113, T2 = w114, T3 = w115,
    purpose = "24 V supply's breaker, 3 x C6")
g1 = QUINT4_PS_3AC_24DC_5("G1", L1 = w113, L2 = w114, L3 = w115, PE = w117, p = psu_p, n = zero_v,
    purpose = "24 V DC control supply")
f1 = S5SY6102_7("F1", supply = psu_p, out = fused, purpose = "24 V DC control circuit, C2")

# --- Rail 2: the drive and the EtherCAT block ----------------------------------------
# The motor cable lands on U2, V2 and W2; its earth on XM.PE.
u1 = G120C_6SL3210_1KE18_8UF1("U1", tag = "U1", L1 = w110, L2 = w111, L3 = w112, PE = w116,
    U2 = motor.u, V2 = motor.v, W2 = motor.w,
    t3 = u1_ref, t4 = u1_ref_ret, t5 = u1_run, t69 = zero_v, t20 = u1_ready_feed, t19 = u1_ready,
    ramp_up = 0.3, ramp_down = 0.3, purpose = "pump drive, 4 kW")
k1 = EK1100("K1", us_p = fused, up_p = fused, us_n = zero_v, up_n = zero_v,
    pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail, purpose = "EtherCAT coupler")
k2 = EL1008("K2", in1 = u1_ready, in3 = stop, pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail,
    purpose = "U1 ready, F-1 clogged, the emergency stop")
k3 = EL3054("K3", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail, purpose = "ZT-1, ZT-2, ZT-3, PT-1")
k4 = EL3054("K4", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail, purpose = "PT-11, PT-21")
k5 = EL9184("K5", p2 = u1_ready_feed, pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail,
    purpose = "the sensors' 0 V and the contacts' 24 V")
# Each output's own GND point carries its command's reference; GND 8 bonds
# the isolated outputs to the cabinet's 0 V at one point.
k6 = EL4134("K6", out1 = yv1_cmd, gnd1 = yv1_ref, out2 = yv2_cmd, gnd2 = yv2_ref, out3 = u1_ref, gnd3 = u1_ref_ret,
    gnd4 = zero_v, purpose = "YV-1 and YV-2 commands, U1 speed reference")
k7 = EL9100("K7", p1 = stop, z1 = zero_v, pc_24v = pc_stop, pc_0v = pc_stop_0v, pc_pe = pe_rail,
    purpose = "the outputs' supply, behind the emergency stop")
k8 = EL2008("K8", out1 = u1_run, out2 = lamp, pc_24v = pc_stop, pc_0v = pc_stop_0v, pc_pe = pe_rail,
    purpose = "U1 run, hydraulics lamp")
k9 = EL9011("K9")

# --- Rail 3: 24 V distribution, the valves' strip, the motor cable's earth -------------
# X1: +24 V behind F1, 0 V, and the +24 V behind the emergency stop,
# each bridged: the hubs the policy wires each of the three from.
x1_p1 = PT_2_5("X1.P1", p = fused, purpose = "+24 V distribution")
x1_p2 = PT_2_5("X1.P2", p = fused, purpose = "+24 V distribution")
x1_m1 = PT_2_5_BU("X1.M1", p = zero_v, purpose = "0 V distribution")
x1_m2 = PT_2_5_BU("X1.M2", p = zero_v, purpose = "0 V distribution")
x1_m3 = PT_2_5_BU("X1.M3", p = zero_v, purpose = "0 V distribution")
x1_m4 = PT_2_5_BU("X1.M4", p = zero_v, purpose = "0 V distribution")
x1_m5 = PT_2_5_BU("X1.M5", p = zero_v, purpose = "0 V distribution")
x1_s1 = PT_2_5("X1.S1", p = stop, purpose = "+24 V behind the emergency stop")
x1_s2 = PT_2_5("X1.S2", p = stop, purpose = "+24 V behind the emergency stop")
x1_s3 = PT_2_5("X1.S3", p = stop, purpose = "+24 V behind the emergency stop")
FBS_2_5("X1.BP", p1 = x1_p1.bridge, p2 = x1_p2.bridge)
FBS_2_5("X1.BM1", p1 = x1_m1.bridge, p2 = x1_m2.bridge)
FBS_2_5("X1.BM2", p1 = x1_m2.bridge, p2 = x1_m3.bridge)
FBS_2_5("X1.BM3", p1 = x1_m3.bridge, p2 = x1_m4.bridge)
FBS_2_5("X1.BM4", p1 = x1_m4.bridge, p2 = x1_m5.bridge)
FBS_2_5("X1.BS1", p1 = x1_s1.bridge, p2 = x1_s2.bridge)
FBS_2_5("X1.BS2", p1 = x1_s2.bridge, p2 = x1_s3.bridge)
# X2: the valves, J10's field side on point 1. Each command's screen and
# each housing's earth land on a PE block, on the rail.
x2_1 = PT_2_5("X2.1", p1 = w201, p2 = stop, purpose = "YV-1 supply, behind the emergency stop")
x2_2 = PT_2_5_BU("X2.2", p1 = w202, p2 = zero_v, purpose = "YV-1 0 V")
x2_3 = PT_2_5("X2.3", p1 = w203, p2 = yv1_cmd, purpose = "YV-1 command +")
x2_4 = PT_2_5("X2.4", p1 = w204, p2 = yv1_ref, purpose = "YV-1 command -")
x2_5 = PT_2_5_PE("X2.5", p1 = w205, rail = pe_rail, purpose = "YV-1 command's screen")
x2_6 = PT_2_5_PE("X2.6", p1 = w206, rail = pe_rail, purpose = "YV-1 housing")
x2_7 = PT_2_5("X2.7", p1 = w207, p2 = stop, purpose = "YV-2 supply, behind the emergency stop")
x2_8 = PT_2_5_BU("X2.8", p1 = w208, p2 = zero_v, purpose = "YV-2 0 V")
x2_9 = PT_2_5("X2.9", p1 = w209, p2 = yv2_cmd, purpose = "YV-2 command +")
x2_10 = PT_2_5("X2.10", p1 = w210, p2 = yv2_ref, purpose = "YV-2 command -")
x2_11 = PT_2_5_PE("X2.11", p1 = w211, rail = pe_rail, purpose = "YV-2 command's screen")
x2_12 = PT_2_5_PE("X2.12", p1 = w212, rail = pe_rail, purpose = "YV-2 housing")
# XM: the motor cable's earth core.
xm_pe = PT_4_PE("XM.PE", p1 = motor.pe, rail = pe_rail, purpose = "motor cable earth")

# --- Rail 4: the sensors' strip ---------------------------------------------------------
# J11's field side on point 1. A loop's supply comes from the EL3054 point
# beside its input; a three-wire sensor's 0 V and a measuring system's
# signal ground from the EL9184's 0 V points. Each screen lands on a PE
# block: earthed here, cut back at the device.
x3_1 = PT_2_5("X3.1", p1 = w231, p2 = k3.supply1, purpose = "ZT-1 supply")
x3_2 = PT_2_5_BU("X3.2", p1 = w232, p2 = k5.z1, purpose = "ZT-1 0 V")
x3_3 = PT_2_5("X3.3", p1 = w233, p2 = k3.in1, purpose = "ZT-1 signal")
x3_4 = PT_2_5_BU("X3.4", p1 = w234, p2 = k5.z2, purpose = "ZT-1 signal ground")
x3_5 = PT_2_5_PE("X3.5", p1 = w235, rail = pe_rail, purpose = "ZT-1 supply pair's screen")
x3_6 = PT_2_5_PE("X3.6", p1 = w236, rail = pe_rail, purpose = "ZT-1 signal pair's screen")
x3_7 = PT_2_5("X3.7", p1 = w237, p2 = k3.supply2, purpose = "ZT-2 supply")
x3_8 = PT_2_5_BU("X3.8", p1 = w238, p2 = k5.z3, purpose = "ZT-2 0 V")
x3_9 = PT_2_5("X3.9", p1 = w239, p2 = k3.in2, purpose = "ZT-2 signal")
x3_10 = PT_2_5_BU("X3.10", p1 = w240, p2 = k5.z4, purpose = "ZT-2 signal ground")
x3_11 = PT_2_5_PE("X3.11", p1 = w241, rail = pe_rail, purpose = "ZT-2 supply pair's screen")
x3_12 = PT_2_5_PE("X3.12", p1 = w242, rail = pe_rail, purpose = "ZT-2 signal pair's screen")
x3_13 = PT_2_5("X3.13", p1 = w243, p2 = k3.supply3, purpose = "ZT-3 supply")
x3_14 = PT_2_5_BU("X3.14", p1 = w244, p2 = k5.z5, purpose = "ZT-3 0 V")
x3_15 = PT_2_5("X3.15", p1 = w245, p2 = k3.in3, purpose = "ZT-3 signal")
x3_16 = PT_2_5_PE("X3.16", p1 = w246, rail = pe_rail, purpose = "ZT-3 screen")
x3_17 = PT_2_5("X3.17", p1 = w247, p2 = k3.supply4, purpose = "PT-1 loop supply")
x3_18 = PT_2_5("X3.18", p1 = w248, p2 = k3.in4, purpose = "PT-1 loop return")
x3_19 = PT_2_5_PE("X3.19", p1 = w249, rail = pe_rail, purpose = "PT-1 screen")
x3_20 = PT_2_5("X3.20", p1 = w250, p2 = k4.supply1, purpose = "PT-11 loop supply")
x3_21 = PT_2_5("X3.21", p1 = w251, p2 = k4.in1, purpose = "PT-11 loop return")
x3_22 = PT_2_5_PE("X3.22", p1 = w252, rail = pe_rail, purpose = "PT-11 screen")
x3_23 = PT_2_5("X3.23", p1 = w253, p2 = k4.supply2, purpose = "PT-21 loop supply")
x3_24 = PT_2_5("X3.24", p1 = w254, p2 = k4.in2, purpose = "PT-21 loop return")
x3_25 = PT_2_5_PE("X3.25", p1 = w255, rail = pe_rail, purpose = "PT-21 screen")
x3_26 = PT_2_5("X3.26", p1 = w256, p2 = k5.p1, purpose = "F-1 clogging switch feed")
x3_27 = PT_2_5("X3.27", p1 = w257, p2 = k2.in2, purpose = "F-1 clogging switch signal")
x3_28 = PT_2_5_PE("X3.28", p1 = w258, rail = pe_rail, purpose = "F-1 screen")

# --- Door: the emergency stop and the lamp ---------------------------------------------
s1 = S3SU1100_1HB20_1CG0("S1", tag = "S1", a = fused, b = stop, purpose = "emergency stop")
h1 = PHT22_PL_GN("H1", tag = "H1", a = lamp, b = zero_v, purpose = "hydraulics on")

# --- Wall: the trunk's D38999 receptacles ------------------------------------------------
# Wall mounting receptacles with pins on the bottom: the trunk's plugs bring
# the sockets. J10, size 20 contacts, for the valves, which draw up to 2 A
# each; J11, 22D, for the sensors. Keyed apart, so the two plugs cannot be
# swapped. The face carries the trunk's circuits, the back what the strips
# take; a spare cavity takes its contact and a sealing plug.
j10 = D38999("J10", style = WALL_MOUNT, arrangement = A_15_19, contacts = PINS, key = KEY_A,
    faceA = valves.yv1_supply, faceB = valves.yv1_zero, faceC = valves.yv1_cmd_p, faceD = valves.yv1_cmd_n,
    faceE = valves.yv1_screen, faceF = valves.yv1_pe,
    faceG = valves.yv2_supply, faceH = valves.yv2_zero, faceJ = valves.yv2_cmd_p, faceK = valves.yv2_cmd_n,
    faceL = valves.yv2_screen, faceM = valves.yv2_pe,
    backA = w201, backB = w202, backC = w203, backD = w204,
    backE = w205, backF = w206,
    backG = w207, backH = w208, backJ = w209, backK = w210,
    backL = w211, backM = w212,
    backN = NotConnected(), backP = NotConnected(), backR = NotConnected(), backS = NotConnected(),
    backT = NotConnected(), backU = NotConnected(), backV = NotConnected(), purpose = "trunk, valves")
j11 = D38999("J11", style = WALL_MOUNT, arrangement = A_15_35, contacts = PINS, key = KEY_N,
    face1 = sensors.zt1_supply, face2 = sensors.zt1_zero, face3 = sensors.zt1_signal, face4 = sensors.zt1_ground,
    face5 = sensors.zt1_screen_a, face6 = sensors.zt1_screen_b,
    face7 = sensors.zt2_supply, face8 = sensors.zt2_zero, face9 = sensors.zt2_signal, face10 = sensors.zt2_ground,
    face11 = sensors.zt2_screen_a, face12 = sensors.zt2_screen_b,
    face13 = sensors.zt3_supply, face14 = sensors.zt3_zero, face15 = sensors.zt3_signal, face16 = sensors.zt3_screen,
    face17 = sensors.pt1_p, face18 = sensors.pt1_n, face19 = sensors.pt1_screen,
    face20 = sensors.pt11_p, face21 = sensors.pt11_n, face22 = sensors.pt11_screen,
    face23 = sensors.pt21_p, face24 = sensors.pt21_n, face25 = sensors.pt21_screen,
    face26 = sensors.f1_feed, face27 = sensors.f1_sig, face28 = sensors.f1_screen,
    back1 = w231, back2 = w232, back3 = w233,
    back4 = w234, back5 = w235, back6 = w236,
    back7 = w237, back8 = w238, back9 = w239,
    back10 = w240, back11 = w241, back12 = w242,
    back13 = w243, back14 = w244, back15 = w245,
    back16 = w246,
    back17 = w247, back18 = w248, back19 = w249,
    back20 = w250, back21 = w251, back22 = w252,
    back23 = w253, back24 = w254, back25 = w255,
    back26 = w256, back27 = w257, back28 = w258,
    back29 = NotConnected(), back30 = NotConnected(), back31 = NotConnected(), back32 = NotConnected(),
    back33 = NotConnected(), back34 = NotConnected(), back35 = NotConnected(), back36 = NotConnected(),
    back37 = NotConnected(), purpose = "trunk, sensors")

# --- Where everything goes ------------------------------------------------------
Panel(
    Rail(
        Row(x0_l1, x0_l2, x0_l3, x0_pe, x0_pe2),
        Gap(mm(10)),
        Row(f2, ends = None),
        Gap(mm(10)),
        Row(g1, ends = None),
        Gap(mm(10)),
        Row(f1, ends = None),
        Gap(mm(10)),
        Row(q1, ends = None),
    ),
    Rail(
        Row(u1, ends = None),
        Gap(mm(20)),
        Row(k1, k2, k3, k4, k5, k6, k7, k8, k9, ends = RIGHT),
    ),
    Rail(
        Row(x1_p1, x1_p2, x1_m1, x1_m2, x1_m3, x1_m4, x1_m5, x1_s1, x1_s2, x1_s3),
        Gap(mm(10)),
        Row(x2_1, x2_2, x2_3, x2_4, x2_5, x2_6, x2_7, x2_8, x2_9, x2_10, x2_11, x2_12),
        Gap(mm(10)),
        Row(xm_pe),
    ),
    Rail(
        Row(x3_1, x3_2, x3_3, x3_4, x3_5, x3_6, x3_7, x3_8, x3_9, x3_10, x3_11, x3_12, x3_13, x3_14,
            x3_15, x3_16, x3_17, x3_18, x3_19, x3_20, x3_21, x3_22, x3_23, x3_24, x3_25, x3_26, x3_27, x3_28),
    ))

# The main switch, the emergency stop and the lamp on the door; on the
# bottom, the trunk's receptacles, the mains cable's gland, and the motor
# cable's EMC gland, which clamps its braid all round on the enclosure.
Enclosure(MAS0806030R5,
    door = Face(
        Row(q0, s1, h1),
    ),
    bottom = Face(
        Row(j10, j11, G_INS_M20, SKINTOP_MS_SC_M20),
    ))

Cabinet(name = "CAB-1", wiring = Wiring, layout = Layout)
