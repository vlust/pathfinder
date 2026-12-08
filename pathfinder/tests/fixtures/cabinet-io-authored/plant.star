"""Four field circuits on real cabinet hardware.

    TT-101  Pt100          -> EL3204 channel 1
    PT-101  4..20 mA loop  -> EL3054 channel 1, powered from the terminal
    FV-201  solenoid coil  -> EL2008 output 1, returning on EL9187
    ZS-201  position       -> EL1008 input 1, fed from the +24 V rail

Nothing on this sheet says which terminal point a circuit lands on. That is
inside the cabinet, where the manufacturers' pin numbers are, and the field
knows only the cable and the block it lands on.
"""
load("//lib/interfaces.star", "Dc24V", "DigitalIn24V")
load("@hardware/interfaces.star", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/process.star", "Pt100Probe", "PressureTransmitter", "NormallyClosedSolenoid", "LimitSwitch")
load("@hardware/electrical.star", "ControlSupply")

CabinetModule = Module("cabinet.star")

# The field: generic instruments, because which product is fitted is a separate
# decision from how it is wired. The cabinet is where the real parts are. Each
# reaches it on its own two-conductor cable, stated in plant.layout.star.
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
cab = CabinetModule(name = "CAB-IO", supply = supply,
    temperature = temperature, pressure = pressure, valve = coil, position = position)

# Stated constraints are checks; the cables' are in plant.layout.star.
require("isolated", at = [temperature.p, coil.out])

