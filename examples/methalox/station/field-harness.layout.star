"""How W-FLD-1 is built: one four-core cable from the plug's back, its far
ends leads that land on JB-1's blocks."""
load("@pf/harness.star", "Section")
load("@hardware/phoenix.star", "SAC_4P_186_075")

w1 = SAC_4P_186_075("W1", a1 = x1.back1, a2 = x1.back2, a3 = x1.back3, a4 = x1.back4)

# --- Where it runs: one section, from the plug to its leads at JB-1 -------
Section(x1, w1.b, mm(12000))

bind(field, x1.face)
bind(jb, w1)
bind(jb2, w1)
Harness(name = "W-FLD-1")
