"""Control cabinet: a WAGO field strip and a Beckhoff EtherCAT block.

Every field circuit crosses terminal strip X1 and continues on hook-up wire to
the terminal point that reads or drives it. The strip is where the field's
names end and the cabinet's begin; the terminal point is where a node
stops being wiring and becomes process data.

Both halves are real products, so the pin numbers here are the manufacturers'
own and not this sheet's invention. Which point a circuit is put on still is.
"""
load("@pf/colours.star", "BU", "RD", "WH")
load("//lib/interfaces.star", "Dc24V", "DigitalIn24V")
load("@hardware/interfaces.star", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/beckhoff.star", "EK1100", "EL1008", "EL2008", "EL3054", "EL3204", "EL9187", "EL9011")
load("@hardware/wago.star", "TopJobS_2002_1201", "TopJobS_2002_1204", "TopJobS_2002_1207",
     "TopJobS_2002_1401", "TopJobS_2002_1611", "TopJobS_2002_405")
load("@hardware/cables.star", "hookup_wire")
load("@hardware/mechanical.star", "CabinetEnclosure")

supply = io(Dc24V)
temperature = io(Rtd2Wire)
pressure = io(Loop420)
valve = io(DigitalOut24V)
position = io(DigitalIn24V)
Presentation(kind = "control cabinet", lens = ELECTRICAL)

Signal = hookup_wire(WH)
Positive = hookup_wire(RD)
Return = hookup_wire(BU)

# The three power contacts run the length of the block behind the terminals, so
# every terminal that uses them sits on the same three nodes. The coupler is
# what feeds them; PE reaches them through the mounting rail, which is a
# mechanical bond this sheet states as a shared net and not as a wire.
pc_24v = Net("PC24")
pc_0v = Net("PC0")
pe_rail = Net("PE-RAIL")

# --- Cabinet wiring ----------------------------------------------------------
# One wire per connection, because that is what is in the cabinet. A terminal
# point named in two places is not the same thing as a wire between them.
# Each wire is passed into the two points it joins, below.
w_f1 = Positive("W-F1", length = mm(90))
w_k1 = Positive("W-K1", length = mm(250))
w_k2 = Positive("W-K2", length = mm(250))
w_k3 = Return("W-K3", length = mm(250))
w_k4 = Return("W-K4", length = mm(250))

# The RTD is a two-wire sensor: both conductors carry the measuring current, so
# the resistance of this pair is added to the sensor's.
w_t1 = Signal("W-T1", length = mm(320))
w_t2 = Signal("W-T2", length = mm(320))

# The transmitter is powered from the loop. Its positive lead is fed from the
# terminal's own +24 V point, and the current it modulates returns into the
# input beside it.
w_p1 = Signal("W-P1", length = mm(300))
w_p2 = Signal("W-P2", length = mm(300))

# The output switches +24 V from the power contacts onto its point; the coil's
# other lead returns to 0 V on the distribution terminal rather than travelling
# back to the strip.
w_v1 = Signal("W-V1", length = mm(280))
w_v2 = Return("W-V2", length = mm(260))

# The switch is fed from the +24 V rail and returns into the input terminal.
w_s1 = Positive("W-S1", length = mm(120))
w_s2 = Signal("W-S2", length = mm(240))

# --- Terminal strip X1 -------------------------------------------------------
# The fuse is the one block on the strip whose two points are not one node, so
# the supply reaches the distribution block only through it.
fuse = TopJobS_2002_1611("X1.F1", p1 = supply.p, p2 = w_f1, purpose = "24 V DC control supply")
positive = TopJobS_2002_1401("X1.L", p1 = w_f1, p2 = w_k1, p3 = w_k2, p4 = w_s1, purpose = "+24 V distribution")

# Field side is point 1 of each block, cabinet side is point 2. The block is
# what joins them: two named connections on one node.
rtd_p = TopJobS_2002_1201("X1.1", p1 = temperature.p, p2 = w_t1)
rtd_n = TopJobS_2002_1201("X1.2", p1 = temperature.n, p2 = w_t2)
loop_p = TopJobS_2002_1201("X1.3", p1 = pressure.p, p2 = w_p1)
loop_n = TopJobS_2002_1201("X1.4", p1 = pressure.n, p2 = w_p2)
valve_out = TopJobS_2002_1201("X1.5", p1 = valve.out, p2 = w_v1)
valve_ret = TopJobS_2002_1204("X1.6", p1 = valve.ret, p2 = w_v2)
switch_feed = TopJobS_2002_1201("X1.7", p1 = position.feed, p2 = w_s1)
switch_sig = TopJobS_2002_1201("X1.8", p1 = position.sig, p2 = w_s2)
TopJobS_2002_1207("X1.PE", p1 = supply.pe, rail = pe_rail)

# Five blue blocks made into one 0 V rail by the jumper bar that spans them.
# Without the bar these are five separate blocks; the bar is the part that
# commons them, and it is in the drawing because it is in the cabinet.
zero = [
    TopJobS_2002_1204("X1.N1", p1 = supply.n, purpose = "0 V rail"),
    TopJobS_2002_1204("X1.N2", p2 = w_k3, purpose = "0 V rail"),
    TopJobS_2002_1204("X1.N3", p2 = w_k4, purpose = "0 V rail"),
    TopJobS_2002_1204("X1.N4", purpose = "0 V rail"),
    TopJobS_2002_1204("X1.N5", purpose = "0 V rail"),
]
TopJobS_2002_405("X1.J", pins = {str(i + 1): zero[i].jumper for i in range(5)})

# --- EtherCAT block ----------------------------------------------------------
# Us feeds the coupler and the E-bus; Up feeds the power contacts and therefore
# the field. The coupler keeps them apart so field power can be switched
# without dropping the bus. This cabinet takes both from the same fused rail
# and gives that up — two wires from X1.L rather than one, so the separation
# stays visible and is a change of feed rather than a change of drawing.
coupler = EK1100("K1", us_p = w_k1, up_p = w_k2, us_n = w_k3, up_n = w_k4,
    pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
rtd = EL3204("K2", ch1_p = w_t1, ch1_n = w_t2)
loop = EL3054("K3", supply1 = w_p1, in1 = w_p2, pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
outputs = EL2008("K4", out1 = w_v1, pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
inputs = EL1008("K5", in1 = w_s2, pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
returns = EL9187("K6", p1 = w_v2, pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
EL9011("K7")

CabinetEnclosure("ENCLOSURE")
Cabinet(name = "CAB-IO")
