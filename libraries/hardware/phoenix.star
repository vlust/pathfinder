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
load("@pf/components.star", "ComponentType", "Pin", "Pins")
load("@pf/sim.star", "Behaviour", "Contact", "Drive", "Model", "V", "ohm")
load("@hardware/interfaces.star", "DigitalIn24V", "DigitalOut24V")
load("@pf/representations.star", "connector_faces", "terminal_face")
load("@pf/specs.star", "Form", "Landing", "Mating", "UNLIMITED", "face_id")
load("@pf/terminations.star", "Bare", "Crimp")
load("@pf/harness.star", "CableType", "Conductor")
load("@hardware/ferrules.star", "FERRULES", "TWIN_FERRULES")
load("@hardware/m12.star", "m12_face")
load("@pf/connector.star", "cordset")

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
        # Its front: the two push-in clamps one above the other, each a
        # conductor opening with its release button, and the function shaft
        # between them that an FBS bridge plugs into. Drawn inside the
        # page's outline; the page states no positions.
        representations = [terminal_face("phoenix." + mpn.replace(" ", "_").replace(",", "_").replace("-", "_"),
            ["1", "2"], (5.2, height), columns = 1, label = "Front", bridge = 0.5,
            source = url + "; the clamps are drawn above and below the function shaft inside the stated " +
                     "outline; the page states no positions")],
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
    # Intact, as shipped with a fuse fitted; its resistance is assumed.
    model = Model(electrical = Behaviour("PF.Electrical.Fuse", ports = {"p": "1", "n": "2"},
        params = {"R": ohm(0.05)})),
    # Its front: a push-in point at each end and the hinged fuse carrier
    # between them, the 5 x 20 cartridge lengthways in it. Drawn inside the
    # page's outline; the page states no positions.
    representations = [terminal_face("phoenix.PT_4_HESI_5X20", ["1", "2"], (6.2, 55.9), columns = 1,
        label = "Front", fuse = (0.3, 0.7),
        source = _HESI + "; the points are drawn at the ends and the carrier between them inside the " +
                 "stated outline; the page states no positions")],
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
    pins = {"A1": Pin("A1", doc = "coil, 24 V DC, polarised"), "A2": Pin("A2", doc = "coil, 24 V DC, polarised"),
            "c11": Pin("11", doc = "changeover contact, common"), "c12": Pin("12", doc = "normally closed"),
            "c14": Pin("14", doc = "normally open")},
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
    pins = {"L": Pin("L", doc = "input line, 100 to 240 V AC"), "N": Pin("N", doc = "input neutral"),
            "PE": Pin("PE", doc = "protective earth"),
            "p": Pin("+", doc = "output +, 24 V DC, adjustable 24 to 29.5 V"), "n": Pin("-", doc = "output -"),
            "ok13": Pin("13", optional = True, doc = "floating signal relay, reports the output"),
            "ok14": Pin("14", optional = True, doc = "floating signal relay, reports the output")},
    part = Part(kind = "power-supply", manufacturer = "Phoenix Contact", mpn = "2904600",
        designation = "QUINT4-PS/1AC/24DC/5", series = "QUINT POWER",
        output = "24 V DC / 5 A", width = mm(36), height = mm(130), depth = mm(125)),
    datasheet = _QUINT,
    # Its output only: the mains side is not simulated.
    model = Model(electrical = Behaviour("PF.Electrical.Supply24", ports = {"p": "+", "n": "-"},
        params = {"U": V(24)})),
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

# --- Station parts, read 19 Nov 2026 -----------------------------------------------

