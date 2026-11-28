"""WIKA pressure transmitters, as their data sheets state them.

Why this one: the machine's pressures (pump, and each boom cylinder's load)
need 0 to 250 bar gauge in mineral oil, 4-20 mA two-wire. The Druck
UNIK5000 the station uses offers 250 bar only as sealed gauge, and its
D38999 connector (option L) only on the oxygen-service UNIK5000F, which is
filled for oxygen and not specified for hydraulic oil. The WIKA A-10 is the
mainstream industrial transmitter for it, with an M12 connector.

Read 28 Nov 2026 from data sheet PE 81.60, 02/2026.
"""
load("@pf/components.star", "ComponentType", "Pin", "Pins")
load("@pf/sim.star", "Behaviour", "Measure", "Model")
load("@pf/symbols.star", "LoopSource", "Transmitter")
load("@hardware/interfaces.star", "Loop420")
load("@hardware/m12.star", "m12_face")

_A10 = "https://www.wika.com/media/Data-sheets/Pressure/Pressure-sensors/ds_pe8160_en_co.pdf"
_FACE = m12_face("A", 4, "male", "receptacle")

# What a model needs, PE 81.60: range 0 to 250 bar gauge (the instance's
# order); 4-20 mA two-wire; supply 8 to 30 V DC; load at most (U - 8 V) /
# 0.02 A; signal current at most 25 mA; settling time < 1 ms; non-linearity
# <= ±0.5 % of span BFSL; overpressure 2 times. Not stated: a full ordering
# code (the sheet lists the configurator's fields only).
"""A-10, 0 to 250 bar gauge, 4-20 mA two-wire, G 1/4 A, M12 4-pin."""
A10_250BAR = ComponentType("wika.A-10-250bar",
    pins = {
        "p": Pin("face.1", doc = "1: U+, supply 8 to 30 V DC"),
        "n": Pin("face.3", doc = "3: U-, the loop's return"),
        "unused2": Pin("face.2", optional = True, doc = "2: not used with a two-wire output"),
        "unused4": Pin("face.4", optional = True, doc = "4: S+ with a three-wire output; not used with two"),
        "loop": Pins(Loop420, p = "face.1", n = "face.3", doc = "the 4 to 20 mA loop: 1 U+, 3 U-"),
    },
    ports = ["process"],
    # Its G 1/4 A process thread is screwed into a gauge port: joined by mounting.
    construction = ["process"],
    # Gauge, 0 to 250 bar over 4 to 20 mA; settling under 1 ms, which the
    # class's sensing volume (5 ms) is slower than: its default, assumed.
    model = Model(
        fluidic = Behaviour("PF.Fluid.PressureTransmitter", ports = {"process": "process"},
            outputs = ["pv"], show = {"pressure": "process.p"}),
        electrical = Behaviour("PF.Electrical.LoopTransmitter", ports = {"p": "face.1", "n": "face.3"},
            params = {"lo": bar(0), "hi": bar(250)}, inputs = ["pv"]),
        circuits = {"loop": Measure("pv", lo = bar(0), hi = bar(250))}),
    mating = _FACE["mating"],
    symbol = {"fluidic": Transmitter, "electrical": LoopSource(**{"1": "face.1", "2": "face.3"})},
    part = Part(kind = "pressure-transmitter", manufacturer = "WIKA", series = "A-10", range = "0 to 250 bar gauge",
        output = "4-20 mA 2-wire", connector = "M12 x 1, 4-pin", process = "G 1/4 A, DIN EN ISO 1179-2",
        ordered = "the configurator's fields; the data sheet gives no full ordering code", datasheet = _A10),
    datasheet = _A10,
    doc = """Pressure transmitter, 0 to 250 bar gauge, 4-20 mA two-wire, M12 4-pin, IP67.

    Supply 8 to 30 V DC on 1, the loop back on 3; the load may be at most
    (U - 8 V) / 0.02 A, 800 Ohm at 24 V. Settling time under 1 ms;
    non-linearity at most ±0.5 % of span; it takes twice its range.
    """)
