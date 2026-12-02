"""Control cabinet CAB-1: the station's control and charging.

A Phoenix stainless enclosure. On the mounting plate, the mains strip, a
24 V supply and the battery charger that charges the vehicle through the
umbilical, a Beckhoff EtherCAT block, and the two terminal strips the wall
connectors are wired from. On the door, the start button and the
lamp; on the bottom wall, two HEAVYCON bulkhead connectors, X10 to the
skid's junction box and X11 to the umbilical, and the gland the mains
cable enters by.

    Rail 1  X0.L X0.N X0.PE | G1 | G2 | F1
    Rail 2  K1 K2 K3 K4 K5 K6
    Rail 3  X1.1 … X1.4 | X2.1 … X2.6 | X3.P1 X3.P2 X3.P3 X3.M1 X3.M2

The wires are derived from the nets by the project's wiring policy; the
charge current's are stated, since they are larger than the policy's.
"""
load("@pf/layout.star", "Enclosure", "Face", "Gap", "Panel", "RIGHT", "Rail", "Row")
load("@hardware/beckhoff.star", "EK1100", "EL1008", "EL2008", "EL3054", "EL6021", "EL9011")
load("@hardware/phoenix.star", "PT_2_5", "PT_2_5_BU", "PT_2_5_PE", "PT_4_HESI", "QUINT4_PS_1AC_24DC_5",
     "QUINT4_CHARGER_1AC_24DC_10", "FBS_2_5", "PHT22_FR_GN_PT10", "PHT22_PL_GN", "C_S6_A_600X600X210", "G_INS_M20")
load("@hardware/heavycon.star", "Heavycon", "HC_STA_B10_BWD", "HC_B10_I_UT_F")
load("@hardware/cables.star", "hookup_wire")
load("@hardware/ferrules.star", "TWIN_FERRULE_075")
load("@hardware/interfaces.star", "Loop420")
load("@pf/colours.star", "BU", "RD")
load("//lib/interfaces.star", "Ac230", "Dc0", "Dc24", "Pe", "Umbilical")
load("//lib/policies.star", "Layout", "Wiring")

mains = io(Ac230)
# The skid's two pressure loops, on the wall connector to the junction box.
field = io(Loop420)
field2 = io(Loop420)
umbilical = io(Umbilical)

Presentation(kind = "control cabinet", lens = ELECTRICAL)

# --- Nets ----------------------------------------------------------------------
psu_p = Dc24("+24V")
fused = Dc24("+24V-F")
zero_v = Dc0("0V")
pe_rail = Pe("PE-RAIL")
pc_24v = Net("PC24")
pc_0v = Net("PC0")
# Behind each wall connector, the circuits on their way to the strips; and
# past the strips, at the terminals that read and drive them.
pt301_in = Loop420("PT-301.in")
pt302_in = Loop420("PT-302.in")
pt301 = Loop420("PT-301")
pt302 = Loop420("PT-302")
umb = Umbilical("umbilical.in")
data_a = Net("RS485.A")
data_b = Net("RS485.B")
present_sig = Net("PRESENT.sig")
start = Net("START")
lamp = Net("LAMP")

# --- Rail 1: mains, supply, charger, fuse ---------------------------------------------
# Each mains block takes the incoming cable and the two supplies: both of
# its points are on the net, and the cable lands on the first.
x0_l = PT_2_5("X0.L", p = mains.L, purpose = "mains L")
x0_n = PT_2_5_BU("X0.N", p = mains.N, purpose = "mains N")
x0_pe = PT_2_5_PE("X0.PE", p = mains.PE, rail = pe_rail, purpose = "protective earth")
g1 = QUINT4_PS_1AC_24DC_5("G1", L = mains.L, N = mains.N, PE = mains.PE, p = psu_p, n = zero_v,
    purpose = "24 V DC control supply")
# The charger's output is the vehicle's charge current, on conductors of
# its own size: the sheet states them.
charge_out = hookup_wire(RD, gauge = mm2(2.5))
charge_ret = hookup_wire(BU, gauge = mm2(2.5))
wc1 = charge_out("WC1", length = mm(700))
wc2 = charge_ret("WC2", length = mm(700))
wc3 = charge_out("WC3", length = mm(500))
wc4 = charge_ret("WC4", length = mm(500))
g2 = QUINT4_CHARGER_1AC_24DC_10("G2", L = mains.L, N = mains.N, PE = mains.PE, bat_p = wc1, bat_n = wc2,
    purpose = "vehicle battery charger")
