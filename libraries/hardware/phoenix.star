"""Phoenix Contact products, as their own product pages state them.

Every value here was read from the item's page on phoenixcontact.com, linked
from its type as `datasheet`; a value a page does not state is left out and
said so, never filled in. Dimensions are the page's "Item dimensions": width
along the rail, height on the panel, depth off it. A rail's and a duct's width
is across their run, as the catalogue gives it.

- COMBICON cable/cable connectors, sourced 2026-09-21: four positions in one
  row, 5.08 mm pitch, screw terminations. IC is the inverted pin-contact
  counterpart to the MSTB socket-contact plug. Cavities 1..4 are
  position IDs we apply, not moulded markings, and the faces are
  schematic grids, not production drawings.
- PT push-in terminal blocks, their FBS plug-in bridges and the PT 4-HESI
  fuse block, sourced 2026-11-14.
- The PLC-RSC relay module and the QUINT4 power supply, sourced 2026-11-14.
- Mounting hardware with no connectivity of its own, as part records a
  cabinet layout names: the NS 35 rail, the CD wiring duct, the CLIPFIX end
  bracket and the D-ST end cover. Sourced 2026-11-14.
"""
load("@pf/components.star", "ComponentType", "Pin")
load("@pf/representations.star", "connector_faces")
load("@pf/specs.star", "Form", "Landing", "Mating", "UNLIMITED", "face_id")
load("@pf/terminations.star", "Bare")
load("@hardware/ferrules.star", "FERRULES", "TWIN_FERRULES")

_FAMILY = "phoenix.COMBICON-MSTB-2.5-5.08-4"
_CAVITIES = ["1", "2", "3", "4"]

# The connection data both pages give, the MSTB's and the IC's alike (read
# 18 Nov 2026): rigid and flexible 0.2 to 2.5 mm2, AWG 24 to 12; flexible
# with a ferrule, with or without plastic sleeve, 0.25 to 2.5 mm2; strip
# 7 mm. Two conductors of one cross section in a cavity: rigid 0.2 to 1 mm2,
# flexible 0.2 to 1.5 mm2, in a TWIN ferrule with plastic sleeve 0.5 to
# 1.5 mm2. The pages also allow two flexible conductors each in a ferrule
# without plastic sleeve, 0.25 to 1 mm2; a form cannot say "without
# sleeve", so that one is not recorded, and no port puts two single
# ferrules in one cavity. Sizes are never converted, so the AWG range
# stands beside the mm2 one: a 24 AWG conductor goes in bare, since no
# ferrule here is for an AWG size.
# A conductor passed alone gets the first form that takes it. The order is
# this library's convention, not the datasheet's: a fine-stranded end takes
# a ferrule where one fits, and goes in bare only where none does; a solid
# end goes in bare.
_FORMS = [
    Form(Bare, stranding = "solid", gauge = [(mm2(0.2), mm2(2.5)), (awg(24), awg(12))]),
    Form(FERRULES, stranding = "fine", gauge = [(mm2(0.25), mm2(2.5))]),
    Form(Bare, stranding = "fine", gauge = [(mm2(0.2), mm2(2.5)), (awg(24), awg(12))]),
    Form(Bare, stranding = "solid", conductors = 2, gauge = [(mm2(0.2), mm2(1))]),
    Form(TWIN_FERRULES, stranding = "fine", gauge = [(mm2(0.5), mm2(1.5))]),
    Form(Bare, stranding = "fine", conductors = 2, gauge = [(mm2(0.2), mm2(1.5))]),
]

