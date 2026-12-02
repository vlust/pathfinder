"""The project's own parts: what is designed here, not bought, and the edge
of what is drawn.

None of these has a datasheet. A tank is a vessel this project designs; the
flight computer is the board inside the avionics box, which step 7 of the
plan builds; the supplies are the boundaries of the drawing, as a mains
feed is.
"""
load("@pf/components.star", "ComponentType", "Pins")
load("@pf/specs.star", "Landing")
load("@pf/symbols.star", "BusBar")
load("@hardware/process.star", "tank_type")
load("@pf/components.star", "Attribute")
load("@pf/sim.star", "Behaviour", "Channel", "Device", "Model", "attribute")
load("@hardware/interfaces.star", "DigitalOut24V", "Loop420", "Rtd2Wire")
load("@hardware/media.star", "LCH4", "LOX")
load("//lib/interfaces.star", "PowerAtBox", "TankAtBox")

"""A propellant tank with one thermowell: inlet N1, pressure tap N2, vent
N4. A vessel this project designs; it has no datasheet."""
PropellantTank = tank_type(1)

"""The flight computer: the board inside the avionics box, drawn as the
edge of what this step designs. It reads and drives each tank's circuits
and the bus, as its two receptacles' backs present them."""
FlightComputer = ComponentType("methalox.FlightComputer",
    pins = {"lox_p_p": "LOX.P+", "lox_p_n": "LOX.P-", "lox_t_p": "LOX.T+", "lox_t_n": "LOX.T-",
            "lox_fill": "LOX.FILL", "lox_vent": "LOX.VENT", "lox_ret": "LOX.RET",
            "ch4_p_p": "CH4.P+", "ch4_p_n": "CH4.P-", "ch4_t_p": "CH4.T+", "ch4_t_n": "CH4.T-",
            "ch4_fill": "CH4.FILL", "ch4_vent": "CH4.VENT", "ch4_ret": "CH4.RET",
            "bus_p": "BUS+", "bus_n": "BUS-", "coil_out": "K.OUT", "coil_ret": "K.RET",
            "data_a": "RS485.A", "data_b": "RS485.B", "data_screen": "RS485.S"},
    # Its channels are what step 7's board will read and drive, on the pins
    # it has now; its outputs run from the vehicle's 28 V bus.
    device = Device(channels = {
        "lox_p": Channel(Loop420, p = "LOX.P+", n = "LOX.P-"),
        "ch4_p": Channel(Loop420, p = "CH4.P+", n = "CH4.P-"),
        "lox_t": Channel(Rtd2Wire, p = "LOX.T+", n = "LOX.T-"),
        "ch4_t": Channel(Rtd2Wire, p = "CH4.T+", n = "CH4.T-"),
        "lox_fill": Channel(DigitalOut24V, out = "LOX.FILL", ret = "LOX.RET"),
        "lox_vent": Channel(DigitalOut24V, out = "LOX.VENT", ret = "LOX.RET"),
        "ch4_fill": Channel(DigitalOut24V, out = "CH4.FILL", ret = "CH4.RET"),
        "ch4_vent": Channel(DigitalOut24V, out = "CH4.VENT", ret = "CH4.RET"),
        "contactor": Channel(DigitalOut24V, out = "K.OUT", ret = "K.RET"),
    }),
    model = Model(electrical = Behaviour("PF.Devices.FlightComputer", ports = {
        "lox_p_p": "LOX.P+", "lox_p_n": "LOX.P-", "lox_t_p": "LOX.T+", "lox_t_n": "LOX.T-",
        "lox_fill": "LOX.FILL", "lox_vent": "LOX.VENT", "lox_ret": "LOX.RET",
        "ch4_p_p": "CH4.P+", "ch4_p_n": "CH4.P-", "ch4_t_p": "CH4.T+", "ch4_t_n": "CH4.T-",
        "ch4_fill": "CH4.FILL", "ch4_vent": "CH4.VENT", "ch4_ret": "CH4.RET",
        "coil_out": "K.OUT", "coil_ret": "K.RET"})),
    doc = """The avionics board, as the edge of this design: its pins are the signals its
    receptacles bring in. What it does with them is step 7's.
    """)

"""Liquid oxygen, as the station receives it: the edge of the drawing."""
LoxSupply = ComponentType("methalox.LoxSupply", ports = ["port"],
    attributes = {"pressure": Attribute(bar, default = bar(7), doc = "absolute pressure it delivers at")},
    model = Model(fluidic = Behaviour("PF.Fluid.Supply", ports = {"port": "port"},
        params = {"p_set": attribute("pressure")}, show = {"pressure": "port.p"}), medium = LOX),
    doc = "Where liquid oxygen enters the station, as a boundary: a supply nobody here designs.")
"""Liquid methane, as the station receives it: the edge of the drawing."""
Ch4Supply = ComponentType("methalox.Ch4Supply", ports = ["port"],
    attributes = {"pressure": Attribute(bar, default = bar(7), doc = "absolute pressure it delivers at")},
    model = Model(fluidic = Behaviour("PF.Fluid.Supply", ports = {"port": "port"},
        params = {"p_set": attribute("pressure")}, show = {"pressure": "port.p"}), medium = LCH4),
    doc = "Where liquid methane enters the station, as a boundary.")

"""A copper stud with three lug positions, M6: what the battery box's
positive and return meet on. Designed here; it has no datasheet, and says
nothing of how a lug lands on it."""
BusStud = ComponentType("methalox.BusStud",
    pins = {"p1": "1", "p2": "2", "p3": "3"},
    nets = [{"name": "stud", "ports": ["1", "2", "3"]}],
    part = Part(kind = "bus-stud", designed = "methalox", thread = "M6"),
    symbol = BusBar(a = "1", b = "2", c = "3"),
    landing = {pin: Landing(source = "designed here: an M6 lug, which no page read states")
               for pin in ["1", "2", "3"]},
    doc = "A copper stud with three lug positions on one node, designed for the battery box.")

"""A fill coupling on the umbilical plate: one per propellant. The product
is not selected: no datasheet was read for one."""
FillCoupling = ComponentType("methalox.FillCoupling", ports = ["vehicle", "umbilical"],
    nets = [["vehicle", "umbilical"]],
    doc = "A cryogenic quick-disconnect coupling, its product not yet selected.")
