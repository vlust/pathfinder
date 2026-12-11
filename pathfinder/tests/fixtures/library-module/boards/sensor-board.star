"""A sensor board: a sensor and its header on one carrier, bought as one.

The fixture library's one module, the shape the boards of step 6 will have:
a design that uses it sees one part, with its io as its ports.
"""
load("@pf/components.star", "ComponentType")
load("@pf/generics.star", "PIN_HEADER", "SENSOR")

signal = io(Net)
ret = io(Net)

Presentation(kind = "sensor board")

Header = ComponentType("fixture.Header", parent = PIN_HEADER, pins = {"p": "1", "n": "2"},
    part = Part(manufacturer = "Fixture", mpn = "H-2"))
Sensor = ComponentType("fixture.Sensor", parent = SENSOR, pins = ["a", "b"],
    part = Part(manufacturer = "Fixture", mpn = "S-1"))

Header("J1", p = signal, n = ret)
Sensor("U1", a = signal, b = ret)
