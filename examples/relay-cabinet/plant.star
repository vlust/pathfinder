"""Four switches and four valves on a Beckhoff I/O cabinet with interface relays.

    ZS-301..304  position switches  -> EL1008 inputs 1 to 4, fed from +24 V
    FV-301..304  solenoid valves    <- relays KA1 to KA4, driven by EL2008 outputs 1 to 4

The cabinet takes single-phase mains and makes its own 24 V. Which terminal
point a circuit lands on is inside the cabinet; the field knows the cable and
the strip it lands on.
"""
load("//lib/interfaces.star", "Ac230", "DigitalIn24V", "Switched24V")
load("@hardware/process.star", "LimitSwitch", "NormallyClosedSolenoid")
load("@hardware/electrical.star", "MainsFeed")
load("@hardware/cables.star", Cable = "SignalCable")
load("@hardware/ferrules.star", "FERRULE_05")
load("@pf/terminations.star", "Ferrule", "terminate")

CabinetModule = Module("cabinet.star")

mains = Ac230("mains")
MainsFeed("MAINS", tag = "MAINS", L = mains.L, N = mains.N, PE = mains.PE)
cab = CabinetModule(name = "CAB-RL", mains = mains)

# The field. Generic instruments: which product is fitted is a separate
# decision from how it is wired. Each reaches the cabinet on its own cable,
# and which core carries which conductor is stated here.
def field(i):
    switch = DigitalIn24V("switch%d" % (i + 1))
    LimitSwitch("ZS-30%d" % (i + 1), tag = "ZS-30%d" % (i + 1), a = switch.feed, b = switch.sig)
    Cable(name = "W2%d" % (i + 1), ITF = DigitalIn24V, A = switch, B = getattr(cab, "in%d" % (i + 1)),
        core_map = {"feed": "1", "sig": "2"}, length = mm(6000 + 1500 * i))

    coil = Switched24V("coil%d" % (i + 1))
    NormallyClosedSolenoid("FV-30%d" % (i + 1), tag = "FV-30%d" % (i + 1),
        a = Line("line%d_a" % (i + 1)), b = Line("line%d_b" % (i + 1)), A1 = coil.out, A2 = coil.ret)
    Cable(name = "W3%d" % (i + 1), ITF = Switched24V, A = coil, B = getattr(cab, "out%d" % (i + 1)),
        core_map = {"out": "1", "ret": "2"}, length = mm(5000 + 1500 * i))

[field(i) for i in range(4)]

# Each field cable's cores are ferruled where they enter the cabinet. This
# sheet sees both ends of every cable, so it is the one that says so; the
# ferrules are on its bill, each against the core end it finishes and the
# block it lands in.
terminate(Ferrule(FERRULE_05, on = [cab.in1, cab.in2, cab.in3, cab.in4,
                                    cab.out1, cab.out2, cab.out3, cab.out4]))

Skid(name = "RELAY-STAND")
