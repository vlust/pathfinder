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

This sheet says what the stand is and which ports share a net; how it is
built, the tubes, the field cables and where the harness's leads land, is
plant.layout.star.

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
    "tank_type", "VentBoundary", "PressureTransmitter", "Pt100Probe")

CabinetModule = Module("cabinet.star")
JunctionBox = Module("junction.star")
FieldHarness = Module("harness.star")

# Equipment definitions live in the shared library; this sheet selects and connects instances.
fill = DigitalOut24V("fill")
vent_coil = DigitalOut24V("vent_coil")
pressure = Loop420("pressure")
temperature = Rtd2Wire("rtd1")

# The process lines, by their line numbers.
l001 = Line("L-001")
l002 = Line("L-002")
l003 = Line("L-003")
l004 = Line("L-004")
l005 = Line("L-005")
l006 = Line("L-006")

gn2 = GasSupply("GN2-SUPPLY", port = l001, pressure = bar(200))
hv = IsolationValve("HV-001", a = l001, b = l002)
reg = PressureRegulator("PR-100", inlet = l002, outlet = l003, outlet_pressure = bar(30))
fv = NormallyClosedSolenoid(
    "FV-201",
    a = l003,
    b = l004,
    A1 = fill.out,
    A2 = fill.ret,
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
    A1 = vent_coil.out,
    A2 = vent_coil.ret,
    tag = "VV-202",
)
vent = VentBoundary("VENT", port = l006)
pt = PressureTransmitter(
    "PT-101",
    process = tank.N2,
    p = pressure.p,
    n = pressure.n,
    tag = "PT-101",
)
tt = Pt100Probe(
    "TT-101",
    tag = "TT-101",
    p = temperature.p,
    n = temperature.n,
    well = tank.well1,
)

# The harness's two ends: the contacts of the cabinet's wall connector, and
# the junction box's terminals. This sheet makes their nets and passes them
# to each module on them.
x10 = Field("x10")
field = Field("field")
cab = CabinetModule(name = "CAB-1", x10 = x10)
jb = JunctionBox(name = "JB-1", field = field,
    temperature = temperature, pressure = pressure, fill = fill, vent = vent_coil)
harness = FieldHarness(name = "W-FIELD-1", cab = x10, jb = field)