# Source: https://www.phoenixcontact.com/en-pc/products/battery-charger-quint4-charger-1ac-24dc-10-2907990
# Input 100 to 240 V AC; output 24 V DC nominal, set 19.2 to 28.6 V DC, 10 A,
# charging voltage max. 32 V DC, for VRLA, VRLA-WTR and LiFePO4 batteries of
# 7 to 300 Ah, IU charge curve. Screw connection, 0.2 to 2.5 mm², stripped
# 6.5 mm. 60 x 130 x 126 mm (read 20 Nov 2026; on 19 Nov the page answered
# 403). The terminal markings are the data sheet's, DB EN
# QUINT4-CHARGER/1AC/24DC/10 (107808_en_00), in the page's downloads, section
# 9: input L, N and earth on points 1.1 to 1.3; output/battery +, - and LIN
# on points 4.1 to 4.3. The signal block is not declared.
_CHARGER = _page("battery-charger-quint4-charger-1ac-24dc-10-2907990")
_CHARGER_POINT = Landing(gauge = [(mm2(0.2), mm2(2.5))], insulation = UNLIMITED, strip = (mm(6.5), mm(6.5)),
    forms = [Form(Bare, stranding = "solid"), Form(FERRULES, stranding = "fine", gauge = [(mm2(0.25), mm2(2.5))]),
             Form(Bare, stranding = "fine")],
    source = _CHARGER)
QUINT4_CHARGER_1AC_24DC_10 = ComponentType("phoenix.QUINT4_CHARGER_1AC_24DC_10",
    pins = {"L": Pin("L", doc = "input line, point 1.1"), "N": Pin("N", doc = "input neutral, point 1.2"),
            "PE": Pin("PE", doc = "protective earth, point 1.3"),
            "bat_p": Pin("+", doc = "output/battery +, 19.2 to 28.6 V DC, 10 A, point 4.1"),
            "bat_n": Pin("-", doc = "output/battery -, point 4.2"),
            "lin": Pin("LIN", optional = True, doc = "battery communication (LIN), point 4.3")},
    part = Part(kind = "battery-charger", manufacturer = "Phoenix Contact", mpn = "2907990",
        designation = "QUINT4-CHARGER/1AC/24DC/10", output = "19.2 to 28.6 V DC, 10 A",
        width = mm(60), height = mm(130), depth = mm(126), datasheet = _CHARGER),
    datasheet = _CHARGER,
    landing = {pin: _CHARGER_POINT for pin in ["L", "N", "PE", "bat_p", "bat_n", "lin"]},
    doc = """Battery charger, 1-phase input, 24 V DC nominal, 10 A, IU curve, 7 to 300 Ah.

    The output is set from 19.2 to 28.6 V DC; the page states a charging
    voltage of at most 32 V DC. The markings are the data sheet's: L, N and
    earth on the input block, +, - and LIN on the output/battery block.
    """)

# Source: https://www.phoenixcontact.com/en-pc/products/mounting-plate-ae-mp-sh-600x600-0161988
# The mounting plate the 600 x 600 enclosures list: 544 x 544 mm, 2 mm thick,
# fixed at four 8.5 mm holes 530 mm apart.
AE_MP_SH_600X600 = Part(kind = "mounting-plate", manufacturer = "Phoenix Contact", mpn = "0161988",
    designation = "AE MP SH 600X600", width = mm(544), height = mm(544), thickness = mm(2),
    datasheet = _page("mounting-plate-ae-mp-sh-600x600-0161988"))

# Source: https://www.phoenixcontact.com/en-pc/products/junction-box-c-s6-a-600x600x210-0899105
# The enclosure's scope of supply includes its mounting panel, the plate above.
# Stainless steel 316L, 600 x 600 x 210 mm, IP66, with a door (quarter turn
# lock), a mounting panel and external M12 grounding bolts. The page states
# no mounting panel size and no wall thickness beyond "max. material
# thickness 2 mm".
C_S6_A_600X600X210 = Part(kind = "enclosure", manufacturer = "Phoenix Contact", mpn = "0899105",
    designation = "C S6 A 600X600X210", material = "stainless steel 316L", protection = "IP66",
    width = mm(600), height = mm(600), depth = mm(210), door = "hinged, quarter turn lock",
    mounting_panel = AE_MP_SH_600X600, datasheet = _page("junction-box-c-s6-a-600x600x210-0899105"))

