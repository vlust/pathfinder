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
the nets, 0.75 mm2 and ferruled; the field cables are stated in
plant.layout.star, the layout sheet that sees both ends of each cable.

There is no layout file. The cabinet's `Panel`, in cabinet.layout.star, says which rail each part is
on, in what order, with which gaps, on a 400 x 520 mm plate; `pf-cabinet`
derives every millimetre from the datasheets, and `lib/layout.star` is the
project's rail, duct and bracket.

Not known: Phoenix lists no terminal markings for the relay or the supply;
the types use A1/A2, 11/12/14 and L/N/PE, +/- as the devices are marked. No
enclosure is selected.
"""
load("//lib/interfaces.star", "Ac230", "DigitalIn24V", "Switched24V")
load("@hardware/process.star", "LimitSwitch", "NormallyClosedSolenoid")
load("@hardware/electrical.star", "MainsFeed")

CabinetModule = Module("cabinet.star")

mains = Ac230("mains")
MainsFeed("MAINS", tag = "MAINS", L = mains.L, N = mains.N, PE = mains.PE)

# The field. Generic instruments: which product is fitted is a separate
# decision from how it is wired. Each reaches the cabinet on its own
# two-conductor cable, stated in plant.layout.star.
def field(i):
    switch = DigitalIn24V("switch%d" % (i + 1))
    zs = LimitSwitch("ZS-30%d" % (i + 1), tag = "ZS-30%d" % (i + 1), a = switch.feed, b = switch.sig)
    coil = Switched24V("coil%d" % (i + 1))
    fv = NormallyClosedSolenoid("FV-30%d" % (i + 1), tag = "FV-30%d" % (i + 1),
        a = Line("line%d_a" % (i + 1)), b = Line("line%d_b" % (i + 1)), A1 = coil.out, A2 = coil.ret)
    return {"switch": switch, "coil": coil, "zs": zs, "fv": fv}

fields = [field(i) for i in range(4)]
cab = CabinetModule(name = "CAB-RL", mains = mains,
    in1 = fields[0]["switch"], in2 = fields[1]["switch"], in3 = fields[2]["switch"], in4 = fields[3]["switch"],
    out1 = fields[0]["coil"], out2 = fields[1]["coil"], out3 = fields[2]["coil"], out4 = fields[3]["coil"])
