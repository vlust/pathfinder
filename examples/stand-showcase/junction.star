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
TopJobS_2002_1201("X2.1", p1 = field.rtd1_p, p2 = temperature.p)
TopJobS_2002_1201("X2.2", p1 = field.rtd1_n, p2 = temperature.n)
TopJobS_2002_1201("X2.3", p1 = field.loop_p, p2 = pressure.p)
TopJobS_2002_1201("X2.4", p1 = field.loop_n, p2 = pressure.n)
TopJobS_2002_1201("X2.5", p1 = field.fill_out, p2 = fill.out)
TopJobS_2002_1201("X2.6", p1 = field.fill_ret, p2 = fill.ret)
TopJobS_2002_1201("X2.7", p1 = field.vent_out, p2 = vent.out)
TopJobS_2002_1201("X2.8", p1 = field.vent_ret, p2 = vent.ret)
TopJobS_2002_1201("X2.9", p1 = field.rtd2_p, p2 = temperature2.p)
TopJobS_2002_1201("X2.10", p1 = field.rtd2_n, p2 = temperature2.n)
TopJobS_2002_1201("X2.11", p1 = field.switch_feed, p2 = position.feed)
TopJobS_2002_1201("X2.12", p1 = field.switch_sig, p2 = position.sig)
endpoint("field", kind = "entry", contacts = {
    "1": "X2.1:1",
    "2": "X2.2:1",
    "3": "X2.3:1",
    "4": "X2.4:1",
    "5": "X2.5:1",
    "6": "X2.6:1",
    "7": "X2.7:1",
    "8": "X2.8:1",
    "9": "X2.9:1",
    "10": "X2.10:1",
    "11": "X2.11:1",
    "12": "X2.12:1",
})
expose("field", at = "field")
endpoint("temperature", kind = "terminals", contacts = {"1": "X2.1:2", "2": "X2.2:2"})
expose("temperature", at = "temperature", kind = "entry")
endpoint("pressure", kind = "terminals", contacts = {"1": "X2.3:2", "2": "X2.4:2"})
expose("pressure", at = "pressure", kind = "entry")
endpoint("fill", kind = "terminals", contacts = {"1": "X2.5:2", "2": "X2.6:2"})
expose("fill", at = "fill", kind = "entry")
endpoint("vent", kind = "terminals", contacts = {"1": "X2.7:2", "2": "X2.8:2"})
expose("vent", at = "vent", kind = "entry")
endpoint("temperature2", kind = "terminals", contacts = {"1": "X2.9:2", "2": "X2.10:2"})
expose("temperature2", at = "temperature2", kind = "entry")
endpoint("position", kind = "terminals", contacts = {"1": "X2.11:2", "2": "X2.12:2"})
expose("position", at = "position", kind = "entry")
JunctionEnclosure("ENCLOSURE")
Cabinet(name = "JB-1")
View(lens = "electrical")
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
