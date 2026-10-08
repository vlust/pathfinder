"""Two physical cable cores between two connectors, using port handles."""

source = Component(name = "X1", pins = ["1", "2"])
sink = Component(name = "X2", pins = {"1": None, "2": None})

def core(pin):
    return link("A." + pin, "B." + pin, role = "conductor", kind = "core", gauge = mm2(0.5), length = mm(2500))

cable = Component(
    name = "W1",
    pins = {"A.1": source["1"], "A.2": source["2"], "B.1": sink["1"], "B.2": sink["2"]},
    links = [core(pin) for pin in ["1", "2"]],
    part = Part(kind = "cable", spec = {"cores": 2, "gauge": mm2(0.5)}),
    properties = {"length": mm(2500)},
)
