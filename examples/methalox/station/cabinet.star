"""Control cabinet CAB-1: the station's control and charging.

A Phoenix stainless enclosure. On the mounting plate, the mains strip, a
24 V supply and the battery charger that charges the vehicle through the
umbilical, a Beckhoff EtherCAT block, and the two terminal strips the wall
connectors are wired from. On the door, the start button and the
lamp; on the bottom wall, two HEAVYCON bulkhead connectors, X10 to the
skid's junction box and X11 to the umbilical, the EtherCAT feedthrough X12
to the skid's box, and glands for the mains and skid power cables.

    Rail 1  X0.L X0.N X0.PE X0.FE | G1 | G2 | F1
    Rail 2  K1 K2 K3 K4 K5 K6
    Rail 3  X1.1 … X1.4 | X2.1 … X2.6 | X3.P1 … X3.P4 X3.M1 … X3.M3 | X4.1 … X4.4

The wires are derived from the nets by the project's wiring policy; the
charge current's are stated, since they are larger than the policy's. Both,
the patch cord from K1 to X12, and where everything goes, are
cabinet.layout.star. The EtherCAT master is outside the station, so K1's
in, X1, is left open.
"""
load("@hardware/beckhoff.star", "EK1100", "EL1008", "EL2008", "EL3054", "EL6021", "EL9011")
load("@hardware/phoenix.star", "PT_2_5", "PT_2_5_BU", "PT_2_5_PE", "PT_4_HESI", "QUINT4_PS_1AC_24DC_5",
     "QUINT4_CHARGER_1AC_24DC_10", "FBS_2_5", "PHT22_FR_GN_PT10", "PHT22_PL_GN")
load("@hardware/heavycon.star", "Heavycon", "HC_STA_B10_BWD", "HC_B10_I_UT_F")
load("@hardware/interfaces.star", "Loop420")
load("//lib/ethernet.star", "IE_M12_ADAP_S")
load("//lib/interfaces.star", "Ac230", "Dc0", "Dc24", "SkidAtCabinet", "SkidPower", "Umbilical", "UmbilicalAtStation")

mains = io(Ac230)
# The skid's two pressure loops, on the wall connector to the junction box.
field = io(SkidAtCabinet)
umbilical = io(UmbilicalAtStation)
# EtherCAT on to the skid's box, at the wall feedthrough's M12.
ethercat = io(Link)
power = io(SkidPower)

Presentation(kind = "control cabinet", lens = ELECTRICAL)

# --- Nets ----------------------------------------------------------------------
psu_p = Dc24("+24V")
fused = Dc24("+24V-F")
zero_v = Dc0("0V")
pc_24v = Net("PC24")
pc_0v = Net("PC0")
ecat_out = Link("ECAT-OUT")
# Behind each wall connector, the circuits on their way to the strips; and
# past the strips, at the terminals that read and drive them.
pt301_in = Loop420("PT-301.in")
pt302_in = Loop420("PT-302.in")
pt301 = Loop420("PT-301")
pt302 = Loop420("PT-302")
umb = Umbilical("umbilical.in")
# The charger's output, on its way to the umbilical's strip.
charge_p = Net("CHARGE+")
charge_n = Net("CHARGE-")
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
x0_pe = PT_2_5_PE("X0.PE", p = mains.PE, purpose = "protective earth")
x0_fe = PT_2_5_PE("X0.FE", p2 = power.fe, purpose = "skid functional earth via the bonded rail")
g1 = QUINT4_PS_1AC_24DC_5("G1", L = mains.L, N = mains.N, PE = mains.PE, p = psu_p, n = zero_v,
    purpose = "24 V DC control supply")
g2 = QUINT4_CHARGER_1AC_24DC_10("G2", L = mains.L, N = mains.N, PE = mains.PE, bat_p = charge_p, bat_n = charge_n,
    purpose = "vehicle battery charger")
f1 = PT_4_HESI("F1", p1 = psu_p, p2 = fused, purpose = "24 V DC control circuit fuse")

