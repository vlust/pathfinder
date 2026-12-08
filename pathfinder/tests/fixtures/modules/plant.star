"""Phase 3 acceptance fixture: fourteen ports from the probe to the card."""
load("//lib/interfaces.star", "Rtd2Wire")
load("@pf/quantities.star", "mm")

CabinetModule = Module("cabinet.star")
JunctionBox = Module("junction.star")
FieldHarness = Module("harness.star")
Probe = Module("probe.star")

# The harness's two ends: this sheet makes their nets and passes them on.
x10 = Rtd2Wire("x10")
x1 = Rtd2Wire("x1")
rtd = Rtd2Wire("rtd")
CabinetModule(name = "CAB-1", x10 = x10)
jb = JunctionBox(name = "JB-1", x1 = x1, rtd = rtd)
probe = Probe(name = "TT-101", tag = "TT-101", rtd = rtd)
FieldHarness(name = "W-FIELD-1", cab = x10, jb = x1, length = mm(18000))
