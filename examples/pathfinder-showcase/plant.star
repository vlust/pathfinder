"""STAND-1: a GN2 tank pressurisation stand. The whole plant, every domain, one file.

Nothing here is organised by discipline. The P&ID, the field wiring and the
control loop are instantiated side by side, and the fact that a valve has a
coil *and* two fluid ports is just the valve having ports in two domains.

Read it top to bottom: process first, then how the process is wired, then
what runs on it.

                 HV-001    PR-100        FV-201
    GN2-SUPPLY ---|><|----[REG]----------|><|-------+
      200 bar    L-001    L-002  L-003   fill  L-004 |
                                                     |   TK-100
                                                  +-----------+
                                       PT-101 --o |  50 l     |
                                       TT-101 --o |  PN40     |
                                                  +-----------+
                                                     | L-005
                                                   |><| VV-202 vent
                                                     | L-006
                                                    VENT
"""

load("//lib/interfaces.star", "Mains230", "Han12", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@pf/quantities.star", "bar", "l", "DN", "mm")
load("@pf/assembly.star", "Skid")

# ----------------------------------------------------------------- P&ID --
#
# Equipment first. Port handles are nets, so a tube is written between two
# equipment ports and no Line() has to be named by hand.

Boundary      = Module("@pf/fluidic/Boundary.star")
HandValve     = Module("//parts/HandValve.star")
Regulator     = Module("//parts/Regulator.star")
Tank          = Module("//parts/Tank.star")
Tube          = Module("//parts/Tube.star")
SolenoidValve = Module("//parts/SolenoidValve.star")
Pt100Probe    = Module("//parts/Pt100Probe.star")
PressureTransmitter = Module("//parts/PressureTransmitter.star")

gn2   = Boundary(name = "GN2-SUPPLY", medium = "GN2", pressure = bar(200), direction = "source")
hv001 = HandValve(name = "HV-001", tag = "HV-001")
pr100 = Regulator(name = "PR-100", tag = "PR-100", outlet_pressure = bar(30))
tk100 = Tank(name = "TK-100", tag = "TK-100", volume = l(50), pn = bar(40))
vv202 = SolenoidValve(name = "VV-202", tag = "VV-202")
vent  = Boundary(name = "VENT", medium = "GN2", pressure = bar(1), direction = "sink")

pt101 = PressureTransmitter(name = "PT-101", tag = "PT-101", process = tk100.N2)
tt101 = Pt100Probe(name = "TT-101", tag = "TT-101", well = tk100.N3)

# The fill valve lives inside the control module below (PB-201); L-003 and
# L-004 connect to the ports it exposes.

# ---------------------------------------------------------- electrical --

Cabinet      = Module("//cabinet/CAB-1.star")
JunctionBox  = Module("//field/JB-1.star")
FieldHarness = Module("//harness/W-FIELD-1.star")
Cable        = Module("//lib/Cable.star")

cab = Cabinet(name = "CAB-1", mains = Mains230("MAINS"))
jb  = JunctionBox(name = "JB-1")

# Faces mate by being the same bundle on both sides. Genders are checked.
FieldHarness(name = "W-FIELD-1", cab = cab.x10, jb = jb.x1, length = mm(18000))

# Short field cables, used like interfaces, evaluated as components.
# Gauge and shield follow from the interface; lengths are estimates until
# geometry/STAND-1.star overlays the routed ones.
Cable(name = "W101", ITF = Rtd2Wire,      A = tt101.rtd,  B = jb.rtd,   length = mm(2500))
Cable(name = "W102", ITF = Loop420,       A = pt101.loop, B = jb.loop,  length = mm(2000))
Cable(name = "W104", ITF = DigitalOut24V, A = vv202.coil, B = jb.do[1], length = mm(3000))
# W103 (jb.do[0] -> FV-201.coil) is inside PB-201.

# ------------------------------------------------------------ software --

PressureBangBang = Module("//control/PressureBangBang.star")

pb201 = PressureBangBang(
    name = "PB-201",
    tag  = "FV-201",                            # the valve it owns and is about
    do   = jb.do[0],                            # ec:4/ch0 -> K1 -> W-FIELD-1 -> JB-1, today
    pv   = Signal("PT-101.pressure"),           # resolved at evaluation; error if it does not exist
    cable_length = mm(2000),
)

# ------------------------------------------------------------- lines --
#
# Tubes are fluidic segments. Written last so the equipment they join is
# already named above; order does not matter to the graph.

Tube(name = "L-001", a = gn2.port,      b = hv001.a,     dn = DN(6),  pn = bar(250), length = mm(1500))
Tube(name = "L-002", a = hv001.b,       b = pr100.inlet, dn = DN(6),  pn = bar(250), length = mm(400))
Tube(name = "L-003", a = pr100.outlet,  b = pb201.a,     dn = DN(6),  pn = bar(40),  length = mm(600))
Tube(name = "L-004", a = pb201.b,       b = tk100.N1,    dn = DN(6),  pn = bar(40),  length = mm(800))
Tube(name = "L-005", a = tk100.N4,      b = vv202.a,     dn = DN(6),  pn = bar(40),  length = mm(500))
Tube(name = "L-006", a = vv202.b,       b = vent.port,   dn = DN(10), pn = bar(40),  length = mm(3000))

# ------------------------------------------------------------ assembly --
#
# The stand is built as one unit, so it is a fluidic assembly the way the
# VDB is an electrical one. CAB-1, JB-1 and W-FIELD-1 declare their own;
# in the system view they are boxes joined at mated faces, and this file is
# the sheet above them (pathfinder.md §3, "Assemblies and views").
Skid(name = "STAND-1", frame = Part(mpn = "custom-frame-1200x800", manufacturer = "ETEE"), layout = "./cad/STAND-1.step")
