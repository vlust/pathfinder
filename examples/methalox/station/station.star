"""Station: the control cabinet, the fuelling skid, and the field harness
between them. Industrial throughout: HEAVYCON on the cabinet's wall, M12
on the skid. A system of its own: the cabinet and the skid are its bodies,
and the field harness runs between them.
"""
load("@hardware/interfaces.star", "Loop420")
load("@hardware/heavycon.star", "Heavycon", "HC_STA_B10_HLFD", "HC_B10_I_UT_M")
load("@hardware/phoenix.star", "SAC_4P_186_075")
load("//lib/interfaces.star", "Ac230", "Dc0", "Dc24", "Fill", "SkidAtCabinet", "SkidPower", "UmbilicalAtStation")

Cabinet = Module("cabinet.star")
Skid = Module("skid.star")

mains = io(Ac230)
umbilical = io(UmbilicalAtStation)
fill = io(Fill)

Presentation(kind = "station")

# The skid's two loops: their mate on the cabinet's wall connector, and each
# at the junction box.
wall = SkidAtCabinet("skid.wall")
jb = Loop420("PT-301.jb")
jb2 = Loop420("PT-302.jb")

# EtherCAT from the cabinet's wall to the skid's box: one link, its cord
# stated in station.layout.star.
ethercat = Link("ECAT-SKID")
power = SkidPower(gndp = Dc0("W304.gndp"), gnds = Dc0("W304.gnds"), fe = mains.PE,
    us = Dc24("W304.us"), up = Dc24("W304.up"))

cab = Cabinet(name = "CAB-1", mains = mains, field = wall, umbilical = umbilical,
    ethercat = ethercat, power = power)
skid = Skid(name = "SKID-1", field = jb, field2 = jb2, fill = fill, ethercat = ethercat, power = power)

# X1 mates with CAB-1 X10. Both loops use the same PUR cable to JB-1.
# Its screw insert takes the 0.75 mm² cores. The far ends land on the
# terminals exposed by the skid.
x1 = Heavycon("X1", housing = HC_STA_B10_HLFD, insert = HC_B10_I_UT_M,
    face = wall,
    back1 = jb.p, back2 = jb.n, back3 = jb2.p, back4 = jb2.n,
    back5 = NotConnected(), back6 = NotConnected(), back7 = NotConnected(), back8 = NotConnected(),
    back9 = NotConnected(), back10 = NotConnected(), backPE = NotConnected(), purpose = "to CAB-1 X10")
w1 = SAC_4P_186_075("W1", a1 = x1.back1, a2 = x1.back2, a3 = x1.back3, a4 = x1.back4)
