"""Control cabinet CAB-1: a WAGO field strip and a Beckhoff EtherCAT block.

Every field circuit enters on a wall connector, crosses terminal strip X1 and
continues to the terminal point that reads or drives it. The strip is where
the field's names end and the cabinet's begin.

    Rail 1  K1 K2 K3 K4 K5 K6 K7
    Rail 2  X1.1 … X1.12 | X1.PE X1.S3 | X1.F1 X1.L | X1.N1 … X1.N5

The conductors are derived from the nets below by the project's wiring
policy; the panel is derived from the `Panel` at the end.
"""
load("@pf/layout.star", "Gap", "Panel", "Rail", "Row")
load("@pf/terminations.star", "Ferrule", "land")
load("@hardware/ferrules.star", "FERRULE_05")
load("@hardware/beckhoff.star", "EK1100", "EL1008", "EL2008", "EL3054", "EL3204", "EL9011", "EL9187")
load("@hardware/wago.star", "TopJobS_2002_1201", "TopJobS_2002_1204", "TopJobS_2002_1207",
     "TopJobS_2002_1401", "TopJobS_2002_1611", "TopJobS_2002_405")
load("@hardware/phoenix.star", "IC4")
load("@hardware/mechanical.star", "CabinetEnclosure")
load("@hardware/electrical.star", "EarthStud")
load("//lib/interfaces.star", "Dc0", "Dc24", "DigitalIn24V", "DigitalOut24V", "Dc24V", "Four", "Loop420", "Rtd2Wire")
load("//lib/policies.star", "Layout", "Wiring")

supply = io("supply", Dc24V)
analog = io("analog", Four)
actuators = io("actuators", Four)
auxiliary = io("auxiliary", Four)
# Where each screened field cable's screen is earthed: W1's drain on an earth
# stud, W3's lead on a PE block.
analog_screen = io("analog_screen", Net)
auxiliary_screen = io("auxiliary_screen", Net)

Presentation(kind = "control cabinet", lens = "electrical")

# --- Nets ----------------------------------------------------------------------
# The field circuits, named where they enter: each is the field side of a
# block on strip X1.
temperature = Rtd2Wire("temperature")
pressure = Loop420("pressure")
valve = DigitalOut24V("valve")
position = DigitalIn24V("position")
temperature2 = Rtd2Wire("temperature2")
vent = DigitalOut24V("vent")
fused = Dc24("+24V-F")
zero = Dc0("0V")
# The three power contacts run the length of the block behind the terminals,
# so every terminal that uses them sits on the same three nodes. PE reaches
# them through the mounting rail, a mechanical bond stated as a net.
pc_24v = Net("PC24")
pc_0v = Net("PC0")
pe_rail = Net("PE-RAIL")

# --- Rail 1: EtherCAT block --------------------------------------------------
# Us feeds the coupler and the E-bus, Up the power contacts and so the field.
# Both come from the fused rail, each on a wire of its own, so separating them
# later is a change of feed and not of drawing.
k1 = EK1100("K1", us_p = fused, up_p = fused, us_n = zero, up_n = zero,
    pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail, purpose = "EtherCAT coupler")
k2 = EL3204("K2", purpose = "TT-101 and the spare RTD channel")
k3 = EL3054("K3", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail, purpose = "PT-101 4–20 mA loop")
k4 = EL2008("K4", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail, purpose = "FV-201 and VV-202 coils")
k5 = EL1008("K5", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail, purpose = "ZS-201 position switch")
k6 = EL9187("K6", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail, purpose = "0 V return of the coils")
k7 = EL9011("K7")

# --- Rail 2: terminal strip X1 -----------------------------------------------
# Field side is point 1 of each block, cabinet side point 2.
x1_1 = TopJobS_2002_1201("X1.1", p1 = temperature.p, p2 = k2.ch1_p, purpose = "TT-101 +")
x1_2 = TopJobS_2002_1201("X1.2", p1 = temperature.n, p2 = k2.ch1_n, purpose = "TT-101 −")
x1_3 = TopJobS_2002_1201("X1.3", p1 = pressure.p, p2 = k3.supply1, purpose = "PT-101 loop supply")
x1_4 = TopJobS_2002_1201("X1.4", p1 = pressure.n, p2 = k3.in1, purpose = "PT-101 loop return")
x1_5 = TopJobS_2002_1201("X1.5", p1 = valve.out, p2 = k4.out1, purpose = "FV-201 coil")
x1_6 = TopJobS_2002_1204("X1.6", p1 = valve.ret, p2 = k6.p1, purpose = "FV-201 coil return")
x1_7 = TopJobS_2002_1201("X1.7", p1 = position.feed, p2 = fused, purpose = "ZS-201 feed")
x1_8 = TopJobS_2002_1201("X1.8", p1 = position.sig, p2 = k5.in1, purpose = "ZS-201 signal")
x1_9 = TopJobS_2002_1201("X1.9", p1 = temperature2.p, p2 = k2.ch2_p, purpose = "spare RTD +")
x1_10 = TopJobS_2002_1201("X1.10", p1 = temperature2.n, p2 = k2.ch2_n, purpose = "spare RTD −")
x1_11 = TopJobS_2002_1201("X1.11", p1 = vent.out, p2 = k4.out2, purpose = "VV-202 coil")
x1_12 = TopJobS_2002_1204("X1.12", p1 = vent.ret, p2 = k6.p2, purpose = "VV-202 coil return")

