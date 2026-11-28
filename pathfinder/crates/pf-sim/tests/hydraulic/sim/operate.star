"""The fixture arm end to end: it holds its start pose, the drive spins the
pump and pressure builds, a spool command moves the boom and its sensors
follow, and a clogged filter reports. Fluidics and mechanics always; the
electrical depth is the run's."""

def operate():
    # The first frames carry the signals of the tick before.
    wait(s(0.1))
    expect(within("ZT-3", deg(29.8), deg(30.2)), "the boom starts at its drawn 30 degrees")
    wait(s(1))
    expect(within("ZT-3", deg(29.8), deg(30.2)), "and holds there with the pump off")
    expect(within("ZT-1", mm(166), mm(170)), "ZT-1 reads the stroke the geometry gives")
    expect(equal("U1.ready", True), "the drive is ready")
    set("U1.run", True)
    set("U1.reference", 1)
    # The pressure line is shut in: the pressure is up long before the
    # motor is, on its 2 s ramp.
    until(above("PT-1", bar(150)), timeout = s(6))
    until(above(truth("M-1").n, rpm(1400)), timeout = s(4))
    wait(s(0.5))
    expect(within("PT-1", bar(155), bar(180)), "the relief holds the pressure at its setting")
    set("YV-1", 0.5)
    wait(s(1.5))
    expect(above("ZT-1", mm(190)), "half a spool command extends the boom cylinder")
    expect(above("ZT-3", deg(31)), "and the boom rises with it")
    set("YV-1", 0)
    set(world("F-1").fouling, 1)
    wait(s(1))
    expect(equal("F-1", True), "a blocked filter element trips its clogging switch")

def make_safe():
    set("YV-1", 0)
    set("U1.run", False)

experiment(plant = "../plant.star", electrical = OFF, sequence = operate, always = make_safe)