# Source: https://www.phoenixcontact.com/en-pc/products/cable-gland-g-ins-m20-s68n-pnes-bk-1411133
# M20 x 1.5, hole 20.1 to 20.2 mm, cable 6 to 12 mm, IP66/IP68, PA, wrench 24 mm.
G_INS_M20 = Part(kind = "cable-gland", manufacturer = "Phoenix Contact", mpn = "1411133",
    designation = "G-INS-M20-S68N-PNES-BK", thread = "M20 x 1.5", hole = mm(20.2),
    cable = (mm(6), mm(12)), across_corners = mm(27.8), length = mm(42), front = (mm(27.8), mm(27.8)),
    datasheet = _page("cable-gland-g-ins-m20-s68n-pnes-bk-1411133"))

# The PHT22 operators: push-in, 0.5 to 2.5 mm² rigid, 0.5 to 1.5 mm² flexible,
# two of one size in a twin ferrule 0.5 to 1.5 mm² (the lamp) or 2.5 mm²
# (the button), stripped 8 mm; panel mounting in a 22.3 mm hole. On the door
# each is its round 30 mm front ring, as the product photo shows; the
# button's 46 mm height is its contact block behind.
def _pht22_point(url, twin):
    return Landing(gauge = [(mm2(0.5), mm2(2.5))], insulation = UNLIMITED, strip = (mm(8), mm(8)),
        forms = [Form(Bare, stranding = "solid"),
                 Form(FERRULES, stranding = "fine", gauge = [(mm2(0.5), mm2(1.5))]),
                 Form(Bare, stranding = "fine", gauge = [(mm2(0.5), mm2(1.5))]),
                 Form(TWIN_FERRULES, stranding = "fine", gauge = [(mm2(0.5), twin)])],
        source = url)

_BUTTON = _page("button-pht22-fr-gn-pt10-1108217")
PHT22_FR_GN_PT10 = ComponentType("phoenix.PHT22_FR_GN_PT10",
    pins = {"a": "13", "b": "14",
            "contact": Pins(DigitalIn24V, feed = "13", sig = "14", doc = "the N/O contact a digital input reads")},
    # Pressed by hand: `closed` is set from outside.
    model = Model(electrical = Behaviour("PF.Electrical.Contact", ports = {"a": "13", "b": "14"},
        inputs = ["closed"]), circuits = {"contact": Contact("closed")}),
    part = Part(kind = "push-button", manufacturer = "Phoenix Contact", mpn = "1108217",
        designation = "PHT22-FR-GN/PT10", colour = "green", contacts = "1 NO",
        width = mm(30), height = mm(46), depth = mm(47.9), hole = mm(22.3), front = mm(30), datasheet = _BUTTON),
    datasheet = _BUTTON,
    landing = {"a": _pht22_point(_BUTTON, mm2(2.5)), "b": _pht22_point(_BUTTON, mm2(2.5))},
    doc = """Flat push button, green, momentary, one normally open contact, push-in, IP66.

    Rated 5 A at 24 V DC-13. The page states one N/O contact and not its
    terminal markings; 13 and 14 are the EN 50005 numbering of a first N/O
    contact. Its contact joins nothing in the design: that it closes is a
    state.
    """)

