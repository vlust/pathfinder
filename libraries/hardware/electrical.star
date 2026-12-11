"""Reusable generic electrical hardware. These types require product selection.

Pin and attribute declarations live here; sheets only allocate instances.
Generic numbered devices are design specifications, not verified vendor pinouts.
"""
load("@pf/components.star", "ComponentType", "Attribute", "Pin", "Setting")
load("@pf/symbols.star", "Terminal")
load("@pf/representations.star", "connector_faces")
load("@pf/terminations.star", "Crimp", "Lug")
load("@pf/components.star", "makes", "part_with")
load("@pf/generics.star", "CONNECTOR", "FEED_THROUGH_TERMINAL_BLOCK", "IO_MODULE", "LUG", "MOUNTING", "SLEEVE", "SPLICE")
load("@pf/specs.star", "Form", "Landing")

# A generic part has no datasheet to say how a conductor ends on it: its
# landing states no form, so a sheet states the termination, or a finding
# says that nothing does.
_GENERIC = Landing(source = "generic: no datasheet behind it")

# A generic M5 ring lug for 0.1 to 0.5 mm², like the field instruments: which
# product it is, is a later step. Units are never converted, so the AWG
# sizes that lie in that range, 26 to 22, are stated beside it: a 24 AWG
# drain takes it.
RING_LUG_M5 = Lug(part_with(LUG, shape = "ring", stud = "M5", spec = "M5, 0.1-0.5 mm2"),
    gauge = [(mm2(0.1), mm2(0.5)), (awg(26), awg(22))])


SpringTerminal = ComponentType("hardware.SpringTerminal", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = ["a", "b"],
    attributes = {"gauge": Attribute(mm2, default = mm2(0.5))},
    nets = [["a", "b"]], symbol = Terminal,
    landing = {"a": _GENERIC, "b": _GENERIC})
CurrentInput = ComponentType("hardware.CurrentInput", parent = IO_MODULE, pins = {"p": "1", "n": "2"},
    part = Part(signal = "analog", direction = "input"))
DigitalOutput = ComponentType("hardware.DigitalOutput", parent = IO_MODULE, pins = {
    "out1": "1", "ret1": "2",
    "out2": "3", "ret2": "4"},
    part = Part(signal = "digital", direction = "output"))
def rtd_input(channels):
    """An RTD input module of `channels` two-wire channels, `ch1_p` and
    `ch1_n` up, on terminals 1 up.

    Args:
      channels: how many, 1 to 8.

    Examples:

    ```python
    rtd_input(2)("A1", ch1_p = Net("probe+"), ch1_n = Net("probe-"))
    ```
    """
    if channels < 1 or channels > 8:
        fail("RTD input supports 1 to 8 channels")
    return ComponentType("hardware.RtdInput%d" % channels, parent = IO_MODULE,
        pins = {"ch%d_%s" % (i + 1, pole): str(2 * i + offset + 1)
            for i in range(channels) for offset, pole in enumerate(["p", "n"])},
        part = Part(signal = "rtd", direction = "input", channels = channels))
rtd_input = makes(IO_MODULE, rtd_input)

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
    terminal's points are.

    Args:
      ends: how many conductor ends it takes, 2 to 8.

    Examples:

    ```python
    crimp_splice(3)("S1", a = Net("a"), b = Net("b"), c = Net("c"))
    ```
    """
    names = "abcdefgh"
    if ends < 2 or ends > len(names):
        fail("a crimp splice takes 2 to %d ends" % len(names))
    pins = {names[i]: str(i + 1) for i in range(ends)}
    return ComponentType("hardware.CrimpSplice%d" % ends, parent = SPLICE, pins = pins,
        nets = [{"name": "barrel", "ports": [str(i + 1) for i in range(ends)]}],
        # Each end is crimped into the splice's own barrel: the splice brings
        # it, and it is the splice's one part, so the crimp adds none.
        landing = {str(i + 1): _BARREL for i in range(ends)},
        doc = """A crimp splice: one barrel that joins %d conductor ends crimped into it.

        A port for each end, joined by the barrel, as a terminal's points are
        joined: the hub of a star of conductors.
        """ % ends)

crimp_splice = makes(SPLICE, crimp_splice)

CrimpSplice = crimp_splice(2)
CrimpSplice3 = crimp_splice(3)
# An M5 earth stud: a conductor lands on it in a ring lug, which the
# conductor's builder fits and bills. Generic: the stud takes the ring lug
# above and states nothing else.
EarthStud = ComponentType("hardware.EarthStud", parent = MOUNTING, kind = "earth-stud", pins = ["PE"],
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
    """A connector of `contacts` isolated numbered contacts for the harness
    examples, `p1` up, drawn as a grid of `columns`.

    Args:
      contacts: how many, 1 to 64.
      columns: how many across its drawn faces.

    Examples:

    ```python
    test_connector(12)("X1", p1 = Net("signal"), p2 = Net("return"))
    ```
    """
    if contacts < 1 or contacts > 64:
        fail("a test connector has 1 to 64 contacts")
    names = [str(i + 1) for i in range(contacts)]
    # The two faces are the same part seen from opposite sides. Selecting a
    # contact in either one selects the same physical contact, because the
    # regions are bound by contact name rather than by where they sit.
    return ComponentType("hardware.TestConnector%d" % contacts, parent = CONNECTOR,
        pins = {"p" + name: name for name in names},
        part = Part(contacts = contacts),
        landing = {name: _GENERIC for name in names},
        representations = connector_faces("hardware.TestConnector%d" % contacts, names, columns),
        doc = """%d isolated numbered contacts for the harness examples; choose a compatible product before building.

        The mating and wire-entry faces are an authored %d-column layout on a
        nominal pitch, drawn to show how the two sides relate. They are not a
        product drawing and state no real cavity dimensions.
        """ % (contacts, columns))

test_connector = makes(CONNECTOR, test_connector)

TestConnector4 = test_connector(4)
Heatshrink = ComponentType("hardware.Heatshrink", parent = SLEEVE,
    settings = {"length": Setting(mm, required = True)},
    attributes = {"diameter": Attribute(mm, required = True)})
MainsFeed = ComponentType("hardware.MainsFeed",
    pins = ["L", "N", "PE"],
    doc = """Where single-phase mains enters the drawing, as a boundary rather than a product.

    Like `ControlSupply`, this is the edge of what is drawn: the distribution
    board that feeds it is somewhere else. It is not a BOM item, and it states
    no voltage or protection, which belong to that board.
    """)
