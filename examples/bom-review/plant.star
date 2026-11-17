"""Scoped materials: nested assemblies, shared domains, partial lengths and changes.

A small skid: a frame, one cabinet holding a dual-domain valve, a flow
sensor, a bolt and `count` connectors, and a harness in that cabinet with two
cuts of one wire stock and a sleeve. NO-PART is a component nobody gave a
part number to.

Only instances with a part are counted, once each; a twelve-core cable is one
length, not twelve. Each row is filed under the nearest enclosing assembly.
A group with an unmeasured member has no total, only its known subtotal: one
cut of W-1 is measured and the other is not. An assembly with a part of its
own is counted as that part and its contents still count as theirs.

Compare `count = 3` or `count = 1` against the default, or change
`CAB-1/W-1.spec`: the same cuts then move to another row, and nothing is
renamed in place.
"""
load("@hardware/mechanical.star", "Frame")
count = config("count", int, default = 2, allowed = [1, 2, 3, 4])
Panel = Module("cabinet.star")
Panel(name = "CAB-1", count = count)
Frame("FRAME")
Component("NO-PART", ports = {})
System(name = "BOM-REVIEW")