_LAMP = _page("led-light-pht22-pl-gn-1109037")
PHT22_PL_GN = ComponentType("phoenix.PHT22_PL_GN",
    pins = {"a": "X1", "b": "X2",
            "lamp": Pins(DigitalOut24V, out = "X1", ret = "X2", doc = "the LED, driven by a 24 V output")},
    model = Model(electrical = Behaviour("PF.Electrical.Lamp", ports = {"p": "X1", "n": "X2"},
        outputs = ["on"], show = {"on": "on"}), circuits = {"lamp": Drive("on")}),
    part = Part(kind = "indicator-light", manufacturer = "Phoenix Contact", mpn = "1109037",
        designation = "PHT22-PL-GN", colour = "green", current = "25 mA max.",
        width = mm(30), height = mm(30), depth = mm(47.9), hole = mm(22.3), front = mm(30), datasheet = _LAMP),
    datasheet = _LAMP,
    landing = {"a": _pht22_point(_LAMP, mm2(1.5)), "b": _pht22_point(_LAMP, mm2(1.5))},
    doc = """LED indicator light, green, two connections, push-in, IP66; 25 mA at most.

    The page states two connections and not their markings; X1 and X2 are
    the IEC 60445 marking of a lamp's two.
    """)

# --- Signal tower and cordsets --------------------------------------------------

# Source: https://www.phoenixcontact.com/en-pc/products/connection-element-psd-s-50-ce-m12-5p-1018853
# The PSD-S 50 connection element with an M12 5-pin connection, end cover
# and seal, for up to 4 signal elements, 50 mm diameter, IP65, M22 mounting.
# The page states no pin assignment. The data sheet, DB EN PSD-S 50
# CE-M12-5P (109309_en_01), in the page's downloads, figure 1, numbers the
# M12's connections 0 to 4 by their place on the face: 0 the reference (GND,
# N), 1 to 4 the control of signal elements 1 to 4, 4 at the centre, 3 at the
# top, 2 on the right, 1 at the bottom, 0 on the left. It does not give the
# IEC 61076-2-101 pin number of each place, and no position layout of the
# standard has been read, so the type joins no element to a pin.
_TOWER_FACE = m12_face("A", 5, "male", "receptacle")
PSD_S_50_CE_M12_5P = ComponentType("phoenix.PSD_S_50_CE_M12_5P",
    pins = _TOWER_FACE["pins"],
    mating = _TOWER_FACE["mating"],
    part = Part(kind = "signal-tower-base", manufacturer = "Phoenix Contact", mpn = "1018853",
        designation = "PSD-S 50 CE-M12-5P", height = mm(90), diameter = mm(50),
        pinout = "by face position only, data sheet figure 1", datasheet = _page("connection-element-psd-s-50-ce-m12-5p-1018853")),
    datasheet = _page("connection-element-psd-s-50-ce-m12-5p-1018853"),
    doc = """Signal tower connection element with an M12 5-pin connection, for up to four elements.

    Its data sheet numbers the connections 0 to 4 by their place on the
    face, 0 the reference and 1 to 4 the four elements; which IEC pin number
    each place is, it does not say, so no element is joined to a pin.
    """)

"""PSD-S OE LED GN, 2700119: a green LED signal element, 24 V AC/DC, 25 mA."""
PSD_S_OE_LED_GN = Part(kind = "signal-element", manufacturer = "Phoenix Contact", mpn = "2700119",
    designation = "PSD-S OE LED GN", colour = "green", voltage = "24 V AC/DC", current = "25 mA typ.",
    datasheet = _page("optical-element-psd-s-oe-led-gn-2700119"))
"""PSD-S OE LED RD, 2700107: a red LED signal element, 24 V AC/DC, 35 mA."""
PSD_S_OE_LED_RD = Part(kind = "signal-element", manufacturer = "Phoenix Contact", mpn = "2700107",
    designation = "PSD-S OE LED RD", colour = "red", voltage = "24 V AC/DC", current = "35 mA typ.",
    datasheet = _page("optical-element-psd-s-oe-led-rd-2700107"))