# --- Rail 2: EtherCAT block -----------------------------------------------------------
k1 = EK1100("K1", us_p = fused, up_p = fused, us_n = zero_v, up_n = zero_v, x2 = ecat_out,
    pc_24v = pc_24v, pc_0v = pc_0v, purpose = "EtherCAT coupler")
k2 = EL1008("K2", in1 = present_sig, in2 = start, pc_24v = pc_24v, pc_0v = pc_0v,
    purpose = "umbilical present, start button")
k3 = EL2008("K3", out1 = lamp, pc_24v = pc_24v, pc_0v = pc_0v, purpose = "door lamp")
k4 = EL3054("K4", in1 = pt301.n, supply1 = pt301.p, in2 = pt302.n, supply2 = pt302.p,
    pc_24v = pc_24v, pc_0v = pc_0v, purpose = "PT-301 and PT-302 loops")
k5 = EL6021("K5", tx_p = data_a, rx_p = data_a, tx_n = data_b, rx_n = data_b, purpose = "RS-485 to the vehicle")
k6 = EL9011("K6")

# --- Rail 3: terminal strips ------------------------------------------------------------
# X1: the skid's loops, cabinet side point 1, at the top toward the
# terminals above; field side point 2, toward the bulkhead connectors below.
x1_1 = PT_2_5("X1.1", p1 = pt301.p, p2 = pt301_in.p, purpose = "PT-301 loop supply")
x1_2 = PT_2_5("X1.2", p1 = pt301.n, p2 = pt301_in.n, purpose = "PT-301 loop return")
x1_3 = PT_2_5("X1.3", p1 = pt302.p, p2 = pt302_in.p, purpose = "PT-302 loop supply")
x1_4 = PT_2_5("X1.4", p1 = pt302.n, p2 = pt302_in.n, purpose = "PT-302 loop return")
# X2: the umbilical's circuits.
x2_1 = PT_2_5("X2.1", p1 = charge_p, p2 = umb.charge_p, purpose = "charge +")
x2_2 = PT_2_5_BU("X2.2", p1 = charge_n, p2 = umb.charge_n, purpose = "charge −")
x2_3 = PT_2_5("X2.3", p1 = data_a, p2 = umb.data_a, purpose = "RS-485 A")
x2_4 = PT_2_5("X2.4", p1 = data_b, p2 = umb.data_b, purpose = "RS-485 B")
x2_5 = PT_2_5("X2.5", p1 = fused, p2 = umb.present_feed, purpose = "present loop feed")
x2_6 = PT_2_5("X2.6", p1 = present_sig, p2 = umb.present_sig, purpose = "present loop return")
# X3: +24 V and 0 V distribution, bridged.
x3_p1 = PT_2_5("X3.P1", p = fused, purpose = "+24 V distribution")
x3_p2 = PT_2_5("X3.P2", p = fused, purpose = "+24 V distribution")
x3_p3 = PT_2_5("X3.P3", p = fused, purpose = "+24 V distribution")
x3_p4 = PT_2_5("X3.P4", p = fused, purpose = "+24 V distribution")
x3_m1 = PT_2_5_BU("X3.M1", p = zero_v, purpose = "0 V distribution")
x3_m2 = PT_2_5_BU("X3.M2", p = zero_v, purpose = "0 V distribution")
x3_m3 = PT_2_5_BU("X3.M3", p = zero_v, purpose = "0 V distribution")
x3_bp1 = FBS_2_5("X3.BP1", p1 = x3_p1.bridge, p2 = x3_p2.bridge)
x3_bp2 = FBS_2_5("X3.BP2", p1 = x3_p2.bridge, p2 = x3_p3.bridge)
x3_bp3 = FBS_2_5("X3.BP3", p1 = x3_p3.bridge, p2 = x3_p4.bridge)
x3_bm = FBS_2_5("X3.BM", p1 = x3_m1.bridge, p2 = x3_m2.bridge)
x3_bm2 = FBS_2_5("X3.BM2", p1 = x3_m2.bridge, p2 = x3_m3.bridge)

