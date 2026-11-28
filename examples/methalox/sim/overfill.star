"""Overfill the methane tank: a fill left open with the vent open.

TK-201 fills through FV-302 and FV-201 while VV-202 vents it, and nobody
stops the fill. A full tank spills through its vent nozzle: the level holds
just under the top, the vent line carries liquid, and the tank pressure
rises to where the fill and the vent path share the supply pressure.
"""

def sequence():
    tank = truth("TK-201")
    wait(s(2))
    mark("fill, vent open, nobody stops it")
    set("VV-202", True)
    set("FV-302", True)
    set("FV-201", True)
    until(above(tank.level, 0.95), timeout = s(150))

    mark("full: the vent spills")
    hold(below(tank.level, 1), s(60), "the level stays under the top")
    expect(above("PT-201", bar(1)), "the liquid in the vent line backs the pressure up")

    mark("shut the vent of the full tank")
    set("VV-202", False)
    hold(below(tank.level, 1), s(20), "the ullage left stops the fill")

def make_safe():
    set("FV-201", False)
    set("FV-302", False)
    set("VV-202", True)

experiment(
    plant = "../plant.star",
    electrical = OFF,
    record = SIGNALS,
    sequence = sequence,
    always = make_safe,
)
