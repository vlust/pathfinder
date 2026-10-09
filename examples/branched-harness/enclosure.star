"""A small enclosure reached through one connector on its wall.

The connector is where the box is reached from outside; the strip inside is
where its circuits land. Declaring the access says where, not that anything
mates with it: whether a plug fits this face is a statement nobody made here.
"""
ITF = config("ITF", Interface)
pinout = config("pinout", dict)
tag = config("tag", str)
link = io("link", ITF)
load("@pf/generics.star", "Connector")
Strip = Module("@hardware/TerminalStrip.star")
inside = ITF("inside")
X1 = Connector(name = "X1", ITF = ITF, face = link, back = inside, gender = "female", pinout = pinout)
Strip(name = "X2", ITF = ITF, a = inside, b = ITF("field"), positions = pinout)
Cabinet(name = tag)
expose("link", at = X1.face, kind = "connector")