# X4 feeds both circuits from F1. Each has its own return to the cabinet.
x4_1 = PT_2_5_BU("X4.1", p1 = zero_v, p2 = power.gndp, purpose = "skid output return")
x4_2 = PT_2_5_BU("X4.2", p1 = zero_v, p2 = power.gnds, purpose = "skid control return")
x4_3 = PT_2_5("X4.3", p1 = fused, p2 = power.us, purpose = "skid control supply")
x4_4 = PT_2_5("X4.4", p1 = fused, p2 = power.up, purpose = "skid output supply")

# --- Door: start button and lamp --------------------------------------------------------
s1 = PHT22_FR_GN_PT10("S1", a = fused, b = start, purpose = "start fuelling")
h1 = PHT22_PL_GN("H1", a = lamp, b = zero_v, purpose = "vehicle connected")

# --- Wall: HEAVYCON bulkhead connectors -------------------------------------------------
# Field side on the face, cabinet side behind; a screw insert takes the
# policy's ferruled wires.
x10 = Heavycon("X10", housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F,
    face = field,
    back1 = pt301_in.p, back2 = pt301_in.n, back3 = pt302_in.p, back4 = pt302_in.n,
    back5 = NotConnected(), back6 = NotConnected(), back7 = NotConnected(), back8 = NotConnected(),
    back9 = NotConnected(), back10 = NotConnected(), backPE = NotConnected(), purpose = "to the skid")
x11 = Heavycon("X11", housing = HC_STA_B10_BWD, insert = HC_B10_I_UT_F,
    face = umbilical,
    back1 = umb.charge_p, back2 = umb.charge_n, back3 = umb.data_a, back4 = umb.data_b,
    back5 = umb.present_feed, back6 = umb.present_sig,
    back7 = NotConnected(), back8 = NotConnected(), back9 = NotConnected(), back10 = NotConnected(),
    backPE = NotConnected(), purpose = "to the umbilical")
# EtherCAT through the wall: RJ45 inside, from K1's out, M12 outside.
x12 = IE_M12_ADAP_S("X12", inside = ecat_out, outside = ethercat, purpose = "EtherCAT to the skid")

# --- What the parts do together -------------------------------------------------
# One frame per job on the schematic; a wire that leaves a frame is broken
# there, and its two ends name each other.
Function("Mains entry", x0_l, x0_n, x0_pe,
    doc = """The mains cable enters by the gland on the bottom wall and lands
    on X0. Both supplies take L, N and PE from X0; the PE block bonds the
    rail.""")
Function("24 V supply", g1, f1, x3_p1, x3_p2, x3_p3, x3_p4, x3_m1, x3_m2, x3_m3,
    x3_bp1, x3_bp2, x3_bp3, x3_bm, x3_bm2,
    doc = """G1 makes 24 V DC from the mains. F1 fuses all of it for the
    control circuit, and X3 hands out +24 V and 0 V on two bridged groups.""")
Function("Vehicle charging", g2, x2_1, x2_2,
    doc = """G2 charges the vehicle's battery through the umbilical. Its
    current is larger than the control circuit's, so its four wires are
    stated in the layout sheet, 2.5 mm², and not derived.""")
Function("Umbilical", x11, x2_3, x2_4, x2_5, x2_6, k5,
    doc = """X11 is the umbilical's wall connector. The RS-485 pair runs to
    K5, the present loop is fed from +24 V and read back on K2.""")
Function("Skid power", x4_1, x4_2, x4_3, x4_4, x0_fe,
    doc = "W304 supplies the skid EtherCAT box from X4. Its functional earth lands on X0.FE.")
Function("Skid loops", x10, x1_1, x1_2, x1_3, x1_4, k4,
    doc = """X10 brings the skid's two 4-20 mA loops, PT-301 and PT-302, in
    from the junction box. X1 lands them, and K4 supplies and reads both.""")
Function("Controller", k1, k2, k3, k6, x12,
    doc = """The EtherCAT block: K1 couples it and feeds its power contacts,
    K2 reads the present loop and the start button, K3 drives the lamp, K6
    closes the bus. K1's out goes on through X12 to the skid's box.""")
Function("Operator door", s1, h1,
    doc = """On the door: S1 starts fuelling, H1 shows the vehicle is
    connected.""")