def _housing(mpn, role, url, size):
    opposite = "receptacle" if role == "plug" else "plug"
    return ComponentType("phoenix." + mpn,
        pins = {"face" + c: "face." + c for c in _CAVITIES} |
               {"back" + c: "back." + c for c in _CAVITIES},
        # The page's [w] x [h] x [l]: across the row, its height, and its
        # length along the mating direction.
        part = Part(kind = "pluggable-terminal", manufacturer = "Phoenix Contact", mpn = mpn,
            colour = "green", width = mm(size[0]), height = mm(size[1]), depth = mm(size[2])),
        datasheet = url,
        nets = [{"name": c, "ports": ["face." + c, "back." + c]} for c in _CAVITIES],
        representations = connector_faces("phoenix." + mpn, _CAVITIES, 4,
            pitch = 5.08, keyed = False, mating_port = "face.", wire_port = "back.",
            source = "Schematic grid at catalogue pitch; applied position IDs 1..4; not a manufacturer orientation drawing"),
        mating = Mating(face = ["face." + c for c in _CAVITIES],
            family = _FAMILY, role = role, cavities = _CAVITIES,
            mates_with = [face_id(_FAMILY, opposite)],
            correspondence = {c: c for c in _CAVITIES},
            source = url),
        # The catalogue's ranges, as published: AWG 24 to 12, and flexible
        # 0.2 to 2.5 mm2, the strip length and the ways an end may be
        # finished. It states no insulation range.
        landing = {"back." + c: Landing(gauge = [(awg(24), awg(12)), (mm2(0.2), mm2(2.5))],
            strip = (mm(7), mm(7)), forms = _FORMS, source = url) for c in _CAVITIES},
        doc = """Four-position screw connector for a free-hanging cable/cable joint.
        Apply position labels 1..4 consistently to the mating pair. The model
        records electrical correspondence, not mounting or strain relief.
        Insulation diameter acceptance is not stated; validation retains that
        missing information. No switching under voltage or load is specified.
        """)

MSTB4 = _housing("1757035", "receptacle",
    "https://www.phoenixcontact.com/en-pc/products/printed-circuit-board-connector-mstb-25-4-st-508-1757035",
    (20.32, 15, 18.3))
IC4 = _housing("1786190", "plug",
    "https://www.phoenixcontact.com/en-pc/products/printed-circuit-board-connector-ic-25-4-st-508-1786190",
    (21.82, 15, 19.2))

def _page(slug):
    return "https://www.phoenixcontact.com/en-pc/products/" + slug

# --- PT push-in terminal blocks ----------------------------------------------
# The family's connection data, from each block's page: 0.14 to 4 mm² solid or
# flexible, a ferrule with or without a plastic sleeve 0.14 to 2.5 mm², a TWIN
# ferrule with sleeve for two 0.5 mm² conductors, stripped 8 to 10 mm.
def _pt_point(url):
    return Landing(
        gauge = [(mm2(0.14), mm2(4)), (awg(26), awg(12))],
        insulation = UNLIMITED,
        strip = (mm(8), mm(10)),
        forms = [
            Form(Bare, stranding = "solid"),
            Form(FERRULES, stranding = "fine", gauge = [(mm2(0.14), mm2(2.5))]),
            Form(Bare, stranding = "fine"),
            Form(TWIN_FERRULES, stranding = "fine", gauge = [mm2(0.5)]),
        ],
        source = url)

# Source: https://www.phoenixcontact.com/en-pc/products/end-cover-d-st-25-3030417
# The end cover the PT 2,5 page lists among its accessories.
D_ST_2_5 = Part(kind = "end-cover", manufacturer = "Phoenix Contact", mpn = "3030417",
    designation = "D-ST 2,5", colour = "gray", width = mm(2.2), height = mm(48.6),
    depth = mm(29.1), datasheet = _page("end-cover-d-st-25-3030417"))

def _pt(mpn, item, slug, kind, colour, height, doc, rail_foot = False):
    """A two-point PT 2,5 block: two push-in points on one node, and the
    function shaft an FBS bridge plugs into, which a bridge takes by mounting
    and no wire lands on.

    A sheet reaches each point, `p1` and `p2`, where the block is a
    feed-through with a net on each side; or both at once, `p`, where it is
    a distribution block and its points are interchangeable."""
    url = _page(slug)
    return ComponentType("phoenix." + mpn.replace(" ", "_").replace(",", "_").replace("-", "_"),
        pins = {"p1": "1", "p2": "2", "p": ["1", "2"],
                "bridge": Pin("bridge", optional = True)} |
               ({"rail": Pin("rail", optional = True)} if rail_foot else {}),
        part = Part(kind = kind, manufacturer = "Phoenix Contact", mpn = item, designation = mpn,
            series = "PT", colour = colour, width = mm(5.2), height = mm(height), depth = mm(35.3)),
        datasheet = url,
        nets = [["1", "2", "bridge"] + (["rail"] if rail_foot else [])],
        construction = ["bridge"] + (["rail"] if rail_foot else []),
        landing = {"p1": _pt_point(url), "p2": _pt_point(url)},
        # The page lists the D-ST 2,5 among its accessories, 2.2 mm wide:
        # what closes the open side of the last block in a strip.
        accessories = {"end-cover": D_ST_2_5},
        doc = doc)

