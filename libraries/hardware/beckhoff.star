"""Beckhoff EtherCAT Terminals, as their own documentation states them.

A pin here is a terminal point printed on the housing, and every point map is
the manufacturer's connection table, cited on the type it belongs to. The
numbering runs 1 to 4 down the left column and 5 to 8 down the right; what a
point carries does not follow that order, so the pin parameters name the
channel and the marking stays what the housing says.

The power contacts each terminal uses are pins too. A
sensor supply crossing the block is a connection like any other, and a design
that never says where a load returns has not said how it is wired. A terminal
whose contacts only pass through does not declare them, because it does not
use them.

An EtherCAT port is a jack, `Jack(...)`: one port a cord plugs into, not
the eight conductors and screen inside the cord, which is why no pinout is
stated for the coupler's RJ45 sockets. The E-bus that carries the terminals'
own communication is internal to the block and is not a connection at all.
"""
load("@pf/ratings.star", "DC")
load("@pf/drawing.star", "symbol")
load("@pf/power.star", "Power", "Consumer", "FuseLimit", "Outputs", "PowerContact", "RailEnd", "RailLoad", "RailSupply", "ReturnPath")
load("@pf/components.star", "Channel", "ComponentType", "Jack", "Pin")
load("@pf/network.star", "FAST_ETHERNET", "M8_A", "RJ45")
load("@hardware/interfaces.star", "DigitalIn24V", "DigitalOut24V", "Loop420", "Rtd2Wire")
load("@pf/specs.star", "Form", "Landing", "UNLIMITED")
load("@pf/terminations.star", "Bare")
load("@hardware/ferrules.star", "FERRULES")
load("@pf/representations.star", "terminal_face")
load("@pf/generics.star", "BUS_COUPLER", "IO_MODULE", "SYSTEM_TERMINAL")

# The connection level of a 12 mm terminal, read as it is printed: point 1 at
# the top left, 5 at the top right. The housing is the datasheet's
# "Dimensions (W x H x D)": 12 mm x 100 mm x 68 mm, the same on every 12 mm
# terminal used here.
_HOUSING = (12.0, 100.0)
_DEPTH = 68.0
_READING_ORDER = ["1", "5", "2", "6", "3", "7", "4", "8"]

# The connection drawings for EL1008, EL2008 and EL3054 show two power
# contacts. EL9187 explicitly specifies "left without PE". The EK1100
# supplies a third contact, which these terminals do not carry through.
def _power_contacts():
    return {"pc_24v": Pin("+24 V", doc = "+24 V power contact, fed by the coupler's Up"),
            "pc_0v": Pin("0 V", doc = "0 V power contact, fed by the coupler's Up")}

# The power contacts join the next terminal by mounting it, never by a wire.
_POWER_CONTACTS = ["+24 V", "0 V"]

# Source: the "Technical data" table every EL terminal's documentation gives,
# https://infosys.beckhoff.com/content/1033/el1xxx/1033_el1xxx.html among them.
# The spring-loaded points take solid and fine-stranded wire from 0.08 to
# 2.5 mm², a ferrule from 0.14 to 1.5 mm², stripped 8 to 9 mm.
_POINT = Landing(
    gauge = [(mm2(0.08), mm2(2.5))],
    insulation = UNLIMITED,
    strip = (mm(8), mm(9)),
    # In this library's order: a fine-stranded end in a ferrule where one
    # fits, bare where none does. The convention, not the documentation's.
    forms = [
        Form(Bare, stranding = "solid"),
        Form(FERRULES, stranding = "fine", gauge = [(mm2(0.14), mm2(1.5))]),
        Form(Bare, stranding = "fine"),
    ],
    source = "https://infosys.beckhoff.com/content/1033/el1xxx/1033_el1xxx.html")

def _terminal(mpn, parent, values, points, doc, datasheet, contacts = True,
              nets = [], housing = _HOUSING, order = _READING_ORDER, does = {}, channels = {},
              bus = None, passive = False, power = [], units = None):
    """One EtherCAT Terminal: its own points, plus the contacts it draws on.

    `points` maps a parameter to the terminal point it lands on, which is
    the manufacturer's connection table read the other way round; `does`
    maps a parameter to what that table says its point is; `channels` are
    the terminal's channels over its points and contacts, by name;
    `parent` is the category it is of, and `values` what its part states
    besides its maker and size.
    """
    ports = {parameter: Pin(point, doc = does[parameter]) if parameter in does else point
             for parameter, point in points.items()}
    return ComponentType("beckhoff." + mpn, parent = parent,
        aspects = Power(RailLoad("E-bus", bus, typical = True, passive = passive), *power),
        pins = ports | channels | (_power_contacts() if contacts else {}), units = units,
        # The width is the housing's, which is what the terminal takes of
        # the rail.
        part = Part(**(values | ({"ebus_current": bus} if bus != None else {}) | {"manufacturer": "Beckhoff", "mpn": mpn,
            "width": mm(housing[0]), "height": mm(housing[1]), "depth": mm(_DEPTH)})),
        datasheet = datasheet, nets = nets, doc = doc,
        construction = _POWER_CONTACTS if contacts else [],
        landing = {parameter: _POINT for parameter in points},
        # The front: status LEDs at the top, the eight spring-loaded points
        # in two columns below them, each a conductor opening with its
        # release above. Where they sit inside the stated housing is drawn,
        # not measured: no page read states their positions.
        representations = [terminal_face("beckhoff." + mpn, order, housing, span = (0.3, 0.97),
            leds = len(points) if len(points) <= 8 else 8,
            source = "terminal point numbering from the Beckhoff documentation; " +
                     "the points are drawn in their columns below the LEDs inside the stated housing; " +
                     "no page read states their positions")])

