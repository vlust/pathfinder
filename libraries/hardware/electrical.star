"""Reusable generic electrical hardware. These types require product selection.

Pin and attribute declarations live here; assemblies only allocate instances.
Generic numbered devices are design specifications, not verified vendor pinouts.
"""
load("@pf/components.star", "ComponentType", "Attribute", "Pin")
load("@pf/conditions.star", "Not", "energised")
load("@pf/symbols.star", "Terminal")
load("@pf/representations.star", "connector_faces")

SpringTerminal = ComponentType("hardware.SpringTerminal", pins = {"a": Net, "b": Net},
    attributes = {"gauge": Attribute(mm2, default = mm2(0.5))},
    part = {"kind": "spring-terminal"}, part_attributes = {"gauge": "gauge"},
    nets = [["a", "b"]], symbol = Terminal)
CurrentInput = ComponentType("hardware.CurrentInput", pins = {"p": Pin("1", Net), "n": Pin("2", Net)},
    part = Part(kind = "current-input-card"))
DigitalOutput = ComponentType("hardware.DigitalOutput", pins = {
    "out1": Pin("1", Net), "ret1": Pin("2", Net),
    "out2": Pin("3", Net), "ret2": Pin("4", Net)},
    part = Part(kind = "digital-output-card"))
def rtd_input(channels):
    if channels < 1 or channels > 8:
        fail("RTD input supports 1 to 8 channels")
    return ComponentType("hardware.RtdInput%d" % channels,
        pins = {"ch%d_%s" % (i + 1, pole): Pin(str(2 * i + offset + 1), Net)
            for i in range(channels) for offset, pole in enumerate(["p", "n"])},
        part = Part(kind = "rtd-input-card", channels = channels))

# Splices have distinct wire-entry points and a declared common potential.
Splice3 = ComponentType("hardware.Splice3", pins = {"p1": Pin("1", Net), "p2": Pin("2", Net), "p3": Pin("3", Net)},
    attributes = {"gauge": Attribute(mm2, default = mm2(0.5))},
    part = {"kind": "three-way-splice"}, part_attributes = {"gauge": "gauge"},
    nets = [["1", "2", "3"]],
    doc = "Three wire entries joined by one physical splice.")
# An interface relay with one changeover contact, numbered to EN 50005:
# coil A1 and A2, common 11, normally closed 12, normally open 14. Both
# contacts are nets with a condition, so neither is always joined: the
# common reaches 12 as shipped and 14 while the coil is energised.
Relay1CO = ComponentType("hardware.Relay1CO",
    pins = {"A1": Pin("A1", Net), "A2": Pin("A2", Net),
            "c11": Pin("11", Net), "c12": Pin("12", Net), "c14": Pin("14", Net)},
    nets = [
        {"name": "nc", "ports": ["11", "12"], "when": Not(energised("A1", "A2"))},
        {"name": "no", "ports": ["11", "14"], "when": energised("A1", "A2")},
    ],
    part = Part(kind = "interface-relay", contacts = "1 CO"),
    doc = """Interface relay, one changeover contact, 24 V DC coil.

    A generic specification: the coil voltage and contact rating are what a
    product has to meet, and the product is a later choice.
    """)
EarthStud = ComponentType("hardware.EarthStud", pins = {"PE": Net}, part = Part(kind = "earth-stud"))
ControlSupply = ComponentType("hardware.ControlSupply",
    pins = {"p": Pin("+", Net), "n": Pin("-", Net), "pe": Pin("PE", Net)},
    doc = """Where DC control power enters the drawing, as a boundary rather than a product.

    Like a gas supply, this is the edge of what is drawn: something feeds it,
    and that something is somewhere else. It is not a BOM item, and it states
    no voltage or rating — a boundary that claimed one would be claiming to
    have selected the supply.
    """)
def test_connector(contacts, columns = 2):
    if contacts < 1 or contacts > 64:
        fail("a test connector has 1 to 64 contacts")
    names = [str(i + 1) for i in range(contacts)]
    # The two faces are the same part seen from opposite sides. Selecting a
    # contact in either one selects the same physical contact, because the
    # regions are bound by contact name rather than by where they sit.
    return ComponentType("hardware.TestConnector%d" % contacts,
        pins = {"p" + name: Pin(name, Net) for name in names},
        part = Part(kind = "generic-%d-contact-connector" % contacts),
        representations = connector_faces("hardware.TestConnector%d" % contacts, names, columns),
        doc = """%d isolated numbered contacts for the harness examples; choose a compatible product before assembly.

        The mating and wire-entry faces are an authored %d-column layout on a
        nominal pitch, drawn to show how the two sides relate. They are not a
        product drawing and state no real cavity dimensions.
        """ % (contacts, columns))

TestConnector4 = test_connector(4)
Heatshrink = ComponentType("hardware.Heatshrink", pins = {},
    attributes = {"length": Attribute(mm, required = True), "diameter": Attribute(mm, required = True)},
    part = {"kind": "heat-shrink-sleeve"}, part_attributes = {"diameter": "diameter"})
MainsFeed = ComponentType("hardware.MainsFeed",
    pins = {"L": Pin("L", Net), "N": Pin("N", Net), "PE": Pin("PE", Net)},
    doc = """Where single-phase mains enters the drawing, as a boundary rather than a product.

    Like `ControlSupply`, this is the edge of what is drawn: the distribution
    board that feeds it is somewhere else. It is not a BOM item, and it states
    no voltage or protection, which belong to that board.
    """)