PT_2_5 = _pt("PT 2,5", "3209510", "feed-through-terminal-block-pt-25-3209510",
    "feed-through-terminal-block", "gray", 48.6,
    doc = """Feed-through terminal block, push-in, 2.5 mm², 5.2 mm wide, gray.

    Two points on one node. Nominal 800 V and 24 A at 2.5 mm², 30 A with
    a 4 mm² solid conductor. 48.6 mm tall and 35.3 mm deep; a strip of them
    ends in a D-ST 2,5 cover, 2.2 mm.
    """)

PT_2_5_BU = _pt("PT 2,5 BU", "3209523", "feed-through-terminal-block-pt-25-bu-3209523",
    "feed-through-terminal-block", "blue", 48.5,
    doc = """Feed-through terminal block, push-in, 2.5 mm², 5.2 mm wide, blue.

    The blue PT 2,5: the same ratings and connection data as the gray one, in
    the colour a 0 V return or a neutral is given by convention. 48.5 mm tall.
    """)

PT_2_5_PE = _pt("PT 2,5-PE", "3209536", "ground-modular-terminal-block-pt-25-pe-3209536",
    "ground-terminal-block", "green-yellow", 48.5, rail_foot = True,
    doc = """Protective conductor terminal block, push-in, 2.5 mm², 5.2 mm wide, green-yellow.

    Its foot bonds it to the DIN rail it snaps onto, so the rail is a third
    connection, the `rail` pin, made by mounting. 48.5 mm tall and 35.3 mm deep.
    """)

# Source: https://www.phoenixcontact.com/en-pc/products/fuse-modular-terminal-block-pt-4-hesi-5x20-3211861
# The fuse joins its two points, so a node runs through it; what is behind it
# is still a different node from what feeds it.
_HESI = _page("fuse-modular-terminal-block-pt-4-hesi-5x20-3211861")
_HESI_POINT = Landing(
    gauge = [(mm2(0.2), mm2(6))],
    insulation = UNLIMITED,
    strip = (mm(10), mm(12)),
    forms = [
        Form(Bare, stranding = "solid"),
        Form(FERRULES, stranding = "fine", gauge = [(mm2(0.25), mm2(4))]),
        Form(Bare, stranding = "fine", gauge = [(mm2(0.2), mm2(4))]),
    ],
    source = _HESI)
PT_4_HESI = ComponentType("phoenix.PT_4_HESI_5X20",
    pins = {"p1": "1", "p2": "2"},
    part = Part(kind = "fuse-terminal-block", manufacturer = "Phoenix Contact", mpn = "3211861",
        designation = "PT 4-HESI (5X20)", series = "PT", colour = "black", fuse = "G / 5 x 20",
        width = mm(6.2), height = mm(55.9), depth = mm(63.4)),
    datasheet = _HESI,
    landing = {"p1": _HESI_POINT, "p2": _HESI_POINT},
    doc = """Fuse terminal block for a 5 x 20 mm glass or ceramic fuse, push-in, 4 mm², black.

    Its two points are joined through the fuse, as shipped with one fitted, so
    a node runs through it and two nodes meet at it. The block is rated
    500 V and 6.3 A; what the circuit behind it is protected for is the fuse
    that goes in, which this type does not name. 6.2 mm wide, 55.9 mm tall and
    63.4 mm deep.
    """)

