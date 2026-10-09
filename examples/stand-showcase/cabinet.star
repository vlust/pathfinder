"""Control cabinet: a WAGO field strip and a Beckhoff EtherCAT block.

Every field circuit crosses terminal strip X1 and continues on hook-up wire to
the terminal point that reads or drives it. The strip is where the field's
names end and the cabinet's begin; the terminal point is where a potential
stops being wiring and becomes process data.

Both halves are real products, so the pin numbers here are the manufacturers'
own and not this sheet's invention. Which point a circuit is put on still is.
"""
load("//lib/interfaces.star", "Dc24V", "DigitalIn24V", "Four", "CONTACTS")
load("@pf/routing.star", "place")
load("@hardware/interfaces.star", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/beckhoff.star", "EK1100", "EL1008", "EL2008", "EL3054", "EL3204", "EL9187", "EL9011")
load("@hardware/wago.star", "TopJobS_2002_1201", "TopJobS_2002_1204", "TopJobS_2002_1207",
     "TopJobS_2002_1401", "TopJobS_2002_1611", "TopJobS_2002_405")
load("@hardware/cables.star", "hookup_wire")
load("@hardware/mechanical.star", "CabinetEnclosure")

supply = io("supply", Dc24V)
temperature = io("temperature", Rtd2Wire)
pressure = io("pressure", Loop420)
valve = io("valve", DigitalOut24V)
position = io("position", DigitalIn24V)
temperature2 = io("temperature2", Rtd2Wire)
vent = io("vent", DigitalOut24V)
vent_channel = config("vent_channel", int, default = 2, allowed = [2, 3])
Presentation(kind = "control cabinet", lens = "electrical")

Signal = hookup_wire("WH")
Positive = hookup_wire("RD")
Return = hookup_wire("BU")

# The three power contacts run the length of the block behind the terminals, so
# every terminal that uses them sits on the same three nodes. The coupler is
# what feeds them; PE reaches them through the mounting rail, which is a
# mechanical bond this sheet states as a shared potential and not as a wire.
pc_24v = Net("PC24")
pc_0v = Net("PC0")
pe_rail = Net("PE-RAIL")

# --- Terminal strip X1 -------------------------------------------------------
# Field side is point 1 of each block, cabinet side is point 2. The block is
# what joins them: two named connections at one potential.
rtd_p = TopJobS_2002_1201("X1.1", p1 = temperature.p)
rtd_n = TopJobS_2002_1201("X1.2", p1 = temperature.n)
loop_p = TopJobS_2002_1201("X1.3", p1 = pressure.p)
loop_n = TopJobS_2002_1201("X1.4", p1 = pressure.n)
valve_out = TopJobS_2002_1201("X1.5", p1 = valve.out)
valve_ret = TopJobS_2002_1204("X1.6", p1 = valve.ret)
switch_feed = TopJobS_2002_1201("X1.7", p1 = position.feed)
switch_sig = TopJobS_2002_1201("X1.8", p1 = position.sig)
TopJobS_2002_1207("X1.PE", p1 = supply.pe, p2 = pe_rail)

# The fuse is the one block on the strip whose two points are not one node, so
# the supply reaches the distribution block only through it.
fuse = TopJobS_2002_1611("X1.F1", p1 = supply.p, purpose = "24 V DC control supply")
positive = TopJobS_2002_1401("X1.L", purpose = "+24 V distribution")

# Five blue blocks made into one 0 V rail by the jumper bar that spans them.
# Without the bar these are five separate blocks; the bar is the part that
# commons them, and it is in the drawing because it is in the cabinet.
zero = [TopJobS_2002_1204("X1.N1", p1 = supply.n, purpose = "0 V rail")] + [
    TopJobS_2002_1204("X1.N%d" % (i + 2), purpose = "0 V rail") for i in range(4)]
TopJobS_2002_405("X1.J", pins = {str(i + 1): zero[i].p1 for i in range(5)})

# --- EtherCAT block ----------------------------------------------------------
# Us feeds the coupler and the E-bus; Up feeds the power contacts and therefore
# the field. The coupler keeps them apart so field power can be switched
# without dropping the bus. This cabinet takes both from the same fused rail
# and gives that up — two wires from X1.L rather than one, so the separation
# stays visible and is a change of feed rather than a change of drawing.
coupler = EK1100("K1", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
rtd = EL3204("K2")
loop = EL3054("K3", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
outputs = EL2008("K4", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
inputs = EL1008("K5", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
returns = EL9187("K6", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
EL9011("K7")

# --- Cabinet wiring ----------------------------------------------------------
# One wire per connection, because that is what is in the cabinet. A terminal
# point named in two places is not the same thing as a wire between them.
Positive("W-F1", a = fuse.p2, b = positive.p1, length = mm(90))
Positive("W-K1", a = positive.p2, b = coupler.us_p, length = mm(180))
Positive("W-K2", a = positive.p3, b = coupler.up_p, length = mm(180))
Return("W-K3", a = zero[1].p2, b = coupler.us_n, length = mm(180))
Return("W-K4", a = zero[2].p2, b = coupler.up_n, length = mm(180))

# The RTD is a two-wire sensor: both conductors carry the measuring current, so
# the resistance of this pair is added to the sensor's.
Signal("W-T1", a = rtd_p.p2, b = rtd.ch1_p, length = mm(320))
Signal("W-T2", a = rtd_n.p2, b = rtd.ch1_n, length = mm(320))

# The transmitter is powered from the loop. Its positive lead is fed from the
# terminal's own +24 V point, and the current it modulates returns into the
# input beside it.
Signal("W-P1", a = loop_p.p2, b = loop.supply1, length = mm(300))
Signal("W-P2", a = loop_n.p2, b = loop.in1, length = mm(300))

# The output switches +24 V from the power contacts onto its point; the coil's
# other lead returns to 0 V on the distribution terminal rather than travelling
# back to the strip.
Signal("W-V1", a = valve_out.p2, b = outputs.out1, length = mm(280))
Return("W-V2", a = valve_ret.p2, b = returns.p1, length = mm(260))

# The switch is fed from the +24 V rail and returns into the input terminal.
Positive("W-S1", a = positive.p4, b = switch_feed.p2, length = mm(120))
Signal("W-S2", a = switch_sig.p2, b = inputs.in1, length = mm(240))

CabinetEnclosure("ENCLOSURE")
Cabinet(name = "CAB-1")

# Spare RTD channel is prewired through the harness for a second probe.
rtd2_p = TopJobS_2002_1201("X1.9", p1 = temperature2.p)
rtd2_n = TopJobS_2002_1201("X1.10", p1 = temperature2.n)
vent_out = TopJobS_2002_1201("X1.11", p1 = vent.out)
vent_ret = TopJobS_2002_1204("X1.12", p1 = vent.ret)
Signal("W-T3", a = rtd2_p.p2, b = rtd.ch2_p, length = mm(340))
Signal("W-T4", a = rtd2_n.p2, b = rtd.ch2_n, length = mm(340))
Signal("W-V3", a = vent_out.p2, b = outputs.out2 if vent_channel == 2 else outputs.out3, length = mm(300))
Return("W-V4", a = vent_ret.p2, b = returns.p2, length = mm(280))

Connector = Module("@hardware/Phoenix4.star")
analog = io("analog", Four)
analog_back = Four("analog_back")
X10 = Connector(name = "X10", ITF = Four, face = analog, back = analog_back, gender = "male", pinout = CONTACTS)
expose("analog", at = X10)
Signal("W-X10-1", a = analog_back.c1, b = temperature.p, length = mm(250))
Signal("W-X10-2", a = analog_back.c2, b = temperature.n, length = mm(250))
Signal("W-X10-3", a = analog_back.c3, b = pressure.p, length = mm(250))
Signal("W-X10-4", a = analog_back.c4, b = pressure.n, length = mm(250))
actuators = io("actuators", Four)
actuators_back = Four("actuators_back")
X11 = Connector(name = "X11", ITF = Four, face = actuators, back = actuators_back, gender = "male", pinout = CONTACTS)
expose("actuators", at = X11)
Signal("W-X11-1", a = actuators_back.c1, b = valve.out, length = mm(250))
Signal("W-X11-2", a = actuators_back.c2, b = valve.ret, length = mm(250))
Signal("W-X11-3", a = actuators_back.c3, b = vent.out, length = mm(250))
Signal("W-X11-4", a = actuators_back.c4, b = vent.ret, length = mm(250))
auxiliary = io("auxiliary", Four)
auxiliary_back = Four("auxiliary_back")
X12 = Connector(name = "X12", ITF = Four, face = auxiliary, back = auxiliary_back, gender = "male", pinout = CONTACTS)
expose("auxiliary", at = X12)
Signal("W-X12-1", a = auxiliary_back.c1, b = temperature2.p, length = mm(250))
Signal("W-X12-2", a = auxiliary_back.c2, b = temperature2.n, length = mm(250))
Signal("W-X12-3", a = auxiliary_back.c3, b = position.feed, length = mm(250))
Signal("W-X12-4", a = auxiliary_back.c4, b = position.sig, length = mm(250))

Layout(placements = {
    "K1": place(at = (80, 80)), "K2": place(at = (200, 80)),
    "K3": place(at = (320, 80)), "K4": place(at = (440, 80)),
    "K5": place(at = (560, 80)), "K6": place(at = (680, 80)),
    "K7": place(at = (800, 80)),
    "X10/X": place(at = (200, 470)), "X11/X": place(at = (440, 470)),
    "X12/X": place(at = (680, 470)),
    "X1.1": place(at = (60, 250)),
    "X1.2": place(at = (130, 250)),
    "X1.3": place(at = (200, 250)),
    "X1.4": place(at = (270, 250)),
    "X1.5": place(at = (340, 250)),
    "X1.6": place(at = (410, 250)),
    "X1.7": place(at = (480, 250)),
    "X1.8": place(at = (550, 250)),
    "X1.9": place(at = (620, 250)),
    "X1.10": place(at = (690, 250)),
    "X1.11": place(at = (760, 250)),
    "X1.12": place(at = (830, 250)),
    "X1.PE": place(at = (60, 360)),
    "X1.F1": place(at = (130, 360)),
    "X1.L": place(at = (200, 360)),
    "X1.N1": place(at = (270, 360)),
    "X1.N2": place(at = (340, 360)),
    "X1.N3": place(at = (410, 360)),
    "X1.N4": place(at = (480, 360)),
    "X1.N5": place(at = (550, 360)),
    "X1.J": place(at = (620, 360)),
}, source = "Authored cabinet arrangement; wire ducts, rail hardware and enclosure geometry are not modelled")
