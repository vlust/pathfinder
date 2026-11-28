"""Turck sensors, as their data sheets state them.

Why this one: the arm's first joint needs its angle as 4-20 mA. An
inductive angle sensor reads a positioning element on the shaft without
touching it, has no bearing of its own to align with the pivot's, and is
sealed IP68/IP69K, which suits a pin joint outdoors better than an
encoder with a coupling or an inclinometer that also reads the base's tilt.
Turck's RI360 publishes its full data sheet.

Read 28 Nov 2026. The analog version in the brief, RI360P0-QR24M0-ELIU5X2-
H1181, is on no Turck page; the one Turck publishes is -H1151, ID 1590908,
typed here.
"""
load("@pf/components.star", "Attribute", "ComponentType", "Mount", "Pin", "Pins")
load("@pf/sim.star", "Behaviour", "Measure", "Model", "attribute")
load("@pf/symbols.star", "AngleSensor", "LoopSource3")
load("@hardware/interfaces.star", "Sensor420")
load("@hardware/m12.star", "m12_face")

_RI360 = "https://www.turck.us/datasheet/_us/edb_1590908_eng_us.pdf"
_FACE = m12_face("A", 5, "male", "receptacle")

# What a model needs, the data sheet: measuring range 0 to 360°, taught down
# to 45, 60, 90, 180 or 270° or between two taught positions, clockwise by
# default; 16 bit; linearity <= 0.05 % f.s.; repeatability <= 0.01 % f.s.;
# sample rate 5000 Hz; current output 4 to 20 mA into at most 0.4 kOhm; 24 mA
# when the positioning element is out of range. Not stated: a response time
# beyond the sample rate, the linearity of a taught range.
"""RI360P0-QR24M0-ELIU5X2-H1151: inductive angle sensor, 0 to 360°, 4-20 mA
and 0-10 V, M12 5-pin."""
RI360P0_QR24M0_ELIU5X2_H1151 = ComponentType("turck.RI360P0-QR24M0-ELIU5X2-H1151",
    pins = {
        "supply": Pin("face.1", doc = "1 (BN): + supply, 15 to 30 V DC, under 50 mA"),
        "current": Pin("face.2", doc = "2 (WH): current output, 4 to 20 mA, load at most 0.4 kOhm"),
        "zero": Pin("face.3", doc = "3 (BU): - (GND)"),
        "voltage": Pin("face.4", optional = True, doc = "4 (BK): voltage output, 0 to 10 V, load at least 4.7 kOhm"),
        "teach": Pin("face.5", optional = True,
            doc = "5 (GY): external teach; 'to avoid unintended teaching, keep pin 5 potential-free'"),
        "sensor": Pins(Sensor420, supply = "face.1", zero = "face.3", signal = "face.2",
            doc = "supplied on 1 and 3, its 4-20 mA sourced on 2 and returned through 3"),
    },
    mounts = {"housing": Mount("housing", doc = "the sensor's body, on the joint's fixed side"),
              "shaft": Mount("shaft", doc = "the positioning element, on the side that turns")},
    attributes = {"taught_zero": Attribute(deg, default = deg(0),
        doc = "the joint's angle, shaft from housing, at which it reads 0: where it was taught")},
    # 0 to 360° over 4 to 20 mA, its factory range. Its own draw is under
    # 50 mA (stated as a bound): 1200 Ohm, 20 mA, assumed.
    model = Model(
        mechanical = Behaviour("PF.Mechanical.AngleSensor", ports = {"a": "housing", "b": "shaft"},
            params = {"offset": attribute("taught_zero")}, outputs = ["angle"], show = {"angle": "angle"}),
        electrical = Behaviour("PF.Electrical.CurrentOutputSensor",
            ports = {"sup": "face.1", "zero": "face.3", "sig": "face.2"},
            params = {"lo": deg(0), "hi": deg(360), "R_own": 1200}, inputs = {"pv": "angle"}),
        circuits = {"sensor": Measure("angle", lo = deg(0), hi = deg(360))}),
    mating = _FACE["mating"],
    symbol = {"electrical": LoopSource3(supply = "face.1", zero = "face.3", signal = "face.2"), "mechanical": AngleSensor},
    part = Part(kind = "angle-sensor", manufacturer = "Turck", mpn = "1590908",
        designation = "RI360P0-QR24M0-ELIU5X2-H1151", principle = "inductive, contactless",
        range = "0 to 360°, teachable", output = "4-20 mA and 0-10 V", connector = "M12 x 1, 5-pin male",
        protection = "IP68, IP69K", positioning_element = "ordered separately, e.g. P1-RI-QR24 (ID 1590921)",
        datasheet = _RI360),
    datasheet = _RI360,
    doc = """Inductive angle sensor, 0 to 360° single turn, 4-20 mA and 0-10 V, M12 5-pin, IP68/IP69K.

    It reads a positioning element on the shaft, ordered separately, from
    1.5 mm, without contact. The range can be taught: 45 to 270° presets or
    two taught end positions. It is a three-wire sensor: supply on 1, 0 V on
    3, the current sourced on 2 (the data sheet's wiring diagram; its text
    does not say "sourcing"). Both outputs are on the connector at once. Out
    of range it reports 24 mA.
    """)
