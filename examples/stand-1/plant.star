"""Reduced GN2 stand: process equipment and physical wiring in one graph.

GN2 -> HV-001 -> PR-100 -> FV-201 -> TK-100 -> VV-202 -> VENT
                                      | PT-101 and TT-101

Valves, the regulator, and tank declare ports, not unconditional continuity.
Only tubes, wires, terminals, and connector contacts join nodes.

A fixed, explicitly authored design: one Pt100 probe and four short field
cables, W101 (temperature), W102 (pressure), W103 (fill valve) and W104 (vent
valve). The sheets take nothing by configuration and contain no loops: every
strip terminal, connector contact, harness conductor end and card pin is
written out where it is passed. These are design assignments on generic
hardware, not a manufacturer's pinout.

This stand and `examples/stand-1-configurable` are a pair: this explicit
sheet first, and the same stand with the number of probes as a parameter,
paid for with loops over the interface and its maps, second. Both build to
the same ports and nodes.

Follow card K1's pin 1: it is one node of 16 ports reaching TT-101:1 through
the probe cable, the junction-box terminal, the harness core, the harness
connector, the cabinet connector and the cabinet terminal. The cabinet takes
the harness on connector X10 and lands it on strip X1; the junction box has
no plug, so the harness arrives as ferruled lead ends on strip X2.
"""
load("//lib/interfaces.star", "Field", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/process.star", "GasSupply", "IsolationValve", "PressureRegulator", "NormallyClosedSolenoid",
    "tank_type", "VentBoundary", "PressureTransmitter", "Pt100Probe", "Tube")
load("@hardware/mechanical.star", "Frame")
load("@hardware/cables.star", "TwoCore05")

CabinetModule = Module("cabinet.star")
JunctionBox = Module("junction.star")
FieldHarness = Module("harness.star")

# Equipment definitions live in the shared library; this sheet selects and connects instances.
fill = DigitalOut24V("fill")
vent_coil = DigitalOut24V("vent_coil")
pressure = Loop420("pressure")
temperature = Rtd2Wire("rtd1")

# Every short cable and every circuit-to-conductor assignment is named here.
w101 = TwoCore05("W101", c1 = temperature.p, c2 = temperature.n, length = mm(2500))
w102 = TwoCore05("W102", c1 = pressure.p, c2 = pressure.n, length = mm(2000))
w103 = TwoCore05("W103", c1 = fill.out, c2 = fill.ret, length = mm(2000))
w104 = TwoCore05("W104", c1 = vent_coil.out, c2 = vent_coil.ret, length = mm(3000))

l001 = Tube("L-001", length = mm(1500), pn = bar(250))
l002 = Tube("L-002", length = mm(400), pn = bar(250))
l003 = Tube("L-003", length = mm(600), pn = bar(40))
l004 = Tube("L-004", length = mm(800), pn = bar(40))
l005 = Tube("L-005", length = mm(500), pn = bar(40))
l006 = Tube("L-006", length = mm(3000), pn = bar(40), dn = DN(10))

gn2 = GasSupply("GN2-SUPPLY", port = l001, pressure = bar(200))
hv = IsolationValve("HV-001", a = l001, b = l002)
reg = PressureRegulator("PR-100", inlet = l002, outlet = l003, outlet_pressure = bar(30))
fv = NormallyClosedSolenoid(
    "FV-201",
    a = l003,
    b = l004,
    A1 = w103.a1,
    A2 = w103.a2,
    tag = "FV-201",
)
Tank = tank_type(1)
tank = Tank(
    "TK-100",
    N1 = l004,
    N4 = l005,
    N2 = Line("tank_pressure"),
    well1 = Line("tank_well1"),
)
vv = NormallyClosedSolenoid(
    "VV-202",
    a = l005,
    b = l006,
    A1 = w104.a1,
    A2 = w104.a2,
    tag = "VV-202",
)
vent = VentBoundary("VENT", port = l006)
PressureTransmitter(
    "PT-101",
    process = tank.N2,
    p = w102.a1,
    n = w102.a2,
    tag = "PT-101",
)
Pt100Probe(
    "TT-101",
    tag = "TT-101",
    p = w101.a1,
    n = w101.a2,
    well = tank.well1,
)

# The harness's two ends: the contacts of the cabinet's wall connector, and
# the junction box's terminals. This sheet makes their nets and passes them
# to each module on them.
x10 = Field("x10")
field = Field("field")
CabinetModule(name = "CAB-1", x10 = x10)
JunctionBox(name = "JB-1", field = field,
    temperature = Rtd2Wire(p = w101.b1, n = w101.b2),
    pressure = Loop420(p = w102.b1, n = w102.b2),
    fill = DigitalOut24V(out = w103.b1, ret = w103.b2),
    vent = DigitalOut24V(out = w104.b1, ret = w104.b2))
FieldHarness(name = "W-FIELD-1", cab = x10, jb = field)
Frame("FRAME")
System(name = "STAND-1")
