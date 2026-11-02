"""Field harness between the cabinet and the junction box.

The cabinet end is a male connector, so the harness can be unplugged without
disturbing the cabinet wiring. The junction-box end is flying leads: every core
is crimped into a ferrule and lands on its own terminal. Continuity belongs to
the cable cores; the connector only mates its face to its back, and a ferrule
is how an end is finished, not a connection.
"""
ITF = config("ITF", Interface)
pinout = config("pinout", dict)
core_map = config("core_map", dict)
length = config("length", mm, default = mm(18000))
cab = io("cab", ITF)
jb = io("jb", ITF)
load("@pf/generics.star", "Connector", "Cable")
load("@pf/terminations.star", "Ferrule", "terminate")
load("@hardware/ferrules.star", "FERRULE_05")
A = ITF("A")
X1 = Connector(name = "X1", ITF = ITF, face = cab, back = A, gender = "male", pinout = pinout)
# The cores are allocated, so their colours are stated here rather than left to
# the module default: this harness is built to the DIN 47100 core order.
Cable(name = "W1", ITF = ITF, A = A, B = jb, length = length, core_map = core_map,
    core_colours = {
        "1": "WH", "2": "BN", "3": "GN", "4": "YE",
        "5": "GY", "6": "PK", "7": "BU", "8": "RD",
    })
# The cores' junction-box ends are the leads, each crimped into a ferrule
# here, where the harness is built.
terminate(Ferrule(FERRULE_05, on = jb))
Harness(name = "W-FIELD-1")
