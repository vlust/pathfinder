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
load("@hardware/mechanical.star", "Frame")
load("@hardware/cables.star", Cable = "SignalCable")

CabinetModule = Module("cabinet.star")

# The field: generic instruments, because which product is fitted is a separate
# decision from how it is wired. The cabinet is where the real parts are.
temperature = Rtd2Wire("temperature")
Pt100Probe("TT-101", tag = "TT-101", p = temperature.p, n = temperature.n, well = Line("well"))

pressure = Loop420("pressure")
PressureTransmitter("PT-101", tag = "PT-101", process = Line("tank_pressure"),
    p = pressure.p, n = pressure.n)

coil = DigitalOut24V("coil")
NormallyClosedSolenoid("FV-201", tag = "FV-201",
    a = Line("fill_a"), b = Line("fill_b"), A1 = coil.out, A2 = coil.ret)

position = DigitalIn24V("position")
LimitSwitch("ZS-201", tag = "ZS-201", a = position.feed, b = position.sig)

# The 24 V supply is a boundary of this drawing, the way the gas inlet is a
# boundary of a process one: something feeds it, and that something is not here.
supply = Dc24V("supply")
ControlSupply("PS-1", tag = "PS-1", purpose = "24 V DC control supply",
    p = supply.p, n = supply.n, pe = supply.pe)
cab = CabinetModule(name = "CAB-IO", supply = supply)

# Every field cable and its circuit-to-core assignment is named here, because
# which core carries which conductor is a decision, not a consequence.
W101 = Cable(name = "W101", ITF = Rtd2Wire, A = temperature, B = cab.temperature,
    conductor_map = {"p": "1", "n": "2"}, length = mm(4200))
W102 = Cable(name = "W102", ITF = Loop420, A = pressure, B = cab.pressure,
    conductor_map = {"p": "1", "n": "2"}, length = mm(3600))
W103 = Cable(name = "W103", ITF = DigitalOut24V, A = coil, B = cab.valve,
    conductor_map = {"out": "1", "ret": "2"}, length = mm(2800))
W104 = Cable(name = "W104", ITF = DigitalIn24V, A = position, B = cab.position,
    conductor_map = {"feed": "1", "sig": "2"}, length = mm(2900))

# Stated constraints are checks. The engine verifies what it implements and
# reports the rest as unverified, never as passed: nothing here computes a
# voltage drop yet, so that requirement stays open in Validation.
require("max-length", at = [W101, W102, W103, W104], limit = mm(5000))
require("isolated", at = [temperature.p, coil.out])
require("voltage-drop", at = W103, max_percent = 3)

Frame("FRAME")
System(name = "IO-STAND")