def _fbs(positions, item, slug, width):
    url = _page(slug)
    names = [str(i + 1) for i in range(positions)]
    return ComponentType("phoenix.FBS_%d_5" % positions,
        pins = {"p" + n: n for n in names},
        part = Part(kind = "plug-in-bridge", manufacturer = "Phoenix Contact", mpn = item,
            designation = "FBS %d-5" % positions, positions = positions, pitch = mm(5.2),
            colour = "red", width = mm(width)),
        datasheet = url,
        nets = [names],
        # Each leg is pushed into a block's function shaft: mounted, never wired.
        construction = names,
        doc = """Plug-in bridge, %d positions at 5.2 mm, red, 24 A.

        Pushed into the function shafts of %d PT blocks standing side by side,
        it makes them one node. It is hardware in the cabinet and a
        connection in the drawing at once.
        """ % (positions, positions))

FBS_2_5 = _fbs(2, "3030161", "plug-in-bridge-fbs-2-5-3030161", 9)
FBS_5_5 = _fbs(5, "3030190", "plug-in-bridge-fbs-5-5-3030190", 24.6)

# --- Relay module --------------------------------------------------------------
# Source: https://www.phoenixcontact.com/en-pc/products/relay-module-plc-rsc-24dc-21-2966171
# The page states the coil, the contact and the connection data. It does not
# list the terminal markings; A1/A2 and 11/12/14 are the EN 50005 numbering
# of a coil and one changeover contact, which is how the module is marked.
_RSC = _page("relay-module-plc-rsc-24dc-21-2966171")
_RSC_POINT = Landing(
    gauge = [(mm2(0.14), mm2(2.5)), (awg(26), awg(14))],
    insulation = UNLIMITED,
    strip = (mm(8), mm(8)),
    forms = [
        Form(Bare, stranding = "solid"),
        Form(FERRULES, stranding = "fine", gauge = [(mm2(0.2), mm2(2.5))]),
        Form(Bare, stranding = "fine"),
        Form(TWIN_FERRULES, stranding = "fine", gauge = [(mm2(0.5), mm2(1.5))]),
    ],
    source = _RSC)
PLC_RSC_24DC_21 = ComponentType("phoenix.PLC_RSC_24DC_21",
    pins = {"A1": "A1", "A2": "A2",
            "c11": "11", "c12": "12", "c14": "14"},
    part = Part(kind = "relay-module", manufacturer = "Phoenix Contact", mpn = "2966171",
        designation = "PLC-RSC- 24DC/21", series = "PLC-INTERFACE", contacts = "1 CO",
        coil = "24 V DC", colour = "gray", width = mm(6.2), height = mm(80), depth = mm(94)),
    datasheet = _RSC,
    landing = {pin: _RSC_POINT for pin in ["A1", "A2", "c11", "c12", "c14"]},
    doc = """Relay module: PLC-BSC basic terminal block with screw connection and a
    plugged-in miniature power relay, one changeover contact, 24 V DC coil.

    The coil takes 9 mA at 24 V DC, works from 18.5 to 33.6 V DC, is polarised
    with a freewheeling diode and shows a yellow LED. The contact switches at
    most 250 V AC/DC and carries 6 A continuously, 10 A inrush for 4 s; at
    24 V DC13 it switches 2 A. Coil and contact are safely isolated, 4 kV.

    The contacts join nothing in the design: whether 11 reaches 12 or 14 is
    a state, so a trace stops there; `contacts` says the form. 6.2 mm wide,
    80 mm tall and 94 mm deep, mounted on NS 35/7,5 in rows with no gap.
    """)

# --- Power supply ----------------------------------------------------------------
# Source: https://www.phoenixcontact.com/en-pc/products/power-supply-unit-quint4-ps-1ac-24dc-5-2904600
# The page names the signal contacts (relay 13/14, Out1, Out2, SGnd, Rem). It
# does not list the input and output terminal markings; L, N, PE and + / -
# are those printed on the device's connection levels.
_QUINT = _page("power-supply-unit-quint4-ps-1ac-24dc-5-2904600")
_QUINT_POWER = Landing(
    gauge = [(mm2(0.2), mm2(2.5))],
    insulation = UNLIMITED,
    strip = (mm(6.5), mm(6.5)),
    forms = [Form(Bare, stranding = "solid"),
             Form(FERRULES, stranding = "fine", gauge = [(mm2(0.2), mm2(2.5))]),
             Form(Bare, stranding = "fine")],
    source = _QUINT)
