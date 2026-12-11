"""Batteries and contactors for a 24 V nominal, 28 V charged bus, as the
pages linked from each type state them.
"""
load("@pf/components.star", "ComponentType", "Pin", "Signal")
load("@pf/specs.star", "Landing")
load("@pf/symbols.star", "Battery", "Contactor")
load("@hardware/interfaces.star", "DigitalOut24V")
load("@pf/generics.star", "BATTERY", "CONTACTOR")
load("@pf/ratings.star", "DC")

# Source: an EnerSys datasheet copy for the ODYSSEY PC925 (ODS-AGM28L),
# https://skanbatt.no/files/public/214738d9-3f9f-4620-a6d5-74b53e9c19aa/592314678cf310fe5f1ff2930deae06cf9bdc949/PC925%20datablad.pdf
# 12 V, 28 Ah at the 20 hour rate, AGM; M6 terminals, internally threaded
# brass; 168.6 x 179.0 x 148.1 mm. The sheet states no lug for the terminal.
_PC925 = "https://skanbatt.no/files/public/214738d9-3f9f-4620-a6d5-74b53e9c19aa/592314678cf310fe5f1ff2930deae06cf9bdc949/PC925%20datablad.pdf"
_M6 = Landing(source = _PC925 + "; an M6 terminal, no lug stated")

"""ODYSSEY PC925: 12 V, 28 Ah AGM battery with M6 terminals."""
PC925 = ComponentType("enersys.PC925", parent = BATTERY,
    pins = {"p": "+", "n": "-"},
    landing = {"+": _M6, "-": _M6},
    symbol = Battery(p = "+", n = "-"),
    part = Part(manufacturer = "EnerSys", mpn = "PC925", designation = "ODYSSEY PC925",
        chemistry = "AGM", voltage = "12 V", capacity = "28 Ah (20 h)", terminals = "M6",
        width = mm(168.6), height = mm(148.1), depth = mm(179.0), datasheet = _PC925),
    datasheet = _PC925,
    doc = """A 12 V, 28 Ah absorbed glass mat battery; two in series make a 24 V pack.

    Its two terminals are separate nodes: a battery is a source, and what it
    holds is no net.
    """)

# Source: a distributor's copy of TE's KILOVAC LEV200 sheet,
# https://media.e-sonic.com/productfiles/mf-kil/kil-lev200a4ana-11635201.pdf
# with its coil table: 12, 24 or 48 V DC coils; the 24 V coil 40 ohm, picking
# up at 19.2 V DC at most. LEV200A4ANA is the 12 V coil; the 24 V coil is
# TE part 7-1618387-1 as a distributor lists it. Main terminals are studs;
# the sheet copy read states no stud size and no coil terminal markings.
_LEV200 = "https://media.e-sonic.com/productfiles/mf-kil/kil-lev200a4ana-11635201.pdf"
_STUD = Landing(source = _LEV200 + "; a main stud, no lug stated")
_COIL = Landing(source = _LEV200 + "; the coil's connection is not stated")

"""KILOVAC LEV200 contactor, 24 V DC coil (7-1618387-1), 500 A, one normally
open main contact."""
LEV200_24V = ComponentType("te.LEV200_24V", parent = CONTACTOR,
    pins = {"main1": Pin("1", doc = "main contact, normally open, 500 A, stud"),
            "main2": Pin("2", doc = "main contact, normally open, 500 A, stud"),
            "x1": Pin("X1", doc = "coil, 24 V DC, 40 ohm"), "x2": Pin("X2", doc = "coil, 24 V DC, 40 ohm"),
            "coil": Signal(DigitalOut24V, out = "X1", ret = "X2", doc = "the 24 V DC coil")},
    landing = {"1": _STUD, "2": _STUD, "X1": _COIL, "X2": _COIL},
    symbol = Contactor(a = "1", b = "2", x1 = "X1", x2 = "X2"),
    part = Part(manufacturer = "TE Connectivity", mpn = "7-1618387-1",
        designation = "KILOVAC LEV200, 24 V DC coil", contacts = "1 NO", rated_current = A(500), coil = [DC(voltage = V(24), resistance = ohm(40))],
        datasheet = _LEV200),
    datasheet = _LEV200,
    doc = """High voltage contactor, one normally open main contact, 500 A, 24 V DC coil.

    Its main contact joins nothing in the design: whether it is closed is a
    state. The sheet read states no stud size and no coil terminal markings;
    1, 2 and X1, X2 are this type's names for them.
    """)
