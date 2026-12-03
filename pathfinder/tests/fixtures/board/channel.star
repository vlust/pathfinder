"""An indicator: an LED and the resistor that sets its current, driven
from one net to ground."""
load("@pf/board.star", "Led", "Resistor", "CHIP_0402", "CHIP_0603")

drive = io(Net)
gnd = io(Net)
# The colour of its light, a choice of @pf/board.star: GREEN.
color = config("color", dict)

lit = Net()

r1 = Resistor("R1", value = kohm(1), package = CHIP_0402, p1 = drive, p2 = lit)
d1 = Led("D1", color = color, package = CHIP_0603, a = lit, k = gnd)
