"""Field harness between the cabinet and the junction box.

The cabinet end is a male connector, so the harness can be unplugged without
disturbing the cabinet wiring. The junction-box end is flying leads: every
conductor is crimped into a ferrule and lands on its own terminal. Each
circuit mates on the connector's face and leaves its back for the junction
box; the cable that carries it, and its leads, are harness.layout.star.
"""
ITF = config("ITF", Interface)
pinout = config("pinout", dict)
conductor_map = config("conductor_map", dict)
length = config("length", mm, default = mm(18000))
cab = io(ITF)
jb = io(ITF)
load("@pf/generics.star", "Connector")

X1 = Connector(name = "X1", ITF = ITF, face = cab, back = jb, gender = "male", pins = pinout)
