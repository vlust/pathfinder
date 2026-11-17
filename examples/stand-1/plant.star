"""Reduced GN2 stand: process equipment and physical wiring in one graph.

GN2 -> HV-001 -> PR-100 -> FV-201 -> TK-100 -> VV-202 -> VENT
                                      | PT-101 and TT-101

Valves, the regulator, and tank declare ports, not unconditional continuity.
Only tubes, wires, terminals, and connector contacts join nodes.

A fixed, explicitly authored design: one Pt100 probe and four short field
cables, W101 (temperature), W102 (pressure), W103 (fill valve) and W104 (vent
valve). The sheets contain no loops; every strip position, connector contact,
cable core and card pin is stated in a literal map in `lib/interfaces.star`.
Those maps are independent even where their numbers match: cabinet
positions, junction-box positions and harness cores can differ, and both
halves of a mating connector assign each circuit to the same contact. These
are design assignments on generic hardware, not a manufacturer's pinout.

Follow card K1's pin 1: it is one node of 16 ports reaching TT-101:1 through
the probe cable, the junction-box terminal, the harness core, the harness
connector, the cabinet connector and the cabinet terminal. The cabinet takes
the harness on connector X10 and lands it on strip X1; the junction box has
no plug, so the harness arrives as ferruled lead ends on strip X2.

`--config CAB-1.n_terminals=6` reports the strip's shortage at its source
line; 10 gives the eight allocated terminals and two spares.
"""
load("//lib/interfaces.star", "Field", "CABINET_CONTACTS", "CABINET_TERMINALS",
    "JUNCTION_TERMINALS", "HARNESS_CORES", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/process.star", "GasSupply", "IsolationValve", "PressureRegulator", "NormallyClosedSolenoid",
    "tank_type", "VentBoundary", "PressureTransmitter", "Pt100Probe", "Tube")
load("@hardware/mechanical.star", "Frame")
load("@hardware/cables.star", Cable = "SignalCable")

CabinetModule = Module("cabinet.star")
JunctionBox = Module("junction.star")
FieldHarness = Module("harness.star")

# Equipment definitions live in the shared library; this sheet selects and connects instances.
gn2 = GasSupply("GN2-SUPPLY", pressure = bar(200))
hv = IsolationValve("HV-001")
reg = PressureRegulator("PR-100", outlet_pressure = bar(30))
fill = DigitalOut24V("fill")
vent_coil = DigitalOut24V("vent_coil")
fv = NormallyClosedSolenoid(
    "FV-201",
    A1 = fill.out,
    A2 = fill.ret,
    tag = "FV-201",
)
vv = NormallyClosedSolenoid(
    "VV-202",
    A1 = vent_coil.out,
    A2 = vent_coil.ret,
    tag = "VV-202",
)
Tank = tank_type(1)
tank = Tank(
    "TK-100",
    N2 = Line("tank_pressure"),
    well1 = Line("tank_well1"),
)
vent = VentBoundary("VENT")
pressure = Loop420("pressure")
PressureTransmitter(
    "PT-101",
    process = tank.N2,
    p = pressure.p,
    n = pressure.n,
    tag = "PT-101",
)
temperature = Rtd2Wire("rtd1")
Pt100Probe(
    "TT-101",
    tag = "TT-101",
    p = temperature.p,
    n = temperature.n,
    well = tank.well1,
)

Tube("L-001", a = gn2.port, b = hv.a, length = mm(1500), pn = bar(250))
Tube("L-002", a = hv.b, b = reg.inlet, length = mm(400), pn = bar(250))
Tube("L-003", a = reg.outlet, b = fv.a, length = mm(600), pn = bar(40))
Tube("L-004", a = fv.b, b = tank.N1, length = mm(800), pn = bar(40))
Tube("L-005", a = tank.N4, b = vv.a, length = mm(500), pn = bar(40))
Tube("L-006", a = vv.b, b = vent.port, length = mm(3000), pn = bar(40), dn = DN(10))

# Every short cable and every circuit-to-core assignment is named here.
cab = CabinetModule(name = "CAB-1", ITF = Field,
    pinout = CABINET_CONTACTS, positions = CABINET_TERMINALS)
jb = JunctionBox(name = "JB-1", ITF = Field, positions = JUNCTION_TERMINALS)
FieldHarness(name = "W-FIELD-1", ITF = Field, cab = cab.x10, jb = jb.field,
    pinout = CABINET_CONTACTS, conductor_map = HARNESS_CORES)
Cable(name = "W101", ITF = Rtd2Wire, A = temperature, B = jb.temperature,
    conductor_map = {"p": "1", "n": "2"}, length = mm(2500))
Cable(name = "W102", ITF = Loop420, A = pressure, B = jb.pressure,
    conductor_map = {"p": "1", "n": "2"}, length = mm(2000))
Cable(name = "W103", ITF = DigitalOut24V, A = fill, B = jb.fill,
    conductor_map = {"out": "1", "ret": "2"}, length = mm(2000))
Cable(name = "W104", ITF = DigitalOut24V, A = vent_coil, B = jb.vent,
    conductor_map = {"out": "1", "ret": "2"}, length = mm(3000))
Frame("FRAME")
System(name = "STAND-1")