# Source: https://infosys.beckhoff.com/content/1033/ek110x_ek15xx/1880439691.html
# The EtherCAT sockets, from the documentation EK110x, EK15xx, version 4.8.0,
# https://download.beckhoff.com/download/Document/io/ethercat-terminals/ek110x_ek15xx_en.pdf:
# page 21, "Bus connection 2 x RJ45", "100 MBaud", "at least Ethernet CAT5
# cable"; page 94, "LINK / ACT (X1 IN)" incoming and "(X2 OUT)" outgoing.
# Whether the sockets are shielded is not stated; the cable is, on the
# product page: "Ethernet/EtherCAT cable (min. Cat.5), shielded".
# Dimensions (W x H x D) 44 mm x 100 mm x 68 mm, read from the product page
# https://www.beckhoff.com/en-us/products/i-o/ethercat-terminals/ek-ec1xxx-bk1xx0-ethercat-coupler/ek1100.html
# The coupler's two supplies are named by its own diagnostic LEDs: Us feeds the
# coupler and the E-bus, Up feeds the power contacts. Beckhoff does not publish
# a numbered terminal point table for them, so the markings here are those
# names rather than invented numbers.
EK1100 = ComponentType("beckhoff.EK1100", parent = BUS_COUPLER,
    # https://infosys.beckhoff.com/content/1033/ek110x_ek15xx/7636174091.html
    # Fuse ceiling and passive terminal placement, sections 4.13 and 4.14:
    # https://download.beckhoff.com/download/document/io/ethercat-terminals/ek110x_ek15xx_en.pdf#page=74
    aspects = Power(PowerContact("Up +24 V", "+24 V", A(10)), FuseLimit("Up +24 V", A(10)),
        RailSupply("E-bus", "Us +24 V", "Us 0 V", idle = mA(70), ratio = 0.25, max_passive = 2,
            limits = [(degC(-25), degC(55), A(2)), (degC(55), degC(60), A(1))])),
    pins = {
        "us_p": Pin("Us +24 V", doc = "supply of the coupler and the E-bus, +24 V"),
        "us_n": Pin("Us 0 V", doc = "supply of the coupler and the E-bus, 0 V"),
        "up_p": Pin("Up +24 V", doc = "supply of the power contacts, +24 V, up to 10 A"),
        "up_n": Pin("Up 0 V", doc = "supply of the power contacts, 0 V"),
    } | _power_contacts() | {"pc_pe": Pin("PE", doc = "Earth contact on the coupler", optional = True)},
    jacks = {
        "x1": Jack("X1", face = RJ45, speed = FAST_ETHERNET, doc = "EtherCAT in, from the master or the box before"),
        "x2": Jack("X2", face = RJ45, speed = FAST_ETHERNET, doc = "EtherCAT out, to the next box or coupler"),
    },
    part = Part(manufacturer = "Beckhoff", mpn = "EK1100",
        width = mm(44), height = mm(100), depth = mm(68)),
    datasheet = "https://www.beckhoff.com/en-us/products/i-o/ethercat-terminals/ek-ec1xxx-bk1xx0-ethercat-coupler/ek1100.html",
    nets = [["Up +24 V", "+24 V"], ["Up 0 V", "0 V"]],
    construction = _POWER_CONTACTS + ["PE"],
    landing = {pin: _POINT for pin in ["us_p", "us_n", "up_p", "up_n"]},
    doc = """EtherCAT Bus Coupler, 24 V DC, feeding the power contacts of the block to its right.

    Us is the coupler's own supply and the source of the E-bus, which can give
    the terminals behind it at most 5 V / 2 A. Up is a separate supply, and it
    is the one that reaches the field: it lands on the +24 V and 0 V power
    contacts. The coupler supplies up to 24 V DC and 10 A. The two supplies are separate on purpose, so field power can be
    switched without dropping the coupler.

    The coupler has a third power contact for earth. A downstream terminal
    can interrupt it. The capacitive coupling to the mounting rail does
    not establish continuity.

    EtherCAT enters on X1 and leaves on X2, RJ45 jacks at 100 Mbit/s. A
    design whose master is outside it leaves X1 open: the type does not
    require it linked.
    """)

