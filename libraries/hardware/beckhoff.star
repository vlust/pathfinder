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
load("@pf/components.star", "ComponentType", "Pin")
load("@pf/specs.star", "Form", "Landing", "UNLIMITED")
load("@pf/terminations.star", "Bare")
load("@hardware/ferrules.star", "FERRULES")
load("@pf/representations.star", "terminal_face")
load("@pf/sim.star", "Behaviour", "Channel", "Device", "Model")
load("@hardware/interfaces.star", "AnalogOut10V", "DigitalIn24V", "DigitalOut24V", "Loop420")

# The connection level of a 12 mm terminal, read as it is printed: point 1 at
# the top left, 5 at the top right. The housing is the datasheet's
# "Dimensions (W x H x D)": 12 mm x 100 mm x 68 mm, the same on every 12 mm
# terminal used here.
_HOUSING = (12.0, 100.0)
_DEPTH = 68.0
_READING_ORDER = ["1", "5", "2", "6", "3", "7", "4", "8"]

# Every EtherCAT Terminal carries the same three power contacts along the
# block, behind the terminal points. They are one contact each: the knife
# passes straight through, so the terminals on a rail sit at one node. The
# coupler's Up feeds the +24 V and 0 V contacts (its documentation, below).
def _power_contacts():
    return {"pc_24v": Pin("+24 V", doc = "+24 V power contact, fed by the coupler's Up"),
            "pc_0v": Pin("0 V", doc = "0 V power contact, fed by the coupler's Up"),
            "pc_pe": Pin("PE", doc = "PE power contact")}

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
              nets = [], housing = _HOUSING, order = _READING_ORDER, does = {}, device = None, model = None,
              point = _POINT, columns = 2):
    """One EtherCAT Terminal: its own points, plus the contacts it draws on.

    `points` maps a parameter to the terminal point it lands on, which is
    the manufacturer's connection table read the other way round; `does`
    maps a parameter to what that table says its point is.
    """
    ports = {parameter: Pin(point, doc = does[parameter]) if parameter in does else point
             for parameter, point in points.items()}
    return ComponentType("beckhoff." + mpn,
        pins = ports | (_power_contacts() if contacts else {}),
        # The width is the housing's, which is what the terminal takes of
        # the rail.
        part = Part(kind = kind, manufacturer = "Beckhoff", mpn = mpn,
            width = mm(housing[0]), height = mm(housing[1]), depth = mm(_DEPTH)),
        datasheet = datasheet, nets = nets, doc = doc, device = device, model = model,
        construction = _POWER_CONTACTS if contacts else [],
        landing = {parameter: point for parameter in points},
        # The front: status LEDs at the top, the eight spring-loaded points
        # in two columns below them, each a conductor opening with its
        # release above. Where they sit inside the stated housing is drawn,
        # not measured: no page read states their positions.
        representations = [terminal_face("beckhoff." + mpn, order, housing, columns = columns, span = (0.3, 0.97),
            leds = len(points) if len(points) <= 8 else 8,
            source = "terminal point numbering from the Beckhoff documentation; " +
                     "the points are drawn in their columns below the LEDs inside the stated housing; " +
                     "no page read states their positions")])

