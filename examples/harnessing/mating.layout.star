"""How MATED-PAIR is built: a wire in each of X1's first three cavities.
Each wire's other end is not drawn here: it is a free end."""
load("@hardware/cables.star", "ThickWire", "ThinWire", "UnmeasuredWire")

ThinWire("W1", plug.back1, length = mm(400))
ThickWire("W2", plug.back2, length = mm(400))
UnmeasuredWire("W3", plug.back3, length = mm(400))

Harness(name = "MATED-PAIR")
