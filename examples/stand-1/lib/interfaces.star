"""Physical interfaces and allocation shared by cabinet, harness, and JB."""
load("@pf/symbols.star", "Terminal")
Rtd2Wire = interface(p = Net, n = Net)
Loop420 = interface(p = Net, n = Net)
DigitalOut24V = interface(out = Net, ret = Net)

def field_interface(n):
    # Fixed circuits retain their names as probe contacts are appended.
    return interface(**dict([(f, Net) for f in ["loop_p", "loop_n", "fill_out", "fill_ret", "vent_out", "vent_ret"] +
        ["rtd%d_%s" % (i + 1, pole) for i in range(n) for pole in ["p", "n"]]]))

def terminal(name, a, b, circuit = "Spare"):
    return Component(name, pins = {"a": a, "b": b},
        segments = [segment(a, b, kind = "terminal")],
        part = Part(kind = "spring-terminal", gauge = mm2(0.5)),
        properties = {"viewer": {"purpose": circuit}},
        symbol = Terminal)

# Example design assignments, not a manufacturer's pinout. Explicit fixed
# positions keep existing hardware identities stable when probes are added.
def field_allocation(n):
    return {"loop_p": "1", "loop_n": "2", "fill_out": "3", "fill_ret": "4",
            "vent_out": "5", "vent_ret": "6"} | {
        "rtd%d_%s" % (i + 1, pole): str(7 + 2 * i + offset)
        for i in range(n) for offset, pole in enumerate(["p", "n"])}
