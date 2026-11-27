"""The LOX fill again, with every conductor its copper.

With the electrical domain simulated as wired, TT-101's 2-wire RTD is
measured through the vehicle harness: the input reads the element and its
two leads, so the reading is high by the leads' resistance. Only this depth
shows it; with the electrical domain off the reading is the element's.
The start button and the lamp go through the cabinet's wiring as well.
"""

def fill():
    wait(s(2))
    mark("fill TK-101, vent open")
    set("VV-102", True)
    set("FV-301", True)
    set("FV-101", True)
    until(above(truth("TK-101").level, 0.6), timeout = s(90))
    set("FV-101", False)
    set("FV-301", False)
    wait(s(5))

    # The RTD sits in the cold liquid's well; two leads of harness copper
    # are in series with it.
    lead_error = signal("TT-101") - truth("TT-101").T
    expect(within(lead_error, K(0.2), K(3)), "TT-101 reads high by its leads")
    hold(within(lead_error, K(0.2), K(3)), s(10), "and keeps reading high while the tank sits")

    mark("start button and lamp, through the cabinet")
    expect(equal("S1", False), "S1 reads released")
    set(world("S1").closed, True)
    set("H1", True)
    wait(s(0.5))
    expect(equal("S1", True), "the cabinet reads S1 pressed")
    expect(equal(truth("H1").on, True), "the lamp is lit")

def make_safe():
    set("FV-101", False)
    set("FV-301", False)
    set("VV-102", True)
    set("H1", False)
    set(world("S1").closed, False)

experiment(
    plant = "../plant.star",
    electrical = RESISTIVE,
    sequence = fill,
    always = make_safe,
)
