"""Read one 4–20 mA pressure loop through a pair of feed-through blocks.

The field run ends at point 1 of each block. Point 2 is wired to the
terminal card at the cabinet bench.
"""
load("@hardware/interfaces.star", "Loop420")
load("@hardware/process.star", "PressureTransmitter")
load("@hardware/wago.star", "TopJobS_2002_1201")
load("@hardware/cables.star", "TwoCore05")

tag = config(str)
length = config(mm)
reading = io(Loop420)
tap = io(Line)
pair = Loop420("field")
sensor = PressureTransmitter("PT-" + tag, tag = "PT-" + tag, process = tap, loop = pair)
positive = TopJobS_2002_1201("X%s.1" % tag, p1 = pair.p, p2 = reading.p)
negative = TopJobS_2002_1201("X%s.2" % tag, p1 = pair.n, p2 = reading.n)
lead = TwoCore05("W" + tag, length = length, a1 = sensor.p, a2 = sensor.n, b1 = positive.p1, b2 = negative.p1)
require("max-length", at = lead, limit = mm(6000))
