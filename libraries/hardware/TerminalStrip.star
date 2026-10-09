"""Terminal strip: one spring terminal per circuit, plus unused spares.

A terminal joins two separate connections into one node. The wire arriving on
side a and the wire leaving on side b keep their own identity and their own
names; the terminal gives them the same potential.
"""
load("@hardware/electrical.star", "SpringTerminal")
load("@pf/allocation.star", "allocation")
ITF = config("ITF", Interface)
positions = config("positions", dict)
assigned = allocation(ITF.fields, positions)
n = config("n", int, default = len(ITF.fields))
available = [str(i + 1) for i in range(n)]
_capacity = None if all([p in available for p in assigned.values()]) else fail("terminal position outside strip capacity")
a = io("a", ITF)
b = io("b", ITF)
Presentation(kind = "terminal strip", lens = "electrical")

used = {assigned[f]: SpringTerminal(assigned[f], a = a[f], b = b[f]) for f in ITF.fields}
spares = {p: SpringTerminal(p, purpose = "Spare") for p in available if p not in used}
terminals = used | spares

# Each side is reached at every terminal of the strip, spares included, so a
# drawing of the strip shows the free positions next to the used ones.
expose(a, kind = "terminals", at = {p: terminals[p].a for p in available})
expose(b, kind = "terminals", at = {p: terminals[p].b for p in available})
