"""Reusable generic electrical hardware. These types require product selection.

Pin and attribute declarations live here; sheets only allocate instances.
Generic numbered devices are design specifications, not verified vendor pinouts.
"""
load("@pf/components.star", "ComponentType", "Attribute")
load("@pf/symbols.star", "Terminal")
load("@pf/representations.star", "connector_faces")

SpringTerminal = ComponentType("hardware.SpringTerminal", pins = ["a", "b"],
    attributes = {"gauge": Attribute(mm2, default = mm2(0.5))},
    part = {"kind": "spring-terminal"}, part_attributes = {"gauge": "gauge"},
    nets = [["a", "b"]], symbol = Terminal)
CurrentInput = ComponentType("hardware.CurrentInput", pins = {"p": "1", "n": "2"},
    part = Part(kind = "current-input-card"))
DigitalOutput = ComponentType("hardware.DigitalOutput", pins = {
    "out1": "1", "ret1": "2",
    "out2": "3", "ret2": "4"},
    part = Part(kind = "digital-output-card"))
def rtd_input(channels):
    if channels < 1 or channels > 8:
        fail("RTD input supports 1 to 8 channels")
    return ComponentType("hardware.RtdInput%d" % channels,
        pins = {"ch%d_%s" % (i + 1, pole): str(2 * i + offset + 1)
            for i in range(channels) for offset, pole in enumerate(["p", "n"])},
        part = Part(kind = "rtd-input-card", channels = channels))

# A crimp splice is one barrel: every conductor end crimped into it is in the
# same place, and which side an end enters does not matter for building it,
# so it has one port. Generic: no product is selected. A splice states two
# ports only where the side an end enters matters for building it, as a
# connector's faces do.
CrimpSplice = ComponentType("hardware.CrimpSplice", pins = {"p": "1"},
    part = {"kind": "splice"},
    doc = """A crimp splice: one barrel that joins every conductor end crimped into it.

    The hub of a star of conductors. One port, because the side an end
    enters does not matter for building it.
    """)
# An interface relay with one changeover contact, numbered to EN 50005:
# coil A1 and A2, common 11, normally closed 12, normally open 14. Its
# contacts join nothing in the design: which one is closed is a state, so a
# trace stops at them. The contact form is the part's `contacts`.
Relay1CO = ComponentType("hardware.Relay1CO",
    pins = {"A1": "A1", "A2": "A2",
            "c11": "11", "c12": "12", "c14": "14"},
    part = Part(kind = "interface-relay", contacts = "1 CO"),
    doc = """Interface relay, one changeover contact, 24 V DC coil.

    A generic specification: the coil voltage and contact rating are what a
    product has to meet, and the product is a later choice.
    """)
EarthStud = ComponentType("hardware.EarthStud", pins = ["PE"], part = Part(kind = "earth-stud"))
ControlSupply = ComponentType("hardware.ControlSupply",
    pins = {"p": "+", "n": "-", "pe": "PE"},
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
        pins = {"p" + name: name for name in names},
        part = Part(kind = "generic-%d-contact-connector" % contacts),
        representations = connector_faces("hardware.TestConnector%d" % contacts, names, columns),
        doc = """%d isolated numbered contacts for the harness examples; choose a compatible product before building.

        The mating and wire-entry faces are an authored %d-column layout on a
        nominal pitch, drawn to show how the two sides relate. They are not a
        product drawing and state no real cavity dimensions.
        """ % (contacts, columns))

TestConnector4 = test_connector(4)
Heatshrink = ComponentType("hardware.Heatshrink",
    attributes = {"length": Attribute(mm, required = True), "diameter": Attribute(mm, required = True)},
    part = {"kind": "heat-shrink-sleeve"}, part_attributes = {"diameter": "diameter"})
MainsFeed = ComponentType("hardware.MainsFeed",
    pins = ["L", "N", "PE"],
    doc = """Where single-phase mains enters the drawing, as a boundary rather than a product.

    Like `ControlSupply`, this is the edge of what is drawn: the distribution
    board that feeds it is somewhere else. It is not a BOM item, and it states
    no voltage or protection, which belong to that board.
    """)
