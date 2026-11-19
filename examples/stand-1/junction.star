"""Junction box: the field harness lands on terminal strip X2.

The harness arrives as flying leads rather than a plug, so each core lands on
its own terminal. Probe, transmitter, and valve cables leave from the other
side of the same terminals, at the same node under different names.
"""
load("//lib/interfaces.star", "Field", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/mechanical.star", "JunctionEnclosure")

field = io(Field)
temperature = io(Rtd2Wire)
pressure = io(Loop420)
fill = io(DigitalOut24V)
vent = io(DigitalOut24V)

# The field cables' circuits, in the strip's order.
internal = Field("internal",
    loop_p = pressure.p,
    loop_n = pressure.n,
    fill_out = fill.out,
    fill_ret = fill.ret,
    vent_out = vent.out,
    vent_ret = vent.ret,
    rtd1_p = temperature.p,
    rtd1_n = temperature.n,
)
Strip = Module("strip.star")
Strip(name = "X2", a = field, b = internal)
JunctionEnclosure("ENCLOSURE")
Cabinet(name = "JB-1")
