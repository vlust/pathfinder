"""Field junction box with a WAGO block for every allocated circuit."""
load("//lib/interfaces.star", "Field", "Rtd2Wire", "Loop420", "DigitalOut24V", "DigitalIn24V")
load("@hardware/wago.star", "TopJobS_2002_1201")
load("@hardware/mechanical.star", "JunctionEnclosure")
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
JunctionEnclosure("ENCLOSURE")
Cabinet(name = "JB-1")
Presentation(lens = "electrical")
