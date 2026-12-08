"""How DATA-LINK is built: one Belden 9842, its screen landed at end A
only, on the earth stud."""
load("@hardware/cables.star", "Belden9842")

Belden9842("W1", length = mm(2500),
    a1 = a.p1, b1 = b.p1, a2 = a.p2, b2 = b.p2,
    a3 = a.p3, b3 = b.p4, a4 = a.p4, b4 = b.p3,
    aS = earth.PE)

Harness(name = "DATA-LINK")
