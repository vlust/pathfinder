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
load("@pf/power.star", "Power", "Consumer")
load("@pf/components.star", "ComponentType", "Signal")
load("@pf/symbols.star", "LoopSource", "Transmitter")
load("@hardware/interfaces.star", "Loop420")
load("@hardware/d38999.star", "A_9_35", "CLASS_Y", "EYELET_PINS", "HERMETIC", "KEY_N", "device_face")
load("@hardware/m12.star", "m12_face", "m12_symbol")
load("@pf/generics.star", "SENSOR")

_DATASHEET = "https://www.instrumart.com/assets/druck-unik5000f-oxygen-pressure-sensor-datasheet.pdf"
_FACE_L = device_face(HERMETIC, A_9_35, EYELET_PINS, KEY_N, cls = CLASS_Y)

"""UNIK5000F PTX, connector L, electronics 2: a 4 to 20 mA two-wire
transmitter with a D38999/25YA35XN receptacle."""
UNIK5000F_PTX_L = ComponentType("druck.UNIK5000F-PTX-L-2", parent = SENSOR,
    pins = _FACE_L["pins"] | {"loop": Signal(Loop420, p = "face.1", n = "face.2",
        doc = "the 4 to 20 mA loop: pin 1 +ve supply, pin 2 -ve supply")},
    ports = ["process"],
    mating = _FACE_L["mating"], representations = _FACE_L["representations"],
    symbol = {"fluidic": Transmitter, "electrical": LoopSource},
    part = Part(manufacturer = "Druck", series = "UNIK5000F", measures = "pressure",
        variant = "PTX", connector = _FACE_L["connector"], electronics = "4 to 20 mA 2-wire",
        datasheet = _DATASHEET),
    datasheet = _DATASHEET,
    doc = """Pressure transmitter, 4 to 20 mA two-wire, supply 7 to 32 V, with a D38999 receptacle.

    Pins 3 to 6 of the receptacle are unused. The datasheet's widest
    compensated range is -40 to +80 °C; it states no cryogenic rating.
    """)

_FACE_G = m12_face("A", 4, "male", "receptacle")

"""UNIK5000F PTX, connector G, electronics 2: a 4 to 20 mA two-wire
transmitter with an M12 x 1 4-pin male connector."""
UNIK5000F_PTX_G = ComponentType("druck.UNIK5000F-PTX-G-2", parent = SENSOR,
    # Top of the normal signal range, excluding fault signalling.
    aspects = Power(Consumer("face.1", "face.3", mA(20), typical = True)),
    pins = _FACE_G["pins"] | {"loop": Signal(Loop420, p = "face.1", n = "face.3",
        doc = "the 4 to 20 mA loop: pin 1 +ve supply, pin 3 -ve supply")},
    ports = ["process"],
    mating = _FACE_G["mating"], representations = _FACE_G["representations"],
    # The electrical side is its M12: what the loop is, its pins say.
    symbol = {"fluidic": Transmitter, "electrical": m12_symbol([_FACE_G], wired = False, side = "right")},
    part = Part(manufacturer = "Druck", series = "UNIK5000F", measures = "pressure",
        variant = "PTX", connector = "M12 x 1 4-pin male", electronics = "4 to 20 mA 2-wire",
        datasheet = _DATASHEET),
    datasheet = _DATASHEET,
    doc = """Pressure transmitter, 4 to 20 mA two-wire, supply 7 to 32 V, with an M12 connector.

    Pin 2 is unused and pin 4 is the case. The mating connector is not
    supplied.
    """)
