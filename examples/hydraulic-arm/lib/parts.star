"""The machine's own parts: what is designed here, not bought.

None of these has a datasheet. The pedestal, the boom and the stick are
weldments this project draws; their geometry is stated once, here, in
millimetres, and every pose of the arm is derived from it. The reservoir,
the valve manifold and the bulkhead plate are made for this power unit.
Masses and inertias are the instance's, on the arm's sheet, with where they
come from.

The geometry, x forward and y up from the pedestal's foot, angles counter-
clockwise; every number is the design's choice, checked in `arm.star`:

    pedestal  J1 at (0, 1500), C-1's clevis at (150, 400)
    boom      from J1: J2 at (2200, 0), C-1's rod eye at (550, -120),
              C-2's clevis at (1350, 250)
    stick     from J2: C-2's rod eye at (-220, 80), the tip at (1600, 0)
"""
load("@pf/components.star", "ComponentType", "Port")
load("@hardware/mechanics.star", "link_type", "pedestal_type")
load("@hardware/hydraulics.star", "reservoir_type")
load("@hardware/media.star", "HLP46")

"""The pedestal: a welded column bolted to the floor, J1's bearing on top
and the boom cylinder's clevis bracket low in front. Designed here."""
Pedestal = pedestal_type("arm.Pedestal", {"j1": (mm(0), mm(1500)), "c1": (mm(150), mm(400))},
    doc = "The arm's pedestal: J1 1500 mm up, C-1's clevis 150 mm forward and 400 mm up. Designed here; no datasheet.")

"""The boom, in its own frame: origin on J1, x along to J2. C-1's rod eye
sits on a bracket below it, C-2's clevis on one above it."""
Boom = link_type("arm.Boom", {"j1": (mm(0), mm(0)), "j2": (mm(2200), mm(0)),
                              "c1": (mm(550), mm(-120)), "c2": (mm(1350), mm(250))},
    doc = "The boom: 2200 mm from J1 to J2, a box section with C-1's eye bracket below and C-2's clevis above. Designed here; no datasheet.")

"""The stick, in its own frame: origin on J2, x along to the tip. C-2's
rod eye is on a lever behind J2."""
Stick = link_type("arm.Stick", {"j2": (mm(0), mm(0)), "c2": (mm(-220), mm(80)), "tip": (mm(1600), mm(0))},
    doc = "The stick: 1600 mm from J2 to the tip, C-2's eye on a lever 220 mm behind J2. Designed here; no datasheet.")

"""The power unit's reservoir, 60 l of HLP 46, with its breather, return
diffuser and suction strainer. Designed here."""
Reservoir = reservoir_type("hpu.Reservoir", HLP46,
    doc = """The power unit's reservoir: a 60 l steel tank, filled with 45 l of HLP 46. Designed here; no datasheet.

    The pump draws below the oil through its suction port, the return
    filter discharges below the oil. A breather keeps it at atmosphere.
    """)

"""The valve manifold: a block with two ISO 4401-03 valve stations on a P
and a T gallery, and each station's A and B drilled to a port of its own.
Its passages are short against the hoses on it, so it is the junction its
nets state, and is drawn as one: each gallery the lines meeting. Designed
here."""
ValveManifold = ComponentType("hpu.ValveManifold",
    ports = {
        "P": Port("P", doc = "the pressure line in, from the check valve"),
        "T": Port("T", doc = "the return to the filter"),
        "MP": Port("MP", doc = "the P gallery's gauge port, where PT-1 sits"),
        "MA": Port("MA", doc = "the P gallery's accumulator port"),
        "TR": Port("TR", doc = "the relief valve's return into the T gallery"),
        "TA": Port("TA", doc = "the accumulator safety block's return into the T gallery"),
        "p1": Port("1P", doc = "station 1, P"), "t1": Port("1T", doc = "station 1, T"),
        "a1": Port("1A", doc = "station 1, A"), "b1": Port("1B", doc = "station 1, B"),
        "p2": Port("2P", doc = "station 2, P"), "t2": Port("2T", doc = "station 2, T"),
        "a2": Port("2A", doc = "station 2, A"), "b2": Port("2B", doc = "station 2, B"),
        "A1": Port("A1", doc = "station 1's A to its hose"), "B1": Port("B1", doc = "station 1's B to its hose"),
        "A2": Port("A2", doc = "station 2's A to its hose"), "B2": Port("B2", doc = "station 2's B to its hose"),
    },
    nets = [{"name": "P", "ports": ["P", "MP", "MA", "1P", "2P"]},
            {"name": "T", "ports": ["T", "TR", "TA", "1T", "2T"]},
            {"name": "1A", "ports": ["1A", "A1"]}, {"name": "1B", "ports": ["1B", "B1"]},
            {"name": "2A", "ports": ["2A", "A2"]}, {"name": "2B", "ports": ["2B", "B2"]}],
    # The stations are faces a valve is bolted on, MP a gauge port a
    # transmitter screws into: joined by mounting, with no pipe.
    construction = ["MP", "MA", "1P", "1T", "1A", "1B", "2P", "2T", "2A", "2B"],
    part = Part(kind = "manifold", designed = "hydraulic-arm", stations = "2 x ISO 4401-03", material = "steel"),
    draw = CONNECTION,
    doc = """Valve manifold, two ISO 4401-03 stations on common P and T galleries. Designed here; no datasheet.

    Each valve is bolted on its station; the station's A and B are drilled
    to ports of their own, where the hoses to the cylinders start. PT-1
    reads the P gallery, the accumulator's safety block sits on it, and the
    relief valve and the safety block return into the T gallery.
    """)

"""The pump block: the pump's pressure port, the relief valve and the check
valve on one drilled block. Designed here."""
PumpBlock = ComponentType("hpu.PumpBlock",
    ports = {"pump": Port("P", doc = "from the pump"), "relief": Port("RV", doc = "the relief valve's inlet"),
             "out": Port("CV", doc = "to the check valve")},
    nets = [{"name": "P", "ports": ["P", "RV", "CV"]}],
    # The relief and check valves screw into its ports.
    construction = ["RV", "CV"],
    part = Part(kind = "manifold", designed = "hydraulic-arm", material = "steel"),
    draw = CONNECTION,
    doc = "Pump block: one gallery from the pump to the relief valve and the check valve. Designed here; no datasheet.")

"""The machine's bulkhead plate on the pedestal: where the trunk from the
cabinet plugs in, two D38999 jam nut receptacles in a 3 mm steel plate.
It carries no connection: the receptacles do. Designed here."""
BulkheadPlate = ComponentType("arm.BulkheadPlate",
    part = Part(kind = "bulkhead-plate", designed = "hydraulic-arm", material = "steel, 3 mm",
        cutouts = "2 x D38999 jam nut, shell 15"),
    doc = "The pedestal's bulkhead plate for the trunk's two receptacles. Designed here; no datasheet.")

"""The bracket on the boom that holds the boom harness's receptacle: where
the boom and its cylinder come off the machine harness. Designed here."""
BoomBracket = ComponentType("arm.BoomBracket",
    part = Part(kind = "bracket", designed = "hydraulic-arm", material = "steel, 3 mm",
        cutouts = "1 x D38999 jam nut, shell 13"),
    doc = "The boom's connector bracket for the boom harness's receptacle. Designed here; no datasheet.")
