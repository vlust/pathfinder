"""Junction box: the field harness lands on terminal strip X2.

The harness arrives as flying leads rather than a plug, so each core lands on
its own terminal. Probe, transmitter, and valve cables leave from the other
side of the same terminals, at the same potential under different names.
"""
load("//lib/interfaces.star", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/mechanical.star", "JunctionEnclosure")
ITF = config("ITF", Interface)
positions = config("positions", dict)
field = io("field", ITF)
temperature = io("temperature", Rtd2Wire)
pressure = io("pressure", Loop420)
fill = io("fill", DigitalOut24V)
vent = io("vent", DigitalOut24V)
Strip = Module("@hardware/TerminalStrip.star")
internal = ITF("internal",
    loop_p = pressure.p,
    loop_n = pressure.n,
    fill_out = fill.out,
    fill_ret = fill.ret,
    vent_out = vent.out,
    vent_ret = vent.ret,
    rtd1_p = temperature.p,
    rtd1_n = temperature.n,
)
X2 = Strip(name = "X2", ITF = ITF, a = field, b = internal, positions = positions)
JunctionEnclosure("ENCLOSURE")
Cabinet(name = "JB-1")
expose("field", at = X2, kind = "entry")
