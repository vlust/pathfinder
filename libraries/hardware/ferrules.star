"""Generic insulated wire-end ferrules to DIN 46228-4, and twin ferrules, as
termination types.

These are specifications, not products: a ferrule's size is its conductor
cross-section, and its length is the one a clamp's strip length asks for.
Colours are left out on purpose: the DIN and the French colour codes give
the same size different colours, and a colour belongs to the product chosen
later. A twin ferrule takes two conductors of one size into one sleeve.

A layout sheet states one on the port an end lands on, `FERRULE_05(x2.p1)`:
as a conductor's end it finishes that end, and alone it finishes whatever a
crate derives there. A terminal type names them in its forms,
`Form(FERRULES, stranding = "fine", ...)`, and a conductor that names a port
alone gets the one of its size.
"""
load("@pf/terminations.star", "Ferrule", "TwinFerrule")

def _ferrule(size):
    return Ferrule(size = mm2(size), length = mm(8), standard = "DIN 46228-4", insulated = True)

def _twin(size):
    return TwinFerrule(size = mm2(size), length = mm(8), standard = "DIN 46228-4", insulated = True)

FERRULE_025 = _ferrule(0.25)
FERRULE_034 = _ferrule(0.34)
FERRULE_05 = _ferrule(0.5)
FERRULE_075 = _ferrule(0.75)
FERRULE_1 = _ferrule(1)
FERRULE_15 = _ferrule(1.5)
FERRULE_25 = _ferrule(2.5)
TWIN_FERRULE_05 = _twin(0.5)
TWIN_FERRULE_075 = _twin(0.75)
TWIN_FERRULE_1 = _twin(1)

"""Every ferrule size, smallest first: what a terminal's ferrule form names."""
FERRULES = [FERRULE_025, FERRULE_034, FERRULE_05, FERRULE_075, FERRULE_1, FERRULE_15, FERRULE_25]

"""Every twin ferrule size, smallest first."""
TWIN_FERRULES = [TWIN_FERRULE_05, TWIN_FERRULE_075, TWIN_FERRULE_1]