_QUINT_SIGNAL = Landing(
    gauge = [(mm2(0.2), mm2(1.5))],
    insulation = UNLIMITED,
    strip = (mm(8), mm(8)),
    forms = [Form(Bare, stranding = "solid"), Form(FERRULES, stranding = "fine", gauge = [(mm2(0.2), mm2(1.5))])],
    source = _QUINT)
QUINT4_PS_1AC_24DC_5 = ComponentType("phoenix.QUINT4_PS_1AC_24DC_5",
    pins = {"L": "L", "N": "N", "PE": "PE",
            "p": "+", "n": "-",
            "ok13": Pin("13", optional = True), "ok14": Pin("14", optional = True)},
    part = Part(kind = "power-supply", manufacturer = "Phoenix Contact", mpn = "2904600",
        designation = "QUINT4-PS/1AC/24DC/5", series = "QUINT POWER",
        output = "24 V DC / 5 A", width = mm(36), height = mm(130), depth = mm(125)),
    datasheet = _QUINT,
    landing = {"L": _QUINT_POWER, "N": _QUINT_POWER, "PE": _QUINT_POWER,
               "p": _QUINT_POWER, "n": _QUINT_POWER, "ok13": _QUINT_SIGNAL, "ok14": _QUINT_SIGNAL},
    doc = """Primary-switched power supply, 1-phase input, 24 V DC / 5 A output, 120 W.

    Input 100 to 240 V AC, or 110 to 250 V DC. The output is adjustable from
    24 to 29.5 V and carries Selective Fuse Breaking, so a load's fuse trips
    before the supply limits. Its floating signal relay 13/14 reports the
    output, and is a contact a design may leave open; the configurable
    outputs Out1, Out2 and the Rem input are not declared here.

    Input and output are separate nodes, joined by nothing in the
    drawing: a supply is a source, and what it converts is not a net. 36 mm
    wide, 130 mm tall and 125 mm deep; input and output on screw connections,
    signals on push-in.
    """)

# --- Mounting hardware -------------------------------------------------------------
# None of these has connectivity of its own, so none is an instance: a cabinet
# layout names each, places it, and bills it to its assembly.

# Source: https://www.phoenixcontact.com/en-pc/products/din-rail-perforated-ns-35-75-perf-2000mm-0801733
NS_35_7_5_PERF = Part(kind = "din-rail", manufacturer = "Phoenix Contact", mpn = "0801733",
    designation = "NS 35/ 7,5 PERF 2000MM", profile = "35 x 7.5, perforated",
    width = mm(35), depth = mm(7.5), stock_length = mm(2000),
    datasheet = _page("din-rail-perforated-ns-35-75-perf-2000mm-0801733"))

# Source: https://www.phoenixcontact.com/en-pc/products/cable-duct-cd-40x60-cus-3240389
# The catalogue's height, 60 mm, is how far the duct stands off the plate.
CD_40X60_CUS = Part(kind = "wiring-duct", manufacturer = "Phoenix Contact", mpn = "3240389",
    designation = "CD 40X60 CUS", colour = "gray", material = "PVC", cover = True,
    cut_to_length = True, width = mm(40), depth = mm(60),
    datasheet = _page("cable-duct-cd-40x60-cus-3240389"))

# Source: https://www.phoenixcontact.com/en-pc/products/end-clamp-clipfix-35-3022218
CLIPFIX_35 = Part(kind = "end-bracket", manufacturer = "Phoenix Contact", mpn = "3022218",
    designation = "CLIPFIX 35", colour = "gray", width = mm(9.5), height = mm(54.6),
    depth = mm(33.5), datasheet = _page("end-clamp-clipfix-35-3022218"))
