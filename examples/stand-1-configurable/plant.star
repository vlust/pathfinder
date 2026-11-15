"""Reduced GN2 stand: process equipment and physical wiring in one graph.

GN2 -> HV-001 -> PR-100 -> FV-201 -> TK-100 -> VV-202 -> VENT
                                      | PT-101 and TT-101 (plus extra probes)

Valves, the regulator, and tank declare ports, not unconditional continuity.
Only tubes, wires, terminals, and connector contacts join nodes.

The parameterised twin of stand-1. `n_probes` (1 to 8) adds, per probe, a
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
load("@hardware/cables.star", Cable = "SignalCable")

# Equipment definitions live in the shared library; this sheet selects and connects instances.
gn2 = GasSupply("GN2-SUPPLY", pins = {"port": Line("supply")}, pressure = bar(200))
hv = IsolationValve("HV-001", pins = {"a": Line("hv_a"), "b": Line("hv_b")})
reg = PressureRegulator("PR-100", pins = {"inlet": Line("reg_in"), "outlet": Line("reg_out")}, outlet_pressure = bar(30))
fill = DigitalOut24V("fill")
vent_coil = DigitalOut24V("vent_coil")
fv = NormallyClosedSolenoid("FV-201", pins = {"a": Line("fill_a"), "b": Line("fill_b"), "A1": fill.out, "A2": fill.ret}, tag = "FV-201")
vv = NormallyClosedSolenoid("VV-202", pins = {"a": Line("vent_a"), "b": Line("vent_b"), "A1": vent_coil.out, "A2": vent_coil.ret}, tag = "VV-202")
Tank = tank_type(n_probes)
tank = Tank("TK-100", pins = {"N1": Line("tank_in"), "N2": Line("tank_pressure"), "N4": Line("tank_out")} |
    {"well%d" % (i + 1): Line("tank_well%d" % (i + 1)) for i in range(n_probes)})
vent = VentBoundary("VENT", pins = {"port": Line("vent_boundary")})
pressure = Loop420("pressure")
PressureTransmitter("PT-101", pins = {"process": tank.N2, "1": pressure.p, "2": pressure.n}, tag = "PT-101")
rtds = [Rtd2Wire("rtd%d" % (i + 1)) for i in range(n_probes)]
probes = [Pt100Probe("TT-%d" % (101 + i), tag = "TT-%d" % (101 + i),
    pins = {"1": rtds[i].p, "2": rtds[i].n, "well": tank["well%d" % (i + 1)]}) for i in range(n_probes)]

Tube("L-001", pins = {"a": gn2.port, "b": hv.a}, length = mm(1500), pn = bar(250))
Tube("L-002", pins = {"a": hv.b, "b": reg.inlet}, length = mm(400), pn = bar(250))
Tube("L-003", pins = {"a": reg.outlet, "b": fv.a}, length = mm(600), pn = bar(40))
Tube("L-004", pins = {"a": fv.b, "b": tank.N1}, length = mm(800), pn = bar(40))
Tube("L-005", pins = {"a": tank.N4, "b": vv.a}, length = mm(500), pn = bar(40))
Tube("L-006", pins = {"a": vv.b, "b": vent.port}, length = mm(3000), pn = bar(40), dn = DN(10))

# Electrical: four short field cables at the default probe count.
cab = CabinetModule(name = "CAB-1", ITF = Field, n_probes = n_probes, pinout = assigned, positions = assigned)
jb = JunctionBox(name = "JB-1", ITF = Field, n_probes = n_probes, positions = assigned)
FieldHarness(name = "W-FIELD-1", ITF = Field, cab = cab.x10, jb = jb.field, pinout = assigned, core_map = assigned)
probe_cables = [Cable(name = "W101" if i == 0 else "W%d" % (104 + i), ITF = Rtd2Wire,
    A = rtds[i], B = jb.rtd[i], length = mm(2500)) for i in range(n_probes)]
Cable(name = "W102", ITF = Loop420, A = pressure, B = jb.loop, length = mm(2000))
Cable(name = "W103", ITF = DigitalOut24V, A = fill, B = jb.do[0], length = mm(2000))
Cable(name = "W104", ITF = DigitalOut24V, A = vent_coil, B = jb.do[1], length = mm(3000))
Frame("FRAME")
System(name = "STAND-1")