f1 = PT_4_HESI("F1", p1 = psu_p, p2 = fused, purpose = "24 V DC control circuit fuse")

# --- Rail 2: EtherCAT block -----------------------------------------------------------
k1 = EK1100("K1", us_p = fused, up_p = fused, us_n = zero_v, up_n = zero_v,
    pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail, purpose = "EtherCAT coupler")
k2 = EL1008("K2", in1 = present_sig, in2 = start, pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail,
    purpose = "umbilical present, start button")
k3 = EL2008("K3", out1 = lamp, pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail, purpose = "door lamp")
k4 = EL3054("K4", in1 = pt301.n, supply1 = pt301.p, in2 = pt302.n, supply2 = pt302.p,
    pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail, purpose = "PT-301 and PT-302 loops")
k5 = EL6021("K5", tx_p = data_a, rx_p = data_a, tx_n = data_b, rx_n = data_b, purpose = "RS-485 to the vehicle")
k6 = EL9011("K6")

# --- Rail 3: terminal strips ------------------------------------------------------------
# X1: the skid's loops, cabinet side point 1, at the top toward the
# terminals above; field side point 2, toward the bulkhead connectors below.
x1_1 = PT_2_5("X1.1", p1 = pt301.p, p2 = pt301_in.p, purpose = "PT-301 loop supply")
x1_2 = PT_2_5("X1.2", p1 = pt301.n, p2 = pt301_in.n, purpose = "PT-301 loop return")
x1_3 = PT_2_5("X1.3", p1 = pt302.p, p2 = pt302_in.p, purpose = "PT-302 loop supply")
x1_4 = PT_2_5("X1.4", p1 = pt302.n, p2 = pt302_in.n, purpose = "PT-302 loop return")
# X2: the umbilical's circuits. The charge current's conductors are stated,
# on both sides of its two blocks.
x2_1 = PT_2_5("X2.1", p1 = wc1, p2 = wc3, purpose = "charge +")
x2_2 = PT_2_5_BU("X2.2", p1 = wc2, p2 = wc4, purpose = "charge −")
# The EL6021 joins its transmit and receive lines in RS485 mode by its
# wiring: two wires leave each data block's point 1, in one twin ferrule.
x2_3 = PT_2_5("X2.3", p1 = TWIN_FERRULE_075(data_a), p2 = umb.data_a, purpose = "RS-485 A")
x2_4 = PT_2_5("X2.4", p1 = TWIN_FERRULE_075(data_b), p2 = umb.data_b, purpose = "RS-485 B")
x2_5 = PT_2_5("X2.5", p1 = fused, p2 = umb.present_feed, purpose = "present loop feed")
x2_6 = PT_2_5("X2.6", p1 = present_sig, p2 = umb.present_sig, purpose = "present loop return")
# X3: +24 V and 0 V distribution, bridged.
x3_p1 = PT_2_5("X3.P1", p = fused, purpose = "+24 V distribution")
x3_p2 = PT_2_5("X3.P2", p = fused, purpose = "+24 V distribution")
x3_p3 = PT_2_5("X3.P3", p = fused, purpose = "+24 V distribution")
x3_m1 = PT_2_5_BU("X3.M1", p = zero_v, purpose = "0 V distribution")
x3_m2 = PT_2_5_BU("X3.M2", p = zero_v, purpose = "0 V distribution")
x3_bp1 = FBS_2_5("X3.BP1", p1 = x3_p1.bridge, p2 = x3_p2.bridge)
x3_bp2 = FBS_2_5("X3.BP2", p1 = x3_p2.bridge, p2 = x3_p3.bridge)
x3_bm = FBS_2_5("X3.BM", p1 = x3_m1.bridge, p2 = x3_m2.bridge)

# --- Door: start button and lamp --------------------------------------------------------
s1 = PHT22_FR_GN_PT10("S1", a = fused, b = start, purpose = "start fuelling")
h1 = PHT22_PL_GN("H1", a = lamp, b = zero_v, purpose = "vehicle connected")