# Source: https://www.phoenixcontact.com/en-pc/products/sensor-actuator-cable-sac-5p-m12ms-15-pur-m12fs-1681606
# M12 5-pin A-coded plug to an M12 5-pin A-coded socket, 1.5 m PUR, 5 x 0.34
# mm2, 4 A. A straight cordset: pin n to pin n, which its two faces state.
SAC_5P_M12MS_15_PUR_M12FS = cordset("phoenix.SAC_5P_M12MS_15_PUR_M12FS",
    ends = [m12_face("A", 5, "male", "plug", prefix = "a."), m12_face("A", 5, "female", "plug", prefix = "b.")],
    wires = {"1": "1", "2": "2", "3": "3", "4": "4", "5": "5"},
    length = mm(1500),
    part = Part(kind = "cordset", manufacturer = "Phoenix Contact", mpn = "1681606",
        designation = "SAC-5P-M12MS/1,5-PUR/M12FS", conductors = "5 x 0.34 mm2", rated = "60 V DC, 4 A",
        datasheet = _page("sensor-actuator-cable-sac-5p-m12ms-15-pur-m12fs-1681606")),
    doc = "A straight M12 5-pin cordset, plug to socket, 1.5 m: bought made, on no cut list.")

# Source: https://www.phoenixcontact.com/en-pc/products/sensor-actuator-cable-sac-3p-m12ms-50-pur-1668030
# An M12 3-pin A-coded plug moulded onto 5 m of PUR cable with a free end,
# 3 x 0.34 mm2, cores brown, blue, black, 3.85 mm O.D., 4 A, 250 V AC. Its
# plug has pins 1, 3 and 4; brown, blue and black are the IEC 60947-5-2
# colours of those pins, which Beckhoff's table for this box confirms.
SAC_3P_M12MS_50_PUR_PLUG = ComponentType("phoenix.SAC_3P_M12MS_50_PUR_PLUG",
    pins = m12_face("A", 5, "male", "plug", only = ["1", "3", "4"])["pins"] |
           {"back1": "back.1", "back3": "back.3", "back4": "back.4"},
    nets = [{"name": c, "ports": ["face." + c, "back." + c]} for c in ["1", "3", "4"]],
    mating = m12_face("A", 5, "male", "plug", only = ["1", "3", "4"])["mating"],
    landing = {"back" + c: Landing(contact = Crimp(), source = "moulded onto its cordset's cable")
               for c in ["1", "3", "4"]},
    doc = """The moulded M12 plug of an SAC-3P-M12MS cordset: bought with its cable, never apart.""")
SAC_3P_M12MS_50_PUR = CableType("phoenix.SAC_3P_M12MS_50_PUR",
    conductors = {"1": Conductor("BN", mm2(0.34), insulation = mm(1.27), stranding = "fine"),
                  "3": Conductor("BU", mm2(0.34), insulation = mm(1.27), stranding = "fine"),
                  "4": Conductor("BK", mm2(0.34), insulation = mm(1.27), stranding = "fine")},
    jacket = "PUR", diameter = mm(3.85), moulded = True,
    part = {"manufacturer": "Phoenix Contact", "mpn": "1668030", "designation": "SAC-3P-M12MS/5,0-PUR",
            "length": mm(5000)},
    datasheet = _page("sensor-actuator-cable-sac-3p-m12ms-50-pur-1668030"),
    doc = """An M12 3-pin plug moulded onto 5 m of cable with a free end: bought made, at its length.""")

# Source: https://www.phoenixcontact.com/en-pc/products/sensor-actuator-cable-sac-3p-50-pur-m12fs-1683510
# (read 21 Nov 2026; on 19 Nov the page answered 403). A straight M12 3-pin
# A-coded socket moulded onto 5 m of PUR cable with a free end, 3 x 0.34 mm²,
# 42 x 0.10 mm litz, 1.27 mm over the core, 3.85 mm O.D., 250 V, 4 A, IP67.
# The page's circuit diagram: socket 1 brown, 4 black, 3 blue.
SAC_3P_50_PUR_M12FS_SOCKET = ComponentType("phoenix.SAC_3P_50_PUR_M12FS_SOCKET",
    pins = m12_face("A", 4, "female", "plug", only = ["1", "3", "4"])["pins"] |
           {"back1": "back.1", "back3": "back.3", "back4": "back.4"},
    nets = [{"name": c, "ports": ["face." + c, "back." + c]} for c in ["1", "3", "4"]],
    mating = m12_face("A", 4, "female", "plug", only = ["1", "3", "4"])["mating"],
    landing = {"back" + c: Landing(contact = Crimp(), source = "moulded onto its cordset's cable")
               for c in ["1", "3", "4"]},
    doc = """The moulded M12 socket of an SAC-3P-.../M12FS cordset: bought with its cable, never apart.""")
