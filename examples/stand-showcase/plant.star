"""Integrated GN2 showcase: process equipment and physical wiring in one graph.

GN2 -> HV-001 -> PR-100 -> FV-201 -> TK-100 -> VV-202 -> VENT
                                      | PT-101 and TT-101

Valves, the regulator, and tank declare ports, not unconditional continuity.
Only tubes, wires, terminals, and connector contacts join nodes.
"""
load("//lib/interfaces.star", "Rtd2Wire", "Loop420", "DigitalOut24V", "DigitalIn24V", "Dc24V")
load("@hardware/electrical.star", "ControlSupply")
load("@pf/routing.star", "place")
load("@hardware/process.star", "GasSupply", "IsolationValve", "PressureRegulator", "NormallyClosedSolenoid",
    "LimitSwitch", "tank_type", "VentBoundary", "PressureTransmitter", "Pt100Probe", "Tube")
load("@hardware/mechanical.star", "Frame")
load("@hardware/cables.star", Cable = "SignalCable")

CabinetModule = Module("cabinet.star")
JunctionBox = Module("junction.star")
FieldHarness = Module("harness.star")

second_probe = config("second_probe", bool, default = False)
include_position = config("include_position", bool, default = True)
larger_tank = config("larger_tank", bool, default = False)

# Equipment definitions live in the shared library; this sheet selects and connects instances.
gn2 = GasSupply("GN2-SUPPLY", port = Line("supply"), pressure = bar(200))
hv = IsolationValve("HV-001", a = Line("hv_a"), b = Line("hv_b"))
reg = PressureRegulator("PR-100", inlet = Line("reg_in"), outlet = Line("reg_out"), outlet_pressure = bar(30))
fill = DigitalOut24V("fill")
vent_coil = DigitalOut24V("vent_coil")
fv = NormallyClosedSolenoid(
    "FV-201",
    a = Line("fill_a"),
    b = Line("fill_b"),
    A1 = fill.out,
    A2 = fill.ret,
    tag = "FV-201",
)
vv = NormallyClosedSolenoid(
    "VV-202",
    a = Line("vent_a"),
    b = Line("vent_b"),
    A1 = vent_coil.out,
    A2 = vent_coil.ret,
    tag = "VV-202",
)
Tank = tank_type(2)
tank = Tank(
    "TK-100",
    N1 = Line("tank_in"),
    N2 = Line("tank_pressure"),
    N4 = Line("tank_out"),
    well1 = Line("tank_well1"),
    well2 = Line("tank_well2"),
    volume_l = 100 if larger_tank else 50,
)
vent = VentBoundary("VENT", port = Line("vent_boundary"))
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
supply = Dc24V("supply")
ControlSupply("PS-1", p = supply.p, n = supply.n, pe = supply.pe, purpose = "External 24 V DC supply")
cab = CabinetModule(name = "CAB-1", supply = supply)
jb = JunctionBox(name = "JB-1")
FieldHarness(name = "W-FIELD-1", analog = cab.analog, actuators = cab.actuators,
    auxiliary = cab.auxiliary, jb = jb.field, pe = supply.pe)
Cable(name = "W101", ITF = Rtd2Wire, A = temperature, B = jb.temperature,
    core_map = {"p": "1", "n": "2"}, length = mm(2500))
Cable(name = "W102", ITF = Loop420, A = pressure, B = jb.pressure,
    core_map = {"p": "1", "n": "2"}, length = mm(2000))
Cable(name = "W103", ITF = DigitalOut24V, A = fill, B = jb.fill,
    core_map = {"out": "1", "ret": "2"}, length = mm(2000))
Cable(name = "W104", ITF = DigitalOut24V, A = vent_coil, B = jb.vent,
    core_map = {"out": "1", "ret": "2"}, length = mm(3000))
Frame("FRAME")
Skid(name = "STAND-SHOWCASE")

def optional_field():
    if second_probe:
        temperature2 = Rtd2Wire("rtd2")
        Pt100Probe("TT-102", tag = "TT-102", p = temperature2.p, n = temperature2.n, well = tank.well2)
        Cable(name = "W105", ITF = Rtd2Wire, A = temperature2, B = jb.temperature2,
            core_map = {"p": "1", "n": "2"}, length = mm(2800))
    if include_position:
        position = DigitalIn24V("fill_position")
        LimitSwitch("ZS-201", tag = "ZS-201", a = position.feed, b = position.sig,
            purpose = "Fill valve open feedback")
        Cable(name = "W106", ITF = DigitalIn24V, A = position, B = jb.position,
            core_map = {"feed": "1", "sig": "2"}, length = mm(2100))

optional_field()

Layout(placements = {
    "CAB-1": place(at = (100, 120)), "W-FIELD-1": place(at = (400, 120)),
    "JB-1": place(at = (700, 120)), "PS-1": place(at = (100, 300)),
    "GN2-SUPPLY": place(at = (80, 520)), "HV-001": place(at = (260, 520)),
    "PR-100": place(at = (440, 520)), "FV-201": place(at = (620, 520)),
    "TK-100": place(at = (820, 520)), "VV-202": place(at = (1030, 520)),
    "VENT": place(at = (1220, 520)), "PT-101": place(at = (900, 320)),
    "TT-101": place(at = (780, 320)), "FRAME": place(at = (600, 700)),
} | ({"TT-102": place(at = (1020, 320))} if second_probe else {}) |
    ({"ZS-201": place(at = (620, 320))} if include_position else {}),
    source = "Authored stand arrangement; drawing coordinates are not installation dimensions")
