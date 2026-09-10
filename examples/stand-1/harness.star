"""Field harness between the cabinet and the junction box.

The cabinet end is a male connector, so the harness can be unplugged without
disturbing the cabinet wiring. The junction-box end is flying leads: every core
is crimped into a ferrule and lands on its own terminal. Continuity belongs to
the cable cores and those crimps; the connector only mates its face to its back.
"""
ITF = config("ITF", Interface)
pinout = config("pinout", dict)
core_map = config("core_map", dict)
length = config("length", mm, default = mm(18000))
cab = io("cab", ITF)
jb = io("jb", ITF)
Connector = Module("@pf/generics/Connector.star")
Cable = Module("@pf/generics/Cable.star")
Leads = Module("@hardware/LeadEnds.star")
A = ITF("A")
B = ITF("B")
Connector(name = "X1", ITF = ITF, face = cab, back = A, gender = "male", pinout = pinout)
# The cores are allocated, so their colours are stated here rather than left to
# the module default: this harness is built to the DIN 47100 core order.
Cable(name = "W1", ITF = ITF, A = A, B = B, length = length, core_map = core_map,
    core_colours = {
        "1": "WH", "2": "BN", "3": "GN", "4": "YE",
        "5": "GY", "6": "PK", "7": "BU", "8": "RD",
    })
Leads(name = "E1", ITF = ITF, a = B, b = jb, core_map = core_map)
Harness(name = "W-FIELD-1")
expose("cab", at = "X1.face")
expose("jb", at = "E1.b")
