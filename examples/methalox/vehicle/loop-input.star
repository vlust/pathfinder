"""One 4 to 20 mA loop input: the flight computer powers a two-wire
pressure transmitter from the bus and reads the current it takes.

    supply ── U1 IN   U1 OUT ── R1 ──┬── U1 ADJ
                                     └── loop + ··· transmitter ··· loop − ──┬── R2 ── ground
                                                                             └── R3 ──┬── reading
                                                                                      ├── C1 ── ground
                                                                                      └── D1 to ground and +3.3 V

U1 and R1 limit the loop. U1 holds its 1.2 V to 1.3 V reference across
R1, so the loop takes 25.5 mA to 27.8 mA at most, above the 20 mA a
transmitter signals and the 21 mA it signals a fault with. Below that U1
is fully on, and U1 and R1 drop about 3 V: with the shunt's 2 V, the
transmitter keeps the 7 V it needs down to a bus of about 13 V. A loop
shorted in the harness takes the limit and no more, and U1 burns the
rest, about 0.7 W from a 29.4 V bus.

R2, the shunt, turns 4 to 20 mA into 0.4 V to 2.0 V; the limit reads 2.6 V
to 2.8 V, still inside the ADC's 3.3 V, so a short reads as one. R3 and C1
filter at 160 Hz. D1 holds the pin within a Schottky drop of the rails
should the loop's return ever meet the bus.
"""
load("@pf/board.star", "Capacitor", "Resistor", "CHIP_0603", "CHIP_0805", "X7R")
load("@hardware/diodes.star", "BAT54S")
load("@hardware/interfaces.star", "Loop420")
load("@hardware/ti.star", "LM317M")

loop = io(Loop420)
supply = io(Net)
reading = io(Net)
logic = io(Net)
ground = io(Net)

Channel(loop, doc = "reads 4 to 20 mA as 0.4 to 2.0 V on reading")

# --- Nets ----------------------------------------------------------------------------
limit = Net("LIMIT")

# --- Current limit --------------------------------------------------------------------
u1 = LM317M("U1", input = supply, output = limit, adjust = loop.p, purpose = "loop current limit")
r1 = Resistor("R1", value = ohm(47), tolerance = percent(1), package = CHIP_0805, p1 = limit, p2 = loop.p,
    purpose = "sets the limit, 1.25 V / 47 Ω")

# --- Measurement ----------------------------------------------------------------------
r2 = Resistor("R2", value = ohm(100), tolerance = percent(0.1), package = CHIP_0805, power = mW(125), p1 = loop.n, p2 = ground,
    purpose = "loop shunt, 10 mV per mA")
r3 = Resistor("R3", value = kohm(1), package = CHIP_0603, p1 = loop.n, p2 = reading, purpose = "filter")
c1 = Capacitor("C1", value = uF(1), package = CHIP_0603, voltage = V(16), dielectric = X7R, p1 = reading, p2 = ground,
    purpose = "filter")
d1 = BAT54S("D1", a1 = ground, k2 = logic, mid = reading, purpose = "clamps the ADC pin to the rails")

Function("Current limit", u1, r1,
    doc = """U1 feeds the loop from the bus and holds the loop under 28 mA
    with R1.""")
Function("Measurement", r2, r3, c1, d1,
    doc = """R2 turns the loop current into a voltage; R3 and C1 filter it
    into the ADC, D1 clamps it.""")
