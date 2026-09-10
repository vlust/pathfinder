"""Scoped materials: nested assemblies, shared domains, partial lengths and changes."""
load("@hardware/mechanical.star", "Frame")
count = config("count", int, default = 2, allowed = [1, 2, 3, 4])
Panel = Module("cabinet.star")
Panel(name = "CAB-1", count = count)
Frame("FRAME")
Component("NO-PART", pins = {})
Skid(name = "BOM-REVIEW")
