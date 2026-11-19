"""GN2 stand: process equipment and the wiring that drives it, in one design.

    GN2 -> HV-001 -> PR-100 -> FV-201 -> TK-100 -> VV-202 -> VENT
                                         | PT-101 and TT-101

CAB-1 is a Beckhoff and WAGO control cabinet. W-FIELD-1 is a removable field
harness: three Phoenix COMBICON plugs, two Belden 9842 pair cables and a
generic actuator cable, laid out on its formboard. JB-1 is a junction box of
twelve WAGO terminal blocks, from which one cable runs to each instrument.

Following TT-101 pin 1 reaches K2 point 1 through W101, X2.1, harness
conductor W1/1, the mated connector, a cabinet conductor and X1.1. The second RTD
circuit is wired through to JB-1 as a spare.

Field instruments, the enclosures and the actuator cable are generic. PLC
logic, EtherCAT order and strain relief are outside this example.
"""
load("@hardware/cables.star", "TwoCore05")
load("@hardware/electrical.star", "ControlSupply")
load("@hardware/process.star", "GasSupply", "IsolationValve", "LimitSwitch", "NormallyClosedSolenoid",
     "PressureRegulator", "PressureTransmitter", "Pt100Probe", "Tube", "VentBoundary", "tank_type")
load("@hardware/mechanical.star", "Frame")
load("//lib/interfaces.star", "Dc24V", "DigitalIn24V", "DigitalOut24V", "Field", "Four", "Loop420", "Rtd2Wire")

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

# --- Field cables, each from its instrument to JB-1 ---------------------------
# Each conductor is a span of its circuit's net; end a is at the instrument,
# end b at JB-1.
w101 = TwoCore05("W101", c1 = temperature.p, c2 = temperature.n, length = mm(2500))
w102 = TwoCore05("W102", c1 = pressure.p, c2 = pressure.n, length = mm(2000))
w103 = TwoCore05("W103", c1 = fill.out, c2 = fill.ret, length = mm(2000))
w104 = TwoCore05("W104", c1 = vent_coil.out, c2 = vent_coil.ret, length = mm(3000))
w106 = TwoCore05("W106", c1 = position.feed, c2 = position.sig, length = mm(2100))

# --- Process -------------------------------------------------------------------
l001 = Tube("L-001", length = mm(1500), pn = bar(250))
l002 = Tube("L-002", length = mm(400), pn = bar(250))
l003 = Tube("L-003", length = mm(600), pn = bar(40))
l004 = Tube("L-004", length = mm(800), pn = bar(40))
l005 = Tube("L-005", length = mm(500), pn = bar(40))
l006 = Tube("L-006", length = mm(3000), pn = bar(40), dn = DN(10))

gn2 = GasSupply("GN2-SUPPLY", port = l001, pressure = bar(200))
hv = IsolationValve("HV-001", a = l001, b = l002)
reg = PressureRegulator("PR-100", inlet = l002, outlet = l003, outlet_pressure = bar(30))
fv = NormallyClosedSolenoid("FV-201", a = l003, b = l004,
    coil = DigitalOut24V(out = w103.a1, ret = w103.a2), tag = "FV-201", purpose = "fills the tank")
tank = Tank("TK-100", N1 = l004, N4 = l005, N2 = Line("tank_pressure"),
    well1 = Line("tank_well1"), well2 = Line("tank_well2"), volume_l = 50)
vv = NormallyClosedSolenoid("VV-202", a = l005, b = l006,
    coil = DigitalOut24V(out = w104.a1, ret = w104.a2), tag = "VV-202", purpose = "vents the tank")
vent = VentBoundary("VENT", port = l006)

# --- Instruments ---------------------------------------------------------------
PressureTransmitter("PT-101", process = tank.N2, loop = Loop420(p = w102.a1, n = w102.a2), tag = "PT-101",
    purpose = "tank pressure")
Pt100Probe("TT-101", rtd = Rtd2Wire(p = w101.a1, n = w101.a2), well = tank.well1, tag = "TT-101",
    purpose = "tank temperature")
LimitSwitch("ZS-201", contact = DigitalIn24V(feed = w106.a1, sig = w106.a2), tag = "ZS-201",
    purpose = "fill valve open feedback")

# --- Control -------------------------------------------------------------------
# The nets the cabinet, the harness and the junction box share: this sheet
# makes them and passes each to every module on it.
analog = Four("analog")
actuators = Four("actuators")
auxiliary = Four("auxiliary")
analog_screen = Net("analog_screen")
auxiliary_screen = Net("auxiliary_screen")
field = Field("field")
jb_earth = Net("jb_earth")

ControlSupply("PS-1", p = supply.p, n = supply.n, pe = supply.pe, purpose = "external 24 V DC supply")
CabinetModule(name = "CAB-1", supply = supply, analog = analog, actuators = actuators, auxiliary = auxiliary,
    analog_screen = analog_screen, auxiliary_screen = auxiliary_screen)
# Each field cable's conductors land at JB-1 in a ferrule.
JunctionBox(name = "JB-1", field = field, earth = jb_earth,
    temperature = Rtd2Wire(p = w101.b1, n = w101.b2),
    pressure = Loop420(p = w102.b1, n = w102.b2),
    fill = DigitalOut24V(out = w103.b1, ret = w103.b2),
    vent = DigitalOut24V(out = w104.b1, ret = w104.b2),
    position = DigitalIn24V(feed = w106.b1, sig = w106.b2))
FieldHarness(name = "W-FIELD-1", analog = analog, actuators = actuators, auxiliary = auxiliary,
    analog_screen = analog_screen, auxiliary_screen = auxiliary_screen, jb = field, jb_earth = jb_earth)

Frame("FRAME")

System(name = "STAND-SHOWCASE")
