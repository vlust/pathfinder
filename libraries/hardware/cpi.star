"""Control Products Inc. TS1000 aerospace RTD probes, as the TS1000 spec
sheet (a draft, January 2026) states them.

The sheet states a PT100 class B or PT1000 class A element, -40 to 150 °C,
IP67, a stainless steel housing, and a "MIL D38999 recommended" connector
that "mates with MIL-DTL-38999 Series III connector, matching shell size
and insert arrangement". It states no shell size, no arrangement and no pin
assignment, and calls the connector customizable. The type here is ordered
so: a D38999 shell 9, 9-35 receptacle with pins, keyed A so that no
pressure transmitter's plug fits it, the element on pins 1 and 2. That
order is this library's, not the sheet's, and says so in its part.
"""
load("@pf/components.star", "ComponentType", "Pins")
load("@pf/symbols.star", "Rtd", "Well")
load("@hardware/interfaces.star", "Rtd2Wire")
load("@pf/sim.star", "Behaviour", "Model", "Pt100")
load("@hardware/d38999.star", "A_9_35", "CLASS_F", "KEY_A", "PINS", "WALL_MOUNT", "device_face")

_SHEET = "https://www.cpi-nj.com/wp-content/uploads/2026/01/TS1000-spec-sheet-draft.pdf"
_FACE = device_face(WALL_MOUNT, A_9_35, PINS, KEY_A, cls = CLASS_F)

"""TS1000 PT100 class B, ordered with a D38999 9-35 receptacle keyed A,
the element on pins 1 and 2."""
TS1000_PT100 = ComponentType("cpi.TS1000-PT100B",
    pins = _FACE["pins"] | {"rtd": Pins(Rtd2Wire, p = "face.1", n = "face.2",
        doc = "the PT100 element, two-wire, on the pins this library orders")},
    ports = ["well"],
    mating = _FACE["mating"], representations = _FACE["representations"],
    symbol = {"electrical": Rtd, "fluidic": Well},
    part = Part(kind = "rtd-probe", manufacturer = "Control Products Inc.", series = "TS1000",
        element = "PT100 class B", connector = _FACE["connector"],
        ordered = "connector, arrangement and pinout chosen by this library; the sheet states none",
        datasheet = _SHEET),
    datasheet = _SHEET,
    model = Model(
        fluidic = Behaviour("PF.Fluid.Pt100Probe", ports = {"well": "well"},
            outputs = ["T"], show = {"temperature": "T"}),
        electrical = Behaviour("PF.Electrical.Pt100", ports = {"p": "face.1", "n": "face.2"},
            inputs = ["T"]),
        circuits = {"rtd": Pt100("T")}),
    doc = """Aerospace RTD probe, PT100 class B, -40 to 150 °C, IP67, stainless steel.

    The sheet states a D38999 connector and nothing of its shell,
    arrangement or pins; this type is the order this library makes. The
    sheet states no rating below -40 °C.
    """)
