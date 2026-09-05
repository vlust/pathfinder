"""Field harness W-FIELD-1: CAB-1.X10 <-> JB-1.X1, 12 contacts.

A module whose leaves are connectors and cables and whose io is the two
faces it presents (pathfinder.md §3). It has its own boundary, so it can be
built, labelled and continuity-tested in isolation: see
generated/tests/W-FIELD-1.md, which is derived from nothing but this file.
"""

load("//lib/interfaces.star", "Han12", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@pf/quantities.star", "mm")
load("@pf/assembly.star", "Harness")

Cable     = Module("//lib/Cable.star")
Connector = Module("@pf/generics/Connector.star")
Splice    = Module("@pf/generics/Splice.star")

cab    = io("cab", Han12)                             # mates CAB-1.X10 (female), so this end is male
jb     = io("jb", Han12)                              # mates JB-1.X1 (male), so this end is female
length = geometry("length", mm, default = mm(18000))   # estimate; geometry/STAND-1.star has the routed value

X1 = Connector(name = "X1", ITF = Han12, face = cab, gender = "male",
               part = Part(mpn = "09140123001", manufacturer = "Harting"), backshell = "09000005090")
X2 = Connector(name = "X2", ITF = Han12, face = jb, gender = "female",
               part = Part(mpn = "09140123101", manufacturer = "Harting"), backshell = "09000005090")

def pair(conn, a, b, ITF):
    return ITF(**dict(zip(ITF.fields, [conn.back["c%d" % a], conn.back["c%d" % b]])))

# Core assignment: four cables in one loom. Each is a Cable over the
# interface it carries, so each is checked against what lands on it.
# Gauge and shield come from each interface's cable spec; nothing is repeated here.
w1 = Cable(name = "W1", ITF = Rtd2Wire,      A = pair(X1, 1, 2, Rtd2Wire),      B = pair(X2, 1, 2, Rtd2Wire),      length = length)
w2 = Cable(name = "W2", ITF = Loop420,       A = pair(X1, 3, 4, Loop420),       B = pair(X2, 3, 4, Loop420),       length = length)
w3 = Cable(name = "W3", ITF = DigitalOut24V, A = pair(X1, 5, 6, DigitalOut24V), B = pair(X2, 5, 6, DigitalOut24V), length = length)
w4 = Cable(name = "W4", ITF = DigitalOut24V, A = pair(X1, 7, 8, DigitalOut24V), B = pair(X2, 7, 8, DigitalOut24V), length = length)
# c9..c12 are spare and intentionally not wired; the tester expects them open.

# Shields land on the cabinet-side backshell only, via one splice.
Splice(name = "SP1", nets = [w1.shd.a, w2.shd.a, X1.shell])

# The assembly declaration (pathfinder.md §3): this module is built as one
# unit. It is what makes the file a harness drawing rather than a sheet,
# gives the BOM a level to roll up to, and names the formboard CAD owns.
Harness(
    name      = "W-FIELD-1",
    loom      = [w1, w2, w3, w4],
    sleeve    = "braided-PET",
    label_at  = [mm(200), length - mm(200)],
    formboard = "./formboard/",          # layout is CAD's; geometry comes back as an overlay
)
