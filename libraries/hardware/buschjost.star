"""Busch Jost cryogenic solenoid valves, as their product pages state them.

The A91-0804 Cryo series is a force-controlled seat valve for liquefied
gases, LN2 and LCO2, and with option F, free of oil and grease, liquid
oxygen. Its solenoid sits on a long spindle, away from the cold. The page
names no methane service.
"""
load("@pf/components.star", "ComponentType", "Pins")
load("@pf/specs.star", "Landing")
load("@hardware/interfaces.star", "DigitalOut24V")
load("@pf/symbols.star", "SolenoidValve", "Coil")
load("@pf/sim.star", "A", "Behaviour", "Drive", "Model", "from_medium", "ohm")

_A9128 = "https://www.buschjostventile.de/en/products/A-91-0804-CRYO/details/A9128-0804-4242-F"

# The solenoid .242 has a terminal box with an M16 x 1.5 gland. Its data
# sheet, "Solenoid coil .242" on the page, gives the gland a cable of 5 to 10
# mm and allows only fine-stranded connection cables; neither it nor the page
# states the terminals' markings or what they take, so a conductor that
# lands there says how it is finished, or a finding says nothing does.
_COIL = "https://www.buschjostventile.de/api/attachments/b2ed092a-8741-4cdb-8063-1b17e9a9f61c.pdf"
_BOX = Landing(source = _COIL + "; the terminal box's connection data is not stated")

"""A9128 0804 4242 F: cryogenic seat valve, G2, PN40, 0 to 16 bar, -196 to
80 °C medium, normally closed, oil and grease free (option F, for LOX), DC
solenoid 46 W in a terminal box M16 x 1.5 for 5 to 10 mm cable, IP65."""
A9128_0804_4242_F = ComponentType("buschjost.A9128_0804_4242_F",
    pins = {"t1": "1", "t2": "2", "coil": Pins(DigitalOut24V, out = "1", ret = "2",
        doc = "the DC solenoid, in its terminal box")},
    ports = ["a", "b"],
    symbol = {"fluidic": SolenoidValve, "electrical": Coil},
    landing = {"1": _BOX, "2": _BOX},
    part = Part(kind = "cryogenic-solenoid-valve", manufacturer = "Busch Jost", mpn = "A9128-0804-4242-F",
        connection = "G2", pressure_rating = "PN40", system_pressure = "0 to 16 bar",
        medium = "-196 to 80 °C", coil = "DC, 46 W, 100 % ED", protection = "IP65",
        option = "F: normally closed, free of oil and grease, dry", datasheet = _A9128),
    datasheet = _A9128,
    model = Model(
        fluidic = Behaviour("PF.Fluid.SolenoidValve", ports = {"a": "a", "b": "b"},
            # Assumed: the page states no flow coefficient for the G2 body.
            params = {"Kv": 6, "rho": from_medium("rho")},
            inputs = ["drive"], show = {"position": "pos", "flow": "m"}),
        electrical = Behaviour("PF.Electrical.Coil", ports = {"p": "1", "n": "2"},
            # The resistance is the page's 46 W at 24 V; the thresholds are
            # assumed, as the page states none.
            params = {"R": ohm(12.5), "pull_in": A(1.2), "drop_out": A(0.3)},
            outputs = ["drive"]),
        circuits = {"coil": Drive("drive")}),
    doc = """Cryogenic solenoid seat valve, normally closed, 46 W DC solenoid in a terminal box.

    At 24 V the solenoid draws 1.9 A. The page states no terminal markings;
    1 and 2 are the coil's two connections as this type names them.
    """)
