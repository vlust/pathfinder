"""Crimped lead ends: one ferrule per core, ready to land on a terminal.

A ferrule terminates a single core so it can be clamped under a screw or
spring. Like a terminal it joins two connections at one potential, but it
belongs to the harness rather than to the enclosure the harness lands in.
"""
load("@hardware/electrical.star", "CrimpFerrule")
load("@pf/allocation.star", "allocation")
ITF = config("ITF", Interface)
core_map = config("core_map", dict)
assigned = allocation(ITF.fields, core_map)
gauge = config("gauge", mm2, default = mm2(0.5))
a = io("a", ITF)
b = io("b", ITF)
Presentation(kind = "lead ends", purpose = "%d crimped cores" % len(ITF.fields), lens = "electrical", draw = "box")

ferrules = {f: CrimpFerrule(assigned[f], core = a[f], lead = b[f], gauge = gauge) for f in ITF.fields}

expose(b, kind = "leads", at = {assigned[f]: ferrules[f].lead for f in ITF.fields})
