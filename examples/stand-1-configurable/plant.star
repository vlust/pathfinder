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
"""
load("//lib/interfaces.star", "field_interface", "field_allocation", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/process.star", "GasSupply", "IsolationValve", "PressureRegulator", "NormallyClosedSolenoid",
    "tank_type", "VentBoundary", "PressureTransmitter", "Pt100Probe", "Tube")
load("@hardware/mechanical.star", "Frame")

n_probes = config("n_probes", int, default = 1, allowed = [1, 2, 3, 4, 5, 6, 7, 8])
Field = field_interface(n_probes)
assigned = field_allocation(n_probes)
CabinetModule = Module("cabinet.star")
JunctionBox = Module("junction.star")
FieldHarness = Module("harness.star")
load("@hardware/cables.star", "TwoCore05")

# Equipment definitions live in the shared library; this sheet selects and connects instances.
fill = DigitalOut24V("fill")
vent_coil = DigitalOut24V("vent_coil")
pressure = Loop420("pressure")
rtds = [Rtd2Wire("rtd%d" % (i + 1)) for i in range(n_probes)]

# Electrical: four short field cables at the default probe count.
probe_cables = [TwoCore05("W101" if i == 0 else "W%d" % (104 + i), c1 = rtds[i].p, c2 = rtds[i].n, length = mm(2500))
                for i in range(n_probes)]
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
fv = NormallyClosedSolenoid("FV-201", ports = {"a": l003, "b": l004},
    pins = {"A1": w103.a1, "A2": w103.a2}, tag = "FV-201")
Tank = tank_type(n_probes)
tank = Tank("TK-100", ports = {"N1": l004, "N4": l005, "N2": Line("tank_pressure")} |
    {"well%d" % (i + 1): Line("tank_well%d" % (i + 1)) for i in range(n_probes)})
vv = NormallyClosedSolenoid("VV-202", ports = {"a": l005, "b": l006},
    pins = {"A1": w104.a1, "A2": w104.a2}, tag = "VV-202")
vent = VentBoundary("VENT", port = l006)
PressureTransmitter("PT-101", ports = {"process": tank.N2}, pins = {"1": w102.a1, "2": w102.a2}, tag = "PT-101")
probes = [Pt100Probe("TT-%d" % (101 + i), tag = "TT-%d" % (101 + i),
    pins = {"1": probe_cables[i].a1, "2": probe_cables[i].a2}, ports = {"well": tank["well%d" % (i + 1)]})
    for i in range(n_probes)]

# The harness's two ends, which this sheet makes and passes to each module
# on them.
x10 = Field("x10")
field = Field("field")
CabinetModule(name = "CAB-1", ITF = Field, n_probes = n_probes, x10 = x10, pinout = assigned, positions = assigned)
JunctionBox(name = "JB-1", ITF = Field, n_probes = n_probes, field = field, positions = assigned,
    rtd = [Rtd2Wire(p = w.b1, n = w.b2) for w in probe_cables],
    loop = Loop420(p = w102.b1, n = w102.b2),
    do = [DigitalOut24V(out = w103.b1, ret = w103.b2), DigitalOut24V(out = w104.b1, ret = w104.b2)])
FieldHarness(name = "W-FIELD-1", ITF = Field, cab = x10, jb = field, pinout = assigned, conductor_map = assigned)
Frame("FRAME")
System(name = "STAND-1")
