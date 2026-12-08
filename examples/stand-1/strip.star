"""Terminal strip: eight spring terminals, one per circuit of the field.

A terminal joins two separate connections into one node. The wire arriving on
side a and the wire leaving on side b keep their own identity and their own
names; the terminal gives them the same node. The cabinet fits it as X1 and
the junction box as X2, both in the same order; how it stands on a rail is
strip.layout.star.
"""
load("//lib/interfaces.star", "Field")
load("@hardware/electrical.star", "SpringTerminal")

a = io(Field)
b = io(Field)
Presentation(kind = "terminal strip", lens = ELECTRICAL)

t1 = SpringTerminal("1", a = a.loop_p, b = b.loop_p)
t2 = SpringTerminal("2", a = a.loop_n, b = b.loop_n)
t3 = SpringTerminal("3", a = a.fill_out, b = b.fill_out)
t4 = SpringTerminal("4", a = a.fill_ret, b = b.fill_ret)
t5 = SpringTerminal("5", a = a.vent_out, b = b.vent_out)
t6 = SpringTerminal("6", a = a.vent_ret, b = b.vent_ret)
t7 = SpringTerminal("7", a = a.rtd1_p, b = b.rtd1_p)
t8 = SpringTerminal("8", a = a.rtd1_n, b = b.rtd1_n)