# Source: https://infosys.beckhoff.com/content/1033/el10xx_el11xx/1629658507.html
#   point: 1=Input 1  2=Input 3  3=Input 5  4=Input 7
#          5=Input 2  6=Input 4  7=Input 6  8=Input 8
EL1008 = _terminal("EL1008", IO_MODULE, {"signal": "digital", "direction": "input"},
    {"in1": "1", "in2": "5", "in3": "2", "in4": "6",
     "in5": "3", "in6": "7", "in7": "4", "in8": "8"},
    # https://infosys.beckhoff.com/content/1033/el10xx_el11xx/1623207563.html
    bus = mA(90), power = [Consumer("+24 V", "0 V", mA(2), typical = True)] +
        [Consumer(pin, "0 V", mA(3), typical = True, optional = True) for pin in _READING_ORDER],
    does = {"in%d" % n: "input %d, 24 V DC" % n for n in range(1, 9)},
    # Each input reads a contact fed from the +24 V power contact.
    channels = {"ch%d" % n: Channel(DigitalIn24V, feed = "+24 V", sig = point,
                    doc = "input %d, a contact fed from the +24 V power contact" % n)
                for n, point in [(1, "1"), (2, "5"), (3, "2"), (4, "6"), (5, "3"), (6, "7"), (7, "4"), (8, "8")]},
    datasheet = "https://www.beckhoff.com/en-en/products/i-o/ethercat-terminals/el1xxx-digital-input/el1008.html",
    doc = """8-channel digital input, 24 V DC, 3 ms filter, in a 12 mm housing.

    The channels do not run down the housing in order. Input 1 is on terminal
    point 1 and input 2 is on point 5, because the odd channels take the left
    column and the even ones the right.

    A contact in the field is fed from the +24 V power contact and returns to
    the input's own point; the terminal's reference is the 0 V power contact,
    and it draws typically 2 mA plus the load through them. The field side is
    isolated from the E-bus at 500 V.
    """)

# Source: https://infosys.beckhoff.com/content/1033/el20xx_el2124/1636470795.html
#   point: 1=Output 1  2=Output 3  3=Output 5  4=Output 7
#          5=Output 2  6=Output 4  7=Output 6  8=Output 8
_EL2008_OUT = DC(current = mA(500), per = "channel")
EL2008 = _terminal("EL2008", IO_MODULE, {"signal": "digital", "direction": "output", "output_current": [_EL2008_OUT]},
    {"out1": "1", "out2": "5", "out3": "2", "out4": "6",
     "out5": "3", "out6": "7", "out7": "4", "out8": "8"},
    bus = mA(110), power = [Consumer("+24 V", "0 V", mA(15), typical = True),
        Outputs("+24 V", "0 V", _READING_ORDER, each = _EL2008_OUT)],
    does = {"out%d" % n: "output %d, 24 V DC, 0.5 A" % n for n in range(1, 9)},
    # Each output's load returns to the 0 V power contact.
    channels = {"ch%d" % n: Channel(DigitalOut24V, out = point, ret = "0 V",
                    doc = "output %d, 24 V DC, 0.5 A, its load returning to the 0 V power contact" % n)
                for n, point in [(1, "1"), (2, "5"), (3, "2"), (4, "6"), (5, "3"), (6, "7"), (7, "4"), (8, "8")]},
    datasheet = "https://www.beckhoff.com/en-en/products/i-o/ethercat-terminals/el2xxx-digital-output/el2008.html",
    doc = """8-channel digital output, 24 V DC, 0.5 A per channel, in a 12 mm housing.

    Like the matching input terminal, the odd channels take the left column and
    the even ones the right: output 1 is on terminal point 1, output 2 on
    point 5.

    Each output switches the +24 V it takes from the power contacts onto its
    own point. A load returns to the 0 V power contact, so a design that names
    the output but never names that return has not said how the load is wired.
    """)

# Source: https://infosys.beckhoff.com/content/1033/el30xx/11327523339.html
#   point: 1=Input 1  2=+24 V  3=Input 3  4=+24 V
#          5=Input 2  6=+24 V  7=Input 4  8=+24 V
#   The four +24 V points are internally connected to each other.
_LOOPS = [(1, "2", "1"), (2, "4", "5"), (3, "6", "3"), (4, "8", "7")]
_LoopInput = symbol("beckhoff.EL3054.input", size = (96, 64),
    anchors = {"supply": (0, 14), "input": (0, 50)},
    draw = [{"d": "M12 0 H96 V64 H12 Z", "fill": "surface"}, "M0 14 H22 M0 50 H22"],
    text = [{"text": "+24 V", "at": (30, 14), "align": "start"},
            {"text": "4–20 mA", "at": (30, 50), "align": "start"}])

EL3054 = _terminal("EL3054", IO_MODULE, {"signal": "analog", "direction": "input"},
    {"in1": "1", "in2": "5", "in3": "3", "in4": "7",
     "supply1": "2", "supply2": "4", "supply3": "6", "supply4": "8"},
    bus = mA(130), power = [ReturnPath(pin, "0 V") for pin in ["1", "5", "3", "7"]],
    does = {"in%d" % n: "input %d, 4 to 20 mA, at most 40 mA" % n for n in range(1, 5)} |
           {"supply%d" % n: "+24 V supply beside input %d, at most 1 A" % n for n in range(1, 5)},
    # Each loop is supplied from its supply point and returns into its input.
    channels = {"ch%d" % n: Channel(Loop420, p = supply, n = point, doc = "input %d, 4 to 20 mA" % n)
                for n, supply, point in _LOOPS},
    units = {"ch%d" % n: _LoopInput(supply = supply, input = point) for n, supply, point in _LOOPS},
    datasheet = "https://www.beckhoff.com/en-en/products/i-o/ethercat-terminals/el3xxx-analog-input/el3054.html",
    # One net, five points: the +24 V power contact and the four supply points.
    nets = [{"name": "supply", "ports": ["+24 V", "2", "4", "6", "8"]}],
    doc = """4-channel analog input, 4…20 mA, 12 bit, single-ended, in a 12 mm housing.

    Every second terminal point is a +24 V supply point rather than a signal:
    a two-wire transmitter takes its supply from the point beside its channel
    and returns its loop current into the channel's own input. Points 2, 4, 6
    and 8 are one node inside the terminal, fed from the +24 V power contact,
    so any of them will do; the pairing with the channel beside it is a wiring
    convention, not a constraint.

    Each input takes at most 40 mA and each supply point carries at most 1 A.
    Single-ended means the four channels share their reference, so this
    terminal cannot separate two loops that must stay isolated.
    """)

