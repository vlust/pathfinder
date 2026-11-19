"""Four switches and four valves on a Beckhoff I/O cabinet with interface relays.

    ZS-301..304  position switches  -> EL1008 inputs 1 to 4, fed from +24 V
    FV-301..304  solenoid valves    <- relays KA1 to KA4, driven by EL2008 outputs 1 to 4

The cabinet takes single-phase mains and makes its own 24 V. Which terminal
point a circuit lands on is inside the cabinet; the field knows the cable and
the strip it lands on.

Every part is a library type or part record read from its manufacturer's
page: Phoenix PT push-in blocks, a QUINT4 supply, a PT 4-HESI fuse, four
PLC-RSC relays, Beckhoff EK1100, EL1008, EL2008 and EL9011, on NS 35 rails
and CD ducts. No wire is stated: `lib/wiring.star` derives every wire from
the nets, 0.75 mm2 and ferruled; the field cables' ferrules are stated
here, the sheet that sees both ends of each cable.

There is no layout file. The cabinet's `Panel` says which rail each part is
on, in what order, with which gaps, on a 400 x 520 mm plate; `pf-cabinet`
derives every millimetre from the datasheets, and `lib/layout.star` is the
project's rail, duct and bracket.

Not known: the EL9011 states no height, so the panel fit is insufficient.
Phoenix lists no terminal markings for the relay or the supply; the types use
A1/A2, 11/12/14 and L/N/PE, +/- as the devices are marked. No enclosure is
selected.
"""
load("//lib/interfaces.star", "Ac230", "DigitalIn24V", "Switched24V")
load("@hardware/process.star", "LimitSwitch", "NormallyClosedSolenoid")
load("@hardware/electrical.star", "MainsFeed")
load("@hardware/cables.star", "TwoCore05")

CabinetModule = Module("cabinet.star")

mains = Ac230("mains")
MainsFeed("MAINS", tag = "MAINS", L = mains.L, N = mains.N, PE = mains.PE)

# The field. Generic instruments: which product is fitted is a separate
# decision from how it is wired. Each reaches the cabinet on its own
# two-conductor cable.
# What reaches the cabinet is each cable's far end, ferruled: this sheet sees
# both ends of every cable, so it is the one that says so, and the ferrules
# are on its bill.
def field(i):
    switch = DigitalIn24V("switch%d" % (i + 1))
    w2 = TwoCore05("W2%d" % (i + 1), c1 = switch.feed, c2 = switch.sig, length = mm(6000 + 1500 * i))
    LimitSwitch("ZS-30%d" % (i + 1), tag = "ZS-30%d" % (i + 1), a = w2.a1, b = w2.a2)

    coil = Switched24V("coil%d" % (i + 1))
    w3 = TwoCore05("W3%d" % (i + 1), c1 = coil.out, c2 = coil.ret, length = mm(5000 + 1500 * i))
    NormallyClosedSolenoid("FV-30%d" % (i + 1), tag = "FV-30%d" % (i + 1),
        a = Line("line%d_a" % (i + 1)), b = Line("line%d_b" % (i + 1)), A1 = w3.a1, A2 = w3.a2)
    return (DigitalIn24V(feed = w2.b1, sig = w2.b2),
            Switched24V(out = w3.b1, ret = w3.b2))

arriving = [field(i) for i in range(4)]
cab = CabinetModule(name = "CAB-RL", mains = mains,
    in1 = arriving[0][0], in2 = arriving[1][0], in3 = arriving[2][0], in4 = arriving[3][0],
    out1 = arriving[0][1], out2 = arriving[1][1], out3 = arriving[2][1], out4 = arriving[3][1])

System(name = "RELAY-STAND")
