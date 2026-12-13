"""Busch Jost cryogenic solenoid valves, as their product pages state them.

The A91-0804 Cryo series is a force-controlled seat valve for liquefied
gases, LN2 and LCO2, and with option F, free of oil and grease, liquid
oxygen. Its solenoid sits on a long spindle, away from the cold. The page
names no methane service.
"""
load("@pf/power.star", "Power", "Consumer")
load("@pf/components.star", "ComponentType", "Signal")
load("@pf/specs.star", "Landing")
load("@hardware/interfaces.star", "DigitalOut24V")
load("@pf/symbols.star", "SolenoidValve", "Coil")
load("@pf/generics.star", "SOLENOID_VALVE")
load("@pf/ratings.star", "DC")

_A9128 = "https://www.buschjostventile.de/en/products/A-91-0804-CRYO/details/A9128-0804-4242-F"

# The solenoid .242 has a terminal box with an M16 x 1.5 gland. Its data
# sheet, "Solenoid coil .242" on the page, gives the gland a cable of 5 to 10
# mm and allows only fine-stranded connection cables; neither it nor the page
# states the terminals' markings or what they take, so a conductor that
# lands there says how it is finished, or a finding says nothing does.
_COIL = "https://www.buschjostventile.de/api/attachments/b2ed092a-8741-4cdb-8063-1b17e9a9f61c.pdf"
_BOX = Landing(source = _COIL + "; the terminal box's connection data is not stated")

# The selected DC coil is operated at 24 V in this model.
_COIL_RATING = DC(power = W(46), voltage = V(24), duty = "100 % ED")

"""A9128 0804 4242 F: cryogenic seat valve, G2, PN40, 0 to 16 bar, -196 to
80 °C medium, normally closed, oil and grease free (option F, for LOX), DC
solenoid 46 W in a terminal box M16 x 1.5 for 5 to 10 mm cable, IP65."""
A9128_0804_4242_F = ComponentType("buschjost.A9128_0804_4242_F", parent = SOLENOID_VALVE,
    # Nominal draw at 24 V, not a bound on coil current.
    aspects = Power(Consumer("1", "2", _COIL_RATING)),
    pins = {"t1": "1", "t2": "2", "coil": Signal(DigitalOut24V, out = "1", ret = "2",
        doc = "the DC solenoid, in its terminal box")},
    ports = ["a", "b"],
    symbol = {"fluidic": SolenoidValve, "electrical": Coil},
    landing = {"1": _BOX, "2": _BOX},
    part = Part(manufacturer = "Busch Jost", mpn = "A9128-0804-4242-F",
        connection = "G2", pressure_rating = "PN40", system_pressure = "0 to 16 bar",
        medium = "-196 to 80 °C", coil = [_COIL_RATING], protection = "IP65",
        option = "F: normally closed, free of oil and grease, dry", datasheet = _A9128),
    datasheet = _A9128,
    doc = """Cryogenic solenoid seat valve, normally closed, 46 W DC solenoid in a terminal box.

    At 24 V the solenoid draws 1.9 A. The page states no terminal markings;
    1 and 2 are the coil's two connections as this type names them.
    """)
