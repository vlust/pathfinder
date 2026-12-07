"""One PT100 input, two-wire: a MAX31865 measures the element's resistance
against a reference and the microcontroller reads it over SPI.

    U1 BIAS, REFIN+ ──── R1 400 Ω ──── REFIN−, ISENSOR
    U1 FORCE+, RTDIN+ ── rtd + ··· PT100 ··· rtd − ── RTDIN−, FORCE−
                         └──────────── C3 ────────────┘

U1 drives the element from its bias through R1, the reference, and
converts the ratio of the two resistances: 400 Ω, four times a PT100's
100 Ω at 0 °C, as the datasheet says. The probes are two-wire, so the
harness's two leads are in series with the element and read as
temperature, about 1 °C per 0.4 Ω: the firmware subtracts the leads'
resistance, measured once. C3 across the inputs filters them. U1's RTD
pins are protected to ±45 V, more than the bus, so a lead shorted to it
in the harness harms nothing.

The SPI bus is shared: each input has its own select and its own ready line,
and SDO is high impedance while select is high.
"""
load("@pf/board.star", "Capacitor", "Resistor", "CHIP_0603", "CHIP_0805", "X7R")
load("@hardware/interfaces.star", "Rtd2Wire")
load("@hardware/maxim.star", "MAX31865")

rtd = io(Rtd2Wire)
logic = io(Net)
ground = io(Net)
sclk = io(Net)
mosi = io(Net)
miso = io(Net)
select = io(Net)
ready = io(Net)

Channel(rtd, doc = "reads a two-wire PT100 over SPI, select and ready its own")

# --- Nets ----------------------------------------------------------------------------
refin_p = Net("REFIN+")
refin_n = Net("REFIN-")

# --- Converter ------------------------------------------------------------------------
u1 = MAX31865("U1", vdd = logic, dvdd = logic, gnd1 = ground, gnd2 = ground, dgnd = ground,
    bias = refin_p, refin_p = refin_p, refin_n = refin_n, isensor = refin_n,
    force_p = rtd.p, rtdin_p = rtd.p, rtdin_n = rtd.n, force_n = rtd.n, force2 = ground,
    sclk = sclk, sdi = mosi, sdo = miso, cs_n = select, drdy_n = ready, nc = NotConnected(),
    purpose = "PT100 to digital")
r1 = Resistor("R1", value = ohm(400), tolerance = percent(0.1), package = CHIP_0805, p1 = refin_p, p2 = refin_n,
    purpose = "reference, four times R0")
c1 = Capacitor("C1", value = nF(100), package = CHIP_0603, voltage = V(16), dielectric = X7R, p1 = logic, p2 = ground,
    purpose = "VDD bypass")
c2 = Capacitor("C2", value = nF(100), package = CHIP_0603, voltage = V(16), dielectric = X7R, p1 = logic, p2 = ground,
    purpose = "DVDD bypass")
c3 = Capacitor("C3", value = nF(100), package = CHIP_0805, voltage = V(50), dielectric = X7R, p1 = rtd.p, p2 = rtd.n,
    purpose = "input filter for a 100 Ω RTD")

Function("RTD converter", u1, r1, c1, c2, c3,
    doc = """U1 measures the PT100 against R1 and answers on the shared SPI
    bus.""")