# Source: https://infosys.beckhoff.com/content/1033/el32xx/10048789131.html
#   point: 1=+R1  2=-R1  3=+R3  4=-R3
#          5=+R2  6=-R2  7=+R4  8=-R4
# The RTD terminal is powered from the E-bus and takes nothing from the power
# contacts, so it declares none: they pass through it untouched.
EL3204 = _terminal("EL3204", IO_MODULE, {"signal": "rtd", "direction": "input"},
    {"ch1_p": "1", "ch1_n": "2", "ch2_p": "5", "ch2_n": "6",
     "ch3_p": "3", "ch3_n": "4", "ch4_p": "7", "ch4_n": "8"},
    bus = mA(190),
    does = {"ch%d_%s" % (n, s): "%sR%d, RTD channel %d" % ("+" if s == "p" else "-", n, n)
            for n in range(1, 5) for s in ["p", "n"]},
    channels = {"ch%d" % n: Channel(Rtd2Wire, p = p, n = m, doc = "RTD channel %d, two-wire" % n)
                for n, p, m in [(1, "1", "2"), (2, "5", "6"), (3, "3", "4"), (4, "7", "8")]},
    contacts = False,
    nets = [{"name": "agnd", "ports": ["2", "6", "4", "8"]}],
    datasheet = "https://www.beckhoff.com/en-en/products/i-o/ethercat-terminals/el3xxx-analog-input/el3204.html",
    doc = """4-channel resistance-sensor input, Pt100 and relatives, 16 bit, in a 12 mm housing.

    Each channel is a pair of current-carrying points, +R and -R, and the four
    pairs are not in column order: channel 1 is on points 1 and 2, channel 2 on
    5 and 6, channel 3 on 3 and 4, channel 4 on 7 and 8.

    This is the two-wire connection. The terminal measures the whole loop, so
    the resistance of the two wires is added to the sensor's; compensating for
    it is a configuration decision, and a three- or four-wire sensor needs a
    terminal that has the sense points to accept one. Sensor types Pt100,
    Pt200, Pt500, Pt1000, Ni100, Ni120 and Ni1000 are supported, with a
    measuring current of typically under 0.5 mA. Power comes from the E-bus.
    """)

# Source: https://www.beckhoff.com/en-en/products/i-o/ethercat-terminals/el9xxx-system/el9187.html
EL9187 = _terminal("EL9187", SYSTEM_TERMINAL, {},
    {"p1": "1", "p2": "5", "p3": "2", "p4": "6",
     "p5": "3", "p6": "7", "p7": "4", "p8": "8"},
    passive = True,
    does = {"p%d" % n: "0 V, on the 0 V power contact" for n in range(1, 9)},
    datasheet = "https://www.beckhoff.com/en-en/products/i-o/ethercat-terminals/el9xxx-system/el9187.html",
    nets = [{"name": "0v", "ports": ["0 V", "1", "2", "3", "4", "5", "6", "7", "8"]}],
    doc = """0 V potential distribution terminal: eight front points on the 0 V power contact.

    All eight terminal points and the 0 V power contact are one node, so this
    is where the returns of a block's field wiring land instead of on a
    separate strip. The +24 V power contact passes through without reaching the
    front. Rated at up to 10 A.
    """)

# Source: https://www.beckhoff.com/en-us/products/i-o/ethercat-terminals/el-ed9xxx-system/el9011.html
# The page states a housing width of 5 mm. Height and depth are from
# Beckhoff's technical drawing "EL9011 Endkappe / Bus end cover" (document
# 0000011001, 10.11.2021), in the download finder:
# https://www.beckhoff.com/en-us/support/download-finder/search-result/?download_group=37409417
# It gives 100 mm high, 33.6 mm deep and 5 mm thick, 7.7 mm with the hooks
# that reach into the last terminal; the STEP model in the same download
# group has the same extents.
EL9011 = ComponentType("beckhoff.EL9011", parent = SYSTEM_TERMINAL,
    aspects = Power(RailEnd("E-bus")),
    part = Part(manufacturer = "Beckhoff", mpn = "EL9011",
        width = mm(5), height = mm(100), depth = mm(33.6)),
    datasheet = "https://www.beckhoff.com/en-us/products/i-o/ethercat-terminals/el-ed9xxx-system/el9011.html",
    doc = """Bus end cap, closing the E-bus and the power contacts at the right of a block.

    It carries no connection. It is in the graph because it is in the cabinet:
    a block without one is not finished, and a parts list that omits it is
    wrong. It is a plate 5 mm thick, 100 mm high like the terminals it closes,
    and 33.6 mm deep, so it stands well back from their fronts.
    """)