SAC_3P_50_PUR_M12FS = CableType("phoenix.SAC_3P_50_PUR_M12FS",
    conductors = {"1": Conductor("BN", mm2(0.34), insulation = mm(1.27), stranding = "fine"),
                  "3": Conductor("BU", mm2(0.34), insulation = mm(1.27), stranding = "fine"),
                  "4": Conductor("BK", mm2(0.34), insulation = mm(1.27), stranding = "fine")},
    jacket = "PUR", diameter = mm(3.85), moulded = True,
    part = {"manufacturer": "Phoenix Contact", "mpn": "1683510", "designation": "SAC-3P- 5,0-PUR/M12FS",
            "length": mm(5000)},
    datasheet = _page("sensor-actuator-cable-sac-3p-50-pur-m12fs-1683510"),
    doc = """An M12 3-pin socket moulded onto 5 m of cable with a free end: bought made, at its length.""")

# --- Cable by the meter ---------------------------------------------------------------

# Source: https://www.phoenixcontact.com/en-pc/products/cable-reel-sac-4p-1000-186-075-1457461
# (read 21 Nov 2026). Sold on a 100 m reel and cut to length. 4 x 0.75 mm²,
# 42 x 0.15 mm bare copper litz, PVC insulation 1.75 mm over the core, the
# four twisted together, unscreened; PUR sheath black-gray, 5.90 mm ±0.15 mm
# outside; 300 V; -25 to 80 °C fixed. The page lists the cores brown, white,
# blue, black; the conductor numbers are our own and follow that order.
SAC_4P_186_075 = CableType("phoenix.SAC_4P_186_075",
    conductors = {"1": Conductor("BN", mm2(0.75), insulation = mm(1.75), stranding = "fine"),
                  "2": Conductor("WH", mm2(0.75), insulation = mm(1.75), stranding = "fine"),
                  "3": Conductor("BU", mm2(0.75), insulation = mm(1.75), stranding = "fine"),
                  "4": Conductor("BK", mm2(0.75), insulation = mm(1.75), stranding = "fine")},
    jacket = "PUR", diameter = mm(5.9),
    part = {"manufacturer": "Phoenix Contact", "mpn": "1457461", "designation": "SAC-4P-100,0-186/0,75"},
    datasheet = _page("cable-reel-sac-4p-1000-186-075-1457461"),
    doc = """Four-core PUR cable by the meter, 4 x 0.75 mm², unscreened, 5.9 mm.

    Cut from a 100 m reel, so a harness gives its length. The cores are
    brown, white, blue and black, numbered 1 to 4 in that order.
    """)

# --- Three-phase cabinet parts, read 28 Nov 2026 --------------------------------------
#
# phoenixcontact.com answered 403 to automated readers on this date, so the
# values below are from the data sheets Phoenix Contact's online catalogue
# generates, each headed with the product's own page, as distributors host
# them. The type's datasheet is the product page; the comment names the
# copy read.

