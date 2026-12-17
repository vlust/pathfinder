"""How CAB-1 is built: its stated wires, its plate, its enclosure, and
what the station reaches of it."""
load("@pf/layout.star", "Enclosure", "Face", "Gap", "Gland", "Panel", "RIGHT", "Rail", "Row")
load("@hardware/beckhoff.star", "ZK2030_1200_0150")
load("@hardware/phoenix.star", "C_S6_A_600X600X210", "G_INS_M20")
load("@hardware/cables.star", "hookup_wire")
load("@hardware/ferrules.star", "TWIN_FERRULE_075")
load("//lib/ethernet.star", "ZK1090_9191")
load("@pf/colours.star", "BU", "RD")
load("//lib/policies.star", "Layout", "Wiring")

# --- Stated wires ------------------------------------------------------------------
# The charger's output is the vehicle's charge current, on conductors of
# its own size: the sheet states them, on both sides of X2's two blocks.
charge_out = hookup_wire(RD, gauge = mm2(2.5))
charge_ret = hookup_wire(BU, gauge = mm2(2.5))
charge_out("WC1", g2.bat_p, x2_1.p1, length = mm(700))
charge_ret("WC2", g2.bat_n, x2_2.p1, length = mm(700))
charge_out("WC3", x2_1.p2, x11.back1, length = mm(500))
charge_ret("WC4", x2_2.p2, x11.back2, length = mm(500))

# The EL6021 joins its transmit and receive lines in RS485 mode by its
# wiring: two wires leave each data block's point 1, in one twin ferrule.
TWIN_FERRULE_075(x2_3.p1)
TWIN_FERRULE_075(x2_4.p1)

# EtherCAT from K1's out to the wall feedthrough: a patch cord, bought in
# the shortest length that covers the run.
ZK1090_9191("WE1", k1.x2, x12.inside)

# The 12 m field route plus reach inside the enclosure and at the skid.
w304 = ZK2030_1200_0150("W304", length = mm(15000),
    b1 = x4_1.p2, b2 = x4_2.p2, b3 = x0_fe.p2, b4 = x4_3.p2, b5 = x4_4.p2)

# --- Where everything goes ------------------------------------------------------
Panel(
    Rail(
        Row(x0_l, x0_n, x0_pe, x0_fe),
        Gap(mm(10)),
        Row(g1, ends = None),
        Gap(mm(10)),
        Row(g2, ends = None),
        Gap(mm(10)),
        Row(f1),
        # X0.PE's foot bonds the rail to PE.
        potential = mains.PE,
    ),
    Rail(
        Row(k1, k2, k3, k4, k5, k6, ends = RIGHT),
    ),
    Rail(
        Row(x1_1, x1_2, x1_3, x1_4),
        Gap(mm(10)),
        Row(x2_1, x2_2, x2_3, x2_4, x2_5, x2_6),
        Gap(mm(10)),
        Row(x3_p1, x3_p2, x3_p3, x3_p4, x3_m1, x3_m2, x3_m3),
        Gap(mm(10)),
        Row(x4_1, x4_2, x4_3, x4_4),
    ))

# The enclosure, and what is on its faces: the start button and the lamp on
# the door; on the bottom, where the field harness, the umbilical and the
# skid's EtherCAT cord plug in and the mains cable enters, the two wall
# connectors, the feedthrough and two glands.
Enclosure(C_S6_A_600X600X210,
    door = Face(
        Row(s1, h1),
    ),
    bottom = Face(
        Row(x10, x11, x12, G_INS_M20, Gland(G_INS_M20, w304)),
    ))

# Mains lands on X0; the field harness, the umbilical and the EtherCAT cord
# plug into the wall.
bind(mains, L = x0_l.p1, N = x0_n.p1, PE = x0_pe.p1)
bind(field, x10.face)
bind(umbilical, x11.face)
bind(ethercat, x12.outside)
bind(power, w304)
Cabinet(name = "CAB-1", wiring = Wiring, layout = Layout)
