"""Four field circuits on real cabinet hardware.

    TT-101  Pt100          -> EL3204 channel 1
    PT-101  4..20 mA loop  -> EL3054 channel 1, powered from the terminal
    FV-201  solenoid coil  -> EL2008 output 1, returning on EL9187
    ZS-201  position       -> EL1008 input 1, fed from the +24 V rail

Nothing on this sheet says which terminal point a circuit lands on. That is
inside the cabinet, where the manufacturers' pin numbers are, and the field
knows only the cable and the block it lands on.

The cabinet states no wire. Its policy, `lib/wiring.star`, derives thirteen
wires from the nets it states, lands each on the nearest free point
of the measured layout, colours it by what its net carries and ferrules each end as
its contact allows. The same cabinet wired by hand is the fixture
`pathfinder/tests/fixtures/cabinet-io-authored`; one colour differs on
purpose: the transmitter's lead is fed from the EL3054's +24 V point, so the
rule makes it red where the hand-wired sheet made it white.

Worth looking at: the EL3204 puts channel 2 on points 5 and 6, not 3 and 4,
because the types carry the manufacturer's own table. X1.F1 is a fuse block
whose two points are separate. X1.J, a jumper bar, is what makes X1.N1 to
X1.N5 one 0 V rail, so it is in the drawing and on the bill.

Not said here: the EtherCAT topology (an RJ45 port is not one node), and
the strip's end plates and marking strips, which are not selected. The end
cap states no height, so whether the panel is clear is not known.
"""
load("//lib/interfaces.star", "Dc24V", "DigitalIn24V")
load("@hardware/interfaces.star", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/process.star", "Pt100Probe", "PressureTransmitter", "NormallyClosedSolenoid", "LimitSwitch")
load("@hardware/electrical.star", "ControlSupply")
load("@hardware/mechanical.star", "Frame")
load("@hardware/cables.star", "TwoCore05")

CabinetModule = Module("cabinet.star")

# The field: generic instruments, because which product is fitted is a separate
# decision from how it is wired. The cabinet is where the real parts are. Each
# reaches it on its own two-conductor cable: which conductor carries which
# circuit is a decision, so it is stated here.
temperature = Rtd2Wire("temperature")
W101 = TwoCore05("W101", c1 = temperature.p, c2 = temperature.n, length = mm(4200))
Pt100Probe("TT-101", tag = "TT-101", p = W101.a1, n = W101.a2, well = Line("well"))

pressure = Loop420("pressure")
W102 = TwoCore05("W102", c1 = pressure.p, c2 = pressure.n, length = mm(3600))
PressureTransmitter("PT-101", tag = "PT-101", process = Line("tank_pressure"),
    p = W102.a1, n = W102.a2)

coil = DigitalOut24V("coil")
W103 = TwoCore05("W103", c1 = coil.out, c2 = coil.ret, length = mm(2800))
NormallyClosedSolenoid("FV-201", tag = "FV-201",
    a = Line("fill_a"), b = Line("fill_b"), A1 = W103.a1, A2 = W103.a2)

position = DigitalIn24V("position")
W104 = TwoCore05("W104", c1 = position.feed, c2 = position.sig, length = mm(2900))
LimitSwitch("ZS-201", tag = "ZS-201", a = W104.a1, b = W104.a2)

# The 24 V supply is a boundary of this drawing, the way the gas inlet is a
# boundary of a process one: something feeds it, and that something is not here.
supply = Dc24V("supply")
ControlSupply("PS-1", tag = "PS-1", purpose = "24 V DC control supply",
    p = supply.p, n = supply.n, pe = supply.pe)
cab = CabinetModule(name = "CAB-IO", supply = supply,
    temperature = Rtd2Wire(p = W101.b1, n = W101.b2),
    pressure = Loop420(p = W102.b1, n = W102.b2),
    valve = DigitalOut24V(out = W103.b1, ret = W103.b2),
    position = DigitalIn24V(feed = W104.b1, sig = W104.b2))

# Stated constraints are checks. The engine verifies what it implements and
# reports the rest as unverified, never as passed: nothing here computes a
# voltage drop yet, so that requirement stays open in Validation.
require("max-length", at = [W101, W102, W103, W104], limit = mm(5000))
require("isolated", at = [temperature.p, coil.out])
require("voltage-drop", at = W103, max_percent = 3)

Frame("FRAME")
System(name = "IO-STAND")
