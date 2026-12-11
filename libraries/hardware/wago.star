"""WAGO TOPJOB S rail-mounted terminal blocks, from their own data sheets.

A block of this family is one node with several clamping points on it, so
that is what these types declare: a numbered point per conductor, joined by the
block that is what puts them at one node. What a point accepts is the
manufacturer's own table, kept in the unit it was published in.

Colour is a real distinction in this family and it is part of the item number
rather than an attribute of one type: 2002-1201 is grey, 2002-1204 is blue,
2002-1207 is green-yellow. It carries no electrical meaning — what a colour is
used for is a convention a drawing has to state, not something the block
enforces.

Nothing here selects the end and intermediate plates, marking strips, or end
stops a built strip needs. A strip that is going to be built is not
complete as a list of blocks.
"""

load("@pf/specs.star", "Form", "Landing", "UNLIMITED")
load("@pf/terminations.star", "Bare")
load("@hardware/ferrules.star", "FERRULES")
load("@pf/components.star", "ComponentType", "Pin")
load("@pf/representations.star", "terminal_face")
load("@pf/symbols.star", _DisconnectSymbol = "DisconnectTerminalBlock")
load("@pf/generics.star", "DISCONNECT_TERMINAL_BLOCK", "FEED_THROUGH_TERMINAL_BLOCK", "FUSE_TERMINAL_BLOCK", "JUMPER", "PE_TERMINAL_BLOCK")

def _conductors(push_in_solid):
    """The family's clamping range. Only the push-in minimum varies by block."""
    return """Solid and fine-stranded copper from 0.25 to 4 mm² (22 to 12 AWG),
    stripped 10 to 12 mm. Pushed straight in without the operating tool, a
    solid conductor has to be at least %s mm²; anything thinner, and any
    fine-stranded conductor without a ferrule, needs the tool.""" % push_in_solid

def _point(datasheet, ferrule):
    """What one clamping point takes. The family's table: solid or fine-stranded
    copper 0.25 to 4 mm² (22 to 12 AWG), stripped 10 to 12 mm, any insulation, one conductor;
    a fine-stranded end goes in bare with the tool or in a ferrule. The
    ferrule range is each block's own, where its data sheet states one."""
    return Landing(
        # The family states both: 0.25 to 4 mm², and 22 to 12 AWG.
        gauge = [(mm2(0.25), mm2(4)), (awg(22), awg(12))],
        insulation = UNLIMITED,
        strip = (mm(10), mm(12)),
        # In this library's order: a fine-stranded end in a ferrule where
        # one fits, bare where none does. The convention, not the table's.
        forms = [
            Form(Bare, stranding = "solid"),
            Form(FERRULES, stranding = "fine", gauge = [ferrule] if ferrule else []),
            Form(Bare, stranding = "fine"),
        ],
        source = datasheet)

def _point_1mm2(datasheet):
    """What one clamping point of a 1 mm² block takes, from its own table:
    solid, stranded and fine-stranded copper 0.14 to 1.5 mm² (24 to 16 AWG),
    stripped 9 to 11 mm, one conductor; a fine-stranded end also in an
    insulated ferrule 0.14 to 0.75 mm²."""
    return Landing(
        gauge = [(mm2(0.14), mm2(1.5)), (awg(24), awg(16))],
        insulation = UNLIMITED,
        strip = (mm(9), mm(11)),
        forms = [
            Form(Bare, stranding = "solid"),
            Form(Bare, stranding = "stranded"),
            Form(FERRULES, stranding = "fine", gauge = [(mm2(0.14), mm2(0.75))]),
            Form(Bare, stranding = "fine"),
        ],
        source = datasheet)

