"""GN2 stand: process equipment and the wiring that drives it, in one design.

    GN2 -> HV-001 -> PR-100 -> FV-201 -> TK-100 -> VV-202 -> VENT
                                         | PT-101 and TT-101

CAB-1 is a Beckhoff and WAGO control cabinet. W-FIELD-1 is a removable field
harness: three Phoenix COMBICON plugs, two Belden 9842 pair cables and a
generic actuator cable, laid out on its formboard. JB-1 is a junction box of
twelve WAGO terminal blocks, from which one cable runs to each instrument.

Following TT-101 contact 1 reaches K2 point 1 through W101, X2.1, harness
core W1/1, the mated connector, a cabinet wire and X1.1. The second RTD
circuit is wired through to JB-1 as a spare.

Field instruments, the enclosures and the actuator cable are generic. PLC
logic, EtherCAT order and strain relief are outside this example.
"""
load("@pf/generics.star", "Cable")
load("@pf/terminations.star", "Ferrule", "terminate")
load("@hardware/ferrules.star", "FERRULE_05")
load("@hardware/electrical.star", "ControlSupply")
load("@hardware/process.star", "GasSupply", "IsolationValve", "LimitSwitch", "NormallyClosedSolenoid",
     "PressureRegulator", "PressureTransmitter", "Pt100Probe", "Tube", "VentBoundary", "tank_type")
load("@hardware/mechanical.star", "Frame")
load("//lib/interfaces.star", "Dc24V", "DigitalIn24V", "DigitalOut24V", "Loop420", "Rtd2Wire")

CabinetModule = Module("cabinet.star")
JunctionBox = Module("junction.star")
FieldHarness = Module("harness.star")
Tank = tank_type(2)

# --- Circuits ------------------------------------------------------------------
supply = Dc24V("supply")
fill = DigitalOut24V("fill")
vent_coil = DigitalOut24V("vent_coil")
pressure = Loop420("pressure")
temperature = Rtd2Wire("rtd1")
position = DigitalIn24V("fill_position")

# --- Process -------------------------------------------------------------------
gn2 = GasSupply("GN2-SUPPLY", port = Line("supply"), pressure = bar(200))
hv = IsolationValve("HV-001", a = Line("hv_a"), b = Line("hv_b"))
reg = PressureRegulator("PR-100", inlet = Line("reg_in"), outlet = Line("reg_out"), outlet_pressure = bar(30))
fv = NormallyClosedSolenoid("FV-201", a = Line("fill_a"), b = Line("fill_b"),
    A1 = fill.out, A2 = fill.ret, tag = "FV-201", purpose = "fills the tank")
tank = Tank("TK-100", N1 = Line("tank_in"), N2 = Line("tank_pressure"), N4 = Line("tank_out"),
    well1 = Line("tank_well1"), well2 = Line("tank_well2"), volume_l = 50)
vv = NormallyClosedSolenoid("VV-202", a = Line("vent_a"), b = Line("vent_b"),
    A1 = vent_coil.out, A2 = vent_coil.ret, tag = "VV-202", purpose = "vents the tank")
vent = VentBoundary("VENT", port = Line("vent_boundary"))

Tube("L-001", a = gn2.port, b = hv.a, length = mm(1500), pn = bar(250))
Tube("L-002", a = hv.b, b = reg.inlet, length = mm(400), pn = bar(250))
Tube("L-003", a = reg.outlet, b = fv.a, length = mm(600), pn = bar(40))
Tube("L-004", a = fv.b, b = tank.N1, length = mm(800), pn = bar(40))
Tube("L-005", a = tank.N4, b = vv.a, length = mm(500), pn = bar(40))
Tube("L-006", a = vv.b, b = vent.port, length = mm(3000), pn = bar(40), dn = DN(10))

# --- Instruments ---------------------------------------------------------------
PressureTransmitter("PT-101", process = tank.N2, p = pressure.p, n = pressure.n, tag = "PT-101",
    purpose = "tank pressure")
Pt100Probe("TT-101", p = temperature.p, n = temperature.n, well = tank.well1, tag = "TT-101",
    purpose = "tank temperature")
LimitSwitch("ZS-201", a = position.feed, b = position.sig, tag = "ZS-201",
    purpose = "fill valve open feedback")

# --- Control -------------------------------------------------------------------
ControlSupply("PS-1", p = supply.p, n = supply.n, pe = supply.pe, purpose = "external 24 V DC supply")
cab = CabinetModule(name = "CAB-1", supply = supply)
jb = JunctionBox(name = "JB-1")
FieldHarness(name = "W-FIELD-1", analog = cab.analog, actuators = cab.actuators,
    auxiliary = cab.auxiliary, analog_screen = cab.analog_screen,
    auxiliary_screen = cab.auxiliary_screen, jb = jb.field)

# --- Field cables, JB-1 to each instrument ------------------------------------
Cable(name = "W101", ITF = Rtd2Wire, A = temperature, B = jb.temperature,
    core_map = {"p": "1", "n": "2"}, core_colours = {"1": "WH", "2": "BN"}, length = mm(2500))
Cable(name = "W102", ITF = Loop420, A = pressure, B = jb.pressure,
    core_map = {"p": "1", "n": "2"}, core_colours = {"1": "WH", "2": "BN"}, length = mm(2000))
Cable(name = "W103", ITF = DigitalOut24V, A = fill, B = jb.fill,
    core_map = {"out": "1", "ret": "2"}, core_colours = {"1": "WH", "2": "BN"}, length = mm(2000))
Cable(name = "W104", ITF = DigitalOut24V, A = vent_coil, B = jb.vent,
    core_map = {"out": "1", "ret": "2"}, core_colours = {"1": "WH", "2": "BN"}, length = mm(3000))
Cable(name = "W106", ITF = DigitalIn24V, A = position, B = jb.position,
    core_map = {"feed": "1", "sig": "2"}, core_colours = {"1": "WH", "2": "BN"}, length = mm(2100))
# Each core lands at JB-1 in a ferrule.
terminate(Ferrule(FERRULE_05, on = [jb.temperature, jb.pressure, jb.fill, jb.vent, jb.position]))

Frame("FRAME")

System(name = "STAND-SHOWCASE")