# --- Wall: HEAVYCON bulkhead connectors -------------------------------------------------
# Field side on the face, cabinet side behind; a screw insert takes the
# policy's ferruled wires.
x10 = Heavycon("X10", housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F,
    face1 = field.p, face2 = field.n, face3 = field2.p, face4 = field2.n,
    back1 = pt301_in.p, back2 = pt301_in.n, back3 = pt302_in.p, back4 = pt302_in.n,
    back5 = NotConnected(), back6 = NotConnected(), back7 = NotConnected(), back8 = NotConnected(),
    back9 = NotConnected(), back10 = NotConnected(), backPE = NotConnected(), purpose = "to the skid")
x11 = Heavycon("X11", housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F,
    face1 = umbilical.charge_p, face2 = umbilical.charge_n, face3 = umbilical.data_a, face4 = umbilical.data_b,
    face5 = umbilical.present_feed, face6 = umbilical.present_sig,
    back1 = wc3, back2 = wc4, back3 = umb.data_a, back4 = umb.data_b,
    back5 = umb.present_feed, back6 = umb.present_sig,
    back7 = NotConnected(), back8 = NotConnected(), back9 = NotConnected(), back10 = NotConnected(),
    backPE = NotConnected(), purpose = "to the umbilical")

# --- What the parts do together -------------------------------------------------
# One frame per job on the schematic; a wire that leaves a frame is broken
# there, and its two ends name each other.
Function("Mains entry", x0_l, x0_n, x0_pe,
    doc = """The mains cable enters by the gland on the bottom wall and lands
    on X0. Both supplies take L, N and PE from X0; the PE block bonds the
    rail.""")
Function("24 V supply", g1, f1, x3_p1, x3_p2, x3_p3, x3_m1, x3_m2, x3_bp1, x3_bp2, x3_bm,
    doc = """G1 makes 24 V DC from the mains. F1 fuses all of it for the
    control circuit, and X3 hands out +24 V and 0 V on two bridged groups.""")
Function("Vehicle charging", g2, x2_1, x2_2,
    doc = """G2 charges the vehicle's battery through the umbilical. Its
    current is larger than the control circuit's, so its four wires are
    stated in the sheet, 2.5 mm², and not derived.""")
Function("Umbilical", x11, x2_3, x2_4, x2_5, x2_6, k5,
    doc = """X11 is the umbilical's wall connector. The RS-485 pair runs to
    K5, the present loop is fed from +24 V and read back on K2.""")
Function("Skid loops", x10, x1_1, x1_2, x1_3, x1_4, k4,
    doc = """X10 brings the skid's two 4-20 mA loops, PT-301 and PT-302, in
    from the junction box. X1 lands them, and K4 supplies and reads both.""")
Function("Controller", k1, k2, k3, k6,
    doc = """The EtherCAT block: K1 couples it and feeds its power contacts,
    K2 reads the present loop and the start button, K3 drives the lamp, K6
    closes the bus.""")
Function("Operator door", s1, h1,
    doc = """On the door: S1 starts fuelling, H1 shows the vehicle is
    connected.""")

# --- Where everything goes ------------------------------------------------------
Panel(
    Rail(
        Row(x0_l, x0_n, x0_pe),
        Gap(mm(10)),
        Row(g1, ends = None),
        Gap(mm(10)),
        Row(g2, ends = None),
        Gap(mm(10)),
        Row(f1),
    ),
    Rail(
        Row(k1, k2, k3, k4, k5, k6, ends = RIGHT),
    ),
    Rail(
        Row(x1_1, x1_2, x1_3, x1_4),
        Gap(mm(10)),
        Row(x2_1, x2_2, x2_3, x2_4, x2_5, x2_6),
        Gap(mm(10)),
        Row(x3_p1, x3_p2, x3_p3, x3_m1, x3_m2),
    ))

# The enclosure, and what is on its faces: the start button and the lamp on
# the door; on the bottom, where the field harness and the umbilical plug in
# and the mains cable enters, the two wall connectors and a gland.
Enclosure(C_S6_A_600X600X210,
    door = Face(
        Row(s1, h1),
    ),
    bottom = Face(
        Row(x10, x11, G_INS_M20),
    ))

Cabinet(name = "CAB-1", wiring = Wiring, layout = Layout)
