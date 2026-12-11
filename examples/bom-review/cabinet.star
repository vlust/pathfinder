"""One multi-domain valve, repeated contacts and a nested harness's materials.

How the cabinet is built, the bolt that holds it among it, is in
cabinet.layout.star.
"""
load("@hardware/electrical.star", "TestConnector4")
load("@pf/generics.star", "SENSOR", "SOLENOID_VALVE")
load("@pf/components.star", "part_with")
count = config("count", int)
Materials = Module("materials.star")

def contacts():
    for n in range(count):
        TestConnector4("X%d" % (n + 1))

contacts()
Component("V1", ports = {"coil": Net("coil"), "in": Line("supply"), "out": Line("outlet")},
    attributes = {"tag": "FV-101"},
    aspects = {"part": part_with(SOLENOID_VALVE, doc = "Generic dual-domain valve")})
Component("FLOW", ports = {"in": Line("sensor_in")}, aspects = {"part": part_with(SENSOR)})
Materials(name = "W-1", count = count)
