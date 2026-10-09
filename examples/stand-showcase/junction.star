"""Field junction box with a WAGO block for every allocated circuit."""
load("//lib/interfaces.star", "Field", "Rtd2Wire", "Loop420", "DigitalOut24V", "DigitalIn24V")
load("@hardware/wago.star", "TopJobS_2002_1201")
load("@hardware/mechanical.star", "JunctionEnclosure")
load("@pf/routing.star", "place")
field = io("field", Field)
temperature = io("temperature", Rtd2Wire)
temperature2 = io("temperature2", Rtd2Wire)
pressure = io("pressure", Loop420)
fill = io("fill", DigitalOut24V)
vent = io("vent", DigitalOut24V)
position = io("position", DigitalIn24V)
X2 = [
    TopJobS_2002_1201("X2.1", p1 = field.rtd1_p, p2 = temperature.p),
    TopJobS_2002_1201("X2.2", p1 = field.rtd1_n, p2 = temperature.n),
    TopJobS_2002_1201("X2.3", p1 = field.loop_p, p2 = pressure.p),
    TopJobS_2002_1201("X2.4", p1 = field.loop_n, p2 = pressure.n),
    TopJobS_2002_1201("X2.5", p1 = field.fill_out, p2 = fill.out),
    TopJobS_2002_1201("X2.6", p1 = field.fill_ret, p2 = fill.ret),
    TopJobS_2002_1201("X2.7", p1 = field.vent_out, p2 = vent.out),
    TopJobS_2002_1201("X2.8", p1 = field.vent_ret, p2 = vent.ret),
    TopJobS_2002_1201("X2.9", p1 = field.rtd2_p, p2 = temperature2.p),
    TopJobS_2002_1201("X2.10", p1 = field.rtd2_n, p2 = temperature2.n),
    TopJobS_2002_1201("X2.11", p1 = field.switch_feed, p2 = position.feed),
    TopJobS_2002_1201("X2.12", p1 = field.switch_sig, p2 = position.sig),
]
# Every circuit enters on side 1 of its block and leaves on side 2.
expose(field, kind = "entry", at = {str(n + 1): block.p1 for n, block in enumerate(X2)})
[expose(name, kind = "entry", at = {"1": X2[first].p2, "2": X2[first + 1].p2})
 for name, first in [("temperature", 0), ("pressure", 2), ("fill", 4), ("vent", 6),
                     ("temperature2", 8), ("position", 10)]]
JunctionEnclosure("ENCLOSURE")
Cabinet(name = "JB-1")
Presentation(lens = "electrical")
Layout(placements = {
    "X2.1": place(at = (80, 100)),
    "X2.2": place(at = (145, 100)),
    "X2.3": place(at = (210, 100)),
    "X2.4": place(at = (275, 100)),
    "X2.5": place(at = (340, 100)),
    "X2.6": place(at = (405, 100)),
    "X2.7": place(at = (470, 100)),
    "X2.8": place(at = (535, 100)),
    "X2.9": place(at = (600, 100)),
    "X2.10": place(at = (665, 100)),
    "X2.11": place(at = (730, 100)),
    "X2.12": place(at = (795, 100)),
}, source = "Authored terminal order; enclosure not dimensioned")
