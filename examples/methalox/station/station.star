"""Station: the control cabinet, the fuelling skid, and the field harness
between them. Industrial throughout: HEAVYCON on the cabinet's wall, M12
on the skid. A system of its own: the cabinet and the skid are its bodies,
and the field harness runs between them.
"""
load("@hardware/interfaces.star", "Loop420")
load("//lib/interfaces.star", "Ac230", "Fill", "Umbilical")

Cabinet = Module("cabinet.star")
Skid = Module("skid.star")
FieldHarness = Module("field-harness.star")

mains = io(Ac230)
umbilical = io(Umbilical)
fill = io(Fill)

Presentation(kind = "station")

# The skid's two loops on the wall connector, and at the junction box.
wall = Loop420("PT-301.wall")
wall2 = Loop420("PT-302.wall")
jb = Loop420("PT-301.jb")
jb2 = Loop420("PT-302.jb")

Cabinet(name = "CAB-1", mains = mains, field = wall, field2 = wall2, umbilical = umbilical)
FieldHarness(name = "W-FLD-1", field = wall, field2 = wall2, jb = jb, jb2 = jb2)
Skid(name = "SKID-1", field = jb, field2 = jb2, fill = fill)

System(name = "STATION")
