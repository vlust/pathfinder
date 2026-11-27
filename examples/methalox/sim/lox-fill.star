"""Fill the LOX tank, fluidics only.

Chill-in and fill TK-101 from the skid through FV-301 and FV-101 with its
vent VV-102 open, to 60 %; stop the fill and shut the vent, and watch the
boil-off raise the pressure; then vent it down. Every expectation along the
way is on what an operator reads, but for the level, which no sensor here
reports and the model knows.
"""

# The tank starts with a little liquid left from the last fill.
LEFT_OVER = kg(2)
TARGET = 0.6

# A tag, "PT-101", is the signal as an operator has it: commanded through its
# set, read through its actual, in its own unit (the transmitters read gauge
# bar). truth("TK-101") is what the model computes, which no sensor need
# report: its variables are its attributes, in SI (pressures absolute Pa).

def settle():
    """Let the loops come up and check the plant starts where it should."""
    wait(s(2))
    expect(below(truth("TK-101").level, 0.05), "the tank starts nearly empty")
    expect(within("PT-101", bar(-0.1), bar(0.3)), "the tank starts near ambient")
    expect(below("PT-301", bar(0.1)), "the skid line is shut off from the supply")

def fill():
    settle()

    mark("chill-in and fill, vent open")
    set("VV-102", True)
    set("FV-301", True)
    set("FV-101", True)
    wait(s(1))
    expect(equal("FV-101", True), "FV-101 reads back open")
    expect(above("PT-301", bar(3)), "the skid line has supply pressure")
    hold(below("PT-101", bar(1)), s(20), "the open vent holds the tank near ambient")
    # Durations are bus time: the same ticks headless or at any pace.
    until(above(truth("TK-101").level, TARGET), timeout = s(90))

    mark("fill stopped, vent shut: boil-off")
    set("FV-101", False)
    set("FV-301", False)
    wait(s(1))
    set("VV-102", False)
    wait(s(1))
    until(above("PT-101", bar(1.5)), timeout = s(120))
    expect(above(truth("TK-101").level, TARGET - 0.02), "the level holds with everything shut")
    expect(within(truth("TK-101").T, K(90), K(105)), "the liquid stays near its boiling point")

    mark("vent down")
    set("VV-102", True)
    until(below("PT-101", bar(0.3)), timeout = s(30))
    hold(below("PT-101", bar(0.5)), s(20), "the vent keeps the tank down")

def make_safe():
    """Whatever happened: fill path shut, vent open."""
    for valve in ["FV-101", "FV-301"]:
        set(valve, False)
    set("VV-102", True)

# What the run is. Everything above is checked against the compiled plant
# before anything starts: a wrong tag, variable or unit is an error at its line.
experiment(
    plant = "../plant.star",
    electrical = OFF,
    start = {truth("TK-101").m_liq: LEFT_OVER},
    dt = s(0.02),
    pace = 1,  # attended: real time; --headless runs as fast as it steps
    record = ALL,
    sequence = fill,
    always = make_safe,
)