# Source: Phoenix's catalogue PDF of 29 Jan 2019, headed
# https://www.phoenixcontact.com/gb/products/2904620, read at
# https://static.chipdip.ru/lib/699/DOC038699738.pdf. Input 3x 400 to 500 V
# AC -20 % +10 %, 2x 400 to 500 V AC or ±300 V DC; 3x 0.53 A at 400 V;
# "Choice of suitable circuit breakers: 3x 6 A (Characteristic B, C or
# comparable)". Output 24 V DC, adjustable 24 to 29.5 V, 5 A, static boost
# 6.25 A, dynamic boost 10 A for 5 s, SFB 30 A for 15 ms. Input on screw
# terminals 0.2 to 6 mm² solid, output on screw terminals 0.2 to 2.5 mm²,
# signals push-in. 36 x 130 x 125 mm, 0.6 kg. The block diagram marks L1,
# L2, L3, PE; + + - -; 13, 14, Rem, SGnd, Out 1, Out 2. Not stated in the
# copy read: the strip lengths, the 13/14 contact's rating.
_QUINT3 = _page("power-supply-unit-quint4-ps-3ac-24dc-5-2904620")
_QUINT3_COPY = "https://static.chipdip.ru/lib/699/DOC038699738.pdf"
_QUINT3_IN = Landing(gauge = [(mm2(0.2), mm2(6))], insulation = UNLIMITED,
    forms = [Form(Bare, stranding = "solid"), Form(FERRULES, stranding = "fine"), Form(Bare, stranding = "fine")],
    source = _QUINT3_COPY)
_QUINT3_OUT = Landing(gauge = [(mm2(0.2), mm2(2.5))], insulation = UNLIMITED,
    forms = [Form(Bare, stranding = "solid"), Form(FERRULES, stranding = "fine"), Form(Bare, stranding = "fine")],
    source = _QUINT3_COPY)
QUINT4_PS_3AC_24DC_5 = ComponentType("phoenix.QUINT4_PS_3AC_24DC_5",
    pins = {"L1": Pin("L1", doc = "input, 3x 400 to 500 V AC"), "L2": Pin("L2", doc = "input"),
            "L3": Pin("L3", doc = "input"), "PE": Pin("PE", doc = "protective earth"),
            "p1": Pin("+1", doc = "output +, 24 V DC, adjustable 24 to 29.5 V"),
            "p2": Pin("+2", optional = True, doc = "output +, the second terminal"),
            "n1": Pin("-1", doc = "output -"), "n2": Pin("-2", optional = True, doc = "output -, the second terminal"),
            "p": Pin(["+1", "+2"], doc = "output +, either terminal"),
            "n": Pin(["-1", "-2"], doc = "output -, either terminal"),
            "ok13": Pin("13", optional = True, doc = "floating signal relay, DC OK"),
            "ok14": Pin("14", optional = True, doc = "floating signal relay, DC OK")},
    nets = [{"name": "+", "ports": ["+1", "+2"]}, {"name": "-", "ports": ["-1", "-2"]}],
    part = Part(kind = "power-supply", manufacturer = "Phoenix Contact", mpn = "2904620",
        designation = "QUINT4-PS/3AC/24DC/5", series = "QUINT POWER", output = "24 V DC / 5 A",
        upstream = "3x 6 A circuit breaker, characteristic B or C", width = mm(36), height = mm(130), depth = mm(125)),
    datasheet = _QUINT3,
    # Its output only: the mains side is not simulated, as for the 1AC one.
    model = Model(electrical = Behaviour("PF.Electrical.Supply24", ports = {"p": "+1", "n": "-1"},
        params = {"U": V(24)})),
    landing = {"L1": _QUINT3_IN, "L2": _QUINT3_IN, "L3": _QUINT3_IN, "PE": _QUINT3_IN,
               "p1": _QUINT3_OUT, "p2": _QUINT3_OUT, "n1": _QUINT3_OUT, "n2": _QUINT3_OUT},
    doc = """Primary-switched power supply, 3-phase input 400 to 500 V AC, 24 V DC / 5 A output, 120 W.

    It runs from two of its three phases too, and from ±300 V DC. Each
    output pole has two terminals on one node. Static boost 6.25 A, dynamic
    10 A for 5 s, and 30 A for 15 ms to trip a load's breaker. Protected
    upstream by a 3 x 6 A breaker, characteristic B or C. The DC OK relay
    13/14 may stay open; Rem, SGnd, Out 1 and Out 2 are not declared.
    """)

