"""How the cabinet is built: reached at its connector's face."""
load("@hardware/cables.star", "ThinWire")

def wired():
    if role == "plug":
        # The wire goes into cavity 1, and the housing crimps its own
        # contact onto it.
        ThinWire("WIRE", x.back1, length = mm(400))

wired()
bind(face, x)
Cabinet(name = "END")
