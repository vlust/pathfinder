"""Physical interfaces and allocation shared by cabinet, harness, and JB."""
load("@pf/symbols.star", "Terminal")
Rtd2Wire = interface(p = Net, n = Net)
Loop420 = interface(p = Net, n = Net)
DigitalOut24V = interface(out = Net, ret = Net)

def field_interface(n):
    # Fixed circuits retain their names as probe contacts are appended.
    return interface(**dict([(f, Net) for f in ["loop_p", "loop_n", "fill_out", "fill_ret", "vent_out", "vent_ret"] +
        ["rtd%d_%s" % (i + 1, pole) for i in range(n) for pole in ["p", "n"]]]))

def terminal(name, a, b):
    return Component(name, pins = {"a": a, "b": b},
        segments = [segment(a, b, kind = "terminal")],
        part = Part(kind = "spring-terminal", gauge = mm2(0.5)),
        symbol = Terminal)
