"""A sourced four-position plug with an explicitly authored circuit allocation."""
load("@hardware/phoenix.star", "MSTB4", "IC4")
load("@pf/allocation.star", "allocation")
ITF = config("ITF", Interface)
pinout = config("pinout", dict)
gender = config("gender", str, allowed = ["male", "female"])
face = io("face", ITF)
back = io("back", ITF)
assigned = allocation(ITF.fields, pinout)
_valid = None if sorted(assigned.values()) == ["1", "2", "3", "4"] else fail("Phoenix4 needs positions 1..4")
Housing = IC4 if gender == "male" else MSTB4
x = Housing("X", pins = {"face." + assigned[f]: face[f] for f in ITF.fields} |
                       {"back." + assigned[f]: back[f] for f in ITF.fields})
_connector_face(face, gender, x)
endpoint("face", kind = "connector", contacts = {assigned[f]: "X:face." + assigned[f] for f in ITF.fields})
endpoint("back", kind = "connector", contacts = {assigned[f]: "X:back." + assigned[f] for f in ITF.fields})
View(lens = "electrical")