def _block(mpn, parent, points, colour, doc, datasheet, height, width = 5.2, fuse = False, ferrule = None,
           rail_foot = False, point = None):
    """A through block: its points, and the block that joins them. A fuse
    block joins nothing: its points are two nodes, with the fuse between.

    The points are numbered here in the order a strip is read. The part itself
    carries no numbering — that is what the marking strip is for — so this is
    the drawing's designation for a clamping point, not a marking on the plastic.
    A sheet reaches each point, `p1`, `p2`, …, or all of a through block's
    points at once, `p`, where they are interchangeable ports of one node.
    It is a child of `parent`, the generic block a sheet places before the
    part is chosen.
    """
    return ComponentType("wago.TopJobS_%s" % mpn.replace("-", "_"), parent = parent,
        pins = {"p%d" % (i + 1): str(i + 1) for i in range(points)} |
               ({} if fuse else {"p": [str(i + 1) for i in range(points)]}) |
               # A ground block's foot bonds it to the rail it snaps onto: a
               # connection made by mounting, which no wire lands on.
               ({"rail": Pin("rail", optional = True)} if rail_foot else {}) |
               # The slot a jumper bar is pushed into: joined to the points
               # inside the block, and taken by mounting a bar, never a wire.
               ({} if fuse else {"jumper": Pin("jumper", optional = True)}),
        # How much rail the block takes, which a cabinet layout adds up, and
        # how tall it stands on the panel, which the layout draws.
        part = Part(manufacturer = "WAGO", mpn = mpn,
            series = "TOPJOB S", colour = colour, width = mm(width), height = mm(height)),
        datasheet = datasheet,
        nets = [] if fuse else [[str(i + 1) for i in range(points)] + (["rail"] if rail_foot else []) + ["jumper"]],
        construction = [] if fuse else ["jumper"],
        foot = "rail" if rail_foot else None,
        landing = {"p%d" % (i + 1): point or _point(datasheet, ferrule) for i in range(points)},
        # Its front: each clamping point a conductor opening with the
        # operating slot above it, top to bottom, and the jumper slot
        # between, inside the data sheet's outline. The data sheet states no
        # positions.
        representations = [terminal_face("wago.TopJobS_%s" % mpn.replace("-", "_"),
            [str(i + 1) for i in range(points)], (width, height), columns = 1, label = "Front",
            bridge = None if fuse else 0.5,
            source = datasheet + "; the clamps are drawn top to bottom inside the stated outline; " +
                     "the data sheet states no positions")],
        doc = doc)

# Source: https://www.wago.com/global/rail-mount-terminal-blocks/2-conductor-through-terminal-block/p/2002-1201
TopJobS_2002_1201 = _block("2002-1201", FEED_THROUGH_TERMINAL_BLOCK, 2, "gray", height = 48.5, ferrule = (mm2(0.25), mm2(2.5)),
    datasheet = "https://www.wago.com/global/rail-mount-terminal-blocks/2-conductor-through-terminal-block/p/2002-1201",
    doc = """2-conductor through terminal block, 2.5 mm² nominal, 5.2 mm wide, gray.

    Two clamping points, one node. A wire arriving on one side and a wire
    leaving on the other keep their own names and their own identity; what the
    block gives them is the same node.

    Rated 800 V and 24 A at overvoltage category III / pollution degree 3, and
    32 A where the current is shared rather than carried through one point.
    Under UL 1059 and CSA C22.2 No 158 it is 600 V and 20 A. In an Ex e II
    installation it derates to 550 V and 22 A, or 20 A once a jumper is fitted.

    %s A fine-stranded conductor with an insulated ferrule is accepted from
    0.25 to 2.5 mm², and from 1 mm² if it is to be pushed in.

    It is 48.5 mm tall, reaches 32.9 mm in front of the DIN-35 rail, and has
    two jumper slots. Housing is polyamide PA66.
    """ % _conductors("1"))

# Source: https://www.wago.com/global/rail-mount-terminal-blocks/2-conductor-through-terminal-block/p/2000-1201
# Read from the product page on 15 Nov 2026.
TopJobS_2000_1201 = _block("2000-1201", FEED_THROUGH_TERMINAL_BLOCK, 2, "gray", width = 3.5, height = 48.5,
    point = _point_1mm2("https://www.wago.com/global/rail-mount-terminal-blocks/2-conductor-through-terminal-block/p/2000-1201"),
    datasheet = "https://www.wago.com/global/rail-mount-terminal-blocks/2-conductor-through-terminal-block/p/2000-1201",
    doc = """2-conductor through terminal block, 1 mm² nominal, 3.5 mm wide, gray.

    The small block of the family: two clamping points on one node, for
    conductors down to 0.14 mm² (24 AWG), which the 2.5 mm² blocks do not take.

    Rated 800 V and 13.5 A at overvoltage category III / pollution degree 3,
    17.5 A at the largest cross-section. Under UL 1059 it is 600 V and 15 A,
    under CSA C22.2 No 158 600 V and 10 A. In an Ex e II installation it is
    550 V and 13 A, or 12 A once a jumper is fitted.

    Solid, stranded and fine-stranded copper from 0.14 to 1.5 mm² (24 to 16
    AWG), stripped 9 to 11 mm; a fine-stranded conductor in an insulated
    ferrule from 0.14 to 0.75 mm². Pushed in without the operating tool, a
    solid conductor has to be 0.5 to 1.5 mm² and a ferruled one 0.5 to
    0.75 mm².

    It is 48.5 mm tall, reaches 32.9 mm in front of the DIN-35 rail, and has
    two jumper slots.
    """)

