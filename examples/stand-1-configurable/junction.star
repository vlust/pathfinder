"""Junction box: the field harness lands on terminal strip X2.

The harness arrives as flying leads rather than a plug, so each core lands on
its own terminal. Probe, transmitter, and valve cables leave from the other
side of the same terminals, at the same potential under different names.
"""
load("//lib/interfaces.star", "Rtd2Wire", "Loop420", "DigitalOut24V")
load("@hardware/mechanical.star", "JunctionEnclosure")
ITF = config("ITF", Interface)
positions = config("positions", dict)
n_probes = config("n_probes", int)
field = io("field", ITF)
rtd = io("rtd", array(Rtd2Wire, n_probes))
loop = io("loop", Loop420)
do = io("do", array(DigitalOut24V, 2))
Strip = Module("@hardware/TerminalStrip.star")
fixed = {"loop_p": loop.p, "loop_n": loop.n, "fill_out": do[0].out,
    "fill_ret": do[0].ret, "vent_out": do[1].out, "vent_ret": do[1].ret}
probe_pins = {"rtd%d_%s" % (i + 1, pole): rtd[i][pole] for i in range(n_probes) for pole in ["p", "n"]}
internal = ITF("internal", **(fixed | probe_pins))
X2 = Strip(name = "X2", ITF = ITF, a = field, b = internal, positions = positions)
JunctionEnclosure("ENCLOSURE")
Cabinet(name = "JB-1")
expose("field", at = X2, kind = "entry")
