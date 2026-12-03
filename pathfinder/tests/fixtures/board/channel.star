"""An indicator: an LED and the resistor that sets its current, driven
from one net to ground."""
load("@pf/board.star", "Led", "Resistor")

drive = io(Net)
gnd = io(Net)
color = config("color", str)

lit = Net()

r1 = Resistor("R1", value = "1k", package = "0402", p1 = drive, p2 = lit)
d1 = Led("D1", color = color, package = "0603", a = lit, k = gnd)
