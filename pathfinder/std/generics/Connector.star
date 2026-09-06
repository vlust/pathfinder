"""One mating face and its back connections; identity belongs to the face bundle."""
ITF = config("ITF", Interface)
face = io("face", ITF)
back = io("back", ITF)
gender = config("gender", str, allowed = ["male", "female"])
View(kind = "connector", purpose = gender + " mating connector", lens = "electrical")

connector = Component(
    name = "X",
    pins = {"face." + f: face[f] for f in ITF.fields} | {"back." + f: back[f] for f in ITF.fields},
    segments = [segment(face[f], back[f], kind = "contact") for f in ITF.fields],
    part = Part(kind = "connector", gender = gender),
)
_connector_face(face, gender, connector)