# Source: https://infosys.beckhoff.com/content/1033/el600x_el602x/1718703371.html
#   point: 1=TxD+  5=TxD-  2=RxD+  6=RxD-  3,7=GND  4,8=Shield
# Dimensions (W x H x D) 12 mm x 100 mm x 68 mm, from the product page. It is
# powered from the E-bus and draws on no power contact. In RS485 mode the
# transmit and receive lines are connected to one another, by the wiring: a
# sheet puts TxD+ and RxD+ on one net, TxD- and RxD- on another.
EL6021 = _terminal("EL6021", IO_MODULE, {"signal": "serial", "direction": "input/output"},
    {"tx_p": "1", "tx_n": "5", "rx_p": "2", "rx_n": "6", "gnd": "3", "gnd2": "7", "shield": "4", "shield2": "8"},
    # https://infosys.beckhoff.com/content/1033/el600x_el602x/1718426763.html
    bus = mA(170),
    does = {"tx_p": "TxD+, transmit +; RS485: joined to RxD+ by the wiring",
            "tx_n": "TxD-, transmit -; RS485: joined to RxD- by the wiring",
            "rx_p": "RxD+, receive +", "rx_n": "RxD-, receive -",
            "gnd": "signal ground, bridged to point 7", "gnd2": "signal ground, bridged to point 3",
            "shield": "shield, bridged to point 8", "shield2": "shield, bridged to point 4"},
    datasheet = "https://www.beckhoff.com/en-us/products/i-o/ethercat-terminals/el-ed6xxx-communication/el6021.html",
    contacts = False,
    nets = [{"name": "gnd", "ports": ["3", "7"]}, {"name": "shield", "ports": ["4", "8"]}],
    doc = """Serial interface, one RS422/RS485 channel, 2400 to 115,200 baud, in a 12 mm housing.

    Ground is bridged inside between points 3 and 7, and the shield between
    4 and 8. In RS485 mode the transmit and receive lines are joined by the
    wiring, so a half-duplex pair lands on TxD+ and RxD+, and TxD- and RxD-.
    """)

# --- EtherCAT Box ------------------------------------------------------------------
load("@pf/drawing.star", "representation", "symbol")
load("@pf/representations.star", "circular_contacts", "circular_face")
load("@pf/harness.star", "CableType", "Conductor")
load("@pf/terminations.star", "Crimp")
load("@pf/specs.star", "Mating", "face_id")
load("@pf/symbols.star", "circular_connector", "face_glyph")
load("@hardware/m12.star", "m12_contacts", "m12_face", "m12_key")

_EP2028 = "https://www.beckhoff.com/en-us/products/i-o/ethercat-box/epxxxx-industrial-housing/ep2xxx-digital-output/ep2028-0032.html"
_EP2028_PINS = "https://infosys.beckhoff.com/content/1033/ep20xx_ep28xx/1143596939.html"
# The Information System's EtherCAT Box documentation for the EP20xx, chapter
# Mounting and connection, Connections: the EtherCAT sockets' pins, and the
# supply voltages' pins with the statement that power IN and OUT are bridged.
_EP_ETHERCAT = "https://infosys.beckhoff.com/content/1033/ep20xx_ep28xx/8287005963.html"
_EP_SUPPLY = "https://infosys.beckhoff.com/content/1033/ep20xx_ep28xx/12125453067.html"
# The product page's picture of the box, beside its connection diagram: the
# front as it is marked, X40 and X41 at the top, X01 to X04 down the left
# and X05 to X08 down the right, X60 and X61 at the bottom.
_EP2028_PHOTO = "https://multimedia.beckhoff.com/media/ep2028-0032__web.jpg.webp"

# A 7/8"-16UN 5-pin power connector, as Beckhoff names the EtherCAT Box's
# supply connectors; the pins are numbered as its pin assignment numbers them.
_SEVEN_EIGHTHS = "7/8\"-16UN 5-pin"

# Where the 7/8" contacts stand on the plug, looking at it with its key at
# the top, in mm, x across and y up: the numbering is Beckhoff's drawing of
# the feed-in plug (`_EP_SUPPLY`), 1 at the upper left, 5 upper right, 2
# left, 4 right, 3 at the bottom; the positions are read off the photo of
# the box (`_EP2028_PHOTO`) to about half a millimetre. The socket is the
# plug's mirror image, as Beckhoff draws it.
_SEVEN_EIGHTHS_PLUG = {"1": (-4.0, 2.4), "2": (-3.85, -2.2), "3": (0.0, -4.5), "4": (3.85, -2.2), "5": (4.0, 2.4)}

def _seven_eighths_face(prefix, parameter, gender, role = "receptacle"):
    """A box's 7/8" power connector: pins 1 to 5, its mating record and
    where its contacts stand. Beckhoff calls the male one a plug and the
    female one a socket; on the box both are receptacles, and a cordset end
    is the plug that meets them."""
    cavities = [str(n + 1) for n in range(5)]
    return {
        "pins": {parameter + c: prefix + c for c in cavities},
        "mating": Mating(face = [prefix + c for c in cavities], family = _SEVEN_EIGHTHS,
            role = role, cavities = cavities,
            mates_with = [face_id(_SEVEN_EIGHTHS, "plug" if role == "receptacle" else "receptacle")],
            correspondence = {c: c for c in cavities}, gender = gender,
            arrangement = "7/8\" 5-pin", source = _EP_SUPPLY),
        "contacts": [(c, -_SEVEN_EIGHTHS_PLUG[c][0] if gender == "female" else _SEVEN_EIGHTHS_PLUG[c][0],
                      _SEVEN_EIGHTHS_PLUG[c][1]) for c in cavities],
    }