# Source: https://pim.galco.com/Manufacturer/Wago/TechDocument/Data%20Sheet/2002-1204_dat.pdf
TopJobS_2002_1204 = _block("2002-1204", FEED_THROUGH_TERMINAL_BLOCK, 2, "blue", height = 48.5,
    datasheet = "https://www.wago.com/global/rail-mount-terminal-blocks/2-conductor-through-terminal-block/p/2002-1204",
    doc = """2-conductor through terminal block, 2.5 mm², 5.2 mm wide, blue.

    Two clamping points on one node, in the colour a neutral or a 0 V
    return is conventionally given. Its data sheet states the same ratings as
    the grey block: 24 A, 32 A where the current is shared, 20 A under UL and
    CSA, and 22 A in an Ex e II installation falling to 20 A with a jumper.

    %s
    """ % _conductors("0.75"))

# Source: https://s3.us-east-2.amazonaws.com/buildingcontrolsgroup.media/downloads_1/2002-1207Datasheet.pdf
TopJobS_2002_1207 = _block("2002-1207", PE_TERMINAL_BLOCK, 2, "green-yellow", height = 50.8, ferrule = (mm2(1), mm2(2.5)),
    rail_foot = True,
    datasheet = "https://www.wago.com/us/rail-chassis-terminal-blocks/topjobs-ground-terminal-block/p/2002-1207",
    doc = """2-conductor ground terminal block, 2.5 mm², 5.2 mm wide, green-yellow.

    A ground block is bonded to the DIN-35 rail it snaps onto by its foot,
    the `rail` pin, which no wire lands on: a rail that states its
    potential, `Rail(..., potential = pe)`, joins the feet of every block on
    it, and a conductor to any of their clamps bonds the rail.

    It is rated to IEC/EN 60947-7-2, the standard for protective conductor
    blocks rather than the one the through blocks are rated to, and states no
    current of its own — a protective conductor is sized by what it protects.

    %s A fine-stranded conductor with an insulated ferrule is accepted from
    1 to 2.5 mm² (18 to 14 AWG).

    It is 50.8 mm tall, stands 32.9 mm above the rail, and has two jumper slots.
    """ % _conductors("0.75"))

# Source: https://pim.galco.com/Manufacturer/Wago/TechDocument/Data%20Sheet/2002-1401_dat.pdf
TopJobS_2002_1401 = _block("2002-1401", FEED_THROUGH_TERMINAL_BLOCK, 4, "gray", height = 69.9,
    datasheet = "https://www.wago.com/global/rail-mount-terminal-blocks/4-conductor-through-terminal-block/p/2002-1401",
    doc = """4-conductor through terminal block, 2.5 mm², 5.2 mm wide, gray.

    Four clamping points on one node, in the width of a two-point block:
    this is how a supply reaches two loads without a jumper. All four are one
    node, so which pair faces the field is a layout decision and not an
    electrical one.

    Rated 800 V and 24 A, or 32 A where the current is shared across the
    points rather than passing through one. It is 69.9 mm tall — noticeably
    taller than the two-point block — and stands 32.9 mm above the rail.

    %s
    """ % _conductors("0.75"))

# Source: https://www.jprelec.co.uk/pdffiles/Data_Sheet2002-1611_30.01.2020%20(1).pdf
# The fuse joins its two points, so a node runs through it; what is behind it
# is still a different node from what feeds it.
TopJobS_2002_1611 = _block("2002-1611", FUSE_TERMINAL_BLOCK, 2, "gray", width = 6.2, height = 66.1, fuse = True,
    ferrule = (mm2(1), mm2(2.5)),
    datasheet = "https://www.wago.com/global/rail-mount-terminal-blocks/2-conductor-fuse-terminal-block/p/2002-1611",
    doc = """2-conductor fuse terminal block with a pivoting fuse holder, for a 5 x 20 mm fuse.

    Its two points are joined by the fuse, as built: the holder down and the
    fuse intact. So the supply reaches everything behind the block, which is
    what "where does this supply reach" has to answer. A blown fuse or an
    open holder is a state, and the design knows none.

    The block itself is rated 250 V and 6.3 A and comes with its end plate;
    what the circuit behind it is actually rated for is decided by the fuse
    that goes in, which this type does not name. It is 6.2 mm wide — wider than
    a plain block, which matters when a strip is laid out — 66.1 mm tall, and
    stands 57.2 mm above the rail.

    %s A fine-stranded conductor with a collared ferrule is accepted from
    1 to 2.5 mm².
    """ % _conductors("0.75"))

