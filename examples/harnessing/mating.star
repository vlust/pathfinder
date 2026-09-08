"""Two housings stated to mate, and what the checks can conclude about them.

Cavity 1 is crimped with a wire the contact accepts and whose insulation
diameter is on record: that check passes. Cavity 2 has a wire of the right
family but the wrong size. Cavity 3's wire is an accepted size, but nobody has
recorded its insulation diameter, so the contact cannot be cleared. Cavity 4's
contact was never specified at all.

X3 and X4 are the same family with the same contact count and opposite
genders, in different keys. They do not mate, and the check says so rather
than counting contacts and agreeing.

Nothing here fails the build. An incomplete design stays explorable; it simply
cannot report itself validated while these questions are open.
"""
load("@hardware/connectors.star", "DemoPlug", "DemoReceptacle", "DemoPlugKeyB")
load("@hardware/cables.star", "ThinWire", "ThickWire", "UnmeasuredWire")

Mated = interface(c1 = Net, c2 = Net, c3 = Net, c4 = Net)
M = Mated("M")
plug = DemoPlug("X1", pins = {
    "face.1": M.c1,
    "face.2": M.c2,
    "face.3": M.c3,
    "face.4": M.c4,
})
socket = DemoReceptacle("X2", pins = {
    "face.1": M.c1,
    "face.2": M.c2,
    "face.3": M.c3,
    "face.4": M.c4,
})
_connector_face(M, "male", plug)
_connector_face(M, "female", socket)

ThinWire("W1", length = mm(400), pins = {"A.1": plug["back.1"]})
ThickWire("W2", length = mm(400), pins = {"A.1": plug["back.2"]})
UnmeasuredWire("W3", length = mm(400), pins = {"A.1": plug["back.3"]})
# A second pair of the same family in different keys. They have the same
# contact count and opposite genders, and they still do not mate.
Wrong = Mated("W")
keyed = DemoPlugKeyB("X3", pins = {
    "face.1": Wrong.c1,
    "face.2": Wrong.c2,
    "face.3": Wrong.c3,
    "face.4": Wrong.c4,
})
other = DemoReceptacle("X4", pins = {
    "face.1": Wrong.c1,
    "face.2": Wrong.c2,
    "face.3": Wrong.c3,
    "face.4": Wrong.c4,
})
_connector_face(Wrong, "male", keyed)
_connector_face(Wrong, "female", other)

Harness(name = "MATED-PAIR")
View(lens = "electrical")
