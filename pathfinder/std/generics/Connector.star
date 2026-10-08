"""One mating face and its back connections; identity belongs to the face bundle."""
load("@pf/symbols.star", "connector")
load("@pf/allocation.star", "allocation")

ITF = config("ITF", Interface)
pinout = config("pinout", dict, default = None)
assigned = allocation(ITF.fields, pinout)
face = io("face", ITF)
back = io("back", ITF)
gender = config("gender", str, allowed = ["male", "female"])
# Drawing anchors are not pin numbers. Both drawings bind the same rows:
# logical interface fields on the wrapper, allocated contacts on the component.
fields = sorted(ITF.fields) if pinout == None else ITF.fields
plug = connector(len(ITF.fields), gender)(
    **({"face%d" % (i + 1): "face." + f for i, f in enumerate(fields)} |
       {"back%d" % (i + 1): "back." + f for i, f in enumerate(fields)}))
View(kind = "connector", purpose = gender + " mating connector", lens = "electrical", symbol = plug)

physical = connector(len(ITF.fields), gender)(
    **({"face%d" % (i + 1): "face." + assigned[f] for i, f in enumerate(fields)} |
       {"back%d" % (i + 1): "back." + assigned[f] for i, f in enumerate(fields)}))

connector = Component(
    name = "X",
    pins = {"face." + assigned[f]: face[f] for f in ITF.fields} | {"back." + assigned[f]: back[f] for f in ITF.fields},
    links = [link("face." + assigned[f], "back." + assigned[f], role = "contact", kind = "contact") for f in ITF.fields],
    part = Part(kind = "connector", gender = gender),
    symbol = physical,
)
_connector_face(face, gender, connector, pinout = assigned if pinout != None else {})

# Physical access groups are declared once, independently of which enclosing
# module chooses to expose them. Keep both sides bound to actual port IDs.
endpoint("face", kind = "connector", contacts = {assigned[f]: "X:face." + assigned[f] for f in fields})
endpoint("back", kind = "connector", contacts = {assigned[f]: "X:back." + assigned[f] for f in fields})