# --- Disconnect/test block ------------------------------------------------------
# Source: WAGO's data sheet for the 2002-1671, page 1: "2-conductor
# disconnect/test terminal block; with test option; orange disconnect link";
# the drawing, 66.1 mm long, 32.9 mm above the rail; the symbol, a clamp,
# a knife link and a clamp. Page 2, "Notes": "The 2 mm test slot is only
# approved for high impedance measurement up to max. 100 mA"; "Electrical
# data": IEC/EN 60947-7-1, 400 V, 6 kV, 16 A; UL 1059 300 V 15 A; CSA 300 V
# 10 A. "Connection Data": 2 potentials, 2 clamping units, 2 jumper slots;
# solid 0.25 to 4 mm² (22 to 12 AWG), pushed in from 0.75 mm²;
# fine-stranded 0.25 to 4 mm²; in an insulated ferrule 0.25 to 2.5 mm²
# (22 to 14 AWG), pushed in from 1 mm²; stripped 10 to 12 mm. "Physical
# data": 5.2 mm wide, 66.1 mm high, 32.9 mm from the rail's upper edge.
_2002_1671 = "https://wago.priintcloud.com/datasheets/2002-1671/en"
TopJobS_2002_1671 = ComponentType("wago.TopJobS_2002_1671", parent = DISCONNECT_TERMINAL_BLOCK,
    pins = {"p1": "1", "p2": "2",
            # The slots a jumper bar is pushed into, one on each side of
            # the link: a bar commons one side of a row of these blocks.
            "jumper1": Pin("jumper 1", optional = True),
            "jumper2": Pin("jumper 2", optional = True)},
    part = Part(manufacturer = "WAGO", mpn = "2002-1671",
        series = "TOPJOB S", colour = "gray", width = mm(5.2), height = mm(66.1), depth = mm(32.9)),
    datasheet = _2002_1671,
    # The knife link opens without a conductor being touched: the two sides
    # are two nodes, and a bond made through the block can be lifted.
    nets = [["1", "jumper 1"], ["2", "jumper 2"]],
    construction = ["jumper 1", "jumper 2"],
    opens = [("1", "2")],
    landing = {"p1": _point(_2002_1671, (mm2(0.25), mm2(2.5))), "p2": _point(_2002_1671, (mm2(0.25), mm2(2.5)))},
    symbol = _DisconnectSymbol(a = "1", b = "2", bridge_a = "jumper 1", bridge_b = "jumper 2"),
    representations = [terminal_face("wago.TopJobS_2002_1671", ["1", "2"], (5.2, 66.1), columns = 1, label = "Front",
        source = _2002_1671 + "; the clamps are drawn top to bottom inside the stated outline")],
    doc = """2-conductor disconnect/test terminal block, 2.5 mm², 5.2 mm wide, gray, orange knife link.

    Two clamping points on two nodes, joined by a pivoting knife link that
    opens without a conductor being touched: where a 0 V is bonded to PE,
    the block an insulation test lifts the bond at, `Bond(zero_v, pe, via =
    x9)`. Each side has a 2 mm test slot, for a high-impedance measurement
    up to 100 mA only.

    Rated 400 V, 6 kV and 16 A to IEC/EN 60947-7-1; 300 V and 15 A under
    UL 1059, 300 V and 10 A under CSA.

    %s A fine-stranded conductor with an insulated ferrule is accepted from
    0.25 to 2.5 mm², and from 1 mm² if it is to be pushed in. It is 66.1 mm
    tall and stands 32.9 mm above the rail.
    """ % _conductors("0.75"))

# Source: https://www.wago.com/global/rail-mount-terminal-blocks/jumper/p/2002-405
TopJobS_2002_405 = ComponentType("wago.TopJobS_2002_405", parent = JUMPER,
    pins = {"p%d" % (i + 1): str(i + 1) for i in range(5)},
    part = Part(manufacturer = "WAGO", mpn = "2002-405",
        series = "TOPJOB S", colour = "light gray", ways = 5,
        width = mm(24.3), height = mm(4.1), depth = mm(19)),
    datasheet = "https://www.wago.com/global/rail-mount-terminal-blocks/jumper/p/2002-405",
    nets = [["1", "2", "3", "4", "5"]],
    # Each leg goes into a block's jumper slot: mounted, never wired.
    construction = ["1", "2", "3", "4", "5"],
    doc = """5-way insulated jumper bar, commoning five adjacent 2002-series blocks.

    Pushed into the jumper slot of five blocks standing side by side, it makes
    them one node in the assignment 1-2-3-4-5. It is hardware in the
    cabinet and a connection in the drawing at the same time: without it the
    blocks it spans are separate, and a drawing that shows them commoned
    without showing the bar has left out the part that does the commoning.

    Rated 800 V and 25 A, and 20 A in an Ex e II installation — it is the
    jumper's presence that derates a 2002-1201 there from 22 A to 20 A.
    """)
