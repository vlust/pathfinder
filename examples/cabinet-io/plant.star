"""Four field circuits on real cabinet hardware.

    TT-101  Pt100          -> EL3204 channel 1
    PT-101  4..20 mA loop  -> EL3054 channel 1, powered from the terminal
    FV-201  solenoid coil  -> EL2008 output 1, returning on EL9187
    ZS-201  position       -> EL1008 input 1, fed from the +24 V rail

Nothing on this sheet says which terminal point a circuit lands on. That is
inside the cabinet, where the manufacturers' pin numbers are, and the field
knows only the cable and the block it lands on. The cables, which
conductor carries which circuit and which block each lands on, are
plant.layout.star.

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

Not said here: where the EtherCAT comes from, since its master is outside
this plant, so the coupler's RJ45 in is left open; and the strip's end
plates and marking strips, which are not selected.
"""
load("//lib/interfaces.star", "Dc24V", "DigitalIn24V")
load("@hardware/interfaces.star", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/process.star", "Pt100Probe", "PressureTransmitter", "NormallyClosedSolenoid", "LimitSwitch")
load("@hardware/electrical.star", "ControlSupply")

CabinetModule = Module("cabinet.star")

# The field: generic instruments, because which product is fitted is a separate
# decision from how it is wired. The cabinet is where the real parts are.
temperature = Rtd2Wire("temperature")
tt = Pt100Probe("TT-101", tag = "TT-101", p = temperature.p, n = temperature.n, well = Line("well"))

pressure = Loop420("pressure")
pt = PressureTransmitter("PT-101", tag = "PT-101", process = Line("tank_pressure"),
    p = pressure.p, n = pressure.n)

coil = DigitalOut24V("coil")
fv = NormallyClosedSolenoid("FV-201", tag = "FV-201",
    a = Line("fill_a"), b = Line("fill_b"), A1 = coil.out, A2 = coil.ret)

position = DigitalIn24V("position")
zs = LimitSwitch("ZS-201", tag = "ZS-201", a = position.feed, b = position.sig)

# The 24 V supply is a boundary of this drawing, the way the gas inlet is a
# boundary of a process one: something feeds it, and that something is not here.
supply = Dc24V("supply")
ControlSupply("PS-1", tag = "PS-1", purpose = "24 V DC control supply",
    p = supply.p, n = supply.n, pe = supply.pe)
cab = CabinetModule(name = "CAB-IO", supply = supply, temperature = temperature,
    pressure = pressure, valve = coil, position = position)

# Stated constraints are checks. The engine verifies what it implements and
# reports the rest as unverified, never as passed. What is required of the
# cables is with them, in plant.layout.star.
require("isolated", at = [temperature.p, coil.out])
