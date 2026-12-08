"""Field harness W-FLD-1: from the cabinet's wall connector X10 to the
skid's junction box JB-1.

A HEAVYCON sleeve housing with a male screw insert at the cabinet; one
four-core cable to JB-1, where its conductors end as leads on the junction
box's blocks. The cable is Phoenix's 4 x 0.75 mm² PUR cable by the meter:
the HEAVYCON screw insert takes 0.5 to 2.5 mm², so not the 0.34 mm² cable
of the skid's cordsets. The cable and its route are field-harness.layout.star.
"""
load("@hardware/heavycon.star", "Heavycon", "HC_STA_B10_HLFD", "HC_B10_I_UT_M")
load("@hardware/interfaces.star", "Loop420")

field = io(Loop420)
field2 = io(Loop420)
# The loops at JB-1, where the cable's leads land.
jb = io(Loop420)
jb2 = io(Loop420)

Presentation(kind = "field harness", lens = ELECTRICAL)

# --- Cabinet end ------------------------------------------------------------------------
x1 = Heavycon("X1", housing = HC_STA_B10_HLFD, insert = HC_B10_I_UT_M,
    face1 = field.p, face2 = field.n, face3 = field2.p, face4 = field2.n,
    back1 = jb.p, back2 = jb.n, back3 = jb2.p, back4 = jb2.n,
    back5 = NotConnected(), back6 = NotConnected(), back7 = NotConnected(), back8 = NotConnected(),
    back9 = NotConnected(), back10 = NotConnected(), backPE = NotConnected(), purpose = "to CAB-1 X10")