# Source: https://infosys.beckhoff.com/content/1033/ek110x_ek15xx/1880439691.html
# Dimensions (W x H x D) 44 mm x 100 mm x 68 mm, read from the product page
# https://www.beckhoff.com/en-us/products/i-o/ethercat-terminals/ek-ec1xxx-bk1xx0-ethercat-coupler/ek1100.html
# The coupler's two supplies are named by its own diagnostic LEDs: Us feeds the
# coupler and the E-bus, Up feeds the power contacts. Beckhoff does not publish
# a numbered terminal point table for them, so the markings here are those
# names rather than invented numbers.
EK1100 = ComponentType("beckhoff.EK1100",
    pins = {
        "us_p": Pin("Us +24 V", doc = "supply of the coupler and the E-bus, +24 V"),
        "us_n": Pin("Us 0 V", doc = "supply of the coupler and the E-bus, 0 V"),
        "up_p": Pin("Up +24 V", doc = "supply of the power contacts, +24 V, up to 10 A"),
        "up_n": Pin("Up 0 V", doc = "supply of the power contacts, 0 V"),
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
    does = {"in%d" % n: "input %d, 24 V DC" % n for n in range(1, 9)},
    # Each input reads a contact fed from the +24 V power contact.
    device = Device(channels = {"in%d" % n: Channel(DigitalIn24V, feed = "+24 V", sig = point)
                                for n, point in [(1, "1"), (2, "5"), (3, "2"), (4, "6"), (5, "3"), (6, "7"), (7, "4"), (8, "8")]}),
    model = Model(electrical = Behaviour("PF.Devices.EL1008", ports = {
        "in1": "1", "in2": "5", "in3": "2", "in4": "6", "in5": "3", "in6": "7", "in7": "4", "in8": "8", "zero": "0 V"})),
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
    does = {"out%d" % n: "output %d, 24 V DC, 0.5 A" % n for n in range(1, 9)},
    # Each load returns to the 0 V power contact.
    device = Device(channels = {"out%d" % n: Channel(DigitalOut24V, out = point, ret = "0 V")
                                for n, point in [(1, "1"), (2, "5"), (3, "2"), (4, "6"), (5, "3"), (6, "7"), (7, "4"), (8, "8")]}),
    model = Model(electrical = Behaviour("PF.Devices.EL2008", ports = {
        "out1": "1", "out2": "5", "out3": "2", "out4": "6", "out5": "3", "out6": "7", "out7": "4", "out8": "8",
        "sup": "+24 V", "zero": "0 V"})),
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
    does = {"in%d" % n: "input %d, 4 to 20 mA, at most 40 mA" % n for n in range(1, 5)} |
           {"supply%d" % n: "+24 V supply beside input %d, at most 1 A" % n for n in range(1, 5)},
    # Each loop is supplied from the point beside its input, by the
    # convention the documentation states.
    device = Device(channels = {"in%d" % n: Channel(Loop420, p = supply, n = point)
                                for n, point, supply in [(1, "1", "2"), (2, "5", "4"), (3, "3", "6"), (4, "7", "8")]}),
    model = Model(electrical = Behaviour("PF.Devices.EL3054", ports = {
        "in1": "1", "in2": "5", "in3": "3", "in4": "7", "zero": "0 V"})),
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

    It also serves a three-wire sensor, one that is supplied on its own pair
    and sources its 4-20 mA: "The reference ground for the inputs is the 0 V
    power contact" (the EL30xx introduction, infosys 11326472459), and the
    I/O Analog Manual's "3-wire connection / Single Ended" figure takes the
    sensor's 0 V to that contact (infosys ioanalogmanual 3311905675). The
    EL3054 has no 0 V point of its own, so the sensor's 0 V lands on a
    terminal that brings the 0 V contact to the front, an EL9184 or EL9187
    on the same block; that routing is read from the two statements, not
    from an EL3054 page. The sensor's supply is the point beside its input,
    and its signal the input, which the channel reads as for a loop.
    """)

# Source: https://infosys.beckhoff.com/content/1033/el32xx/10048789131.html
#   point: 1=+R1  2=-R1  3=+R3  4=-R3
#          5=+R2  6=-R2  7=+R4  8=-R4
# The RTD terminal is powered from the E-bus and takes nothing from the power
# contacts, so it declares none: they pass through it untouched.
EL3204 = _terminal("EL3204", "rtd-input-terminal",
    {"ch1_p": "1", "ch1_n": "2", "ch2_p": "5", "ch2_n": "6",
     "ch3_p": "3", "ch3_n": "4", "ch4_p": "7", "ch4_n": "8"},
    does = {"ch%d_%s" % (n, s): "%sR%d, RTD channel %d" % ("+" if s == "p" else "-", n, n)
            for n in range(1, 5) for s in ["p", "n"]},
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

# --- Analog outputs and potential distribution, read 28 Nov 2026 ------------------

# Source: https://infosys.beckhoff.com/content/1033/el40xx/12759816715.html
#   point: 1=Output 1  2=Ground  3=Output 3  4=Ground
#          5=Output 2  6=Ground  7=Output 4  8=Ground
#   The four ground points are internally connected to each other, 500 mA each.
# Technical data, the product page and
# https://infosys.beckhoff.com/content/1033/el40xx/1712446731.html: -10 to
# +10 V, 12 bit, load > 5 kOhm (short-circuit proof), error < 0.1 % of the
# end value, conversion time about 250 µs, multiplexed, single ended; E-bus
# typ. 140 mA, power contacts typ. 40 mA at full output; isolation 500 V.
# The output stages are powered from the 24 V power contacts ("The output
# stages are powered by the 24 V supply", infosys 1712445707). Whether the
# ground points are joined to the 0 V power contact, the table does not say
# (the EL4032's says so for its 0 V points; this one's does not), so no net
# joins them here. Not stated: the short-circuit or maximum output current,
# the output impedance, the settling time.
EL4034 = _terminal("EL4034", "analog-output-terminal",
    {"out1": "1", "out2": "5", "out3": "3", "out4": "7",
     "gnd1": "2", "gnd2": "6", "gnd3": "4", "gnd4": "8"},
    does = {"out%d" % n: "output %d, -10 to +10 V, load > 5 kOhm" % n for n in range(1, 5)} |
           {"gnd%d" % n: "ground beside output %d, one node with the other three, at most 500 mA" % n for n in range(1, 5)},
    # Each output is paired with the ground point below it in its column; the
    # four grounds are one node, so the pairing is a wiring convention.
    device = Device(channels = {"out%d" % n: Channel(AnalogOut10V, out = o, ret = g)
                                for n, o, g in [(1, "1", "2"), (2, "5", "6"), (3, "3", "4"), (4, "7", "8")]}),
    nets = [{"name": "gnd", "ports": ["2", "4", "6", "8"]}],
    # PF.Devices.EL4034 bonds the grounds to the 0 V power contact through a
    # small resistance: assumed, as above; the point assignment is
    # infosys's table above, the bonding is not read from any page.
    model = Model(electrical = Behaviour("PF.Devices.EL4034", ports = {
        "out1": "1", "out2": "5", "out3": "3", "out4": "7", "gnd": "2", "sup": "+24 V", "zero": "0 V"})),
    datasheet = "https://www.beckhoff.com/en-en/products/i-o/ethercat-terminals/el-ed4xxx-analog-output/el4034.html",
    doc = """4-channel analog output, -10 to +10 V, 12 bit, single-ended, in a 12 mm housing.

    Outputs on points 1, 5, 3 and 7, each with a ground point below it;
    the four grounds are one node inside. The outputs are single-ended
    against that common ground, so a load with a differential input (a
    proportional valve's D and E) takes its reference from a ground point.
    The load must be over 5 kOhm. The output stages draw on the 24 V power
    contact, typically 40 mA at full output; the page does not say whether
    the grounds are the 0 V power contact, so this type does not join them.
    Outputs are multiplexed, about 250 µs a conversion.
    """)

# Source: https://download.beckhoff.com/download/Document/io/ethercat-terminals/el41xxen.pdf
# (version 4.9, section 2.8, pages 41 to 44):
#   point: 1=Output 1  2=GND  3=Output 3  4=GND
#          5=Output 2  6=GND  7=Output 4  8=GND
#   The four GND points are internally connected to each other, 40 mA each.
#   The table's comments name point 4 "signal ground for Output 2" and 6
#   "for Output 3", against the column each sits in; this type pairs each
#   output with the ground below it in its column (out2 with 6, out3 with
#   4). One node either way: the pairing is a wiring convention, not a pin.
# Technical data, the same section and the product page: -10 to +10 V,
# short-circuit proof, 16 bit including sign, load > 5 kOhm, accuracy
# < ±0.1 % at 0 to 55 °C, simultaneous output, 4 kSps (2.5 kSps with
# distributed clocks); outputs powered from the E-bus, typ. 190 mA; the page
# lists no power contact consumption, so the type declares no power
# contacts: they pass through it. Not stated: whether GND is the 0 V power
# contact, the short-circuit or maximum output current.
EL4134 = _terminal("EL4134", "analog-output-terminal",
    {"out1": "1", "out2": "5", "out3": "3", "out4": "7",
     "gnd1": "2", "gnd2": "6", "gnd3": "4", "gnd4": "8"},
    does = {"out%d" % n: "output %d, -10 to +10 V, load > 5 kOhm" % n for n in range(1, 5)} |
           {"gnd%d" % n: "signal ground beside output %d, one node with the other three, at most 40 mA" % n
            for n in range(1, 5)},
    contacts = False,
    device = Device(channels = {"out%d" % n: Channel(AnalogOut10V, out = o, ret = g)
                                for n, o, g in [(1, "1", "2"), (2, "5", "6"), (3, "3", "4"), (4, "7", "8")]}),
    nets = [{"name": "gnd", "ports": ["2", "4", "6", "8"]}],
    # E-bus powered and isolated from the field: PF.Devices.EL4134, whose
    # ground is bonded to nothing; its current limit is assumed.
    model = Model(electrical = Behaviour("PF.Devices.EL4134", ports = {
        "out1": "1", "out2": "5", "out3": "3", "out4": "7", "gnd": "2"})),
    datasheet = "https://www.beckhoff.com/en-en/products/i-o/ethercat-terminals/el-ed4xxx-analog-output/el4134.html",
    doc = """4-channel analog output, -10 to +10 V, 16 bit, single-ended, simultaneous, in a 12 mm housing.

    The same points as the EL4034, outputs on 1, 5, 3 and 7 and a common
    ground on 2, 4, 6 and 8, at 16 bit, the four outputs updated together.
    It is powered from the E-bus (typ. 190 mA) and takes nothing from the
    power contacts, so the field supply can be switched without it. Load
    over 5 kOhm. The machine uses this one: a valve's command and a drive's
    reference want the resolution, and the outputs must not depend on the
    field supply that an emergency stop switches.
    """)

# The HD housing's points: solid wire 0.08 to 1.5 mm² plugged in directly,
# stranded 0.25 to 1.5 mm², a ferrule 0.14 to 0.75 mm². Source:
# https://download.beckhoff.com/download/Document/io/ethercat-terminals/el9xxx_en.pdf
# (version 5.0.0, EL9184, pages 46 to 48). It states no strip length.
_HD_POINT = Landing(
    gauge = [(mm2(0.08), mm2(1.5))],
    insulation = UNLIMITED,
    forms = [
        Form(Bare, stranding = "solid"),
        Form(FERRULES, stranding = "fine", gauge = [(mm2(0.14), mm2(0.75))]),
        Form(Bare, stranding = "fine", gauge = [(mm2(0.25), mm2(1.5))]),
    ],
    source = "https://download.beckhoff.com/download/Document/io/ethercat-terminals/el9xxx_en.pdf")

# Source: the el9xxx manual above, pages 46 to 48: "+24 V 1-8: +24 V output
# (connected to positive power contact); 0V 9-16: 0 V output (connected to
# negative power contact)", at most 60 V DC and 10 A, no E-bus current. The
# housing is the HD 16-pin, 12 x 100 x 68 mm (product page). Which column
# each point is in, the manual's text does not say: they are drawn 1 to 8
# down the left and 9 to 16 down the right.
EL9184 = _terminal("EL9184", "potential-distribution-terminal",
    {"p%d" % n: str(n) for n in range(1, 9)} | {"z%d" % n: str(n + 8) for n in range(1, 9)},
    does = {"p%d" % n: "+24 V, on the +24 V power contact" for n in range(1, 9)} |
           {"z%d" % n: "0 V, on the 0 V power contact" for n in range(1, 9)},
    point = _HD_POINT,
    order = [str(n) for pair in [(r, r + 8) for r in range(1, 9)] for n in pair],
    nets = [{"name": "24v", "ports": ["+24 V"] + [str(n) for n in range(1, 9)]},
            {"name": "0v", "ports": ["0 V"] + [str(n) for n in range(9, 17)]}],
    datasheet = "https://www.beckhoff.com/en-en/products/i-o/ethercat-terminals/el-ed9xxx-system/el9184.html",
    doc = """Potential distribution terminal: eight +24 V points and eight 0 V points from the power contacts.

    Points 1 to 8 are on the +24 V power contact and points 9 to 16 on the
    0 V power contact, at up to 10 A. It is where a block's three-wire
    sensors take their supply and their 0 V: an EL3054 brings only the
    +24 V to its front. HD housing, 16 points in 12 mm, which take thinner
    wire than the 8-point terminals: a ferrule only up to 0.75 mm².
    """)

# Source: https://www.beckhoff.com/en-en/products/i-o/ethercat-terminals/el9xxx-system/el9187.html
EL9187 = _terminal("EL9187", "potential-distribution-terminal",
    {"p1": "1", "p2": "5", "p3": "2", "p4": "6",
     "p5": "3", "p6": "7", "p7": "4", "p8": "8"},
    does = {"p%d" % n: "0 V, on the 0 V power contact" for n in range(1, 9)},
    datasheet = "https://www.beckhoff.com/en-en/products/i-o/ethercat-terminals/el9xxx-system/el9187.html",
    nets = [{"name": "0v", "ports": ["0 V", "1", "2", "3", "4", "5", "6", "7", "8"]}],
    doc = """0 V potential distribution terminal: eight front points on the 0 V power contact.

    All eight terminal points and the 0 V power contact are one node, so this
    is where the returns of a block's field wiring land instead of on a
    separate strip. The +24 V power contact passes through without reaching the
    front. Rated at up to 10 A.
    """)

# Source: https://download.beckhoff.com/download/document/io/ethercat-terminals/el9xxx_en.pdf
# (version 5.0.0, pages 23 to 25):
#   point: 1 not used  2=+24 V  3=0 V  4=ground
#          5 not used  6=+24 V  7=0 V  8=protective conductor
#   2 and 6 are connected to each other and to the positive power contact,
#   3 and 7 to the negative, 4 and 8 to the PE power contact (from hardware
#   version 02). "Renewed infeed: yes": a power supply terminal's power
#   contacts are disconnected from the terminal on its left, "marking the
#   start of a new supply rail" (page 90). At most 10 A, 24 V DC; no E-bus
#   current listed. 12 x 100 x 68 mm, the product page.
EL9100 = _terminal("EL9100", "potential-supply-terminal",
    {"p1": "2", "p2": "6", "z1": "3", "z2": "7", "pe1": "4", "pe2": "8"},
    does = {"p1": "+24 V supply in, on the +24 V power contact", "p2": "+24 V supply in, on the +24 V power contact",
            "z1": "0 V, on the 0 V power contact", "z2": "0 V, on the 0 V power contact",
            "pe1": "ground, on the PE power contact", "pe2": "protective conductor, on the PE power contact"},
    nets = [{"name": "24v", "ports": ["+24 V", "2", "6"]}, {"name": "0v", "ports": ["0 V", "3", "7"]},
            {"name": "pe", "ports": ["PE", "4", "8"]}],
    # Points 1 and 5 are not used and are no ports: the face draws the six
    # that are, in their reading order.
    order = ["2", "6", "3", "7", "4", "8"],
    datasheet = "https://www.beckhoff.com/en-ca/products/i-o/ethercat-terminals/el-ed9xxx-system/el9100.html",
    doc = """Potential supply terminal, 24 V DC: a new feed for the power contacts to its right.

    Points 2 and 6 feed the +24 V power contact, 3 and 7 the 0 V, 4 and 8 the
    PE; its power contacts are cut from the terminal on its left, so the
    terminals to its right are a supply rail of their own, at up to 10 A.
    Points 1 and 5 are not used. It draws nothing from the E-bus.
    """)

# Source: https://www.beckhoff.com/en-us/products/i-o/ethercat-terminals/el-ed9xxx-system/el9011.html
# The page states a housing width of 5 mm. Height and depth are from
# Beckhoff's technical drawing "EL9011 Endkappe / Bus end cover" (document
# 0000011001, 10.11.2021), in the download finder:
# https://www.beckhoff.com/en-us/support/download-finder/search-result/?download_group=37409417
# It gives 100 mm high, 33.6 mm deep and 5 mm thick, 7.7 mm with the hooks
# that reach into the last terminal; the STEP model in the same download
# group has the same extents.
EL9011 = ComponentType("beckhoff.EL9011",
    part = Part(kind = "bus-end-cap", manufacturer = "Beckhoff", mpn = "EL9011",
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
EL6021 = _terminal("EL6021", "serial-interface-terminal",
    {"tx_p": "1", "tx_n": "5", "rx_p": "2", "rx_n": "6", "gnd": "3", "gnd2": "7", "shield": "4", "shield2": "8"},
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
load("@pf/components.star", "Pins")
load("@pf/specs.star", "Mating", "face_id")
load("@hardware/m12.star", "m12_face")

_EP2028 = "https://www.beckhoff.com/en-us/products/i-o/ethercat-box/epxxxx-industrial-housing/ep2xxx-digital-output/ep2028-0032.html"
_EP2028_PINS = "https://infosys.beckhoff.com/content/1033/ep20xx_ep28xx/1143596939.html"
# The Information System's EtherCAT Box documentation for the EP20xx, chapter
# Mounting and connection, Connections: the EtherCAT sockets' pins, and the
# supply voltages' pins with the statement that power IN and OUT are bridged.
_EP_ETHERCAT = "https://infosys.beckhoff.com/content/1033/ep20xx_ep28xx/8287005963.html"
_EP_SUPPLY = "https://infosys.beckhoff.com/content/1033/ep20xx_ep28xx/12125453067.html"

# A 7/8"-16UN 5-pin power connector, as Beckhoff names the EtherCAT Box's
# supply connectors; the pins are numbered as its pin assignment numbers them.
_SEVEN_EIGHTHS = "7/8\"-16UN 5-pin"

def _seven_eighths_face(prefix, gender):
    """A box's 7/8" power connector: pins 1 to 5 and its mating record.
    Beckhoff calls the male one a plug and the female one a socket; on the
    box both are receptacles, and a cordset end is the plug that meets them."""
    cavities = [str(n + 1) for n in range(5)]
    return {
        "pins": {prefix.rstrip(".") + c: prefix + c for c in cavities},
        "mating": Mating(face = [prefix + c for c in cavities], family = _SEVEN_EIGHTHS,
            role = "receptacle", cavities = cavities,
            mates_with = [face_id(_SEVEN_EIGHTHS, "plug")],
            correspondence = {c: c for c in cavities}, gender = gender,
            arrangement = "7/8\" 5-pin", source = _EP_SUPPLY),
    }

def _ep2028_0032():
    """EP2028-0032: eight M12 output sockets X01 to X08, one output each on
    pin 4, +24 V UP on pin 1, GNDP on pin 3, FE on pin 5; pin 2 of each socket
    carries the output of its neighbour, X01 with X02 and on. Two EtherCAT
    sockets, M8 4-pin, and a 7/8" power feed and downstream connection."""
    sockets = ["x0%d" % (n + 1) for n in range(8)]
    pins = {}
    faces = []
    # What each socket pin carries, from the Beckhoff Information System's
    # pin assignment; pin 2 carries the output of the socket's neighbour.
    does = {"1": "+24 V UP", "3": "GNDP", "4": "output", "5": "FE"}
    for n, socket in enumerate(sockets):
        face = m12_face("A", 5, "female", "receptacle", prefix = socket + ".")
        neighbour = sockets[n + 1 if n % 2 == 0 else n - 1].upper()
        pins = pins | {parameter: Pin(marking, doc = ("output of " + neighbour) if marking.endswith(".2")
                                       else does[marking.split(".")[-1]])
                       for parameter, marking in face["pins"].items()}
        faces.append(face["mating"])
    # EtherCAT in and out, M8 4-pin A-coded sockets; the shield is on the housing.
    ethercat = {"1": "Tx+", "2": "Rx+", "3": "Rx-", "4": "Tx-"}
    for name, way in [("ecat_in", "EtherCAT in"), ("ecat_out", "EtherCAT out")]:
        face = m12_face("A", 4, "female", "receptacle", size = "M8", prefix = name + ".")
        pins = pins | {parameter: Pin(marking, doc = way + ", " + ethercat[marking.split(".")[-1]])
                       for parameter, marking in face["pins"].items()}
        faces.append(face["mating"])
    # The supply: fed in on a 7/8" plug, passed on from a 7/8" socket.
    supply = {"1": "GNDP, ground of UP", "2": "GNDS, ground of US", "3": "FE, functional earth",
              "4": "+24 V US, control voltage", "5": "+24 V UP, peripheral voltage"}
    for name, way, gender in [("pwr_in", "supply in", "male"), ("pwr_out", "supply passed on", "female")]:
        face = _seven_eighths_face(name + ".", gender)
        pins = pins | {parameter: Pin(marking, doc = way + ", " + supply[marking.split(".")[-1]])
                       for parameter, marking in face["pins"].items()}
        faces.append(face["mating"])
    power = ["pwr_in.", "pwr_out."]
    channels = {"out%d" % (n + 1): Pins(DigitalOut24V, out = s + ".4", ret = s + ".3",
                    doc = "output %d on socket %s, pin 4, its return GNDP on pin 3" % (n + 1, s.upper()))
                for n, s in enumerate(sockets)}
    # Power IN and OUT are bridged inside, and the outputs' UP, GNDP and FE
    # are the supply's; GNDS and GNDP are isolated from each other.
    nets = [{"name": "UP", "ports": [s + ".1" for s in sockets] + [p + "5" for p in power]},
            {"name": "GNDP", "ports": [s + ".3" for s in sockets] + [p + "1" for p in power]},
            {"name": "FE", "ports": [s + ".5" for s in sockets] + [p + "3" for p in power]},
            {"name": "US", "ports": [p + "4" for p in power]},
            {"name": "GNDS", "ports": [p + "2" for p in power]}]
    for n in range(0, 8, 2):
        a, b = sockets[n], sockets[n + 1]
        nets.append({"name": "%s-%s.out" % (a, b), "ports": [a + ".2", b + ".4"]})
        nets.append({"name": "%s-%s.out" % (b, a), "ports": [b + ".2", a + ".4"]})
    return ComponentType("beckhoff.EP2028-0032",
        pins = pins | channels,
        nets = nets,
        # Its channels are its circuit parameters; UP is internal to its
        # model, since the skid does not draw the box's feed.
        device = Device(channels = {name: Channel(circuit) for name, circuit in channels.items()}),
        model = Model(electrical = Behaviour("PF.Devices.EP2028",
            ports = {"out%d" % (n + 1): s + ".4" for n, s in enumerate(sockets)} | {"gndp": "x01.3"})),
        mating = {"faces": [{"ports": f["face"]} | {k: v for k, v in f.items() if k != "face"} for f in faces]},
        part = Part(kind = "ethercat-box", manufacturer = "Beckhoff", mpn = "EP2028-0032",
            width = mm(60), height = mm(150), depth = mm(26.5), protection = "IP65/66/67", datasheet = _EP2028),
        datasheet = _EP2028,
        doc = """EtherCAT Box, eight digital outputs, 24 V DC, 2.8 A each, 16 A in all, one per M12 socket.

        Sockets X01 to X08 are M12 5-pin A-coded; the pin assignment is the
        Beckhoff Information System's for this box (pins 2 and 4 of each pair
        of sockets are joined inside). EtherCAT enters and leaves on M8 4-pin
        sockets, Tx+ on 1, Rx+ on 2, Rx- on 3, Tx- on 4. Power is fed in on
        a 7/8" plug and passed on from a 7/8" socket, bridged inside: GNDP on
        1, GNDS on 2, FE on 3, US on 4, UP on 5. The outputs are supplied
        from UP; GNDS and GNDP are isolated. 60 x 150 x 26.5 mm, IP65/66/67.
        """)

"""EP2028-0032: EtherCAT Box, 8 digital outputs at 2.8 A on M12 sockets."""
EP2028_0032 = _ep2028_0032()
