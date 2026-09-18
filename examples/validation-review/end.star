"""One cabinet's connector; its mate belongs to the other cabinet."""
load("interfaces.star", "Mated")
load("@hardware/connectors.star", "demo_housing")
load("@hardware/cables.star", "ThinWire")
face = io("face", Mated)
role = config("role", str)
wrong_key = config("wrong_key", bool, default = False)
Housing = demo_housing(role, key = "B" if wrong_key else "A")
x = Housing("X", face1 = face.c1, face2 = face.c2, face3 = face.c3, face4 = face.c4)
_connector_face(face, "male" if role == "plug" else "female", x)
def wire():
    if role == "plug":
        ThinWire("WIRE", length = mm(400), a = x.back1)
wire()
Component("UNRELATED")
Cabinet(name = "END")
