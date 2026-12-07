"""Two coil outputs: a dual high-side switch puts the bus on a valve's or a
contactor's coil, limits its current and clamps it when it turns off.

    supply ── U1 VS ─┬─ OUT1 ── out1 ··· coil ··· return to ground
                     └─ OUT2 ── out2 ··· coil ··· return to ground
    enable1, enable2 ── EN1, EN2        ILIM1 ── R1, ILIM2 ── R2: 1.4 A each
    diagnose, select ── DIA_EN, SEL     SNS ── R3 ── sense, to an ADC

U1 is made for 24 V industrial outputs: its supply takes 60 V, so a bus
clamped by a 36 V TVS is inside its rating. R1 and R2 set each channel's
current limit, ICL = 20.5 A·kΩ / 14.7 kΩ, 1.4 A: twice the contactor's
0.74 A from a 29.4 V bus, and under the 3 A fuse with two channels shorted.
A shorted output limits and retries on its own (LATCH low), and the rest
of the board keeps its supply. U1's own clamp takes the coil's energy at
turn-off, so a valve closes fast; it is rated 200 mJ in one pulse, and no
coil here switches often.

With diagnose high, SNS gives the load current of the channel select
names, 0.83 mA per ampere into R3, 0.46 V per ampere at the ADC, and
3.3 mA to 5.5 mA on a fault, 1.9 V to 3.1 V: inside the ADC's 3.3 V.
FLT says the same as SNS here and is not used.
"""
load("@pf/board.star", "Capacitor", "Resistor", "CHIP_0603", "CHIP_0805", "X7R")
load("@hardware/interfaces.star", "DigitalOut24V")
load("@hardware/ti.star", "TPS272C45B")

supply = io(Net)
ground = io(Net)
enable1 = io(Net)
enable2 = io(Net)
diagnose = io(Net)
select = io(Net)
sense = io(Net)
out1 = io(Net)
out2 = io(Net, optional = True)

# Each output switches the bus; its coil returns to the board's ground.
Channel(DigitalOut24V(out = out1, ret = ground), name = "out1", doc = "output 1, 1.4 A at most")
Channel(DigitalOut24V(out = out2, ret = ground), name = "out2", doc = "output 2, 1.4 A at most")

# --- Nets ----------------------------------------------------------------------------
ilim1 = Net("ILIM1")
ilim2 = Net("ILIM2")

# --- Switch -----------------------------------------------------------------------------
u1 = TPS272C45B("U1", vs = supply, gnd = ground, out1 = out1, out2 = out2,
    en1 = enable1, en2 = enable2, dia_en = diagnose, sel = select, sns = sense,
    ilim1 = ilim1, ilim2 = ilim2, ilimd = ground, latch = ground, flt_n = ground,
    nc1 = NotConnected(), nc2 = NotConnected(), purpose = "dual high-side coil switch")
r1 = Resistor("R1", value = kohm(14.7), tolerance = percent(1), package = CHIP_0603, p1 = ilim1, p2 = ground,
    purpose = "channel 1 current limit, 1.4 A")
r2 = Resistor("R2", value = kohm(14.7), tolerance = percent(1), package = CHIP_0603, p1 = ilim2, p2 = ground,
    purpose = "channel 2 current limit, 1.4 A")
r3 = Resistor("R3", value = ohm(560), tolerance = percent(1), package = CHIP_0603, p1 = sense, p2 = ground,
    purpose = "turns the sense current into a voltage")
c1 = Capacitor("C1", value = nF(100), package = CHIP_0805, voltage = V(100), dielectric = X7R, p1 = supply, p2 = ground,
    purpose = "VS bypass")

Function("Coil switch", u1, r1, r2, r3, c1,
    doc = """U1 switches the bus onto two coils, each limited to 1.4 A by R1
    and R2; R3 reads its sense output.""")
