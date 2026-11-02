"""Control cabinet: a WAGO field strip and a Beckhoff EtherCAT block, wired
by rule.

Every field circuit crosses terminal strip X1 and continues on hook-up wire to
the terminal point that reads or drives it. The strip is where the field's
names end and the cabinet's begin; the terminal point is where a potential
stops being wiring and becomes process data.

This sheet states no wire. It says which points share a potential, and the
project's wiring policy derives the wires: which points need one, where each
end lands, its colour and its gauge. Every build checks the result has the
nodes this sheet states. The same cabinet wired by hand is the test fixture
`pathfinder/tests/fixtures/cabinet-io-authored`.

Both halves are real products, so the pin numbers here are the manufacturers'
own and not this sheet's invention. Which point a circuit is put on still is.
"""
load("//lib/interfaces.star", "Dc0", "Dc24", "Dc24V", "DigitalIn24V")
load("//lib/wiring.star", "ControlWiring")
load("@hardware/interfaces.star", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/beckhoff.star", "EK1100", "EL1008", "EL2008", "EL3054", "EL3204", "EL9187", "EL9011")
load("@hardware/wago.star", "TopJobS_2002_1201", "TopJobS_2002_1204", "TopJobS_2002_1207",
     "TopJobS_2002_1401", "TopJobS_2002_1611", "TopJobS_2002_405")
load("@hardware/mechanical.star", "CabinetEnclosure")

supply = io("supply", Dc24V)
temperature = io("temperature", Rtd2Wire)
pressure = io("pressure", Loop420)
valve = io("valve", DigitalOut24V)
position = io("position", DigitalIn24V)
Presentation(kind = "control cabinet", lens = "electrical")

# The three power contacts run the length of the block behind the terminals, so
# every terminal that uses them sits on the same three nodes. The coupler is
# what feeds them; PE reaches them through the mounting rail, which is a
# mechanical bond this sheet states as a shared potential and not as a wire.
pc_24v = Net("PC24")
pc_0v = Net("PC0")
pe_rail = Net("PE-RAIL")

# The supply's two rails inside the cabinet. They are typed, so the wires
# that make them physical take the supply's colours.
fused = Dc24("+24V-F")
zero_v = Dc0("0V")

# --- Supply: fuse, +24 V distribution, 0 V rail ------------------------------
# The fuse is the one block on the strip whose two points are not one
# potential, so the supply reaches the distribution block only through it.
fuse = TopJobS_2002_1611("X1.F1", p1 = supply.p, p2 = fused, purpose = "24 V DC control supply")
TopJobS_2002_1401("X1.L", p1 = fused, purpose = "+24 V distribution")

# Five blue blocks made into one 0 V rail by the jumper bar that spans them.
# Without the bar these are five separate blocks; the bar is the part that
# commons them, and it is in the drawing because it is in the cabinet.
zero = [TopJobS_2002_1204("X1.N1", p1 = supply.n, p2 = zero_v, purpose = "0 V rail")] + [
    TopJobS_2002_1204("X1.N%d" % (i + 2), purpose = "0 V rail") for i in range(4)]
TopJobS_2002_405("X1.J", pins = {str(i + 1): zero[i].jumper for i in range(5)})
TopJobS_2002_1207("X1.PE", p1 = supply.pe, rail = pe_rail)

# --- EtherCAT block ----------------------------------------------------------
# Us feeds the coupler and the E-bus; Up feeds the power contacts and therefore
# the field. The coupler keeps them apart so field power can be switched
# without dropping the bus. This cabinet takes both from the same fused rail
# and gives that up, with two wires rather than one, so the separation stays
# visible and is a change of feed rather than a change of drawing.
coupler = EK1100("K1", us_p = fused, up_p = fused, us_n = zero_v, up_n = zero_v,
    pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
rtd = EL3204("K2")
loop = EL3054("K3", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
outputs = EL2008("K4", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
inputs = EL1008("K5", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
returns = EL9187("K6", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)
EL9011("K7")

# --- Field strip X1 ----------------------------------------------------------
# Point 1 of each block faces the field; point 2 shares a potential with the
# point that reads or drives it. The RTD is a two-wire sensor, so the
# resistance of its pair is added to the sensor's. The transmitter is powered
# from the terminal's own +24 V point and returns into the input beside it.
# The output switches +24 V from the power contacts onto its point, and the
# coil returns on the 0 V distribution terminal. The switch is fed from the
# +24 V rail and returns into the input terminal.
TopJobS_2002_1201("X1.1", p1 = temperature.p, p2 = rtd.ch1_p)
TopJobS_2002_1201("X1.2", p1 = temperature.n, p2 = rtd.ch1_n)
TopJobS_2002_1201("X1.3", p1 = pressure.p, p2 = loop.supply1)
TopJobS_2002_1201("X1.4", p1 = pressure.n, p2 = loop.in1)
TopJobS_2002_1201("X1.5", p1 = valve.out, p2 = outputs.out1)
TopJobS_2002_1204("X1.6", p1 = valve.ret, p2 = returns.p1)
TopJobS_2002_1201("X1.7", p1 = position.feed, p2 = fused)
TopJobS_2002_1201("X1.8", p1 = position.sig, p2 = inputs.in1)

CabinetEnclosure("ENCLOSURE")
Cabinet(name = "CAB-IO", wiring = ControlWiring)
