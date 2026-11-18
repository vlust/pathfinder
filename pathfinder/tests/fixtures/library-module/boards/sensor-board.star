"""A sensor board: a sensor and its header on one carrier, bought as one.

The fixture library's one module, the shape the boards of step 6 will have:
a design that uses it sees one part, with its io as its ports.
"""
load("@pf/components.star", "ComponentType")

signal = io("signal", Net)
ret = io("ret", Net)

Presentation(kind = "sensor board")

Header = ComponentType("fixture.Header", pins = {"p": "1", "n": "2"},
    part = Part(kind = "header", manufacturer = "Fixture", mpn = "H-2"))
Sensor = ComponentType("fixture.Sensor", pins = ["a", "b"],
    part = Part(kind = "sensor", manufacturer = "Fixture", mpn = "S-1"))

Header("J1", p = signal, n = ret)
Sensor("U1", a = signal, b = ret)
