"""How CAB-1 is built: its stated wires, its plate, its enclosure, and
what the station reaches of it."""
load("@pf/layout.star", "Enclosure", "Face", "Gap", "Panel", "RIGHT", "Rail", "Row")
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
        Row(x3_p1, x3_p2, x3_p3, x3_m1, x3_m2),
    ))

# The enclosure, and what is on its faces: the start button and the lamp on
# the door; on the bottom, where the field harness, the umbilical and the
# skid's EtherCAT cord plug in and the mains cable enters, the two wall
# connectors, the feedthrough and a gland.
Enclosure(C_S6_A_600X600X210,
    door = Face(
        Row(s1, h1),
    ),
    bottom = Face(
        Row(x10, x11, x12, G_INS_M20),
    ))

# Mains lands on X0; the field harness, the umbilical and the EtherCAT cord
# plug into the wall.
expose(x0_l, x0_n, x0_pe, x10.face, x11.face, x12.outside)
Cabinet(name = "CAB-1", wiring = Wiring, layout = Layout)
