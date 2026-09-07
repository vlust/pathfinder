"""Terminal strip: one spring terminal per circuit, plus unused spares.

A terminal joins two separate connections into one node. The wire arriving on
side a and the wire leaving on side b keep their own identity and their own
names; the terminal gives them the same potential.
"""
load("//lib/interfaces.star", "terminal")
load("@pf/symbols.star", "Terminal")
ITF = config("ITF", Interface)
n = config("n", int, default = 0)
a = io("a", ITF)
b = io("b", ITF)
View(kind = "terminal strip", lens = "electrical")

[terminal(f, a[f], b[f]) for f in ITF.fields]
[Component("spare%d" % (i + 1), pins = ["a", "b"], part = Part(kind = "spare-terminal"),
    symbol = Terminal) for i in range(n - len(ITF.fields))]
