"""Phase 3 acceptance fixture: fourteen ports from the probe to the card."""
load("//lib/interfaces.star", "Rtd2Wire")
load("@pf/quantities.star", "mm")
load("@pf/assembly.star", "System")

CabinetModule = Module("cabinet.star")
JunctionBox = Module("junction.star")
FieldHarness = Module("harness.star")
Probe = Module("probe.star")
load("@hardware/cables.star", "TwoCore05")

# The harness's two ends: this sheet makes their nets and passes them on.
x10 = Rtd2Wire("x10")
x1 = Rtd2Wire("x1")
w101 = TwoCore05("W101", length = mm(2500))
CabinetModule(name = "CAB-1", x10 = x10)
JunctionBox(name = "JB-1", x1 = x1, rtd = Rtd2Wire(p = w101.b1, n = w101.b2))
Probe(name = "TT-101", tag = "TT-101", rtd = Rtd2Wire(p = w101.a1, n = w101.a2))
FieldHarness(name = "W-FIELD-1", cab = x10, jb = x1, length = mm(18000))
System(name = "STAND-1", frame = Part(kind = "frame"))
