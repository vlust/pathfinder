"""Beckhoff EtherCAT Terminals, as their own documentation states them.

A pin here is a terminal point printed on the housing, and every point map is
the manufacturer's connection table, cited on the type it belongs to. The
numbering runs 1 to 4 down the left column and 5 to 8 down the right; what a
point carries does not follow that order, so the pin parameters name the
channel and the marking stays what the housing says.

The three power contacts that run through a terminal block are pins too. A
sensor supply crossing the block is a connection like any other, and a design
that never says where a load returns has not said how it is wired. A terminal
whose contacts only pass through does not declare them, because it does not
use them.

What is deliberately absent: the two RJ45 ports on the coupler. An EtherCAT
port is eight conductors and a screen, not one node, and nothing here
states their pinout. The E-bus that carries the terminals' own communication
is internal to the block and is not a wired connection either.
"""
load("@pf/components.star", "ComponentType")
load("@pf/specs.star", "Form", "Landing", "UNLIMITED")
load("@pf/terminations.star", "Bare")
load("@hardware/ferrules.star", "FERRULES")
load("@pf/representations.star", "terminal_face")

# The connection level of a 12 mm terminal, read as it is printed: point 1 at
# the top left, 5 at the top right. The housing is the datasheet's
# "Dimensions (W x H x D)": 12 mm x 100 mm x 68 mm, the same on every 12 mm
# terminal used here.
_HOUSING = (12.0, 100.0)
_DEPTH = 68.0
_READING_ORDER = ["1", "5", "2", "6", "3", "7", "4", "8"]

# Every EtherCAT Terminal carries the same three power contacts along the
# block, behind the terminal points. They are one contact each: the knife
# passes straight through, so the terminals on a rail sit at one node.
def _power_contacts():
    return {"pc_24v": "+24 V", "pc_0v": "0 V", "pc_pe": "PE"}

# The power contacts join the next terminal by mounting it, never by a wire.
_POWER_CONTACTS = ["+24 V", "0 V", "PE"]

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

def _terminal(mpn, kind, points, doc, datasheet, contacts = True,
              nets = [], housing = _HOUSING, order = _READING_ORDER):
    """One EtherCAT Terminal: its own points, plus the contacts it draws on.

    `points` maps a parameter to the terminal point it lands on, which is
    the manufacturer's connection table read the other way round.
    """
    ports = {parameter: point for parameter, point in points.items()}
    return ComponentType("beckhoff." + mpn,
        pins = ports | (_power_contacts() if contacts else {}),
        # The width is the housing's, which is what the terminal takes of
        # the rail.
        part = Part(kind = kind, manufacturer = "Beckhoff", mpn = mpn,
            width = mm(housing[0]), height = mm(housing[1]), depth = mm(_DEPTH)),
        datasheet = datasheet, nets = nets, doc = doc,
        construction = _POWER_CONTACTS if contacts else [],
        landing = {parameter: _POINT for parameter in points},
        representations = [terminal_face("beckhoff." + mpn, order, housing,
            source = "terminal point numbering from the Beckhoff documentation; " +
                     "the points are spread evenly inside the stated housing, which is not a manufacturer drawing")])

