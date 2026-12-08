"""Reduced GN2 stand: process equipment and physical wiring in one graph.

GN2 -> HV-001 -> PR-100 -> FV-201 -> TK-100 -> VV-202 -> VENT
                                      | PT-101 and TT-101 (plus extra probes)

Valves, the regulator, and tank declare ports, not unconditional continuity.
Only tubes, wires, terminals, and connector contacts join nodes.

The parameterised twin of stand-1, and the second of a pair: stand-1 is the
explicit sheet, written out first, and this is its abstraction, which pays for
the number of probes as a parameter with loops over the interface and its
maps. Both build to the same ports and nodes. `n_probes` (1 to 8) adds, per probe, a
probe and its field cable, two terminals in each strip, two harness lead
ends, a tank well and two RTD card pins, allocated by
`field_allocation()` in `lib/interfaces.star`. Existing probes keep their
identities and their nodes, so a build with `--config n_probes=2 --against`
the default shows only the added hardware.

`--config n_probes=2 --config CAB-1.n_terminals=8` reports the strip's
shortage at its source line; 12 gives the ten allocated terminals and two
spares.

This sheet says what the stand is and which ports share a net; how it is
built, the tubes, the field cables and where the harness's leads land, is
plant.layout.star.
"""
load("//lib/interfaces.star", "field_interface", "field_allocation", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/process.star", "GasSupply", "IsolationValve", "PressureRegulator", "NormallyClosedSolenoid",
    "tank_type", "VentBoundary", "PressureTransmitter", "Pt100Probe")

n_probes = config("n_probes", int, default = 1, allowed = [1, 2, 3, 4, 5, 6, 7, 8])
Field = field_interface(n_probes)
assigned = field_allocation(n_probes)
CabinetModule = Module("cabinet.star")
JunctionBox = Module("junction.star")
FieldHarness = Module("harness.star")

# Equipment definitions live in the shared library; this sheet selects and connects instances.
fill = DigitalOut24V("fill")
vent_coil = DigitalOut24V("vent_coil")
pressure = Loop420("pressure")
rtds = [Rtd2Wire("rtd%d" % (i + 1)) for i in range(n_probes)]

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
fv = NormallyClosedSolenoid("FV-201", ports = {"a": l003, "b": l004},
    pins = {"A1": fill.out, "A2": fill.ret}, tag = "FV-201")
Tank = tank_type(n_probes)
tank = Tank("TK-100", ports = {"N1": l004, "N4": l005, "N2": Line("tank_pressure")} |
    {"well%d" % (i + 1): Line("tank_well%d" % (i + 1)) for i in range(n_probes)})
vv = NormallyClosedSolenoid("VV-202", ports = {"a": l005, "b": l006},
    pins = {"A1": vent_coil.out, "A2": vent_coil.ret}, tag = "VV-202")
vent = VentBoundary("VENT", port = l006)
pt = PressureTransmitter("PT-101", ports = {"process": tank.N2}, pins = {"1": pressure.p, "2": pressure.n}, tag = "PT-101")
probes = [Pt100Probe("TT-%d" % (101 + i), tag = "TT-%d" % (101 + i),
    pins = {"1": rtds[i].p, "2": rtds[i].n}, ports = {"well": tank["well%d" % (i + 1)]})
    for i in range(n_probes)]

# The harness's two ends, which this sheet makes and passes to each module
# on them.
x10 = Field("x10")
field = Field("field")
CabinetModule(name = "CAB-1", ITF = Field, n_probes = n_probes, x10 = x10, pinout = assigned, positions = assigned)
jb = JunctionBox(name = "JB-1", ITF = Field, n_probes = n_probes, field = field, positions = assigned,
    rtd = rtds, loop = pressure, do = [fill, vent_coil])
harness = FieldHarness(name = "W-FIELD-1", ITF = Field, cab = x10, jb = field, pinout = assigned, conductor_map = assigned)
