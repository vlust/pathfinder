"""Connectorized field harness between the tank skid and the junction box.

Both ends are male connectors on a single cable, so the harness can be
unplugged and replaced without disturbing the cabinet wiring. Continuity
belongs to the cable cores; the connectors only mate faces to backs.
"""
ITF = config("ITF", Interface)
length = config("length", mm, default = mm(18000))
cab = io("cab", ITF)
jb = io("jb", ITF)
Connector = Module("@pf/generics/Connector.star")
Cable = Module("@pf/generics/Cable.star")
A = ITF("A")
B = ITF("B")
Connector(name = "X1", ITF = ITF, face = cab, back = A, gender = "male")
Connector(name = "X2", ITF = ITF, face = jb, back = B, gender = "male")
Cable(name = "W1", ITF = ITF, A = A, B = B, length = length)
Harness(name = "W-FIELD-1")