# Source: https://infosys.beckhoff.com/content/1033/ek110x_ek15xx/1880439691.html
# Dimensions (W x H x D) 44 mm x 100 mm x 68 mm, read from the product page
# https://www.beckhoff.com/en-us/products/i-o/ethercat-terminals/ek-ec1xxx-bk1xx0-ethercat-coupler/ek1100.html
# The coupler's two supplies are named by its own diagnostic LEDs: Us feeds the
# coupler and the E-bus, Up feeds the power contacts. Beckhoff does not publish
# a numbered terminal point table for them, so the markings here are those
# names rather than invented numbers.
EK1100 = ComponentType("beckhoff.EK1100",
    pins = {
        "us_p": "Us +24 V", "us_n": "Us 0 V",
        "up_p": "Up +24 V", "up_n": "Up 0 V",
    } | _power_contacts(),
    part = Part(kind = "ethercat-bus-coupler", manufacturer = "Beckhoff", mpn = "EK1100",
        width = mm(44), height = mm(100), depth = mm(68)),
    datasheet = "https://www.beckhoff.com/en-us/products/i-o/ethercat-terminals/ek-ec1xxx-bk1xx0-ethercat-coupler/ek1100.html",
    nets = [["Up +24 V", "+24 V"], ["Up 0 V", "0 V"]],
    construction = _POWER_CONTACTS,
    landing = {pin: _POINT for pin in ["us_p", "us_n", "up_p", "up_n"]},
    doc = """EtherCAT Bus Coupler, 24 V DC, feeding the power contacts of the block to its right.

    Us is the coupler's own supply and the source of the E-bus, which can give
    the terminals behind it at most 5 V / 2 A. Up is a separate supply, and it
    is the one that reaches the field: it lands on the +24 V and 0 V power
    contacts, which run through every terminal on the block at up to 24 V DC
    and 10 A. The two supplies are separate on purpose, so field power can be
    switched without dropping the coupler.

    The PE power contact is a third contact on the same block. Its connection
    to the mounting rail is mechanical and is not stated here as a pin.

    The two RJ45 ports are not declared. This type says nothing about EtherCAT
    topology, only about the nets that leave the coupler on wire.
    """)

# Source: https://infosys.beckhoff.com/content/1033/el10xx_el11xx/1629658507.html
#   point: 1=Input 1  2=Input 3  3=Input 5  4=Input 7
#          5=Input 2  6=Input 4  7=Input 6  8=Input 8
EL1008 = _terminal("EL1008", "digital-input-terminal",
    {"in1": "1", "in2": "5", "in3": "2", "in4": "6",
     "in5": "3", "in6": "7", "in7": "4", "in8": "8"},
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
EL2008 = _terminal("EL2008", "digital-output-terminal",
    {"out1": "1", "out2": "5", "out3": "2", "out4": "6",
     "out5": "3", "out6": "7", "out7": "4", "out8": "8"},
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
EL3054 = _terminal("EL3054", "analog-input-terminal",
    {"in1": "1", "in2": "5", "in3": "3", "in4": "7",
     "supply1": "2", "supply2": "4", "supply3": "6", "supply4": "8"},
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
EL3204 = _terminal("EL3204", "rtd-input-terminal",
    {"ch1_p": "1", "ch1_n": "2", "ch2_p": "5", "ch2_n": "6",
     "ch3_p": "3", "ch3_n": "4", "ch4_p": "7", "ch4_n": "8"},
    contacts = False,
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
EL9187 = _terminal("EL9187", "potential-distribution-terminal",
    {"p1": "1", "p2": "5", "p3": "2", "p4": "6",
     "p5": "3", "p6": "7", "p7": "4", "p8": "8"},
    datasheet = "https://www.beckhoff.com/en-en/products/i-o/ethercat-terminals/el9xxx-system/el9187.html",
    nets = [{"name": "0v", "ports": ["0 V", "1", "2", "3", "4", "5", "6", "7", "8"]}],
    doc = """0 V potential distribution terminal: eight front points on the 0 V power contact.

    All eight terminal points and the 0 V power contact are one node, so this
    is where the returns of a block's field wiring land instead of on a
    separate strip. The +24 V power contact passes through without reaching the
    front. Rated at up to 10 A.
    """)

# Source: https://www.beckhoff.com/en-us/products/i-o/ethercat-terminals/el-ed9xxx-system/el9011.html
# The page states a housing width of 5 mm and no height or depth.
EL9011 = ComponentType("beckhoff.EL9011",
    part = Part(kind = "bus-end-cap", manufacturer = "Beckhoff", mpn = "EL9011", width = mm(5)),
    datasheet = "https://www.beckhoff.com/en-us/products/i-o/ethercat-terminals/el-ed9xxx-system/el9011.html",
    doc = """Bus end cap, closing the E-bus and the power contacts at the right of a block.

    It carries no connection. It is in the graph because it is in the cabinet:
    a block without one is not finished, and a parts list that omits it is
    wrong. It is 5 mm wide; Beckhoff states no height for it, so a layout
    knows how much rail it takes and not how tall it stands.
    """)
