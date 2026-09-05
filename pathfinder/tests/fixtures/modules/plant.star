"""Phase 3 acceptance fixture: fourteen ports from the probe to the card."""
load("//lib/interfaces.star", "Rtd2Wire")
load("@pf/quantities.star", "mm")
load("@pf/assembly.star", "Skid")

CabinetModule = Module("cabinet.star")
JunctionBox = Module("junction.star")
FieldHarness = Module("harness.star")
Probe = Module("probe.star")
Cable = Module("@pf/generics/Cable.star")

cab = CabinetModule(name = "CAB-1")
jb = JunctionBox(name = "JB-1")
probe = Probe(name = "TT-101", tag = "TT-101")
FieldHarness(name = "W-FIELD-1", cab = cab.x10, jb = jb.x1, length = mm(18000))
Cable(name = "W101", ITF = Rtd2Wire, A = probe.rtd, B = jb.rtd, length = mm(2500))
Skid(name = "STAND-1", frame = Part(kind = "frame"))
