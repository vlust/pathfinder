load("//lib/interfaces.star", "Rtd2Wire", "Loop420", "DigitalOut24V", "terminal")
ITF = config("ITF", Interface)
n_probes = config("n_probes", int)
x1 = io("x1", ITF)
rtd = io("rtd", array(Rtd2Wire, n_probes))
loop = io("loop", Loop420)
do = io("do", array(DigitalOut24V, 2))
Connector = Module("@pf/generics/Connector.star")
back = ITF("back")
Connector(name = "X1", ITF = ITF, face = x1, back = back, gender = "female")
fixed = {"loop_p": loop.p, "loop_n": loop.n, "fill_out": do[0].out,
    "fill_ret": do[0].ret, "vent_out": do[1].out, "vent_ret": do[1].ret}
probe_pins = {"rtd%d_%s" % (i + 1, pole): rtd[i][pole] for i in range(n_probes) for pole in ["p", "n"]}
terminals = [terminal("X2-" + f, back[f], (fixed | probe_pins)[f]) for f in ITF.fields]
Component("ENCLOSURE", part = Part(kind = "junction-box"))
Cabinet(name = "JB-1")
