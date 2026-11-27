"""Fill both propellant tanks, fluidics only, one after the other.

The LOX and the LCH4 sides are the same plant twice over: a skid valve, a
fill valve, a tank with a vent, a transmitter on the tank and one on the
skid line. One function fills a tank and vents it down, and is called once
for each side; the steps it writes carry their own line and the line of
the call they came from.
"""

# Each side, by the tags of what it is made of.
LOX = struct(tank = "TK-101", skid = "FV-301", fill = "FV-101", vent = "VV-102", tank_pt = "PT-101", line_pt = "PT-301")
LCH4 = struct(tank = "TK-201", skid = "FV-302", fill = "FV-201", vent = "VV-202", tank_pt = "PT-201", line_pt = "PT-302")
SIDES = [LOX, LCH4]

def fill(side, to, boil_to):
    """Fill one side's tank to `to` with its vent open, let it boil off to
    `boil_to` with everything shut, and vent it down."""
    level = truth(side.tank).level
    mark("fill " + side.tank)
    set(side.vent, True)
    set(side.skid, True)
    set(side.fill, True)
    wait(s(1))
    expect(above(side.line_pt, bar(3)), side.line_pt + " reads supply pressure")
    hold(below(side.tank_pt, bar(1)), s(10), "the open vent holds " + side.tank + " near ambient")
    until(above(level, to), timeout = s(90))

    mark("shut " + side.tank)
    set(side.fill, False)
    set(side.skid, False)
    wait(s(1))
    set(side.vent, False)
    until(above(side.tank_pt, boil_to), timeout = s(90))
    expect(above(level, to - 0.02), side.tank + " holds its level shut")

    mark("vent " + side.tank)
    set(side.vent, True)
    until(below(side.tank_pt, bar(0.3)), timeout = s(30))

def sequence():
    wait(s(2))
    for side in SIDES:
        expect(below(side.line_pt, bar(0.1)), side.line_pt + " is shut off from the supply")
    fill(LOX, 0.6, bar(1))
    fill(LCH4, 0.5, bar(1))
    # Both tanks hold what they were given while the other was filled.
    expect(above(truth("TK-101").level, 0.55) & above(truth("TK-201").level, 0.45), "both tanks hold")

def make_safe():
    for side in SIDES:
        set(side.fill, False)
        set(side.skid, False)
        set(side.vent, True)

experiment(
    plant = "../plant.star",
    electrical = OFF,
    # The methane tank was topped up before: it starts with some liquid.
    start = {truth("TK-201").m_liq: kg(3)},
    record = SIGNALS,
    sequence = sequence,
    always = make_safe,
)
