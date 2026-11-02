"""Generic insulated wire-end ferrules to DIN 46228-4, and twin ferrules.

These are specifications, not products: a ferrule's size is its conductor
cross-section, and its length is the one a clamp's strip length asks for.
Colours are left out on purpose: the DIN and the French colour codes give
the same size different colours, and a colour belongs to the product chosen
later. A twin ferrule takes two conductors of one size into one sleeve.

`FERRULES` is the catalogue a wiring policy chooses from: each entry says
which form it serves and for which conductor size.
"""
load("@pf/assembly.star", "Part")

def _ferrule(size, length, twin = False):
    return Part(kind = "twin-ferrule" if twin else "ferrule",
        standard = "DIN 46228-4", insulated = True,
        gauge = {"value": size, "unit": "mm2"}, length = {"value": length, "unit": "mm"},
        spec = ("2 x %s mm2" if twin else "%s mm2") % size)

FERRULE_025 = _ferrule(0.25, 8)
FERRULE_034 = _ferrule(0.34, 8)
FERRULE_05 = _ferrule(0.5, 8)
FERRULE_075 = _ferrule(0.75, 8)
FERRULE_1 = _ferrule(1, 8)
FERRULE_15 = _ferrule(1.5, 8)
FERRULE_25 = _ferrule(2.5, 8)
TWIN_FERRULE_05 = _ferrule(0.5, 8, twin = True)
TWIN_FERRULE_075 = _ferrule(0.75, 8, twin = True)
TWIN_FERRULE_1 = _ferrule(1, 8, twin = True)

def _entry(form, part):
    return {"form": form, "gauge": part["gauge"], "part": part}

FERRULES = [_entry("ferrule", p) for p in [FERRULE_025, FERRULE_034, FERRULE_05, FERRULE_075,
                                          FERRULE_1, FERRULE_15, FERRULE_25]] + [
    _entry("twin-ferrule", p) for p in [TWIN_FERRULE_05, TWIN_FERRULE_075, TWIN_FERRULE_1]]