# Protective earth, and W3's screen drain lead, each on its own block. A ground
# block's foot bonds it to the rail.
x1_pe = TopJobS_2002_1207("X1.PE", p1 = supply.pe, rail = pe_rail, purpose = "protective earth")
x1_s3 = TopJobS_2002_1207("X1.S3", p1 = auxiliary_screen, rail = pe_rail, purpose = "W3 screen drain lead")

# W1's drain lands straight on the cabinet's earth stud, in a ring lug: a
# 24 AWG drain is too thin for a ground block, which takes 22 AWG and up.
EarthStud("PE1", PE = analog_screen, purpose = "W1 screen earth")

# The fuse is the one block whose two points are not one node, so the
# supply reaches the distribution block only through it.
x1_f1 = TopJobS_2002_1611("X1.F1", p1 = supply.p, p2 = fused, purpose = "24 V DC control circuit fuse")
x1_l = TopJobS_2002_1401("X1.L", p = fused, purpose = "+24 V distribution")

# Five blue blocks made one 0 V rail by the jumper bar in their jumper slots;
# the bar is placed with them and never listed on a rail. The supply's 0 V
# arrives on the first; every other clamp is put on the cabinet's 0 V, and
# its wires land wherever the rail has a free point on it.
x1_n1 = TopJobS_2002_1204("X1.N1", p1 = supply.n, p2 = zero, purpose = "0 V distribution")
x1_n2 = TopJobS_2002_1204("X1.N2", p = zero, purpose = "0 V distribution")
x1_n3 = TopJobS_2002_1204("X1.N3", p = zero, purpose = "0 V distribution")
x1_n4 = TopJobS_2002_1204("X1.N4", p = zero, purpose = "0 V distribution")
x1_n5 = TopJobS_2002_1204("X1.N5", p = zero, purpose = "0 V distribution")
TopJobS_2002_405("X1.J", p1 = x1_n1.jumper, p2 = x1_n2.jumper, p3 = x1_n3.jumper,
    p4 = x1_n4.jumper, p5 = x1_n5.jumper)

# --- Wall: the field harness plugs in here -----------------------------------
x10 = IC4("X10", face1 = analog.c1, face2 = analog.c2, face3 = analog.c3, face4 = analog.c4,
    back1 = temperature.p, back2 = temperature.n, back3 = pressure.p, back4 = pressure.n,
    purpose = "analog circuits")
x11 = IC4("X11", face1 = actuators.c1, face2 = actuators.c2, face3 = actuators.c3, face4 = actuators.c4,
    back1 = valve.out, back2 = valve.ret, back3 = vent.out, back4 = vent.ret,
    purpose = "valve coils")
x12 = IC4("X12", face1 = auxiliary.c1, face2 = auxiliary.c2, face3 = auxiliary.c3, face4 = auxiliary.c4,
    back1 = temperature2.p, back2 = temperature2.n, back3 = position.feed, back4 = position.sig,
    purpose = "spare RTD and position switch")

# The connectors' data sheet lists no wire forms the policy could choose from,
# so how a wire lands in each cavity is stated here.
land(x10.back1, Ferrule(FERRULE_05))
land(x10.back2, Ferrule(FERRULE_05))
land(x10.back3, Ferrule(FERRULE_05))
land(x10.back4, Ferrule(FERRULE_05))
land(x11.back1, Ferrule(FERRULE_05))
land(x11.back2, Ferrule(FERRULE_05))
land(x11.back3, Ferrule(FERRULE_05))
land(x11.back4, Ferrule(FERRULE_05))
land(x12.back1, Ferrule(FERRULE_05))
land(x12.back2, Ferrule(FERRULE_05))
land(x12.back3, Ferrule(FERRULE_05))
land(x12.back4, Ferrule(FERRULE_05))

CabinetEnclosure("ENCLOSURE")

# --- Where everything goes ---------------------------------------------------
Panel(
    Rail(
        Row(k1, k2, k3, k4, k5, k6, k7),
    ),
    Rail(
        Row(x1_1, x1_2, x1_3, x1_4, x1_5, x1_6, x1_7, x1_8, x1_9, x1_10, x1_11, x1_12),
        Gap(mm(10)),
        Row(x1_pe, x1_s3),
        Gap(mm(10)),
        Row(x1_f1, x1_l),
        Gap(mm(10)),
        Row(x1_n1, x1_n2, x1_n3, x1_n4, x1_n5),
    ),
    plate = (mm(500), mm(440)))

Cabinet(name = "CAB-1", wiring = Wiring, layout = Layout)