# Sources: PT 4, Phoenix's PDF of 18 Jan 2017 headed
# https://www.phoenixcontact.com/gb/products/3211757, read at
# https://www.farnell.com/datasheets/2198123.pdf: push-in, 4 mm², 32 A, 800
# V; solid 0.2 to 6 mm², flexible 0.2 to 4 mm², AWG 24 to 10, stripped 10
# to 12 mm; 6.2 mm wide, 56 mm long, 35.3 mm high (36.5 mm on NS 35/7,5);
# end cover 2.2 mm. PT 4-PE, Phoenix's PDF of 6 Nov 2025 headed
# https://www.phoenixcontact.com/us/products/3211766, read at
# https://www.mouser.lt/datasheet/3/507/9/phoenix_contact_3211766_en.pdf:
# rigid and flexible 0.2 to 6 mm², ferrule 0.25 to 4 mm², the same outline.
# The PT 4 copy states no ferrule range and the PE copy no strip length;
# neither was read for its function shaft or bridges, so these blocks
# declare none.
def _pt4_point(url, ferrule):
    return Landing(gauge = [(mm2(0.2), mm2(6)), (awg(24), awg(10))], insulation = UNLIMITED,
        strip = (mm(10), mm(12)),
        forms = [Form(Bare, stranding = "solid")] +
                ([Form(FERRULES, stranding = "fine", gauge = [ferrule])] if ferrule != None else []) +
                [Form(Bare, stranding = "fine", gauge = [(mm2(0.2), mm2(4))])],
        source = url)

def _pt4(mpn, item, url, copy, kind, colour, ferrule, doc, rail_foot = False):
    name = "phoenix." + mpn.replace(" ", "_").replace("-", "_")
    return ComponentType(name,
        pins = {"p1": "1", "p2": "2", "p": ["1", "2"]} | ({"rail": Pin("rail", optional = True)} if rail_foot else {}),
        part = Part(kind = kind, manufacturer = "Phoenix Contact", mpn = item, designation = mpn, series = "PT",
            colour = colour, width = mm(6.2), height = mm(56), depth = mm(36.5)),
        datasheet = url,
        nets = [["1", "2"] + (["rail"] if rail_foot else [])],
        construction = ["rail"] if rail_foot else [],
        landing = {"p1": _pt4_point(copy, ferrule), "p2": _pt4_point(copy, ferrule)},
        representations = [terminal_face(name, ["1", "2"], (6.2, 56), columns = 1, label = "Front",
            source = copy + "; the clamps are drawn at the ends inside the stated outline; the sheet states no positions")],
        doc = doc)

PT_4 = _pt4("PT 4", "3211757", "https://www.phoenixcontact.com/gb/products/3211757",
    "https://www.farnell.com/datasheets/2198123.pdf", "feed-through-terminal-block", "gray", None,
    doc = """Feed-through terminal block, push-in, 4 mm², 6.2 mm wide, gray.

    Two points on one node, 32 A and 800 V; 38 A with 6 mm². For the
    cabinet's three-phase distribution. The copy of its sheet read states
    no ferrule range, so a fine-stranded end goes in bare unless the sheet
    states a ferrule.
    """)
PT_4_PE = _pt4("PT 4-PE", "3211766", "https://www.phoenixcontact.com/us/products/3211766",
    "https://www.mouser.lt/datasheet/3/507/9/phoenix_contact_3211766_en.pdf", "ground-terminal-block",
    "green-yellow", (mm2(0.25), mm2(4)), rail_foot = True,
    doc = """Protective conductor terminal block, push-in, 4 mm², 6.2 mm wide, green-yellow.

    Its foot bonds it to the DIN rail, the `rail` pin, made by mounting.
    """)
