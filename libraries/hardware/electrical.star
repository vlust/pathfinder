"""Reusable generic electrical hardware. These types require product selection.

Pin and attribute declarations live here; sheets only allocate instances.
Generic numbered devices are design specifications, not verified vendor pinouts.
"""
load("@pf/components.star", "ComponentType", "Attribute", "Pin")
load("@pf/symbols.star", "Terminal")
load("@pf/representations.star", "connector_faces")
load("@pf/terminations.star", "Crimp", "Lug")
load("@pf/specs.star", "Form", "Landing")

# A generic part has no datasheet to say how a conductor ends on it: its
# landing states no form, so a sheet states the termination, or a finding
# says that nothing does.
_GENERIC = Landing(source = "generic: no datasheet behind it")

# A generic M5 ring lug for 0.1 to 0.5 mm², like the field instruments: which
# product it is, is a later step. Units are never converted, so the AWG
# sizes that lie in that range, 26 to 22, are stated beside it: a 24 AWG
# drain takes it.
RING_LUG_M5 = Lug(Part(kind = "ring-lug", spec = "M5, 0.1-0.5 mm2"),
    gauge = [(mm2(0.1), mm2(0.5)), (awg(26), awg(22))])


SpringTerminal = ComponentType("hardware.SpringTerminal", pins = ["a", "b"],
    attributes = {"gauge": Attribute(mm2, default = mm2(0.5))},
    part = {"kind": "spring-terminal"}, part_attributes = {"gauge": "gauge"},
    nets = [["a", "b"]], symbol = Terminal,
    landing = {"a": _GENERIC, "b": _GENERIC})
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
# A splice's barrel, crimped onto each end that enters it. The splice is the
# part; the crimp adds none.
_BARREL = Landing(contact = Crimp(), source = "generic splice: the barrel is the part")

def crimp_splice(ends):
    """A crimp splice that takes `ends` conductor ends: a port for each, a to
    c and on, joined by the barrel, the part's own net, as a feed-through
    terminal's points are."""
    names = "abcdefgh"
    if ends < 2 or ends > len(names):
        fail("a crimp splice takes 2 to %d ends" % len(names))
    pins = {names[i]: str(i + 1) for i in range(ends)}
    return ComponentType("hardware.CrimpSplice%d" % ends, pins = pins,
        nets = [{"name": "barrel", "ports": [str(i + 1) for i in range(ends)]}],
        part = {"kind": "splice"},
        # Each end is crimped into the splice's own barrel: the splice brings
        # it, and it is the splice's one part, so the crimp adds none.
        landing = {str(i + 1): _BARREL for i in range(ends)},
        doc = """A crimp splice: one barrel that joins %d conductor ends crimped into it.

        A port for each end, joined by the barrel, as a terminal's points are
        joined: the hub of a star of conductors.
        """ % ends)

CrimpSplice = crimp_splice(2)
CrimpSplice3 = crimp_splice(3)
# An interface relay with one changeover contact, numbered to EN 50005:
# coil A1 and A2, common 11, normally closed 12, normally open 14. Its
# contacts join nothing in the design: which one is closed is a state, so a
# trace stops at them. The contact form is the part's `contacts`.
Relay1CO = ComponentType("hardware.Relay1CO",
    pins = {"A1": Pin("A1", doc = "coil, 24 V DC"), "A2": Pin("A2", doc = "coil, 24 V DC"),
            "c11": Pin("11", doc = "changeover contact, common"), "c12": Pin("12", doc = "normally closed"),
            "c14": Pin("14", doc = "normally open")},
    part = Part(kind = "interface-relay", contacts = "1 CO"),
    doc = """Interface relay, one changeover contact, 24 V DC coil.

    A generic specification: the coil voltage and contact rating are what a
    product has to meet, and the product is a later choice.
    """)
# An M5 earth stud: a conductor lands on it in a ring lug, which the
# conductor's builder fits and bills. Generic: the stud takes the ring lug
# above and states nothing else.
EarthStud = ComponentType("hardware.EarthStud", pins = ["PE"], part = Part(kind = "earth-stud"),
    landing = {"PE": Landing(forms = [Form(RING_LUG_M5)], source = "generic: the M5 ring lug above")})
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
        landing = {name: _GENERIC for name in names},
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
MainsFeed3 = ComponentType("hardware.MainsFeed3",
    pins = {"L1": Pin("L1", doc = "phase 1"), "L2": Pin("L2", doc = "phase 2"), "L3": Pin("L3", doc = "phase 3"),
            "N": Pin("N", optional = True, doc = "neutral, where the board brings one"),
            "PE": Pin("PE", doc = "protective earth")},
    doc = """Where three-phase mains enters the drawing, as a boundary rather than a product.

    Like `MainsFeed`, this is the edge of what is drawn: the board that feeds
    it is somewhere else, with its protection. A drive and a motor need no
    neutral, so N may be left open. It states no voltage: which network the
    cabinet is built for is said by the parts it feeds, each of which states
    its own input range.
    """)
