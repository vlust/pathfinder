"""One mating face and its back connections; identity belongs to the face bundle."""
load("@pf/symbols.star", "connector")

ITF = config("ITF", Interface)
face = io("face", ITF)
back = io("back", ITF)
gender = config("gender", str, allowed = ["male", "female"])
# One drawing serves any interface of this size; its numbered anchors are
# bound to the real contacts here.
plug = connector(len(ITF.fields), gender)(
    **({"face%d" % (i + 1): "face." + f for i, f in enumerate(sorted(ITF.fields))} |
       {"back%d" % (i + 1): "back." + f for i, f in enumerate(sorted(ITF.fields))}))
View(kind = "connector", purpose = gender + " mating connector", lens = "electrical", symbol = plug)

connector = Component(
    name = "X",
    pins = {"face." + f: face[f] for f in ITF.fields} | {"back." + f: back[f] for f in ITF.fields},
    segments = [segment(face[f], back[f], kind = "contact") for f in ITF.fields],
    part = Part(kind = "connector", gender = gender),
    symbol = plug,
)
_connector_face(face, gender, connector)
