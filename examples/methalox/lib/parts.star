"""The project's own parts: what is designed here, not bought, and the edge
of what is drawn.

None of these has a datasheet. A tank is a vessel this project designs;
the supplies are the boundaries of the drawing, as a mains feed is.
"""
load("@pf/components.star", "ComponentType", "Pins")
load("@pf/generics.star", "FASTENER")
load("@pf/specs.star", "Landing")
load("@pf/symbols.star", "BusBar")
load("@hardware/process.star", "tank_type")

"""A propellant tank with one thermowell: inlet N1, pressure tap N2, vent
N4. A vessel this project designs; it has no datasheet."""
PropellantTank = tank_type(1)

"""Liquid oxygen, as the station receives it: the edge of the drawing."""
LoxSupply = ComponentType("methalox.LoxSupply", ports = ["port"],
    doc = "Where liquid oxygen enters the station, as a boundary: a supply nobody here designs.")
"""Liquid methane, as the station receives it: the edge of the drawing."""
Ch4Supply = ComponentType("methalox.Ch4Supply", ports = ["port"],
    doc = "Where liquid methane enters the station, as a boundary.")

"""A copper stud with three lug positions, M6: what the battery box's
positive and return meet on. Designed here; it has no datasheet, and says
nothing of how a lug lands on it."""
BusStud = ComponentType("methalox.BusStud", parent = FASTENER,
    pins = {"p1": "1", "p2": "2", "p3": "3"},
    nets = [{"name": "stud", "ports": ["1", "2", "3"]}],
    part = Part(thread = "M6"),
    symbol = BusBar(a = "1", b = "2", c = "3"),
    landing = {pin: Landing(source = "designed here: an M6 lug, which no page read states")
               for pin in ["1", "2", "3"]},
    doc = "A copper stud with three lug positions on one node, designed for the battery box.")

"""A fill coupling on the umbilical plate: one per propellant. The product
is not selected: no datasheet was read for one."""
FillCoupling = ComponentType("methalox.FillCoupling", ports = ["vehicle", "umbilical"],
    nets = [["vehicle", "umbilical"]],
    doc = "A cryogenic quick-disconnect coupling, its product not yet selected.")
