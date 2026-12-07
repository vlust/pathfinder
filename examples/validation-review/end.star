"""One cabinet's connector; its mate belongs to the other cabinet. The
plug's wire, and what the outside reaches, are end.layout.star."""
load("interfaces.star", "Mated")
load("@hardware/connectors.star", "demo_housing")
face = io(Mated)
role = config("role", str)
wrong_key = config("wrong_key", bool, default = False)
Housing = demo_housing(role, key = "B" if wrong_key else "A")
x = Housing("X", face1 = face.c1, face2 = face.c2, face3 = face.c3, face4 = face.c4)
Component("UNRELATED")
