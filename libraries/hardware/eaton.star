"""Eaton switchgear, as Eaton's product pages state it. Read 28 Nov 2026.

Why this one: a cabinet on a three-phase feed needs a main switch that
isolates it, lockable off, rated for the motor it feeds; the P1-25 is a
mainstream one whose page is public.
"""
load("@pf/components.star", "ComponentType", "Pin")
load("@pf/specs.star", "Form", "Landing", "UNLIMITED")
load("@pf/terminations.star", "Bare")

_P1 = "https://www.eaton.com/ie/en-gb/skuPage.041097.html"

# The page's terminals: M4, 1.6 Nm, "2 x (1.5 - 6) mm², solid or stranded".
_TERMINAL = Landing(gauge = [(mm2(1.5), mm2(6))], conductors = 2, insulation = UNLIMITED,
    forms = [Form(Bare, stranding = "solid"), Form(Bare, stranding = "stranded"),
             Form(Bare, stranding = "solid", conductors = 2), Form(Bare, stranding = "stranded", conductors = 2)],
    source = _P1)

# The page states no terminal markings; 1/2, 3/4 and 5/6 are the IEC
# 60947-1 numbering of a three-pole main circuit.
"""P1-25/EA/SVB, 041097: main switch, three poles, 25 A, red handle, yellow
ring, lockable off, for door-coupled mounting."""
P1_25_EA_SVB = ComponentType("eaton.P1-25_EA_SVB",
    pins = {"L1": Pin("1", doc = "line, pole 1"), "T1": Pin("2", doc = "load, pole 1"),
            "L2": Pin("3", doc = "line, pole 2"), "T2": Pin("4", doc = "load, pole 2"),
            "L3": Pin("5", doc = "line, pole 3"), "T3": Pin("6", doc = "load, pole 3")},
    landing = {p: _TERMINAL for p in ["L1", "T1", "L2", "T2", "L3", "T3"]},
    part = Part(kind = "main-switch", manufacturer = "Eaton", mpn = "041097", designation = "P1-25/EA/SVB",
        poles = 3, rated_current = "25 A", ac23a = "25 A at 400 V", ac3 = "7.5 kW at 400 V",
        protection = "25 A gG/gL", handle = "red, yellow ring, lockable in 0",
        terminals = "1 to 6 by IEC 60947-1; the page states none", width = mm(65), height = mm(65), depth = mm(119),
        datasheet = _P1),
    datasheet = _P1,
    doc = """Main switch, three poles, 25 A, AC-23A 25 A at 400 V, emergency-stop handle lockable in 0.

    It isolates the cabinet from its feed. Its contacts join nothing in the
    design: whether it is on is a state. Fused upstream at 25 A gG at most.
    The page states no terminal markings: 1 to 6 are IEC 60947-1's.
    """)