# The front, in mm from its top left corner, read off the product picture
# (`_EP2028_PHOTO`) against the stated 60 x 150 mm housing, to about a
# millimetre: the two columns of connectors at 15 and 45 mm across, the M8
# sockets 8.7 mm down, the M12 sockets every 21.8 mm from 32.1 mm, the 7/8"
# connectors 127.5 mm down. Beckhoff's drawing of X01 and X02 on the box
# (`_EP2028_PINS`) turns each M12 socket so its key is at the upper right:
# pin 1 at the top, 2 right, 3 bottom, 4 left.
_COLUMNS = [15.0, 45.0]
_M12_ROWS = [32.1, 53.9, 75.7, 97.5]
_M8_ROW = 8.7
_POWER_ROW = 127.5
_SOCKET_TURN = 45

def _front(sockets, ethercat, power):
    """The box's front: the housing, its fixing holes, and every connector
    with its contacts where they stand, each a region on its own pin."""
    draw = [{"d": "M 0 0 H 60 V 150 H 0 Z", "fill": "surface"},
            # The EtherCAT strip at the top, the eight socket cells, the power strip.
            "M 0 17.8 H 60 M 0 39.6 H 60 M 0 61.4 H 60 M 0 83.2 H 60 M 0 105 H 60 M 30 17.8 V 105"]
    regions = {}
    holes = [(29.4, 3.8, 2.25), (56.4, 3.1, 1.75), (29.1, 146.0, 2.25), (3.1, 146.8, 1.75)]
    leds = [(5.5, 12.6), (29.6, 13.1), (53.9, 12.6), (21.7, 111.2), (37.7, 111.2)]
    fields = [(24.7, 109.1, 9.8, 5.2)]
    for n, socket in enumerate(sockets):
        x, top = _COLUMNS[n // 4], 17.8 + 21.8 * (n % 4)
        left = x - 15.0
        leds = leds + [(left + 3.8, top + 8.4), (left + 25.9, top + 8.4)]
        fields = fields + [(left + 1.0, top + 1.9, 9.8, 4.4), (left + 18.4, top + 1.9, 10.0, 4.4)]
    draw.append(" ".join(["M %s %s a %s %s 0 1 0 %s 0 a %s %s 0 1 0 %s 0" % (x - r, y, r, r, 2 * r, r, r, -2 * r)
                          for x, y, r in holes]))
    draw.append({"d": " ".join(["M %s %s h %s v %s h %s Z" % (x, y, w, h, -w) for x, y, w, h in fields]),
                 "fill": "surface"})
    draw.append(" ".join(["M %s %s a 0.8 0.8 0 1 0 1.6 0 a 0.8 0.8 0 1 0 -1.6 0" % (x - 0.8, y) for x, y in leds]))
    placed = [(s, (_COLUMNS[n // 4], _M12_ROWS[n % 4]), 14.0, 12.0, 1.05, 0.75,
               m12_contacts("A", 5, "female", turn = _SOCKET_TURN), m12_key(turn = _SOCKET_TURN), "female")
              for n, s in enumerate(sockets)]
    placed = placed + [(s, (_COLUMNS[n], _M8_ROW), 10.0, 8.0, 0.6, 0.45,
                        m12_contacts("A", 4, "female", size = "M8"), None, "female")
                       for n, s in enumerate(ethercat)]
    placed = placed + [(s, (_COLUMNS[n], _POWER_ROW), 24.0, 22.2, 1.3, 1.0,
                        _seven_eighths_face(s + ".", s, gender)["contacts"], (0, 1), gender)
                       for n, (s, gender) in enumerate(power)]
    for name, centre, bezel, rim, region, contact, contacts, key, gender in placed:
        draw.append(" ".join(["M %s %s a %s %s 0 1 0 %s 0 a %s %s 0 1 0 %s 0" % (
            centre[0] - bezel / 2, centre[1], bezel / 2, bezel / 2, bezel, bezel / 2, bezel / 2, -bezel)]))
        art = circular_contacts(contacts, centre, gender, rim = rim, key = key, contact = contact,
                                region = region, prefix = name + ".")
        draw = draw + art["draw"]
        # An EtherCAT socket is one jack, so one region over its bezel; the
        # others are a region per contact.
        regions = regions | ({name: {"circle": (centre[0], centre[1], bezel / 2)}} if name in ethercat
                             else art["regions"])
    return representation("beckhoff.EP2028-0032.front", kind = "mating-face", label = "Front", units = "mm",
        size = (60, 150), draw = draw, regions = regions,
        source = "the product picture's front (" + _EP2028_PHOTO + ") against the stated 60 x 150 mm housing, " +
                 "to about a millimetre; the contacts as the M12, M8 and 7/8\" faces place them",
        doc = """The box's front as it is marked: EtherCAT in on X40 and out on
        X41 at the top, the output sockets X01 to X04 down the left and X05 to
        X08 down the right, each with its label fields and LEDs, and the 7/8"
        supply in on X60 and out on X61 at the bottom.""")

def _symbol(sockets, ethercat, power):
    """The box on a circuit diagram: its connectors as their faces, in its
    front's two columns, the left column's contacts wired at the left and
    the right's at the right; in at the top left, out at the top right."""
    pitch, stub, width = 20, 44, 220
    columns = [[(ethercat[0], 4, "M8")] + [(s, 5, "M12") for s in sockets[:4]] + [(power[0][0], 5, "7/8")],
               [(ethercat[1], 4, "M8")] + [(s, 5, "M12") for s in sockets[4:]] + [(power[1][0], 5, "7/8")]]
    gaps = [12, 8, 8, 8, 12]
    anchors, rows, draw, bands = {}, [], [], []
    for side, column in enumerate(columns):
        y = 16
        for n, (name, count, size) in enumerate(column):
            ys = [y + pitch / 2 + pitch * i for i in range(count)]
            at = 0 if side == 0 else width
            # An EtherCAT socket is one jack, met by one link at its middle;
            # the others meet a wire at each contact.
            if size == "M8":
                middle = (ys[0] + ys[-1]) / 2
                anchors = anchors | {name: (at, middle)}
                rows.append("M %d %d H %d" % (at, middle, stub if side == 0 else width - stub))
            else:
                anchors = anchors | {"%s.%d" % (name, i + 1): (at, ys[i]) for i in range(count)}
                rows.append(" ".join(["M %d %d H %d" % (at, row, stub if side == 0 else width - stub) for row in ys]))
            centre = (stub + 30 if side == 0 else width - stub - 30, (ys[0] + ys[-1]) / 2)
            if size == "M12":
                contacts, key, radius, gender = m12_contacts("A", 5, "female", turn = _SOCKET_TURN), m12_key(turn = _SOCKET_TURN), 26, "female"
                share = 6.0
            elif size == "M8":
                contacts, key, radius, gender, share = m12_contacts("A", 4, "female", size = "M8"), None, 20, "female", 4.0
            else:
                gender = power[side][1]
                contacts, key, radius, share = _seven_eighths_face("", "", gender)["contacts"], (0, 1), 34, 11.1
            draw = draw + face_glyph(centre, radius, [(x / share, y / share) for _, x, y in contacts], gender, key)
            if side == 0 and n < len(column) - 1:
                bands.append(ys[-1] + pitch / 2 + gaps[n] / 2)
            y = ys[-1] + pitch / 2 + (gaps[n] if n < len(gaps) else 0)
        height = y + 16
    # The strips the front is divided into: EtherCAT, the outputs, power.
    lines = "M %d %d H %d M %d %d H %d" % (stub, bands[0], width - stub, stub, bands[-1], width - stub)
    return symbol("beckhoff.EP2028-0032", size = (width, height),
        draw = [{"d": "M %d 0 H %d V %d H %d Z" % (stub, width - stub, height, stub), "fill": "surface"}, lines] +
               rows + draw,
        anchors = anchors,
        doc = """The EP2028-0032 as its front reads: X40 and X41, EtherCAT in and
        out, at the top; X01 to X04 down the left and X05 to X08 down the
        right, each an M12 socket drawn with its key and its five contacts;
        the 7/8" supply in on X60 and passed on from X61 at the bottom.""")

def _ep2028_0032():
    """EP2028-0032: eight M12 output sockets X01 to X08, one output each on
    pin 4, +24 V UP on pin 1, GNDP on pin 3, FE on pin 5; pin 2 of each socket
    carries the output of its neighbour, X01 with X02 and on. EtherCAT in and
    out on M8 4-pin sockets X40 and X41, the supply fed in on a 7/8" plug,
    X60, and passed on from a 7/8" socket, X61."""
    sockets = ["X0%d" % (n + 1) for n in range(8)]
    ethercat = ["X40", "X41"]
    power = [("X60", "male"), ("X61", "female")]
    pins = {}
    faces = []
    # What each socket pin carries, from the Beckhoff Information System's
    # pin assignment; pin 2 carries the output of the socket's neighbour.
    does = {"1": "+24 V UP", "3": "GNDP", "4": "output", "5": "FE"}
    for n, socket in enumerate(sockets):
        face = m12_face("A", 5, "female", "receptacle", prefix = socket + ".", parameter = socket.lower())
        neighbour = sockets[n + 1 if n % 2 == 0 else n - 1]
        pins = pins | {parameter: Pin(marking, doc = ("output of " + neighbour) if marking.endswith(".2")
                                       else does[marking.split(".")[-1]])
                       for parameter, marking in face["pins"].items()}
        faces.append(face["mating"])
    # EtherCAT in and out: a jack each, an M8 4-pin A-coded socket, shielded,
    # as the product page states ("Bus interface 2 x M8 socket, 4-pin,
    # A-coded, shielded"); 100BASE-TX, as EtherCAT runs. Its pins, Tx+ on 1,
    # Rx+ on 2, Rx- on 3, Tx- on 4, are inside the cord plugged into it.
    jacks = {name.lower(): Jack(name, face = M8_A, speed = FAST_ETHERNET, shielded = True, doc = way)
             for name, way in [("X40", "EtherCAT in"), ("X41", "EtherCAT out")]}
    # The supply: fed in on a 7/8" plug, passed on from a 7/8" socket.
    supply = {"1": "GNDP, ground of UP", "2": "GNDS, ground of US", "3": "FE, functional earth",
              "4": "+24 V US, control voltage", "5": "+24 V UP, peripheral voltage"}
    for (name, gender), way in zip(power, ["supply in", "supply passed on"]):
        face = _seven_eighths_face(name + ".", name.lower(), gender)
        pins = pins | {parameter: Pin(marking, supply = name if name == "X60" else None,
                                      doc = way + ", " + supply[marking.split(".")[-1]])
                       for parameter, marking in face["pins"].items()}
        faces.append(face["mating"])
    fed = [name + "." for name, _ in power]
    channels = {"out%d" % (n + 1): Channel(DigitalOut24V, out = s + ".4", ret = s + ".3",
                    doc = "output %d on socket %s, pin 4, its return GNDP on pin 3" % (n + 1, s))
                for n, s in enumerate(sockets)}
    # Power IN and OUT are bridged inside, and the outputs' UP, GNDP and FE
    # are the supply's; GNDS and GNDP are isolated from each other.
    nets = [{"name": "UP", "ports": [s + ".1" for s in sockets] + [p + "5" for p in fed]},
            {"name": "GNDP", "ports": [s + ".3" for s in sockets] + [p + "1" for p in fed]},
            {"name": "FE", "ports": [s + ".5" for s in sockets] + [p + "3" for p in fed]},
            {"name": "US", "ports": [p + "4" for p in fed]},
            {"name": "GNDS", "ports": [p + "2" for p in fed]}]
    for n in range(0, 8, 2):
        a, b = sockets[n], sockets[n + 1]
        nets.append({"name": "%s-%s.out" % (a, b), "ports": [a + ".2", b + ".4"]})
        nets.append({"name": "%s-%s.out" % (b, a), "ports": [b + ".2", a + ".4"]})
    us = DC(current = mA(130), typical = True, per = "US")
    up = DC(current = mA(20), typical = True, per = "UP")
    channel = DC(current = A(2.8), per = "channel")
    bank = DC(current = A(16), per = "bank", ambient = degC(40))
    return ComponentType("beckhoff.EP2028-0032", parent = IO_MODULE,
        # https://infosys.beckhoff.com/content/1033/ep20xx_ep28xx/1143493387.html
        aspects = Power(Consumer("X60.4", "X60.2", us),
            Consumer("X60.5", "X60.1", up),
            Outputs("X60.5", "X60.1", [s + ".4" for s in sockets], each = channel, total = bank, at = bank["ambient"])),
        pins = pins | channels,
        jacks = jacks,
        nets = nets,
        mating = {"faces": [{"ports": f["face"]} | {k: v for k, v in f.items() if k != "face"} for f in faces]},
        representations = [_front(sockets, ethercat, power)],
        symbol = _symbol(sockets, ethercat, power),
        part = Part(signal = "digital", direction = "output", manufacturer = "Beckhoff", mpn = "EP2028-0032",
            supply = [us, up], output_current = [channel, bank],
            width = mm(60), height = mm(150), depth = mm(26.5), protection = "IP65/66/67", datasheet = _EP2028),
        datasheet = _EP2028,
        doc = """EtherCAT Box, eight digital outputs, 24 V DC, 2.8 A each, 16 A in all, one per M12 socket.

        Sockets X01 to X08 are M12 5-pin A-coded, X01 to X04 down the left
        of the front and X05 to X08 down the right; the pin assignment is the
        Beckhoff Information System's for this box (pins 2 and 4 of each pair
        of sockets are joined inside). EtherCAT enters on X40 and leaves on
        X41, jacks of M8 4-pin A-coded sockets, Tx+ on 1, Rx+ on 2, Rx- on 3,
        Tx- on 4: a link each, the cord plugged in carries the pins. Power
        is fed in on X60, a 7/8" plug, and passed on from X61, a 7/8" socket,
        bridged inside: GNDP on 1, GNDS on 2, FE on 3, US on 4, UP on 5. The
        outputs are supplied from UP; GNDS and GNDP are isolated. 60 x 150 x
        26.5 mm, IP65/66/67.
        """)

"""EP2028-0032: EtherCAT Box, 8 digital outputs at 2.8 A on M12 sockets."""
EP2028_0032 = _ep2028_0032()

# Beckhoff's wiring diagram numbers the cores by contact. The socket is
# moulded onto the cord and has no separate bill line.
_ZK2030 = "https://download.beckhoff.com/download/document/io/accessories/zk2030-1200-0xxx_en.pdf"
_CORES = {"1": "BK", "2": "BU", "3": "GY", "4": "BN", "5": "WH"}
_SOCKET = _seven_eighths_face("face.", "face", "female", role = "plug")
ZK2030_1200_SOCKET = ComponentType("beckhoff.ZK2030_1200_SOCKET",
    pins = _SOCKET["pins"] | {"back" + c: "back." + c for c in _CORES},
    nets = [{"name": c, "ports": ["face." + c, "back." + c]} for c in _CORES],
    mating = _SOCKET["mating"],
    landing = {"back" + c: Landing(gauge = [mm2(1.5)], contact = Crimp(), source = _ZK2030) for c in _CORES},
    representations = [circular_face("beckhoff.ZK2030.face", _SOCKET["contacts"], "female", 26,
        key = (0, 1), source = _ZK2030 + ", contact positions mirrored from the box inlet")],
    symbol = circular_connector("beckhoff.ZK2030", list(_CORES), [([(x, y) for c, x, y in _SOCKET["contacts"]], "female", (0, 1))]),
    doc = """The five-pin 7/8" socket of a ZK2030-1200 power cable.""")

ZK2030_1200_0150 = CableType("beckhoff.ZK2030_1200_0150",
    conductors = {c: Conductor(colour, mm2(1.5), stranding = "fine") for c, colour in _CORES.items()},
    jacket = "PUR", diameter = mm(7.8), moulded = True,
    part = Part(manufacturer = "Beckhoff", mpn = "ZK2030-1200-0150", length = mm(15000)),
    datasheet = _ZK2030,
    doc = """15 m power cable with a straight five-pin 7/8" socket and an open end.""")

