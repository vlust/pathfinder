"""How BAT-1 is built: its ten conductors.

Coloured by what they carry, as the vehicle's harnesses are: the positive
red, the return blue, the contactor's switched coil feed orange; the link
between the two batteries, which is neither, white."""
load("@hardware/milspec.star", "M22759_16_16_2", "M22759_16_16_6", "M22759_16_16_9", "M22759_16_20_2",
    "M22759_16_20_3", "M22759_16_20_6")

M22759_16_16_2("W1", bt1.p, k1.main1, length = mm(250))
M22759_16_16_2("W2", k1.main2, s1.p1, length = mm(150))
M22759_16_16_9("W3", bt1.n, bt2.p, length = mm(200))
M22759_16_16_6("W4", bt2.n, s2.p1, length = mm(300))
M22759_16_20_2("W5", s1.p2, j1.backD, length = mm(200))
M22759_16_16_2("W6", s1.p3, j1.backL, length = mm(200))
M22759_16_20_6("W7", s2.p2, j1.backE, length = mm(200))
M22759_16_16_6("W8", s2.p3, j1.backM, length = mm(200))
M22759_16_20_3("W9", k1.x1, j1.backA, length = mm(250))
M22759_16_20_6("W10", k1.x2, j1.backB, length = mm(250))

# The harness plugs into the wall receptacle.
bind(battery, j1.face)
