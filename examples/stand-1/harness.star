"""Field harness between the cabinet and the junction box.

The cabinet end is a male connector, so the harness can be unplugged without
disturbing the cabinet wiring. The junction-box end is flying leads: every core
is crimped into a ferrule and lands on its own terminal. Continuity belongs to
the cable cores and those crimps; the connector only mates its face to its back.
"""
ITF = config("ITF", Interface)
length = config("length", mm, default = mm(18000))
cab = io("cab", ITF)
jb = io("jb", ITF)
Connector = Module("@pf/generics/Connector.star")
Cable = Module("@pf/generics/Cable.star")
Leads = Module("leads.star")
A = ITF("A")
B = ITF("B")
Connector(name = "X1", ITF = ITF, face = cab, back = A, gender = "male")
Cable(name = "W1", ITF = ITF, A = A, B = B, length = length)
Leads(name = "E1", ITF = ITF, a = B, b = jb)
Harness(name = "W-FIELD-1")
