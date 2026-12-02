"""Druck (Baker Hughes) UNIK5000F pressure transmitters, as the UNIK5000F
datasheet states them.

The 4 to 20 mA two-wire transmitter (PTX, electronics option 2) is held in
its two connector options the examples use. With option L the transmitter
brings a D38999/25YA35XN receptacle, shell 9, 6 pins: pin 1 is +ve supply
and pin 2 -ve supply, pins 3 to 6 are unused. With option G it brings an
M12 x 1 4-pin male connector: pin 1 +ve supply, pin 3 -ve supply, pin 4
case. The mating connector is not supplied.

What the datasheet does not state, and so is not here: any rating below
-40 °C (its widest compensated range is -40 to +80 °C), and oxygen service
for the wetted parts. A model number needs the pressure range, which the
examples do not choose; the part records the options that are chosen.
"""
load("@pf/components.star", "ComponentType", "Pins")
load("@pf/symbols.star", "LoopSource", "Transmitter")
load("@hardware/interfaces.star", "Loop420")
load("@hardware/d38999.star", "A_9_35", "CLASS_Y", "EYELET_PINS", "HERMETIC", "KEY_N", "device_face")
load("@hardware/m12.star", "m12_face", "m12_symbol")
load("@pf/sim.star", "Behaviour", "Measure", "Model")

# What a simulation puts in a transmitter's place. The examples choose no
# pressure range, so 0 to 16 bar gauge is assumed: the range is the model
# number's, and the datasheet offers it among others.
_LO = bar(0)
_HI = bar(16)
def _model(p, n):
    return Model(
        fluidic = Behaviour("PF.Fluid.PressureTransmitter", ports = {"process": "process"},
            outputs = ["pv"], show = {"pressure": "process.p"}),
        electrical = Behaviour("PF.Electrical.LoopTransmitter", ports = {"p": p, "n": n},
            # The datasheet's supply is 7 to 32 V; below that the loop current falls.
            params = {"lo": _LO, "hi": _HI, "v_min": 7}, inputs = ["pv"]),
        circuits = {"loop": Measure("pv", lo = _LO, hi = _HI)})

_DATASHEET = "https://www.instrumart.com/assets/druck-unik5000f-oxygen-pressure-sensor-datasheet.pdf"
_FACE_L = device_face(HERMETIC, A_9_35, EYELET_PINS, KEY_N, cls = CLASS_Y)

"""UNIK5000F PTX, connector L, electronics 2: a 4 to 20 mA two-wire
transmitter with a D38999/25YA35XN receptacle."""
UNIK5000F_PTX_L = ComponentType("druck.UNIK5000F-PTX-L-2",
    pins = _FACE_L["pins"] | {"loop": Pins(Loop420, p = "face.1", n = "face.2",
        doc = "the 4 to 20 mA loop: pin 1 +ve supply, pin 2 -ve supply")},
    ports = ["process"],
    mating = _FACE_L["mating"], representations = _FACE_L["representations"],
    symbol = {"fluidic": Transmitter, "electrical": LoopSource},
    part = Part(kind = "pressure-transmitter", manufacturer = "Druck", series = "UNIK5000F",
        variant = "PTX", connector = _FACE_L["connector"], electronics = "4 to 20 mA 2-wire",
        datasheet = _DATASHEET),
    datasheet = _DATASHEET,
    model = _model("face.1", "face.2"),
    doc = """Pressure transmitter, 4 to 20 mA two-wire, supply 7 to 32 V, with a D38999 receptacle.

    Pins 3 to 6 of the receptacle are unused. The datasheet's widest
    compensated range is -40 to +80 °C; it states no cryogenic rating.
    """)

_FACE_G = m12_face("A", 4, "male", "receptacle")

"""UNIK5000F PTX, connector G, electronics 2: a 4 to 20 mA two-wire
transmitter with an M12 x 1 4-pin male connector."""
UNIK5000F_PTX_G = ComponentType("druck.UNIK5000F-PTX-G-2",
    pins = _FACE_G["pins"] | {"loop": Pins(Loop420, p = "face.1", n = "face.3",
        doc = "the 4 to 20 mA loop: pin 1 +ve supply, pin 3 -ve supply")},
    ports = ["process"],
    mating = _FACE_G["mating"], representations = _FACE_G["representations"],
    # The electrical side is its M12: what the loop is, its pins say.
    symbol = {"fluidic": Transmitter, "electrical": m12_symbol([_FACE_G], wired = False, side = "right")},
    part = Part(kind = "pressure-transmitter", manufacturer = "Druck", series = "UNIK5000F",
        variant = "PTX", connector = "M12 x 1 4-pin male", electronics = "4 to 20 mA 2-wire",
        datasheet = _DATASHEET),
    datasheet = _DATASHEET,
    model = _model("face.1", "face.3"),
    doc = """Pressure transmitter, 4 to 20 mA two-wire, supply 7 to 32 V, with an M12 connector.

    Pin 2 is unused and pin 4 is the case. The mating connector is not
    supplied.
    """)
