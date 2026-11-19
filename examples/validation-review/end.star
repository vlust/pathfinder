"""One cabinet's connector; its mate belongs to the other cabinet."""
load("interfaces.star", "Mated")
load("@hardware/connectors.star", "demo_housing")
load("@hardware/cables.star", "ThinWire")
face = io(Mated)
role = config("role", str)
wrong_key = config("wrong_key", bool, default = False)
Housing = demo_housing(role, key = "B" if wrong_key else "A")
def wired():
    if role == "plug":
        # The wire goes into cavity 1, and the housing crimps its own
        # contact onto it.
        return {"back1": ThinWire("WIRE", length = mm(400))}
    return {}
x = Housing("X", face1 = face.c1, face2 = face.c2, face3 = face.c3, face4 = face.c4, **wired())
Component("UNRELATED")
Cabinet(name = "END")
