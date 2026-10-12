"""Two physical cores between two connectors, using port handles."""

source = Component(name = "X1", pins = {"1": Net, "2": Net})
sink = Component(name = "X2", pins = {"1": None, "2": None})

def core(pin):
    return Component("W1." + pin, pins = {"a": source[pin], "b": sink[pin]}, nets = [["a", "b"]],
        type = "pf.Core", attributes = {"gauge": mm2(0.5), "length": mm(2500)},
        aspects = {"part": Part(kind = "core")})

cores = [core(pin) for pin in ["1", "2"]]
