"""The Ethernet parts this station buys that the reference library does not
carry: the wall feedthrough and the two EtherCAT cables, each read from its
maker's data sheet, cited above it."""
load("@pf/components.star", "ComponentType", "Jack")
load("@pf/generics.star", "PANEL_CONNECTOR")
load("@pf/network.star", "CAT5", "CordType", "M12_D", "M8_A", "RJ45")

# Source: Weidmüller's data sheet for 8901620000,
# https://datasheet.weidmueller.com/pdf/en/8901620000/scope/2/
# Page 1: "Adapter, straight, RJ45, M12, Cat.5 (ISO/IEC 11801), IP67".
# Page 2: M12 socket to RJ45 socket, D-coded, 4 poles, shielded, IEC
# 60603-7-5 and IEC 61076-2-101; 1 A at 50 °C. Page 4: the front 23 mm wide
# and 24.6 mm high, 48.2 mm long; "Installation cut-out" Ø 16 mm with flats
# 13.8 mm apart. The thread and nut are on the M12 end, so the M12 socket
# is outside the wall and the RJ45 inside; the drawing says so, not the
# text. The sockets carry no marking, so each jack is marked as its face.
IE_M12_ADAP_S = ComponentType("weidmueller.IE-M12-ADAP-S", parent = PANEL_CONNECTOR,
    jacks = {
        "outside": Jack("M12", face = M12_D, shielded = True, doc = "outside the wall, for a field cord"),
        "inside": Jack("RJ45", face = RJ45, shielded = True, doc = "inside, for a patch cord"),
    },
    # Straight through: the link outside and the link inside are one
    # network, as a terminal's two points are one node.
    nets = [["M12", "RJ45"]],
    part = Part(manufacturer = "Weidmüller", mpn = "8901620000",
        designation = "IE-M12-ADAP S", category = "Cat.5", protection = "IP67",
        hole = mm(16), flats = mm(13.8), width = mm(23), height = mm(24.6), depth = mm(48.2),
        front = (mm(23), mm(24.6))),
    datasheet = "https://datasheet.weidmueller.com/pdf/en/8901620000/scope/2/",
    doc = """IE-M12-ADAP S: a straight Ethernet feedthrough for a wall, an M12
    D-coded socket outside and an RJ45 socket inside, Cat.5, shielded, IP67,
    in a Ø 16 mm hole with flats 13.8 mm apart, held by its nut.""")

def _sold(family, lengths):
    """Each length a family is sold in, in metres, with its order number:
    the family's code with its length in decimetres, as Beckhoff numbers
    them, unless the length is listed with a code of its own."""
    return [(mm(int(metres * 1000 + 0.5)), code if code else "%s-%s" % (family, ("000" + str(int(metres * 10 + 0.5)))[-4:]))
            for metres, code in lengths]

# Source: the data sheet ZK1090-9191-0xxx, revision 2.6,
# https://download.beckhoff.com/download/Document/io/accessories/zk1090-9191-0xxx_en.pdf
# "RJ45, plug, straight, male, 8-pin" at both ends, each "Shielding yes";
# "Electrical parameters (Ethernet) based on Cat.5"; the shield a "braiding
# of tinned copper wires"; 4 x 2 x 0.14 mm² (AWG26), PUR, Ø 5.9 mm. The
# lengths on pages 4 and 5; the last digits are decimetres, except the
# shortest and the three -50xx.
ZK1090_9191 = CordType("beckhoff.ZK1090-9191", ends = (RJ45, RJ45), category = CAT5, shielded = True,
    sold = _sold("ZK1090-9191", [(0.17, "ZK1090-9191-0001"), (0.23, "ZK1090-9191-5023"), (0.26, "ZK1090-9191-0002"),
        (0.32, "ZK1090-9191-5032"), (0.42, "ZK1090-9191-5042"), (0.5, None), (0.75, "ZK1090-9191-0007"), (1.0, None),
        (1.25, "ZK1090-9191-0012"), (1.5, None), (1.75, "ZK1090-9191-0017"), (2.0, None), (2.5, None), (3.0, None),
        (3.5, None), (4.0, None), (5.0, None), (5.5, None), (6.0, None), (7.0, None), (8.0, None), (9.0, None),
        (10.0, None), (12.0, None), (13.0, None), (15.0, None), (20.0, None), (25.0, None), (30.0, None),
        (35.0, None), (40.0, None), (45.0, None), (50.0, None)]),
    part = Part(manufacturer = "Beckhoff", designation = "ZK1090-9191-0xxx",
        category = "Cat.5", jacket = "PUR, green", diameter = mm(5.9)),
    datasheet = "https://download.beckhoff.com/download/Document/io/accessories/zk1090-9191-0xxx_en.pdf",
    doc = """Industrial Ethernet/EtherCAT patch cable, Cat.5, PUR, 4 x 2 x AWG26,
    an RJ45 plug moulded on each end, shielded by a tinned copper braid; for
    fixed installation, 0.17 to 50 m.""")

# Source: the data sheet ZK1090-3161-0xxx, revision 2.8,
# https://download.beckhoff.com/download/Document/io/accessories/zk1090-3161-0xxx_en.pdf
# "M8, plug, straight, male, 4-pin, A-coded – M12, plug, straight, male,
# 4-pin, D-coded", both heads "Shielding yes"; "Electrical parameters
# (Ethernet) based on Cat.5"; star quad, 1 x 4 x 0.14 mm² (AWG26), a tinned
# copper braid, PUR, Ø 5.4 mm, drag-chain suitable. The lengths on pages 5
# and 6; the last digits are decimetres, except the shortest.
ZK1090_3161 = CordType("beckhoff.ZK1090-3161", ends = (M8_A, M12_D), category = CAT5, shielded = True,
    sold = _sold("ZK1090-3161", [(0.17, "ZK1090-3161-0001")] + [(metres, None) for metres in [
        0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 1.0, 1.5, 1.6, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0, 7.0, 7.5, 8.0, 8.5, 9.0,
        10.0, 11.0, 12.0, 15.0, 18.0, 20.0, 22.0, 25.0, 30.0, 35.0, 50.0]]),
    part = Part(manufacturer = "Beckhoff", designation = "ZK1090-3161-0xxx",
        category = "Cat.5", jacket = "PUR, green", diameter = mm(5.4)),
    datasheet = "https://download.beckhoff.com/download/Document/io/accessories/zk1090-3161-0xxx_en.pdf",
    doc = """EtherCAT cable, PUR, AWG26, drag-chain suitable: an M8 A-coded plug,
    as an EtherCAT Box's socket takes, to an M12 D-coded plug, as a field
    socket or a wall feedthrough takes; Cat.5, shielded, 0.17 to 50 m.""")
