"""Reduced GN2 stand: process equipment and physical wiring in one graph.

GN2 -> HV-001 -> PR-100 -> FV-201 -> TK-100 -> VV-202 -> VENT
                                      | PT-101 and TT-101 (plus extra probes)

Valves, the regulator, and tank declare ports, not unconditional continuity.
Only tubes, wires, terminals, and connector contacts join nodes.
"""
load("//lib/interfaces.star", "field_interface", "field_allocation", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@pf/symbols.star", "Valve", "Coil", "tank", "HandValve", "Regulator", "Supply", "Vent", "Transmitter",
    "LoopSource", "Rtd", "Well")

n_probes = config("n_probes", int, default = 1, allowed = [1, 2, 3, 4, 5, 6, 7, 8])
Field = field_interface(n_probes)
assigned = field_allocation(n_probes)
CabinetModule = Module("cabinet.star")
JunctionBox = Module("junction.star")
FieldHarness = Module("harness.star")
Cable = Module("@pf/generics/Cable.star")

# P&ID: fluidic ports and electrical pins coexist on the same equipment.
gn2 = Component("GN2-SUPPLY", pins = {"port": Line("supply")}, properties = {"pressure": bar(200)},
    symbol = Supply)
hv = Component("HV-001", pins = {"a": Line("hv_a"), "b": Line("hv_b")}, part = Part(kind = "hand-valve"),
    symbol = HandValve)
reg = Component("PR-100", pins = {"inlet": Line("reg_in"), "outlet": Line("reg_out")},
    part = Part(kind = "regulator"), properties = {"outlet_pressure": bar(30)},
    symbol = Regulator)
fill = DigitalOut24V("fill")
vent_coil = DigitalOut24V("vent_coil")
fv = Component("FV-201", pins = {"a": Line("fill_a"), "b": Line("fill_b"), "A1": fill.out, "A2": fill.ret},
    part = Part(kind = "solenoid-valve"), tag = "FV-201",
    symbol = {"fluidic": Valve, "electrical": Coil},
    doc = """Normally closed fill valve, energize to open.

    Ports a and b are the process line; A1 and A2 are the 24 V coil. The
    two domains share one physical valve but never join: a closed valve
    carries no continuity, and the coil is not part of the process path.
    """)
vv = Component("VV-202", pins = {"a": Line("vent_a"), "b": Line("vent_b"), "A1": vent_coil.out, "A2": vent_coil.ret},
    part = Part(kind = "solenoid-valve"), tag = "VV-202",
    symbol = {"fluidic": Valve, "electrical": Coil})
tank = Component("TK-100", pins = {"N1": Line("tank_in"), "N2": Line("tank_pressure"), "N4": Line("tank_out")} |
    {"well%d" % (i + 1): Line("tank_well%d" % (i + 1)) for i in range(n_probes)},
    part = Part(kind = "tank", volume_l = 50, pn = bar(40)), symbol = tank(n_probes))
vent = Component("VENT", pins = {"port": Line("vent_boundary")}, symbol = Vent)
pressure = Loop420("pressure")
Component("PT-101", pins = {"process": tank.N2, "1": pressure.p, "2": pressure.n},
    part = Part(kind = "pressure-transmitter"), tag = "PT-101",
    symbol = {"fluidic": Transmitter, "electrical": LoopSource})
# A probe is one component with a process side and a signal side, like the
# pressure transmitter above it: an element in a well, and two wires out.
rtds = [Rtd2Wire("rtd%d" % (i + 1)) for i in range(n_probes)]
probes = [Component("TT-%d" % (101 + i), tag = "TT-%d" % (101 + i),
    pins = {"1": rtds[i].p, "2": rtds[i].n, "well": tank["well%d" % (i + 1)]},
    part = Part(kind = "Pt100-probe"),
    symbol = {"electrical": Rtd, "fluidic": Well},
    doc = "Temperature measurement at the tank well.") for i in range(n_probes)]

def tube(name, a, b, length, pn, dn = DN(6)):
    Component(name, pins = {"a": a, "b": b}, segments = [segment(a, b, kind = "tube", length = length)],
        part = Part(kind = "tube", dn = dn, pn = pn), properties = {"length": length})

tube("L-001", gn2.port, hv.a, mm(1500), bar(250))
tube("L-002", hv.b, reg.inlet, mm(400), bar(250))
tube("L-003", reg.outlet, fv.a, mm(600), bar(40))
tube("L-004", fv.b, tank.N1, mm(800), bar(40))
tube("L-005", tank.N4, vv.a, mm(500), bar(40))
tube("L-006", vv.b, vent.port, mm(3000), bar(40), DN(10))

# Electrical: four short field cables at the default probe count.
cab = CabinetModule(name = "CAB-1", ITF = Field, n_probes = n_probes, pinout = assigned, positions = assigned)
jb = JunctionBox(name = "JB-1", ITF = Field, n_probes = n_probes, positions = assigned)
FieldHarness(name = "W-FIELD-1", ITF = Field, cab = cab.x10, jb = jb.field, pinout = assigned, core_map = assigned)
probe_cables = [Cable(name = "W101" if i == 0 else "W%d" % (104 + i), ITF = Rtd2Wire, core_map = {"p": "1", "n": "2"}, core_colours = {"1": "WH", "2": "BN"},
    A = rtds[i], B = jb.rtd[i], length = mm(2500)) for i in range(n_probes)]
Cable(name = "W102", ITF = Loop420, core_map = {"p": "1", "n": "2"}, core_colours = {"1": "WH", "2": "BN"}, A = pressure, B = jb.loop, length = mm(2000))
Cable(name = "W103", ITF = DigitalOut24V, core_map = {"out": "1", "ret": "2"}, core_colours = {"1": "WH", "2": "BN"}, A = fill, B = jb.do[0], length = mm(2000))
Cable(name = "W104", ITF = DigitalOut24V, core_map = {"out": "1", "ret": "2"}, core_colours = {"1": "WH", "2": "BN"}, A = vent_coil, B = jb.do[1], length = mm(3000))
Component("FRAME", part = Part(kind = "stand-frame"))
Skid(name = "STAND-1")
